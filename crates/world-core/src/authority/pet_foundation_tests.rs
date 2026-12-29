//! Actual authority consumers; private admissions do not enable a production job.
use super::*;
use crate::{
    jobs::{ChangeContext, Job},
    pets::{Admission, Command as PetCommand, Owner, Recipient, Target},
};

fn send(h: &mut Authority, command: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn step(h: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn fixture() -> Authority {
    let mut h = physical_authority_tests::ranged_fixture(Job::Warrior, 50, None, None, 0);
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::Disengage));
    // This shared physical fixture predates native encounter adoption. Bind
    // its owner to the real saved definition before admitting any NPC pet.
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    if !h.state.career.encounters_enabled() {
        assert!(h.state.career.adopt_encounters(context).unwrap());
    }
    let opponent = h.state.practice.unwrap().opponent;
    h.state.practice = Some(
        crate::practice::Round::for_career(opponent, h.state.health.hp, h.state.career).unwrap(),
    );
    h.state.area_motion = crate::area_motion::Motion::from_population(
        h.state.area.as_ref().unwrap(),
        &h.state.area_combat,
        h.state.practice,
    );
    h
}
fn hostile(h: &mut Authority, level: u8) -> u32 {
    let owner = h.state.practice.unwrap().opponent.npc_id();
    let area = h.state.area.as_ref().unwrap();
    let admission = Admission::called(
        Owner::Hostile(owner),
        4,
        level.min(crate::melee_skills::foe_level(h.state.practice.unwrap())),
        area.binding().scene,
        area.identity(),
    )
    .unwrap();
    assert!(h.state.pets.hostile_mut().admit(admission).unwrap());
    let position = h.state.player.position + Vec3::X * 1.2;
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(area.binding().scene, area.identity(), position, 0.));
    h.state.pets.hostile().generation()
}
fn private_job(h: &mut Authority, job: Job) {
    // Trusted earned support fixture. Main-job availability and combat rows
    // remain unchanged; no production selection route enables the pet job.
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    if !h.state.career.support().ready() {
        assert!(h.state.career.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(h.state.career.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(h.state.career.observe_support_zone());
    }
    h.state.career.change_main(job, context, rules).unwrap();
    h.state
        .career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(25)
                .unwrap(),
            rules,
        )
        .unwrap();
    h.state
        .career
        .change_main(Job::Warrior, context, rules)
        .unwrap();
    if crate::melee_skills::career_level(h.state.career) < 50 {
        h.state
            .career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                rules,
            )
            .unwrap();
    }
    let mut extension = h.state.career.encode_support_extension();
    extension[16] = job as u8;
    h.state
        .career
        .restore_support_extension(&extension)
        .unwrap();
    assert_eq!(
        h.state.career.support_level_for_selected(rules).unwrap(),
        Some((job, 25))
    );
    h.state.health.hp = h.state.resource_caps().hp;
    if let Some(round) = h.state.practice.as_mut() {
        round
            .sync_character(h.state.career, h.state.health.hp)
            .unwrap();
    }
}

fn player_pet(h: &mut Authority, position: Vec3) -> u32 {
    private_job(h, Job::Summoner);
    let area = h.state.area.as_ref().unwrap();
    let admission =
        Admission::called(Owner::Player, 4, 25, area.binding().scene, area.identity()).unwrap();
    assert!(h.state.pets.player_mut().admit(admission).unwrap());
    assert!(h
        .state
        .pets
        .player_mut()
        .place(area.binding().scene, area.identity(), position, 0.));
    h.state.pets.player().generation()
}

/// Prior March is a qualified pure completed-cast input; the selected pet,
/// actual player admission, saved binding and damage route below are live.
#[test]
fn bard_tempo_hostile_pet_manual_and_auto_pay_exact_binding_and_cold_restore_once() {
    use crate::bard_tempo::Channel;
    for automatic in [false, true] {
        let mut h = fixture();
        bard_tempo_master_tests::prior_march(&mut h);
        let generation = hostile(&mut h, 50);
        let owner = h.state.practice.unwrap().opponent.npc_id();
        let recipient = Recipient::HostilePet { owner, generation };
        assert!(send(
            &mut h,
            Command::SelectHostilePet { owner, generation }
        ));
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let pet_hp = h.state.pets.hostile().hp();
        let attacker = crate::physical::player(&h.state);
        let defender = pet_actions::fighter(h.state.pets.hostile()).unwrap();
        let chance = crate::melee_skills::hit_rate(
            attacker.accuracy,
            defender.evasion,
            attacker.level,
            defender.level,
        );
        // Select a prior saved RNG stream, as in the existing manual pet test.
        // Actual hit resolution remains in the ordinary paid impact consumer.
        for _ in 0..128 {
            let mut probe = h.state.tactical.skills;
            if probe.roll(chance) {
                break;
            }
            h.state.tactical.skills.roll(50);
        }
        if automatic {
            assert!(send(&mut h, Command::SetAutoAttack(true)));
            assert!(h.state.practice.unwrap().player_swing.is_none());
            assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
            step(&mut h, 1);
        } else {
            assert!(send(&mut h, Command::Attack));
        }
        let paid = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
        let round = h.state.practice.unwrap();
        assert_eq!(paid.base_paid, u32::from(round.cycle_ticks));
        assert_eq!(paid.observed_remaining, u32::from(round.cooldown));
        assert!(paid.march > 0);
        assert_eq!(
            h.state
                .pets
                .cast_recipient(pet_actions::PLAYER_MELEE, pet_actions::PLAYER_MELEE_SPELL),
            Some(recipient)
        );
        assert_eq!(
            h.state.pets.hostile().hp(),
            pet_hp,
            "payment is not an instant hit"
        );
        assert_eq!(round.enemy_hp, owner_hp);
        step(&mut h, 4);
        let saved = h.checkpoint();
        let mut cold = fixture();
        cold.restore(saved.clone()).unwrap();
        assert!(cold.state.selected_hostile_pet.is_none());
        assert_eq!(cold.state.pets.hostile().generation(), generation);
        assert_eq!(
            cold.state
                .pets
                .cast_recipient(pet_actions::PLAYER_MELEE, pet_actions::PLAYER_MELEE_SPELL),
            Some(recipient)
        );
        // Continue suspends auto intent; both paid swings must still resolve the
        // exact prior generation once, before another recovery can be admitted.
        step(&mut h, 20);
        step(&mut cold, 20);
        assert_eq!(h.checkpoint(), cold.checkpoint());
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert!(h.state.pets.hostile().hp() < pet_hp);
        assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_some());
        assert!(crate::job_access::enabled(Job::Bard));
    }
}
#[test]
fn bard_tempo_full_hostile_pet_ledger_refuses_without_publishing_swing_or_payment() {
    let mut h = fixture();
    bard_tempo_master_tests::prior_march(&mut h);
    let generation = hostile(&mut h, 25);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    let recipient = h.state.pets.hostile().recipient().unwrap();
    // Explicit intrinsic-capacity fault fixture, identical to the pre-tempo
    // guard test. These invented non-caster rows are not restorable progress.
    for caster in 1..=crate::pets::CAST_CAPACITY as u32 {
        h.state.pets.bind_cast(caster, 1, 0, recipient).unwrap();
    }
    let before = h.checkpoint();
    assert!(h.strike_hostile_pet().unwrap_err().contains("capacity"));
    assert_eq!(h.checkpoint(), before);
    assert!(h.state.practice.unwrap().player_swing.is_none());
    assert!(h
        .state
        .bard_tempo
        .receipt(crate::bard_tempo::Channel::PlayerMelee)
        .is_none());
}
#[test]
fn pet_commands_roundtrip_and_reject_noncanonical_payload() {
    for command in [
        Command::PetOrder(PetCommand::Attack),
        Command::PetOrder(PetCommand::Follow),
        Command::PetOrder(PetCommand::Stay),
        Command::PetOrder(PetCommand::Dismiss),
        Command::SelectHostilePet {
            owner: 0x01093112,
            generation: 17,
        },
    ] {
        let r = Request {
            sequence: 91,
            command,
        };
        let bytes = r.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), r);
        let mut corrupt = bytes;
        corrupt[31] = 1;
        assert!(Request::decode(&corrupt).is_err());
    }
}
#[test]
fn absent_pets_leave_actual_legacy_tick_and_checkpoint_exact() {
    let mut a = fixture();
    let mut b = fixture();
    assert!(!a.state.pets.used());
    assert_eq!(a.pet_departure_checkpoint().unwrap(), a.checkpoint());
    for _ in 0..120 {
        step(&mut a, 1);
        step(&mut b, 1);
    }
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert!(a
        .state
        .battle
        .entries()
        .iter()
        .all(|e| !matches!(e.kind, crate::battle::Kind::PetHit { .. })));
}
#[test]
fn hostile_paid_action_continues_once_with_actual_mp_tp_and_hp() {
    let mut a = fixture();
    let generation = hostile(&mut a, 50);
    assert_eq!(a.state.pets.hostile_mut().grant_tp(1000), 1000);
    let mp = a.state.pets.hostile().mp();
    assert!(a.state.pets.hostile_mut().begin_action(
        1,
        Target::Friendly(Recipient::Player),
        15,
        240,
        10,
        500
    ));
    step(&mut a, 4);
    assert_eq!(
        (a.state.pets.hostile().mp(), a.state.pets.hostile().tp()),
        (mp - 10, 500)
    );
    let saved = a.checkpoint();
    let mut b = fixture();
    b.restore(saved.clone()).unwrap();
    step(&mut a, 20);
    step(&mut b, 20);
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert!(a.state.pets.hostile().pending().is_none());
    assert_eq!(a.state.pets.hostile().mp(), mp - 10);
    let hits = a.state.battle.entries().iter().filter(|e| matches!(e.kind,
        crate::battle::Kind::PetHit { pet: Recipient::HostilePet { generation: g, .. }, outgoing: true, .. } if g==generation)).count();
    assert_eq!(hits, 1);
}
#[test]
fn hostile_pet_death_or_owner_departure_has_no_owner_victory_or_reward() {
    let mut h = fixture();
    hostile(&mut h, 1);
    let owner = h.state.practice.unwrap();
    let resources = (h.state.career, h.state.wallet, h.state.inventory);
    h.state.pets.hostile_mut().receive_damage(u16::MAX);
    step(&mut h, 1);
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner.enemy_hp);
    assert!(h.state.practice.unwrap().active());
    assert_eq!(
        (h.state.career, h.state.wallet, h.state.inventory),
        resources
    );
    hostile(&mut h, 1);
    let before = h.checkpoint();
    let outgoing = h.pet_departure_checkpoint().unwrap();
    assert!(!outgoing.pets.hostile().present());
    assert_eq!(h.checkpoint(), before, "staging changed the live authority");
    assert_eq!(outgoing.career, before.career);
}
#[test]
fn player_hostile_pet_melee_uses_real_windup_global_recovery_and_saved_target() {
    let mut h = fixture();
    let generation = hostile(&mut h, 50);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    let pet_hp = h.state.pets.hostile().hp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let before_tp = h.state.tactical.amount();
    let attacker = crate::physical::player(&h.state);
    let target = pet_actions::fighter(h.state.pets.hostile()).unwrap();
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        target.evasion,
        attacker.level,
        target.level,
    );
    for _ in 0..128 {
        let mut probe = h.state.tactical.skills;
        if probe.roll(chance) {
            break;
        }
        h.state.tactical.skills.roll(50);
    }
    assert!(send(&mut h, Command::Attack));
    assert_eq!(
        h.state.pets.hostile().hp(),
        pet_hp,
        "admission dealt instant damage"
    );
    assert_eq!(h.state.practice.unwrap().player_swing, Some(0));
    assert!(!send(&mut h, Command::Attack));
    step(&mut h, 4);
    let saved = h.checkpoint();
    let mut continued = fixture();
    continued.restore(saved.clone()).unwrap();
    // UI selection is ephemeral; its paid recipient remains captured.
    assert!(continued.state.selected_hostile_pet.is_none());
    step(&mut h, 20);
    step(&mut continued, 20);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(
        h.state.pets.hostile().hp() < pet_hp,
        "landed typed player melee did not hurt its independent pet target"
    );
    assert!(h.state.tactical.amount() > before_tp);
    assert!(h.state.practice.unwrap().cooldown > 0);
    assert!(send(&mut h, Command::SelectTarget(Some(owner))));
    assert!(
        !send(&mut h, Command::Attack),
        "switching target bypassed player recovery"
    );
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::PetHit {
            outgoing: false,
            ..
        }
    )));
}
#[test]
fn fight_hits_actual_round_and_preserves_owner_damage_and_reward_path() {
    let (mut h, _) = ambient_fixture();
    player_pet(&mut h, Vec3::new(0., 0., 1.));
    assert_eq!(h.state.summoner.generation(), 0);
    assert_eq!(h.state.summoner.perp_phase(), 0);
    assert!(!h
        .state
        .summoner_rewards
        .has_summon(crate::summoner::Summon::Carbuncle));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.selected_target = Some(enemy);
    assert!(send(&mut h, Command::PetOrder(PetCommand::Attack)));
    assert_eq!(h.state.pets.player().order(), crate::pets::Order::Attack);
    let before = h.state.practice.unwrap().enemy_hp;
    for _ in 0..600 {
        step(&mut h, 1);
        if h.state.practice.is_some_and(|r| r.enemy_hp < before) {
            break;
        }
    }
    assert!(h.state.practice.unwrap().enemy_hp < before);
    assert!(
        h.state.pets.player().enmity_score(enemy) > 0
            || h.state.practice.unwrap().outcome == crate::practice::Outcome::Won
    );
    assert!(h.state.pets.player().tp() > 0);
    // The preserved legacy PET action neither learns a Summoner contract nor
    // manufactures a paid summon history/upkeep phase. Native support traits
    // may advance their independent real-frame clocks without granting a pet.
    assert_eq!(h.state.summoner.generation(), 0);
    assert_eq!(h.state.summoner.perp_phase(), 0);
    assert!(!h
        .state
        .summoner_rewards
        .has_summon(crate::summoner::Summon::Carbuncle));
}
#[test]
fn primary_enemy_hate_hits_independent_pet_while_owner_is_out_of_reach() {
    let mut h = fixture();
    let generation = player_pet(&mut h, Vec3::new(0., 0., 1.));
    assert!(send(&mut h, Command::PetOrder(PetCommand::Stay)));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.battle_group.controls.hurt(enemy, true, false);
    h.state
        .pets
        .player_mut()
        .enmity_claim(enemy, 10_000, 10_000)
        .unwrap();
    let owner_hp = h.state.health.hp;
    let pet_hp = h.state.pets.player().hp();
    for _ in 0..12 {
        h.state.practice.as_mut().unwrap().enemy_swing = Some(14);
        step(&mut h, 1);
        assert_eq!(h.state.health.hp, owner_hp);
        if h.state.pets.player().hp() < pet_hp {
            break;
        }
    }
    assert!(h.state.pets.player().hp() < pet_hp);
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        crate::battle::Kind::PetHit { pet: Recipient::PlayerPet { generation: g }, outgoing: false, .. } if g==generation)));
}
#[test]
fn pet_hate_tie_stays_with_legacy_recipient_and_actual_positive_hate_wins() {
    let mut h = fixture();
    player_pet(&mut h, Vec3::new(0., 0., 1.));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let area = h.state.area.as_ref().unwrap();
    h.state
        .enmity
        .claim(enemy, 0, 100, 100, area.binding().scene, area.identity())
        .unwrap();
    let (ce, ve) = h.state.enmity.entry(enemy, 0).unwrap();
    h.state
        .pets
        .player_mut()
        .enmity_claim(enemy, ce, ve)
        .unwrap();
    assert!(pet_actions::defender(&h.state, enemy).is_none());
    h.state.pets.player_mut().enmity_claim(enemy, 1, 1).unwrap();
    assert!(pet_actions::defender(&h.state, enemy).is_some());
}
#[test]
fn player_pet_travel_cancels_paid_windup_without_refilling_any_pool() {
    let mut h = fixture();
    player_pet(&mut h, Vec3::new(0., 0., 1.));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.pets.player_mut().receive_damage(13);
    h.state.pets.player_mut().grant_tp(1000);
    assert!(h.state.pets.player_mut().pay_clock(2, 900));
    assert!(h
        .state
        .pets
        .player_mut()
        .begin_action(1, Target::Enemy(enemy), 15, 240, 10, 500));
    let pet = h.state.pets.player();
    assert!(pet.pending().is_some());
    assert!(h.state.practice.unwrap().active());
    let before = h.checkpoint();
    let mut cp = h.pet_departure_checkpoint().unwrap();
    assert_eq!(
        h.checkpoint(),
        before,
        "preparing a candidate must not mutate live state"
    );
    assert_eq!(h.state.pets.player(), pet);
    assert!(cp.pets.player().pending().is_none());
    assert_eq!(
        (
            cp.pets.player().hp(),
            cp.pets.player().mp(),
            cp.pets.player().tp(),
            cp.pets.player().recast(2)
        ),
        (pet.hp(), pet.mp(), pet.tp(), pet.recast(2))
    );
    pet_actions::settle_departure(&mut cp, h.state.area.as_deref()).unwrap();
    let arrived = cp.pets.player();
    assert_eq!(
        (arrived.hp(), arrived.mp(), arrived.tp(), arrived.recast(2)),
        (pet.hp(), pet.mp(), pet.tp(), pet.recast(2))
    );
    assert!(!arrived.placed());
    assert!(arrived.pending().is_none());
}

#[test]
fn secondary_enemy_incoming_uses_pet_position_and_independent_hp() {
    let mut h =
        additional_recovery_tests::banishga_group_fixture(crate::spellbook::Spell::BanishgaII);
    player_pet(&mut h, Vec3::new(0., 0., 2.));
    assert!(send(&mut h, Command::PetOrder(PetCommand::Stay)));
    let ids: Vec<_> = h
        .state
        .battle_group
        .rounds(h.state.practice)
        .into_iter()
        .flatten()
        .map(|r| r.opponent.npc_id())
        .collect();
    for id in &ids {
        h.state
            .pets
            .player_mut()
            .enmity_claim(*id, 10_000, 10_000)
            .unwrap();
    }
    let owner_hp = h.state.health.hp;
    for _ in 0..12 {
        for id in &ids {
            let mut round = h.state.round_for_actor(*id).unwrap();
            round.enemy_swing = Some(14);
            store_control_round(&mut h.state, round).unwrap();
        }
        step(&mut h, 1);
        assert_eq!(h.state.health.hp, owner_hp);
        let landed: std::collections::BTreeSet<_> = h
            .state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                crate::battle::Kind::PetHit {
                    target: Target::Enemy(id),
                    outgoing: false,
                    amount,
                    ..
                } if amount > 0 => Some(id),
                _ => None,
            })
            .collect();
        if ids.iter().all(|id| landed.contains(id)) {
            return;
        }
    }
    panic!("primary and secondary did not independently hit their pet recipient");
}
fn charm_fixture() -> (Authority, u32) {
    let (mut h, source) = ambient_fixture();
    h.state.practice = None;
    private_job(&mut h, Job::Beastmaster);
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    h.state
        .career
        .change_main(Job::Beastmaster, context, rules)
        .unwrap();
    let target = crate::campaign::progression()
        .unwrap()
        .threshold(50)
        .unwrap();
    let earned = h.state.career.xp_of(Job::Beastmaster);
    h.state
        .career
        .award(target.saturating_sub(earned), rules)
        .unwrap();
    h.state.health.hp = h.state.resource_caps().hp;
    let area = h.state.area.as_ref().unwrap();
    let native = crate::enemies::builtin().unwrap().actor(source).unwrap();
    let admission = Admission {
        owner: Owner::Player,
        kind: crate::pets::Kind::Charmed,
        profile: crate::pets::profile(1).unwrap().reference,
        level: native.level,
        hp: native.hp / 2,
        mp: 0,
        tp: 0,
        scene: area.binding().scene,
        population: area.identity(),
        source_actor: source,
        native: Some(native.reference),
        lifetime: 600,
        position: Vec3::new(1.7, 0., 0.),
        heading: 0.,
        placed: true,
    };
    assert!(h.state.pets.player_mut().admit(admission).unwrap());
    h.state
        .beastmaster
        .bind_pet(h.state.pets.player(), None)
        .unwrap();
    (h, source)
}
#[test]
fn charm_source_is_hidden_exclusive_and_release_quarantines_without_reward() {
    let (mut h, source) = charm_fixture();
    let resources = (h.state.career, h.state.wallet, h.state.inventory);
    assert!(!h.state.npc_visible(source));
    assert!(h.state.encounter_target_blocker(source).is_some());
    step(&mut h, 1);
    assert!(h.state.area_combat.available(source));
    assert!(h.state.practice.is_none());
    validate_pet_checkpoint(
        &h.checkpoint(),
        h.state.area.as_ref().unwrap().binding().scene,
    )
    .unwrap();
    let before = h.checkpoint();
    let outgoing = h.pet_departure_checkpoint().unwrap();
    assert_eq!(
        h.checkpoint(),
        before,
        "failed travel would lose the live source lease"
    );
    assert!(!outgoing.pets.player().present());
    assert_eq!(
        outgoing.area_combat.remaining(source),
        Some(crate::area_combat::RECOVERY)
    );
    // Travel (above) withdraws the source; a local Dismiss returns it to
    // combat as the player's focus with its exact current HP (retail).
    let pet_hp = h.state.pets.player().hp();
    assert!(send(&mut h, Command::PetOrder(PetCommand::Dismiss)));
    assert!(!h.state.pets.player().present());
    let focus = h.state.practice.unwrap();
    assert_eq!(focus.opponent.npc_id(), source);
    assert!(focus.active());
    assert_eq!(focus.enemy_hp, pet_hp);
    assert!(h.state.area_combat.available(source));
    assert_eq!(
        (h.state.career, h.state.wallet, h.state.inventory),
        resources
    );
}
#[test]
fn charm_ko_and_owner_ko_settle_native_recovery_before_dropping_lease() {
    for owner_ko in [false, true] {
        let (mut h, source) = charm_fixture();
        if owner_ko {
            h.state.health.hp = 0;
        } else {
            h.state.pets.player_mut().receive_damage(u16::MAX);
        }
        pet_actions::settle_lifecycle(&mut h.state).unwrap();
        assert!(!h.state.pets.player().present());
        assert_eq!(
            h.state.area_combat.remaining(source),
            Some(if owner_ko {
                crate::area_combat::RECOVERY
            } else {
                crate::area_combat::respawn_ticks(source)
            })
        );
        let native = crate::enemies::builtin()
            .unwrap()
            .actor(source)
            .unwrap()
            .reference;
        let mut settled = crate::practice::Round::for_bound_enemy(
            crate::practice::Opponent::Area(source),
            1,
            h.state.career,
            native,
        )
        .unwrap();
        settled.enemy_hp = if owner_ko { settled.max_hp() / 2 } else { 0 };
        settled.finish(if owner_ko {
            crate::practice::Outcome::Stopped
        } else {
            crate::practice::Outcome::Won
        });
        settled.validate_career(h.state.career).unwrap();
        h.state
            .area_combat
            .validate(h.state.area.as_ref().unwrap().identity(), Some(settled))
            .unwrap();
        assert!(h.state.practice.is_none());
    }
}
fn caster_fixture() -> Authority {
    let mut h = fixture();
    let f = crate::battle_group::builtin().unwrap().current(4).unwrap();
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene: f.scene,
                area_ordinal: f.area,
                entity_slot: 6998,
                entity_source: 91,
                area_source: 92,
            },
            f.members
                .iter()
                .enumerate()
                .map(|(i, id)| crate::area::Actor {
                    id: *id,
                    source_row: i as u32 + 1,
                    name: format!("Pet caster fixture {i}"),
                    role: crate::area::Role::Hostile,
                    home: Vec3::new((i as f32 - 3.) * 1.2, 0., 15.),
                    radius: 0.3,
                    height: 1.8,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    h.state.area = Some(area.clone());
    h.state.player.position = Vec3::ZERO;
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    let primary = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(f.members[0]),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    h.state.practice = Some(primary);
    h.state.battle_group = crate::battle_group::Group::begin(f, primary, h.state.career).unwrap();
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, Some(primary));
    h.state.battle_magic =
        crate::battle_magic::State::begin(h.state.battle_group, primary).unwrap();
    // Trusted fixture skips the initial AI waiting period. The actual producer
    // still admits and pays Freeze, then produces its real pending cast.
    let mut bytes = h.state.battle_magic.encode();
    bytes[42..44].copy_from_slice(&0u16.to_le_bytes());
    bytes[55] = 1;
    h.state.battle_magic = crate::battle_magic::State::decode(&bytes).unwrap();
    player_pet(&mut h, Vec3::new(1., 0., 0.));
    h.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Stay);
    h.state
        .pets
        .player_mut()
        .enmity_claim(f.members[0], 10_000, 10_000)
        .unwrap();
    for id in &f.members[1..] {
        h.state
            .battle_group
            .controls
            .apply(*id, crate::spellbook::Spell::Sleep, 1);
    }
    h
}
#[test]
fn actual_enemy_cast_keeps_encoded_pet_generation_after_hate_changes() {
    let mut h = caster_fixture();
    let caster = h.state.practice.unwrap().opponent.npc_id();
    let mp = h.state.battle_magic.mp(caster).unwrap();
    step(&mut h, 1);
    let (spell, _, wire_target) = h.state.battle_magic.casting(caster).unwrap();
    assert_eq!(wire_target, 0);
    assert_eq!(spell, crate::battle_magic::Spell::Freeze);
    assert_eq!(h.state.battle_magic.mp(caster), Some(mp - spell.mp()));
    let recipient = h.state.pets.player().recipient().unwrap();
    assert_eq!(
        h.state.pets.cast_recipient(caster, spell as u16),
        Some(recipient)
    );
    h.state.pets.player_mut().retain_enemies(&[]);
    assert!(pet_actions::defender(&h.state, caster).is_none());
    let mut bytes = h.state.battle_magic.encode();
    let elapsed = spell.cast_ticks() - 1;
    bytes[40..42].copy_from_slice(&elapsed.to_le_bytes());
    h.state.battle_magic = crate::battle_magic::State::decode(&bytes).unwrap();
    h.state.pets.advance_cast(caster, spell as u16, elapsed);
    let encoded = h.state.pets.encode();
    h.state.pets = crate::pets::Field::decode(&encoded).unwrap();
    validate_pet_checkpoint(
        &h.checkpoint(),
        h.state.area.as_ref().unwrap().binding().scene,
    )
    .unwrap();
    let player_hp = h.state.health.hp;
    let pet_hp = h.state.pets.player().hp();
    step(&mut h, 1);
    assert_eq!(h.state.health.hp, player_hp);
    assert_eq!(h.state.pets.player().hp(), pet_hp.saturating_sub(240));
    assert!(h.state.pets.cast_recipient(caster, spell as u16).is_none());
}
#[test]
fn releasing_cast_recipient_cancels_actual_paid_spell_without_retarget_or_refund() {
    let mut h = caster_fixture();
    let caster = h.state.practice.unwrap().opponent.npc_id();
    step(&mut h, 1);
    let mp = h.state.battle_magic.mp(caster);
    assert!(h.state.battle_magic.casting(caster).is_some());
    assert!(send(&mut h, Command::PetOrder(PetCommand::Dismiss)));
    assert!(h.state.battle_magic.casting(caster).is_none());
    assert!(h.state.pets.cast_bindings().next().is_none());
    assert_eq!(h.state.battle_magic.mp(caster), mp);
}

#[test]
fn hostile_paid_windup_keeps_captured_recipient_when_hate_changes() {
    let mut h = fixture();
    let own_position = h.state.player.position + Vec3::NEG_X * 1.2;
    player_pet(&mut h, own_position);
    h.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Stay);
    let generation = hostile(&mut h, 50);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    h.state.pets.hostile_mut().grant_tp(1000);
    let mp = h.state.pets.hostile().mp();
    assert!(h.state.pets.hostile_mut().begin_action(
        1,
        Target::Friendly(Recipient::Player),
        15,
        240,
        10,
        500
    ));
    h.state
        .pets
        .player_mut()
        .enmity_claim(owner, 10_000, 10_000)
        .unwrap();
    assert!(pet_actions::defender(&h.state, owner).is_some());
    let pet_hp = h.state.pets.player().hp();
    step(&mut h, 15);
    assert!(h.state.pets.hostile().pending().is_none());
    assert_eq!(h.state.pets.hostile().mp(), mp - 10);
    assert_eq!(h.state.pets.player().hp(), pet_hp);
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        crate::battle::Kind::PetHit { pet: Recipient::HostilePet { generation:g,.. }, target: Target::Friendly(Recipient::Player), outgoing:true,.. } if g==generation)));
}

pub(super) fn ambient_fixture() -> (Authority, u32) {
    let mut h = fixture();
    let source = 0x01064006;
    let scene = 0xcf4bef0af0fb23d6;
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: source,
                source_row: 6,
                name: "Forest Hare".into(),
                role: crate::area::Role::Hostile,
                home: Vec3::new(1.7, 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    h.state.player.position = Vec3::new(0., 0., -2.);
    h.state.area = Some(area.clone());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.practice = Some(
        crate::practice::Round::for_career(
            crate::practice::Opponent::Area(source),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap(),
    );
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, h.state.practice);
    h.state.auto_attack = None;
    h.state.selected_target = Some(source);
    (h, source)
}

#[test]
fn typed_pet_actions_use_native_eligibility_and_projectile_never_falls_back_to_owner() {
    let mut h =
        physical_authority_tests::ranged_fixture(Job::Warrior, 50, Some(17152), Some(17330), 10);
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::Disengage));
    assert!(h.state.fire_ranged_blocker().is_none());
    let generation = hostile(&mut h, 25);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    assert_eq!(h.state.combat_target(), Some(owner));
    assert_eq!(h.state.attack_target(), None);
    assert!(h.state.spell_target_blocker().is_some());
    // Native acquisition/TP/job checks still apply to typed recipients.
    assert!(h
        .state
        .weapon_skill_blocker(crate::weapon_skills::Id::LegacyFastBlade)
        .is_some());
    assert_eq!(h.state.fire_ranged_blocker(), None);
    let before = h.checkpoint();
    for command in [
        Command::UseWeaponSkill(crate::weapon_skills::Id::LegacyFastBlade),
        Command::FastBlade,
        Command::CastReal(crate::spellbook::Spell::Stone),
        Command::UseRangerAbility(crate::ranger::Ability::Shadowbind),
        Command::UseJobAbility(crate::job_abilities::Ability::ChiBlast),
        Command::Engage,
    ] {
        assert!(!send(&mut h, command));
        assert_eq!(
            h.checkpoint(),
            before,
            "Refused nativeintent must preserve owner/resources/channel"
        );
    }
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let ammo = h
        .state
        .inventory
        .loadout
        .get(crate::loadout::Slot::Ammo)
        .unwrap();
    let count = h.state.inventory.count(ammo);
    assert!(send(&mut h, Command::FireRanged));
    assert_eq!(h.state.inventory.count(ammo), count - 1);
    assert!(h.state.projectile.busy());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(h
        .state
        .pets
        .cast_bindings()
        .any(|b| b.recipient == Recipient::HostilePet { owner, generation }));
    step(&mut h, 180);
    assert_eq!(
        h.state.practice.unwrap().enemy_hp,
        owner_hp,
        "Typed projectile can never damage its nativeowner placeholder"
    );
}

#[test]
fn pet_runtime_navigation_respects_wall_live_owner_body_and_unsupported_arrival() {
    let mut h = fixture();
    player_pet(&mut h, Vec3::new(0., 0., -2.));
    let wall = CollisionWorld::new([
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        [[-20., 0., -4.], [20., 4., -4.], [20., 0., -4.]],
        [[-20., 0., -4.], [-20., 4., -4.], [20., 4., -4.]],
    ]);
    h.state.collision = std::sync::Arc::new(wall);
    for _ in 0..120 {
        step(&mut h, 1);
        let pet = h.state.pets.player();
        assert!(pet.placed());
        assert!(
            pet.position().z >= -3.7 || pet.position().x.abs() > 20.3,
            "pet crossed a solid wall"
        );
        assert!(h.state.collision.can_stand(pet.position(), 0.3));
        assert!(
            !BodyObstacle {
                feet: h.state.player.position,
                radius: 0.3,
                height: 1.8
            }
            .blocks(pet.position()),
            "pet occupied its living owner's body"
        );
    }
    h.state.pets.player_mut().arrive();
    h.pet_navigation.clear();
    h.state.player.position = Vec3::ZERO;
    // Only the owner's own footprint is supported. Every independent pet
    // placement candidate must fail rather than inventing a floating pose.
    h.state.collision = std::sync::Arc::new(CollisionWorld::new([
        [[-0.4, 0., -0.4], [0.4, 0., 0.4], [0.4, 0., -0.4]],
        [[-0.4, 0., -0.4], [-0.4, 0., 0.4], [0.4, 0., 0.4]],
    ]));
    step(&mut h, 1);
    assert!(!h.state.pets.player().placed());
    assert_eq!(h.state.pets.player().scene(), 0);
}

#[test]
fn full_pet_recipient_ledger_refuses_player_melee_without_publishing_an_untyped_swing() {
    let mut h = fixture();
    let generation = hostile(&mut h, 25);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    let recipient = h.state.pets.hostile().recipient().unwrap();
    // Fault injection exercises a full intrinsic ledger. Context restoration
    // rejects these non-caster rows; trusted admission must still be atomic.
    for caster in 1..=crate::pets::CAST_CAPACITY as u32 {
        h.state.pets.bind_cast(caster, 1, 0, recipient).unwrap();
    }
    let before = h.checkpoint();
    assert!(h.strike_hostile_pet().unwrap_err().contains("capacity"));
    assert_eq!(h.checkpoint(), before);
    assert!(h.state.practice.unwrap().player_swing.is_none());
}
#[test]
fn all_actual_bms_casters_and_player_pet_target_channel_fit_together() {
    let mut h = caster_fixture();
    let policy = crate::battle_magic::policy(h.state.battle_group.magic_policy().unwrap()).unwrap();
    let mut bytes = h.state.battle_magic.encode();
    for (i, caster) in policy.actors.into_iter().enumerate() {
        h.state.battle_group.controls.hurt(caster, true, false);
        h.state
            .pets
            .player_mut()
            .enmity_claim(caster, 10_000, 10_000)
            .unwrap();
        bytes[32 + i * 32 + 10..32 + i * 32 + 12].copy_from_slice(&0u16.to_le_bytes());
    }
    h.state.battle_magic = crate::battle_magic::State::decode(&bytes).unwrap();
    let owner = h.state.practice.unwrap().opponent.npc_id();
    let owner_level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    let generation = hostile(&mut h, owner_level);
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    assert!(send(&mut h, Command::Attack));
    step(&mut h, 1);
    assert_eq!(h.state.pets.cast_bindings().count(), 4);
    assert_eq!(h.state.practice.unwrap().player_swing, Some(1));
    validate_pet_checkpoint(
        &h.checkpoint(),
        h.state.area.as_ref().unwrap().binding().scene,
    )
    .unwrap();
}
#[test]
fn forged_hostile_level_is_rejected_before_restore_and_cleared_from_live_runtime() {
    let mut h = fixture();
    let source_level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    assert!(source_level < 75);
    let area = h.state.area.as_ref().unwrap();
    let owner = h.state.practice.unwrap().opponent.npc_id();
    h.state
        .pets
        .hostile_mut()
        .admit(
            Admission::called(
                Owner::Hostile(owner),
                4,
                source_level + 1,
                area.binding().scene,
                area.identity(),
            )
            .unwrap(),
        )
        .unwrap();
    let before = h.checkpoint();
    let mut next = fixture();
    let untouched = next.checkpoint();
    assert!(next
        .restore(before.clone())
        .unwrap_err()
        .contains("owner's level"));
    assert_eq!(next.checkpoint(), untouched);
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(!h.state.pets.hostile().present());
}
#[test]
fn familiar_modifier_requires_the_future_earned_beastmaster_sp_receipt() {
    let (mut h, _) = charm_fixture();
    assert!(h.state.pets.player_mut().apply_familiar());
    assert!(h.state.pets.player().familiar_remaining() > 0);
    let encoded = h.state.pets.encode();
    assert!(
        crate::pets::Field::decode(&encoded).is_ok(),
        "pure future-compatible modifier record should remain valid"
    );
    assert!(validate_pet_checkpoint(
        &h.checkpoint(),
        h.state.area.as_ref().unwrap().binding().scene
    )
    .unwrap_err()
    .contains("Familiar"));
}

#[test]
fn enemy_pet_binding_capacity_fault_cancels_actual_paid_cast_without_refund_or_retarget() {
    let mut h = caster_fixture();
    step(&mut h, 1);
    let caster = h.state.practice.unwrap().opponent.npc_id();
    let (spell, _, target) = h.state.battle_magic.casting(caster).unwrap();
    let pet = h.state.pets.player();
    let paid_mp = h.state.battle_magic.mp(caster);
    let player_hp = h.state.health.hp;
    h.state.pets.clear_cast(caster);
    for injected in 1..=crate::pets::CAST_CAPACITY as u32 {
        h.state
            .pets
            .bind_cast(injected, spell as u16, 0, pet.recipient().unwrap())
            .unwrap();
    }
    let error = pet_actions::enemy_magic_event(
        &mut h.state,
        crate::battle_magic::Event::Cast(caster, spell, target),
        &[(caster, Some(pet))],
    )
    .unwrap_err();
    assert!(error.contains("capacity"));
    assert!(h.state.battle_magic.casting(caster).is_none());
    assert_eq!(h.state.battle_magic.mp(caster), paid_mp);
    assert_eq!(h.state.health.hp, player_hp);
}

#[test]
fn stale_player_pet_recipient_cancels_real_windup_without_owner_fallback_or_panic() {
    let mut h = fixture();
    let generation = hostile(&mut h, 25);
    let owner = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(
        &mut h,
        Command::SelectHostilePet { owner, generation }
    ));
    assert!(send(&mut h, Command::Attack));
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let recovery = h.state.practice.unwrap().cooldown;
    // Trusted lifecycle fault injection retires the target without its usual
    // callback. The real player consumer must still fail closed next tick.
    h.state.pets.hostile_mut().retire();
    assert!(pet_actions::fighter(h.state.pets.hostile()).is_err());
    step(&mut h, 1);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(h.state.practice.unwrap().player_swing.is_none());
    assert!(h.state.pets.cast_bindings().next().is_none());
    assert_eq!(h.state.practice.unwrap().cooldown, recovery - 1);
}
#[test]
fn paid_pet_lethal_victory_continues_once_and_never_repeats_rewards_or_refunds() {
    let (mut a, enemy) = ambient_fixture();
    player_pet(&mut a, Vec3::new(0., 0., 1.));
    a.state.practice.as_mut().unwrap().enemy_hp = 1;
    a.state.pets.player_mut().grant_tp(1000);
    assert!(a.state.pets.player_mut().pay_clock(2, 900));
    a.state
        .pets
        .player_mut()
        .set_target(Some(Target::Enemy(enemy)));
    a.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Attack);
    assert!(a
        .state
        .pets
        .player_mut()
        .begin_action(1, Target::Enemy(enemy), 15, 240, 10, 500));
    let mp = a.state.pets.player().mp();
    let wins = a.state.progression.wins;
    // Select a landed physical sample; all earlier windup ticks have no pet
    // roll or owner attack. The native target's real remaining HP is one.
    let source = pet_actions::fighter(a.state.pets.player()).unwrap();
    let target = crate::physical::enemy(&a.state, a.state.practice.unwrap());
    let chance =
        crate::melee_skills::hit_rate(source.accuracy, target.evasion, source.level, target.level);
    for _ in 0..128 {
        let mut probe = a.state.tactical.skills;
        if probe.roll(chance) {
            break;
        }
        a.state.tactical.skills.roll(50);
    }
    step(&mut a, 4);
    let saved = a.checkpoint();
    let (mut b, _) = ambient_fixture();
    b.restore(saved.clone()).unwrap();
    step(&mut a, 12);
    step(&mut b, 12);
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert_eq!(
        a.state.practice.unwrap().outcome,
        crate::practice::Outcome::Won
    );
    assert_eq!(a.state.progression.wins, wins + 1);
    assert_eq!(a.state.pets.player().mp(), mp);
    assert_eq!(a.state.pets.player().tp(), 560);
    assert_eq!(a.state.pets.player().recast(2), 884);
    let terminal = a.checkpoint();
    let (mut c, _) = ambient_fixture();
    c.restore(terminal.clone()).unwrap();
    step(&mut a, 30);
    step(&mut c, 30);
    assert_eq!(a.checkpoint(), c.checkpoint());
    assert_eq!(a.state.progression.wins, wins + 1);
    assert_eq!(
        (a.state.career, a.state.wallet, a.state.inventory),
        (terminal.career, terminal.wallet, terminal.inventory)
    );
    assert_eq!(a.state.pets.player().mp(), mp);
    let rewards=a.state.battle.entries().iter().filter(|e| matches!(e.kind,crate::battle::Kind::Won { opponent,.. } if opponent.npc_id()==enemy)).count();
    assert_eq!(rewards, 1);
}
/// A monster turns to the pet that tops its enmity, and its TP moves hit
/// that pet and not the player.
#[test]
fn a_monster_faces_and_strikes_the_pet_that_tops_its_enmity() {
    let (mut h, enemy) = ambient_fixture();
    player_pet(&mut h, Vec3::new(1.7, 0., 1.7));
    h.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Stay);
    let turned = |h: &Authority, to: Vec3| {
        let pose = h.state.area_motion.pose(enemy).unwrap();
        let d = to - pose.position;
        let off = (d.x.atan2(d.z) - pose.heading).rem_euclid(std::f32::consts::TAU);
        off < 0.1 || off > std::f32::consts::TAU - 0.1
    };
    step(&mut h, 60);
    assert!(turned(&h, h.state.player.position), "the player first");
    h.state
        .pets
        .player_mut()
        .enmity_claim(enemy, 10_000, 10_000)
        .unwrap();
    step(&mut h, 60);
    assert!(pet_actions::defender(&h.state, enemy).is_some());
    assert!(turned(&h, h.state.pets.player().position()));
    // A move of a rabbit's at once.
    let round = h.state.practice.unwrap();
    let kick = crate::monster_skills::table()
        .skills("rabbit")
        .into_iter()
        .find(|s| s.name() == "Foot Kick")
        .unwrap();
    let (owner, pet) = (h.state.health.hp, h.state.pets.player().hp());
    for _ in 0..40 {
        super::monster_skill_actions::resolve(&mut h.state, round, kick).unwrap();
        if h.state.pets.player().hp() < pet {
            break;
        }
    }
    assert!(h.state.pets.player().hp() < pet);
    assert_eq!(h.state.health.hp, owner);
}
