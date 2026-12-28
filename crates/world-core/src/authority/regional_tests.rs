//! Regional content through the actual authority. Flat geometry isolates the
//! source/encounter/reward contracts; cached-terrain placement is baked separately.
use super::*;
use crate::{
    area::{Actor, Binding, Definition},
    area_objective::Phase,
    battle::Kind,
    campaign::Campaign,
    inventory::Item,
    jobs::{Career, ChangeContext, Job},
    practice::{Opponent, Outcome, Round},
};

const AREA: u16 = 106;
const HORNET: u32 = 0x0106a006;
const MANUAL: u32 = 0x0106a2cd;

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

fn fixture(ordinal: u16) -> Authority {
    let region = crate::regional_content::region(ordinal).unwrap();
    let scene = 100_000 + u64::from(ordinal);
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: region.entity_slot,
                entity_source: region.entity_source,
                area_source: region.area_source,
            },
            crate::regional_content::actors(ordinal)
                .unwrap()
                .into_iter()
                .map(|actor| Actor {
                    id: actor.id,
                    source_row: actor.row,
                    name: actor.name.clone(),
                    role: actor.role,
                    home: Vec3::new(actor.offset[0], 0., actor.offset[1]),
                    radius: 0.3,
                    height: 1.8,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    crate::regional_content::validate_area(&area).unwrap();
    let collision = CollisionWorld::new([
        [
            [-4096., 0., -4096.],
            [4096., 0., 4096.],
            [4096., 0., -4096.],
        ],
        [
            [-4096., 0., -4096.],
            [-4096., 0., 4096.],
            [4096., 0., 4096.],
        ],
    ]);
    let objective = crate::regional_content::objective(&area).unwrap();
    let loot = crate::regional_content::loot(&area).unwrap();
    let mut host = if let Some(objective) = objective {
        Authority::new_area_with_objective(
            collision,
            Vec2::ZERO,
            scene,
            area,
            std::sync::Arc::new(objective),
        )
        .unwrap()
    } else {
        Authority::new_area(collision, Vec2::ZERO, scene, area).unwrap()
    }
    .with_character_storage()
    .unwrap();
    if let Some(loot) = loot {
        host = host.with_area_loot(std::sync::Arc::new(loot)).unwrap();
    }
    assert!(host.state.wallet.enabled());
    assert_eq!(
        host.state.wallet.gil(),
        0,
        "Storage activation grants no funds"
    );
    let mut checkpoint = host.checkpoint();
    checkpoint.career =
        Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
    assert!(checkpoint.career.encounters_enabled());
    {
        let checkpoint = checkpoint.data_mut();
        checkpoint.magic.mana = crate::resources::caps(checkpoint.career).mp;
    }
    assert!(checkpoint.inventory.add(Item::OnionSword, 1));
    {
        let checkpoint = checkpoint.data_mut();
        assert!(checkpoint
            .inventory
            .equip(Some(Item::OnionSword), checkpoint.career));
    }
    host.restore(checkpoint.clone()).unwrap();
    host
}

fn pose(host: &mut Authority, actor: u32) {
    let mut checkpoint = host.checkpoint();
    checkpoint.position = host
        .state
        .npcs
        .iter()
        .find(|n| n.id == actor)
        .unwrap()
        .position
        + Vec3::Z * 1.2;
    host.restore(checkpoint.clone()).unwrap();
}

fn accept(host: &mut Authority) {
    pose(host, MANUAL);
    assert!(send(host, Command::Interact));
    assert_eq!(host.state.area_objective.phase(), Phase::Active);
    assert!(host
        .state
        .conversation
        .page(&host.state.npcs)
        .unwrap()
        .1
        .contains("150 gil"));
    assert!(send(host, Command::Interact));
    assert!(!host.state.conversation.is_open());
}

// The interaction/combat test below exercises normal Engage and fixed ticks.
// These focused transaction tests enter the same ordinary victory transition
// directly, so their result does not depend on combat duration or enemy AI.
fn victory(host: &mut Authority, actor: u32) -> u32 {
    let mut round = Round::for_career(
        Opponent::Area(actor),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    assert_eq!(
        round.enemy_reference(),
        Some(
            crate::enemies::builtin()
                .unwrap()
                .actor(actor)
                .unwrap()
                .reference
        ),
        "Regional victory must resolve the checked native enemy, never legacy generic rewards"
    );
    let xp = round.reward();
    round.enemy_hp = 0;
    round.finish(Outcome::Won);
    host.state.practice = Some(round);
    host.state.area_combat.resolve(Some(round));
    host.state.area_motion.resolve(
        host.state.area.as_deref(),
        &host.state.area_combat,
        Some(round),
    );
    award_victory(&mut host.state).unwrap();
    xp
}

fn ready() -> Authority {
    let mut host = fixture(AREA);
    accept(&mut host);
    for actor in [HORNET, 0x0106a00e, 0x0106a012] {
        victory(&mut host, actor);
    }
    assert_eq!(host.state.area_objective.phase(), Phase::Ready);
    pose(&mut host, MANUAL);
    host
}

#[test]
fn regional_normal_interaction_three_repeat_victories_continue_and_claim_once() {
    let mut host = fixture(AREA);
    assert!(
        !send(&mut host, Command::Interact),
        "The distant giver cannot accept"
    );
    accept(&mut host);
    super::roe_tests::basics_done(&mut host);
    for kill in 1..=3 {
        assert_eq!(host.state.area_combat.remaining(HORNET), Some(0));
        pose(&mut host, HORNET);
        assert!(send(&mut host, Command::SelectTarget(Some(HORNET))));
        assert!(send(&mut host, Command::Engage));
        assert_eq!(
            host.state.practice.unwrap().enemy_reference(),
            Some(
                crate::enemies::builtin()
                    .unwrap()
                    .actor(HORNET)
                    .unwrap()
                    .reference
            )
        );
        for _ in 0..1800 {
            if host.state.practice.is_some_and(|round| !round.active()) {
                break;
            }
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state.practice.unwrap().outcome, Outcome::Won);
        assert_eq!(host.state.area_objective.kills(), kill);
        assert_eq!(host.state.inventory.count(Item::InsectWing), kill);
        assert_eq!(host.state.wallet.gil(), u32::from(kill) * 40);
        let saved = host.checkpoint();
        let mut continued = fixture(AREA);
        continued.restore(saved.clone()).unwrap();
        assert_eq!(continued.checkpoint(), saved);
        host = continued;
        if kill < 3 {
            pose(&mut host, MANUAL);
            for _ in 0..=crate::area_combat::RESPAWN {
                host.advance(1. / 60.).unwrap();
            }
        }
    }
    pose(&mut host, MANUAL);
    let before = host.checkpoint();
    let party = host.state.career.party();
    assert!(send(&mut host, Command::Interact));
    let claimed = host.checkpoint();
    assert_eq!(claimed.area_objective.phase(), Phase::Claimed);
    let rules = crate::job_content::rules_for(claimed.career).unwrap();
    assert_eq!(
        claimed
            .career
            .progress(Job::Warrior, rules)
            .unwrap()
            .total_xp,
        445 // 100 + 120 + 125 (a chain) and the reward
    );
    assert_eq!(claimed.wallet.gil(), 270);
    assert_eq!(claimed.inventory, before.inventory);
    assert_eq!(claimed.health, before.health);
    assert_eq!(claimed.magic, before.magic);
    assert_eq!(claimed.career.party(), party);
    assert!(!claimed
        .career
        .party()
        .is_recruited(crate::party::Member::SanDoriaHealer));
    assert_eq!(
        host.state
            .battle
            .entries()
            .iter()
            .filter(|e| matches!(
                e.kind,
                Kind::RegionalReward {
                    giver: MANUAL,
                    gil: 150
                }
            ))
            .count(),
        1
    );
    assert!(send(&mut host, Command::Interact));
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.checkpoint(), claimed);
    let mut continued = fixture(AREA);
    continued.restore(claimed.clone()).unwrap();
    assert!(send(&mut continued, Command::Interact));
    assert_eq!(continued.checkpoint(), claimed);
    assert!(continued.state.battle.entries().is_empty());
}

#[test]
fn regional_full_wallet_refuses_exp_and_cash_together_then_allows_one_retry() {
    let mut host = ready();
    let mut saved = host.checkpoint();
    saved.wallet = crate::currency::Wallet::default().prepare();
    assert!(saved.wallet.credit(crate::currency::MAX_GIL));
    host.restore(saved.clone()).unwrap();
    let before = host.checkpoint();
    let events = host.state.battle.entries().len();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.state.battle.entries().len(), events);
    assert!(host
        .state
        .conversation
        .page(&host.state.npcs)
        .unwrap()
        .1
        .contains("Make room"));
    assert!(send(&mut host, Command::Interact));
    assert!(host.state.wallet.debit(150));
    let old_career = host.state.career;
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state.area_objective.phase(), Phase::Claimed);
    assert_eq!(host.state.wallet.gil(), crate::currency::MAX_GIL);
    let rules = crate::job_content::rules_for(old_career).unwrap();
    assert_eq!(
        host.state
            .career
            .progress(Job::Warrior, rules)
            .unwrap()
            .total_xp,
        old_career.progress(Job::Warrior, rules).unwrap().total_xp + 100
    );
}

#[test]
fn regional_ready_plan_requires_accepted_job_and_pays_cash_at_exp_cap() {
    let mut host = ready();
    let mut saved = host.checkpoint();
    {
        let saved = saved.data_mut();
        assert!(saved.inventory.equip(None, saved.career));
    }
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(saved.career).unwrap();
    assert!(saved.career.change_main(Job::Monk, context, rules).unwrap());
    {
        let saved = saved.data_mut();
        let caps = crate::resources::caps(saved.career);
        saved.magic.mana = caps.mp;
        // A level gained restored HP in full: the other job's is lower.
        saved.health.hp = saved.health.hp.min(caps.hp);
        if let Some(round) = &mut saved.practice {
            round.player_hp = saved.health.hp;
        }
    }
    host.restore(saved.clone()).unwrap();
    let wrong_job = host.checkpoint();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.checkpoint(), wrong_job);
    assert!(send(&mut host, Command::Interact));
    let mut capped = host.checkpoint();
    assert!(capped
        .career
        .change_main(Job::Warrior, context, rules)
        .unwrap());
    capped.career.award(u32::MAX, rules).unwrap();
    {
        let capped = capped.data_mut();
        capped.magic.mana = crate::resources::caps(capped.career).mp;
    }
    host.restore(capped.clone()).unwrap();
    let before = host.checkpoint();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state.career, before.career);
    assert_eq!(host.state.wallet.gil(), before.wallet.gil() + 150);
    assert_eq!(host.state.inventory, before.inventory);
    assert_eq!(host.state.area_objective.phase(), Phase::Claimed);
    assert!(host.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        Kind::ObjectiveClaimed {
            xp: 0,
            job: Job::Warrior,
            ..
        }
    )));
}

#[test]
fn regional_full_material_stack_uses_pending_pool_and_respawn_survives_continue() {
    let mut host = fixture(AREA);
    accept(&mut host);
    let mut saved = host.checkpoint();
    assert!(saved.inventory.add(Item::InsectWing, 99));
    host.restore(saved.clone()).unwrap();
    assert_eq!(victory(&mut host, HORNET), 100);
    assert_eq!(host.state.inventory.count(Item::InsectWing), 99);
    assert_eq!(host.state.loot.pending(), 1);
    assert_eq!(host.state.wallet.gil(), 40);
    assert_eq!(
        host.state.area_combat.remaining(HORNET),
        Some(crate::area_combat::RESPAWN)
    );
    let won = host.checkpoint();
    let mut continued = fixture(AREA);
    continued.restore(won.clone()).unwrap();
    assert_eq!(continued.checkpoint(), won);
    assert!(!send(&mut continued, Command::Attack));
    assert_eq!(continued.checkpoint(), won);
    assert!(continued.state.inventory.remove(Item::InsectWing, 1));
    assert!(send(&mut continued, Command::CollectLoot));
    assert_eq!(continued.state.inventory.count(Item::InsectWing), 99);
    assert_eq!(continued.state.loot.pending(), 0);
    pose(&mut continued, MANUAL);
    for _ in 0..=crate::area_combat::RESPAWN {
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.state.area_combat.remaining(HORNET), Some(0));
    assert_eq!(continued.state.wallet.gil(), 40);
    assert_eq!(continued.state.area_objective.kills(), 1);
}

#[test]
fn regional_continue_prepares_bound_combat_wallet_without_funds_or_balance_reset() {
    let mut host = fixture(AREA);
    let mut legacy = host.checkpoint();
    legacy.wallet = crate::currency::Wallet::default();
    let mut continued = fixture(AREA);
    continued.restore(legacy.clone()).unwrap();
    let mut expected = legacy.clone();
    expected.wallet = legacy.wallet.prepare();
    assert_eq!(continued.checkpoint(), expected);
    assert!(continued.state.wallet.enabled());
    assert_eq!(continued.state.wallet.gil(), 0);
    accept(&mut continued);
    victory(&mut continued, HORNET);
    assert_eq!(continued.state.wallet.gil(), 40);
    victory(&mut continued, 0x0106a00e);
    victory(&mut continued, 0x0106a012);
    pose(&mut continued, MANUAL);
    let ordinary_gil = continued.state.wallet.gil();
    assert!(send(&mut continued, Command::Interact));
    assert_eq!(continued.state.area_objective.phase(), Phase::Claimed);
    assert_eq!(continued.state.wallet.gil(), ordinary_gil + 150);
    let saved = continued.checkpoint();
    host.restore(saved.clone()).unwrap();
    assert_eq!(host.checkpoint(), saved);

    // A town has no camp economy to adopt merely because its population shares
    // the regional format. Existing noncombat restore behavior stays exact.
    let mut town = fixture(80);
    let mut legacy_town = town.checkpoint();
    legacy_town.wallet = crate::currency::Wallet::default();
    town.restore(legacy_town.clone()).unwrap();
    assert_eq!(town.checkpoint(), legacy_town);
    assert!(!town.state.wallet.enabled());
}

#[test]
fn regional_town_guide_explains_normal_rest_without_granting_resources() {
    let mut host = fixture(80);
    assert!(host.state.area_objective_def.is_none());
    assert!(host.state.area_loot_def.is_none());
    let mut saved = host.checkpoint();
    {
        let saved = saved.data_mut();
        saved.health.hp = saved.health.hp.saturating_sub(20);
    }
    host.restore(saved.clone()).unwrap();
    assert_eq!(crate::regional_content::region(80).unwrap().giver, 0);
    let guide = crate::regional_content::actors(80)
        .unwrap()
        .into_iter()
        .find(|actor| actor.role == crate::area::Role::Interactable)
        .unwrap()
        .id;
    pose(&mut host, guide);
    let before = host.checkpoint();
    assert!(send(&mut host, Command::Interact));
    assert!(host
        .state
        .conversation
        .page(&host.state.npcs)
        .unwrap()
        .1
        .contains("Rest"));
    assert_eq!(host.checkpoint(), before);
    assert!(send(&mut host, Command::Interact));
    assert!(host
        .state
        .conversation
        .page(&host.state.npcs)
        .unwrap()
        .1
        .contains("recover naturally"));
    assert!(send(&mut host, Command::Interact));
    assert!(send(&mut host, Command::Rest));
    for _ in 0..360 {
        host.advance(1. / 60.).unwrap();
    }
    assert!(host.state.health.hp > before.health.hp);
    assert_eq!(host.state.wallet, before.wallet);
    assert_eq!(host.state.inventory, before.inventory);
}

/// Flat placement is a test fixture; XP, victories, plan claim and recruitment
/// below all use ordinary commands. No trusted kill, XP/skill or roster grant.
fn windurst_ready_normal(ordinal: u16) -> Authority {
    let mut host = fixture(ordinal);
    host.state.career =
        Career::start_campaign_encounters(Job::Warrior, Campaign::Windurst).unwrap();
    let manual = crate::regional_content::region(ordinal).unwrap().giver;
    let target = crate::regional_content::actors(ordinal)
        .unwrap()
        .into_iter()
        .find(|a| a.role == crate::area::Role::Hostile && a.level == 1)
        .unwrap()
        .id;
    pose(&mut host, manual);
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state.area_objective.phase(), Phase::Active);
    assert!(send(&mut host, Command::Interact));
    for kill in 1..=3 {
        assert!(!host
            .state
            .career
            .party()
            .is_recruited(crate::party::Member::SanDoriaHealer));
        pose(&mut host, target);
        assert!(send(&mut host, Command::SelectTarget(Some(target))));
        assert!(send(&mut host, Command::Engage));
        for _ in 0..2400 {
            if host.state.practice.is_some_and(|r| !r.active()) {
                break;
            }
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state.practice.unwrap().outcome, Outcome::Won);
        assert_eq!(host.state.area_objective.kills(), kill);
        pose(&mut host, manual);
        if kill < 3 {
            if host.state.health.hp < host.state.resource_caps().hp {
                assert!(send(&mut host, Command::Rest));
            }
            for _ in 0..=crate::area_combat::RESPAWN {
                host.advance(1. / 60.).unwrap();
            }
            if host.state.health.resting.is_some() {
                assert!(send(&mut host, Command::Rest));
            }
        }
        let saved = host.checkpoint();
        let mut continued = fixture(ordinal);
        continued.restore(saved.clone()).unwrap();
        assert_eq!(continued.checkpoint(), saved);
        host = continued;
    }
    assert_eq!(host.state.area_objective.phase(), Phase::Ready);
    host
}

#[test]
fn windurst_local_first_healer_is_earned_by_either_exact_plan_and_survives_home_recruitment() {
    use crate::party::Member;
    for ordinal in [115, 116] {
        let mut host = windurst_ready_normal(ordinal);
        let before = host.checkpoint();
        assert!(send(&mut host, Command::Interact));
        let claimed = host.checkpoint();
        assert_eq!(claimed.area_objective.phase(), Phase::Claimed);
        let rules = crate::job_content::rules_for(claimed.career).unwrap();
        let xp = |career: Career| career.progress(Job::Warrior, rules).unwrap().total_xp;
        assert_eq!(xp(claimed.career) - xp(before.career), 120);
        assert_eq!(claimed.wallet.gil() - before.wallet.gil(), 180);
        assert_eq!(claimed.inventory, before.inventory);
        assert_eq!(claimed.health, before.health);
        assert_eq!(claimed.magic, before.magic);
        assert!(claimed.career.party().is_recruited(Member::SanDoriaHealer));
        assert_eq!(
            claimed.career.party().members().collect::<Vec<_>>(),
            [Member::SanDoriaHealer]
        );
        assert_eq!(
            host.state
                .battle
                .entries()
                .iter()
                .filter(|e| matches!(e.kind, Kind::CompanionJoined(Member::SanDoriaHealer)))
                .count(),
            1
        );
        // Normal repeated talk and checkpoint Continue cannot pay/recruit twice.
        assert!(send(&mut host, Command::Interact));
        assert!(send(&mut host, Command::Interact));
        assert_eq!(host.checkpoint(), claimed);
        let mut continued = fixture(ordinal);
        continued.restore(claimed.clone()).unwrap();
        assert_eq!(continued.checkpoint(), claimed);
        assert!(send(&mut continued, Command::Interact));
        assert_eq!(continued.checkpoint(), claimed);

        // A controlled area handoff retains the earned roster, then the real
        // Windurst home-service blockers and normal recruit/invite commands run.
        let start = Campaign::Windurst.start();
        let home = Vec3::from_array(start.home);
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: start.scene,
                    area_ordinal: start.area_ordinal,
                    entity_slot: 7001,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                home,
            )
            .unwrap(),
        );
        let mut town = Authority::new_area(
            CollisionWorld::new([
                [
                    [home.x - 30., home.y, home.z - 30.],
                    [home.x + 30., home.y, home.z + 30.],
                    [home.x + 30., home.y, home.z - 30.],
                ],
                [
                    [home.x - 30., home.y, home.z - 30.],
                    [home.x - 30., home.y, home.z + 30.],
                    [home.x + 30., home.y, home.z + 30.],
                ],
            ]),
            Vec2::new(home.x, home.z),
            start.scene,
            area,
        )
        .unwrap();
        let mut arrival = town.checkpoint();
        arrival.career = claimed.career;
        arrival.party_battle = claimed.party_battle;
        arrival.health = claimed.health;
        arrival.magic = claimed.magic;
        town.restore(arrival).unwrap();
        assert_eq!(town.state.party_recruit_blocker(), None);
        assert!(send(&mut town, Command::RecruitParty));
        assert!(!send(&mut town, Command::RecruitParty));
        for member in [
            Member::SanDoriaVanguard,
            Member::SanDoriaGuardian,
            Member::SanDoriaMage,
            Member::SanDoriaRanger,
        ] {
            assert!(send(&mut town, Command::InviteCompanion(member)));
        }
        assert_eq!(town.state.career.party().members().count(), 5);
        assert!(!send(
            &mut town,
            Command::InviteCompanion(Member::SanDoriaSupport)
        ));
        let recruited = town.checkpoint();
        town.restore(recruited.clone()).unwrap();
        assert_eq!(town.checkpoint(), recruited);
    }
}

#[test]
fn windurst_legacy_claimed_plan_adopts_healer_once_without_replaying_rewards() {
    use crate::party::Member;
    for ordinal in [115, 116] {
        let mut host = windurst_ready_normal(ordinal);
        // Explicit old-version fixture: the ordinary objective transaction had
        // already paid before that version offered the local healer unlock.
        let definition = host.state.area_objective_def.clone().unwrap();
        assert!(matches!(
            host.state
                .area_objective
                .talk(
                    &definition,
                    &mut host.state.career,
                    host.state.progression.wins,
                )
                .unwrap(),
            crate::area_objective::Talk::Claimed { xp: 120, .. }
        ));
        assert!(host.state.wallet.credit(180));
        assert!(host.state.career.party().is_empty());
        // A full wallet must not block adoption: there is no new gil award.
        assert!(host
            .state
            .wallet
            .credit(crate::currency::MAX_GIL - host.state.wallet.gil()));
        let legacy = host.checkpoint();
        let mut continued = fixture(ordinal);
        continued.restore(legacy.clone()).unwrap();
        assert!(send(&mut continued, Command::Interact));
        let adopted = continued.checkpoint();
        assert_eq!(adopted.wallet, legacy.wallet);
        assert_eq!(adopted.inventory, legacy.inventory);
        assert_eq!(adopted.health, legacy.health);
        assert_eq!(adopted.magic, legacy.magic);
        assert_eq!(adopted.area_objective, legacy.area_objective);
        let rules = crate::job_content::rules_for(legacy.career).unwrap();
        assert_eq!(
            adopted.career.progress(Job::Warrior, rules),
            legacy.career.progress(Job::Warrior, rules)
        );
        assert_eq!(
            adopted.career.party().members().collect::<Vec<_>>(),
            [Member::SanDoriaHealer]
        );
        assert!(!continued.state.battle.entries().iter().any(|e| matches!(
            e.kind,
            Kind::ObjectiveClaimed { .. } | Kind::RegionalReward { .. }
        )));
        assert!(send(&mut continued, Command::Interact));
        assert!(send(&mut continued, Command::Interact));
        assert_eq!(continued.checkpoint(), adopted);
        let mut cold = fixture(ordinal);
        cold.restore(adopted.clone()).unwrap();
        assert!(send(&mut cold, Command::Interact));
        assert_eq!(cold.checkpoint(), adopted);
        // A recruited but dismissed healer is not an empty roster.
        while cold.state.conversation.is_open() {
            assert!(send(&mut cold, Command::Interact));
        }
        assert!(send(
            &mut cold,
            Command::DismissCompanion(Member::SanDoriaHealer)
        ));
        let dismissed = cold.checkpoint();
        assert!(send(&mut cold, Command::Interact));
        assert!(send(&mut cold, Command::Interact));
        assert_eq!(cold.checkpoint(), dismissed);
    }
}

#[test]
fn windurst_local_first_healer_policy_rejects_other_nations_plans_and_changed_definitions() {
    let windurst = Career::start_campaign_encounters(Job::Warrior, Campaign::Windurst).unwrap();
    for ordinal in [115, 116] {
        let host = fixture(ordinal);
        let area = host.state.area.as_deref().unwrap();
        let definition = host.state.area_objective_def.as_deref().unwrap();
        assert!(windurst_local_companion_plan(windurst, area, definition));
        assert!(!windurst_local_companion_plan(
            host.state.career,
            area,
            definition
        ));
        let changed = crate::area_objective::Definition::new(
            area,
            definition.giver(),
            definition.targets().to_vec(),
            2,
            definition.reward(),
        )
        .unwrap();
        assert!(!windurst_local_companion_plan(windurst, area, &changed));
        let mut binding = area.binding();
        binding.entity_source ^= 1;
        let forged =
            Definition::new_with_spawn(binding, area.actors().to_vec(), area.spawn().unwrap())
                .unwrap();
        let forged_plan = crate::area_objective::Definition::new(
            &forged,
            definition.giver(),
            definition.targets().to_vec(),
            3,
            120,
        )
        .unwrap();
        assert!(!windurst_local_companion_plan(
            windurst,
            &forged,
            &forged_plan
        ));
    }
    let remote = fixture(117);
    assert!(!windurst_local_companion_plan(
        windurst,
        remote.state.area.as_deref().unwrap(),
        remote.state.area_objective_def.as_deref().unwrap()
    ));
}
