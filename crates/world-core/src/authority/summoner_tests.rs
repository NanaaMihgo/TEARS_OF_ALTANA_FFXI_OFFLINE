//! Actual paid Summoner admissions, impacts and independent NPC regressions.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use crate::limit_break::stars::world;
use crate::party::Member;
use crate::{
    campaign::Campaign,
    inventory::{Bag, Item},
    jobs::{Career, ChangeContext, Job},
    limit_break::stars,
    summoner::{Ability, Summon},
    summoner_pacts::{Effect, Id},
};
use std::sync::Arc;
pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn step(h: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn fixture() -> Authority {
    at_level(75)
}
/// Reuse the complete typed earned-career baseline, but configure the new
/// trusted capabilities on a fresh host before restoring any career. This is
/// test preparation, not an ordinary Bard/tempo adoption or acquisition route.
pub(super) fn tempo_fixture() -> Authority {
    let source = fixture();
    let area = source.state.area.clone().unwrap();
    // Rebuild the source fixture's explicit80m analytical floor. CollisionWorld
    // owns its grid and is intentionally not a clonable public asset handle.
    let (x, z) = (source.state.spawn.x, source.state.spawn.z);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [
                [x - 40., 0., z - 40.],
                [x + 40., 0., z + 40.],
                [x + 40., 0., z - 40.],
            ],
            [
                [x - 40., 0., z - 40.],
                [x - 40., 0., z + 40.],
                [x + 40., 0., z + 40.],
            ],
        ]),
        source.state.spawn.xz(),
        area.binding().scene,
        area,
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_absorption_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap();
    h.restore(source.checkpoint()).unwrap();
    h
}
pub(super) fn summon(h: &mut Authority, s: Summon) -> u32 {
    // A runtime fixture represents an earned contract. Acquisition has independent
    // source-bound tests and ordinary commands; no runtime admission grants this bit.
    h.state.summoner_rewards.learn(s);
    assert_eq!(h.state.summoner_summon_blocker(s), None);
    assert!(send(h, Command::SummonAvatar(s)));
    let frames = h.state.summoner.summon().unwrap().remaining as usize;
    step(h, frames + 1);
    assert!(h.state.pets.player().alive() && h.state.pets.player().placed());
    h.state.pets.player().generation()
}
pub(super) fn at_level(level: u8) -> Authority {
    let mut h = physical_authority_tests::ranged_fixture_with_stars(
        Job::Summoner,
        level,
        None,
        None,
        0,
        level > 70,
    );
    // This private world includes the complete shipped WS and shared merit
    // catalogs; character adoption remains a separate earned-state gate.
    crate::weapon_skills::validate_definition().unwrap();
    crate::party_abilities::validate_definition().unwrap();
    crate::enmity::validate_definition().unwrap();
    h.state.weapon_skills_available = true;
    h.state.party_abilities_available = true;
    if level > 70 {
        // The trusted high-level baseline retains the same earned Stars path
        // that a normal character must prove before a level75 Continue.
        let mut c = Career::start_campaign_encounters(Job::Summoner, Campaign::SanDoria).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut progress = stars::Progress::default();
        progress.adopt(c, true, true).unwrap();
        progress.accept(c, true).unwrap();
        let mut bag = Bag::default();
        bag.add(Item::SummonerTestimony, 1);
        assert!(progress.invite(c, bag));
        assert!(progress.admit(&mut c, 139, &mut bag));
        assert!(progress.engage());
        assert!(progress.damage_resolved(true, stars::SUMMONER_TRIAL.hp / 5));
        assert!(progress.leave(&mut c).unwrap());
        assert!(progress.report(&mut c).unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                - c.xp_of(Job::Summoner),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        h.state.stars = progress;
        h.state.limit_break = crate::limit_break::completed_fixture_progress();
        if !h.state.royal_mission.enabled() {
            h.state.royal_mission.adopt(true, true).unwrap();
        }
    }
    if !h.state.career.encounters_enabled() {
        h.state
            .career
            .adopt_encounters(ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        let opponent = h.state.practice.unwrap().opponent;
        h.state.practice = Some(
            crate::practice::Round::for_career(opponent, h.state.health.hp, h.state.career)
                .unwrap(),
        );
    }
    h.state.area_motion = crate::area_motion::Motion::from_population(
        h.state.area.as_ref().unwrap(),
        &h.state.area_combat,
        h.state.practice,
    );
    // Match the actual admitted encounter target before testing command
    // atomicity; old request synchronization must not repair this fixture.
    h.state.party_battle.reset_encounter(
        h.state
            .practice
            .filter(|r| r.active())
            .map_or(0, |r| r.opponent.npc_id()),
    );
    h
}

#[test]
fn summoner_unearned_and_occupied_summons_are_atomic_and_paid_cast_continue_never_refills() {
    let mut h = at_level(1);
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::SummonAvatar(Summon::Carbuncle)));
    assert_eq!(h.checkpoint(), before);
    assert!(h.state.summoner_rewards.learn(Summon::Carbuncle));
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::SummonAvatar(Summon::Carbuncle)));
    assert_eq!(h.state.magic.mana, mp - Summon::Carbuncle.mp());
    assert!(!h.state.pets.player().present());
    let paid = h.checkpoint();
    let mut continued = at_level(1);
    continued.restore(paid.clone()).unwrap();
    let frames = h.state.summoner.summon().unwrap().remaining as usize + 1;
    step(&mut h, frames);
    step(&mut continued, frames);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert!(h.state.pets.player().alive());
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::SummonAvatar(Summon::Carbuncle)));
    assert_eq!(h.checkpoint(), before);
}
/// Fast Cast shortens a summoning, with and without the tempo receipts.
#[test]
fn fast_cast_shortens_a_summoning() {
    use crate::authority::gear_actions::given;
    for fixture in [fixture, tempo_fixture] {
        given::during(&[(crate::gear_mods::Mod::FastCast, 50)], || {
            let mut h = fixture();
            h.state.summoner_rewards.learn(Summon::Ifrit);
            assert!(send(&mut h, Command::SummonAvatar(Summon::Ifrit)));
            let (_, left, whole) = h.state.other_cast_left().unwrap();
            let paid = h.state.summoner.summon().unwrap();
            let shown = h.state.other_magic().unwrap();
            assert_eq!(
                (shown.spell, shown.left, shown.target),
                (
                    crate::spell_groups::SUMMON,
                    left,
                    crate::pets::Target::Friendly(crate::pets::Recipient::Player)
                )
            );
            assert_eq!(
                (left, whole),
                (paid.remaining, paid.windup - paid.windup / 2)
            );
            let saved = h.checkpoint();
            h.restore(saved).unwrap();
            step(&mut h, usize::from(whole) + 1);
            assert!(h.state.pets.player().alive());
        });
    }
}
#[test]
fn summoner_damage_interrupt_retains_paid_master_mp_and_spell_clock() {
    let mut h = fixture();
    h.state.summoner_rewards.learn(Summon::Ifrit);
    assert!(send(&mut h, Command::SummonAvatar(Summon::Ifrit)));
    let mp = h.state.magic.mana;
    assert_eq!(hurt_player(&mut h.state, 1), 1);
    assert!(h.state.summoner.summon().is_none());
    assert_eq!(h.state.magic.mana, mp);
    assert_eq!(h.state.summoner.summon_recast(Summon::Ifrit), 0);
    step(&mut h, 301);
    assert!(!h.state.pets.player().present());
}
#[test]
fn summoner_rage_and_ward_pay_real_master_once_and_keep_independent_clocks() {
    let mut h = fixture();
    summon(&mut h, Summon::Carbuncle);
    let target = h.state.practice.unwrap().opponent.npc_id();
    h.state.selected_target = Some(target);
    h.state.pets.player_mut().grant_tp(700);
    let pet_mp = h.state.pets.player().mp();
    let master_mp = h.state.magic.mana;
    assert_eq!(h.state.summoner_pact_blocker(Id(513)), None);
    assert!(send(&mut h, Command::UseBloodPact(Id(513))));
    assert_eq!(h.state.magic.mana, master_mp - 11);
    assert_eq!(h.state.pets.player().mp(), pet_mp);
    assert_eq!(h.state.pets.player().tp(), 0);
    assert_eq!(h.state.summoner.payment().unwrap().paid_tp, 700);
    assert_eq!(h.state.pets.player().pending().unwrap().paid_mp, 0);
    assert_eq!(h.state.pets.player().pending().unwrap().paid_tp, 0);
    assert_eq!(h.state.summoner.rage_recast(), 3600);
    assert_eq!(h.state.summoner.ward_recast(), 0);
    let paid = h.checkpoint();
    let mut continued = fixture();
    continued.restore(paid.clone()).unwrap();
    // Stay cancels the already-paid pact without refund; the independent Ward
    // channel is available after the retained PET recovery.
    assert!(send(&mut h, Command::UseSummonerAbility(Ability::Retreat)));
    assert!(h.state.summoner.payment().is_none());
    assert_eq!(h.state.magic.mana, master_mp - 11);
    step(&mut h, 181);
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::UseBloodPact(Id(514))));
    assert_eq!(h.state.magic.mana, mp - 44);
    assert!(h.state.summoner.rage_recast() > 0);
    assert_eq!(h.state.summoner.ward_recast(), 3600);
    step(&mut h, 91);
    assert_eq!(h.state.summoner_wards.effect(0, Effect::Defense).power, 10);
    assert!(send(&mut h, Command::UseSummonerAbility(Ability::Release)));
    assert!(h.state.summoner_wards.effect(0, Effect::Defense).remaining > 0);
}
#[test]
fn summoner_perpetuation_exact_phase_and_zero_master_mp_retire_without_offline_gifts() {
    let mut h = at_level(1);
    summon(&mut h, Summon::Carbuncle);
    while h.state.summoner.perp_phase() > 1 {
        step(&mut h, 1);
    }
    h.state.magic.mana = 0;
    let paid = h.checkpoint();
    let mut continued = at_level(1);
    continued.restore(paid.clone()).unwrap();
    assert!(continued.state.pets.player().alive());
    assert_eq!(continued.state.magic.mana, 0);
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert!(!h.state.pets.player().present());
    assert_eq!(h.state.magic.mana, 0);
}
#[test]
fn summoner_siphon_uses_actual_spirit_mp_and_retains_its_paid_source_once() {
    let mut h = fixture();
    summon(&mut h, Summon::FireSpirit);
    h.state.magic.mana = h.state.magic.mana.saturating_sub(200);
    let amount = h
        .state
        .summoner
        .siphon_amount(h.state.career, h.state.pets.player())
        .min(h.state.resource_caps().mp - h.state.magic.mana);
    assert!(amount > 0 && amount <= h.state.pets.player().mp());
    let before = h.state.magic.mana;
    let spirit_mp = h.state.pets.player().mp();
    let generation = h.state.pets.player().generation();
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::ElementalSiphon)
    ));
    assert_eq!(h.state.magic.mana, before + amount);
    assert_eq!(h.state.pets.player().mp(), spirit_mp - amount);
    assert_eq!(h.state.pets.player().generation(), generation);
    assert_eq!(h.state.summoner.recast(Ability::ElementalSiphon), 18000);
    let cp = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UseSummonerAbility(Ability::ElementalSiphon)
    ));
    assert_eq!(h.checkpoint(), cp);
}
#[test]
fn summoner_favor_resource_phase_is_live_and_stops_after_release() {
    let mut h = fixture();
    summon(&mut h, Summon::Carbuncle);
    h.state.health.hp = h.state.health.hp.saturating_sub(20);
    sync_player_hp(&mut h.state);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AvatarsFavor)
    ));
    let hp = h.state.health.hp;
    step(&mut h, 179);
    assert_eq!(h.state.health.hp, hp);
    let cp = h.checkpoint();
    let mut continued = fixture();
    continued.restore(cp.clone()).unwrap();
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert!(h.state.health.hp > hp);
    assert!(send(&mut h, Command::UseSummonerAbility(Ability::Release)));
    let hp = h.state.health.hp;
    step(&mut h, 180);
    assert_eq!(h.state.health.hp, hp);
}
#[test]
fn summoner_terminal_alexander_pays_flow_and_all_mp_once_then_retires() {
    let mut h = fixture();
    h.state.summoner_rewards.learn(Summon::Alexander);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AstralFlow)
    ));
    let mp = h.state.magic.mana;
    assert!(mp >= 150);
    assert!(send(&mut h, Command::SummonAvatar(Summon::Alexander)));
    assert_eq!(h.state.magic.mana, 0);
    step(&mut h, 61);
    let p = h.state.summoner.payment().unwrap();
    assert_eq!(p.paid_mp, mp);
    assert_eq!(p.id, Id(671));
    let cp = h.checkpoint();
    let mut continued = fixture();
    continued.restore(cp.clone()).unwrap();
    step(&mut h, 91);
    step(&mut continued, 91);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert!(!h.state.pets.player().present());
    assert!(
        h.state
            .summoner_wards
            .effect(0, Effect::PerfectDefense)
            .remaining
            > 0
    );
    assert!(h.state.summoner.shared_special_recast() > 0);
    let cp = h.checkpoint();
    assert!(!send(&mut h, Command::SummonAvatar(Summon::Alexander)));
    assert_eq!(h.checkpoint(), cp);
}
#[test]
fn summoner_forged_or_orphaned_pending_pact_is_rejected_by_restore() {
    let mut h = fixture();
    summon(&mut h, Summon::Carbuncle);
    let mut forged = h.checkpoint();
    assert!(forged.pets.player_mut().begin_action(
        Id(514).action(),
        crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        90,
        180,
        0,
        0
    ));
    let before = h.checkpoint();
    assert!(h.restore(forged.clone()).is_err());
    assert_eq!(h.checkpoint(), before);
}

fn maat_floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Summoner);
    let x_slope = (black.y - warrior.y) / (black.x - warrior.x);
    if z <= arena.arrival.z {
        warrior.y
            + x_slope * (x - warrior.x)
            + (arena.arrival.y - warrior.y) * (z - warrior.z) / (arena.arrival.z - warrior.z)
    } else {
        arena.arrival.y
            + x_slope * (x - warrior.x)
            + (arena.exit_home.y - arena.arrival.y) * (z - arena.arrival.z)
                / (arena.exit_home.z - arena.arrival.z)
    }
}

pub(super) fn maat_host() -> Authority {
    maat_host_for(Job::Summoner, |h| h)
}
/// The same retained Horlais arena fixture for another authored Maat job.
pub(super) fn maat_host_for(job: Job, content: impl FnOnce(Authority) -> Authority) -> Authority {
    let arena = *world::for_job(job);
    let mut triangles = Vec::new();
    let mut patch = |x0: f32, x1: f32, z0: f32, z1: f32, height: &dyn Fn(f32, f32) -> f32| {
        let p = |x, z| [x, height(x, z), z];
        triangles.push([p(x0, z0), p(x1, z1), p(x1, z0)]);
        triangles.push([p(x0, z0), p(x0, z1), p(x1, z1)]);
    };
    patch(-175., -135., 100., arena.arrival.z, &maat_floor);
    patch(-175., -135., arena.arrival.z, 155., &maat_floor);
    patch(-550., -500., -230., -190., &|x, _| {
        arena.circle_home.y
            + (arena.lobby.y - arena.circle_home.y) * (x - arena.circle_home.x)
                / (arena.lobby.x - arena.circle_home.x)
    });
    let spawn = Vec3::new(-156., maat_floor(-156., 120.), 120.);
    let mut actors: Vec<_> = world::opponents()
        .iter()
        .filter(|row| stars::trial(row.job).ordinal == arena.ordinal)
        .map(|row| Actor {
            id: row.actor,
            source_row: 1,
            name: "Retained Maat fixture".into(),
            role: Role::Hostile,
            home: row.home,
            radius: 0.3,
            height: 1.8,
        })
        .collect();
    for (id, home) in [
        (arena.circle, arena.circle_home),
        (arena.exit, arena.exit_home),
    ] {
        actors.push(Actor {
            id,
            source_row: 1,
            name: "Battlefield service".into(),
            role: Role::Interactable,
            home,
            radius: 0.3,
            height: 1.8,
        });
    }
    for (index, actor) in actors.iter_mut().enumerate() {
        actor.source_row = index as u32 + 1;
    }
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: arena.scene,
                area_ordinal: arena.ordinal,
                entity_slot: 6720 + u32::from(arena.ordinal),
                entity_source: 1,
                area_source: 1,
            },
            actors,
            spawn,
        )
        .unwrap(),
    );
    world::validate_area(&area).unwrap();
    let mut host = Authority::new_area(
        CollisionWorld::new(triangles),
        spawn.xz(),
        arena.scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    // Ordinary prerequisite fixture. No trial state, opponent or payment is
    // injected after admission: the authority owns those transitions below.
    host = content(host.with_party_ability_content(true).unwrap());
    let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
    for unlock in [
        Career::unlock_first_limit_break,
        Career::unlock_mountains,
        Career::unlock_crests,
        Career::unlock_clouds,
    ] {
        unlock(&mut career).unwrap();
    }
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(66)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    career.recruit_companion(Member::SanDoriaHealer).unwrap();
    career.invite_companion(Member::SanDoriaHealer).unwrap();
    let mut cp = host.checkpoint();
    cp.career = career;
    cp.inventory = Bag::default();
    // A Bard Testimony is a Bard record; the Bard fixture adds it after
    // adoption instead.
    if job != Job::Bard {
        assert!(cp.inventory.add(stars::trial(job).testimony, 1));
    }
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(career, cp.journey).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.wallet = cp.wallet.prepare();
    }
    cp.real_magic.adopt(career).unwrap();
    cp.real_magic.adopt_party(career).unwrap();
    cp.real_magic.adopt_support(career).unwrap();
    cp.party_battle = crate::party_battle::State::adopt(career).unwrap();
    cp.party_battle.adopt_tiered_magic().unwrap();
    cp.tactical = crate::tactical::Tactical::start(career).unwrap();
    cp.tactical.adopt_melee(career, [0; 4]).unwrap();
    crate::melee_skills::project_studies(&mut cp);
    cp.tactical.abilities.adopt(career, true).unwrap();
    cp.real_magic.adopt_control(career, true).unwrap();
    cp.royal_mission.adopt(true, true).unwrap();
    cp.special.adopt(career, true).unwrap();
    cp.afflictions.adopt(career, true).unwrap();
    {
        let cp = cp.data_mut();
        cp.party_battle
            .attributes
            .adopt(career, cp.inventory, true)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .physical
            .adopt(career, cp.party_battle.attributes, cp.tactical.skills, true)
            .unwrap();
    }
    cp.limit_break = crate::limit_break::completed_fixture_progress();
    cp.stars.adopt(career, true, true).unwrap();
    assert!(cp.stars.accept(career, true).unwrap());
    if job != Job::Bard {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(career, cp.inventory));
    }
    cp.steal.adopt(career, true).unwrap();
    cp.steal_claims = crate::steal::Claims::new(&area);
    cp.health.hp = crate::resources::caps(career).hp - 20;
    cp.magic.mana = crate::resources::caps(career).mp;
    host.restore(cp.clone()).unwrap();
    host
}

#[test]
fn summoner_maat_independent_avatar_is_once_per_attempt_and_its_ko_never_wins_owner() {
    let mut h = maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let pet = h.state.pets.hostile();
    assert!(pet.alive() && pet.profile_reference().unwrap().id == Summon::Garuda.profile());
    assert_eq!(
        h.state.maat.summoner_pet_generation(),
        Some(pet.generation())
    );
    assert_eq!(h.state.maat.mp(), 800 - Id(597).definition().mp);
    assert_eq!(h.state.stars.phase(), stars::Phase::Engaged);
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let rewards = (
        h.state.wallet,
        h.state.career.xp_of(Job::Summoner),
        h.state.progression.wins,
    );
    h.state.pets.hostile_mut().receive_damage(pet.hp());
    step(&mut h, 1);
    assert!(!h.state.pets.hostile().present());
    assert!(h.state.maat.summoner_pet_defeated());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(!h.state.stars.won(Job::Summoner));
    step(&mut h, 20);
    assert!(!h.state.pets.hostile().present());
    assert_eq!(
        (
            h.state.wallet,
            h.state.career.xp_of(Job::Summoner),
            h.state.progression.wins
        ),
        rewards
    );
    let cp = h.checkpoint();
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.checkpoint(), cp);
}

#[test]
fn summoner_maat_paid_pact_clocks_and_flow_are_independent_of_player_books() {
    let mut duel = crate::maat::Duel::default();
    duel.start(Job::Summoner, 1).unwrap();
    assert!(duel.bind_summoner_pet(7));
    assert!(duel.begin_summoner_pact(7, Id(597), false, false, 118));
    assert_eq!(duel.mp(), 682);
    assert_eq!(duel.summoner_pact_recast(false), 3600);
    assert_eq!(duel.summoner_pact_recast(true), 0);
    let bytes = duel.encode().unwrap();
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 8);
    let mut continued = crate::maat::Duel::decode(&bytes).unwrap();
    assert_eq!(continued, duel);
    assert!(!continued.begin_summoner_pact(7, Id(597), false, false, 118));
    assert_eq!(continued.mp(), 682);
    continued.clear_summoner_pact();
    assert!(continued.begin_summoner_pact(7, Id(594), true, false, 119));
    assert_eq!(continued.mp(), 563);
    assert!(continued.defeat_summoner_pet(7));
    assert!(continued.summoner_paid_pact().is_none());
    assert!(!continued.begin_summoner_pact(8, Id(597), false, false, 118));
    assert_eq!(continued.mp(), 563);
}

pub(super) fn approach_maat(h: &mut Authority) {
    for _ in 0..600 {
        let target = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == stars::SUMMONER_MAAT)
            .unwrap()
            .position;
        let delta = target - h.state.player.position;
        if delta.length() <= 2.2 {
            break;
        }
        let direction = delta.xz().normalize();

        send(
            h,
            Command::Input {
                movement: Vec2::new(direction.x, -direction.y),
                yaw: 0.,
            },
        );
        step(h, 1);
    }
    send(
        h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: h.yaw,
        },
    );
    let target = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == stars::SUMMONER_MAAT)
        .unwrap()
        .position;
    assert!(
        h.state.player.position.distance(target) <= 2.5,
        "Native supported movement must approach Maat from the actual arrival"
    );
}

#[test]
fn summoner_terminal_odin_keeps_paid_target_and_finite_maat_impact_across_continue() {
    let mut h = maat_host();
    let arena = *world::for_job(Job::Summoner);
    // Private earned-career baseline: finish the previous Stars attempt and
    // gain ordinary EXP before inviting an optional main75 replay. The actual
    // Odin attempt below retains its own live admission, opponent and impacts.
    let mut cp = h.checkpoint();
    {
        let cp = cp.data_mut();
        assert!(cp
            .stars
            .admit(&mut cp.career, arena.ordinal, &mut cp.inventory));
    }
    assert!(cp.stars.engage());
    assert!(cp.stars.damage_resolved(true, stars::SUMMONER_TRIAL.hp / 5));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.leave(&mut cp.career).unwrap());
    }
    {
        let cp = cp.data_mut();
        assert!(cp.stars.report(&mut cp.career).unwrap());
    }
    {
        let cp = cp.data_mut();
        cp.career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    - cp.career.xp_of(Job::Summoner),
                crate::job_content::rules_for(cp.career).unwrap(),
            )
            .unwrap();
    }
    assert!(cp.inventory.add(Item::SummonerTestimony, 1));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(cp.career, cp.inventory));
    }
    {
        let cp = cp.data_mut();
        cp.party_battle.reconcile_level(cp.career);
    }
    {
        let cp = cp.data_mut();
        cp.health.hp = crate::resources::caps(cp.career).hp;
    }
    {
        let cp = cp.data_mut();
        cp.magic.mana = crate::resources::caps(cp.career).mp;
    }
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state.career.main(), Some(Job::Summoner));
    assert_eq!(crate::melee_skills::career_level(h.state.career), 75);
    assert!(h.state.summoner_rewards.learn(Summon::Odin));
    // Isolate a single actual owner impact from incoming damage and master
    // melee. This defensive fixture does not certify earned fight balance.
    h.state
        .summoner_wards
        .apply(0, Effect::PerfectDefense, 90, 10000);
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    h.state.auto_attack = None;
    h.state.practice.as_mut().unwrap().player_swing = None;
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AstralFlow)
    ));
    let mp = h.state.magic.mana;
    assert!(mp >= 150);
    assert_eq!(h.state.summoner_summon_blocker(Summon::Odin), None);
    assert!(send(&mut h, Command::SummonAvatar(Summon::Odin)));
    assert_eq!(h.state.magic.mana, 0);
    let original = crate::pets::Target::Enemy(stars::SUMMONER_MAAT);
    let receipt = h.state.summoner.summon().unwrap();
    assert_eq!(receipt.paid_mp, mp);
    assert_eq!(receipt.target, Some(original));
    // Change the actual UI selection during the master cast to a different
    // living hostile identity. Neither terminal binding nor Continue may
    // reinterpret the already-paid original owner target as its avatar.
    step(&mut h, 1);
    let hostile = h.state.pets.hostile();
    assert!(hostile.alive() && hostile.placed());
    let selected = crate::pets::Target::Friendly(hostile.recipient().unwrap());
    assert!(send(
        &mut h,
        Command::SelectHostilePet {
            owner: stars::SUMMONER_MAAT,
            generation: hostile.generation(),
        }
    ));
    assert_eq!(dragoon_actions::selected_target(&h.state), Some(selected));
    assert_ne!(selected, original);
    step(&mut h, 60);
    let paid = h.state.summoner.payment().unwrap();
    assert_eq!(paid.id, Id(670));
    assert_eq!(paid.paid_mp, mp);
    assert_eq!(paid.target, original);
    let pet = h.state.pets.player();
    assert!(pet.alive() && pet.placed());
    assert_eq!(pet.pending().unwrap().action, Id(670).action());
    assert_eq!(pet.pending().unwrap().target, original);
    let before_hp = h.state.practice.unwrap().enemy_hp;
    assert_eq!(before_hp, stars::SUMMONER_TRIAL.hp);
    let rewards = (
        h.state.career.xp_of(Job::Summoner),
        h.state.wallet,
        h.state.progression.wins,
    );
    let pending = h.checkpoint();
    let mut continued = maat_host();
    continued.restore(pending.clone()).unwrap();
    assert_eq!(continued.checkpoint(), pending);
    step(&mut h, 91);
    step(&mut continued, 91);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    let after_hp = h.state.practice.unwrap().enemy_hp;
    assert!(after_hp < before_hp);
    assert!(
        before_hp - after_hp <= Id(670).definition().power + h.state.summoner.summoning_skill() / 2
    );
    assert!(after_hp > stars::SUMMONER_TRIAL.hp / 5);
    assert_eq!(h.state.stars.phase(), stars::Phase::Engaged);
    assert!(h.state.practice.unwrap().active());
    assert!(!h.state.pets.player().present());
    assert!(h.state.summoner.payment().is_none());
    assert!(h.state.summoner.shared_special_recast() > 0);
    // Native Auto Refresh may produce one MP; none of the original wallet is
    // refunded or charged a second time by binding, impact or restoration.
    assert!(h.state.magic.mana <= 1);
    let impacts = |h: &Authority| {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|entry| {
                matches!(entry.kind, crate::battle::Kind::BloodPact { id: Id(670), target, amount } if target == original && amount > 0)
            })
            .count()
    };
    assert_eq!(impacts(&h), 1);
    let retired = h.checkpoint();
    continued.restore(retired.clone()).unwrap();
    assert_eq!(continued.checkpoint(), retired);
    step(&mut h, 180);
    step(&mut continued, 180);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert_eq!(h.state.practice.unwrap().enemy_hp, after_hp);
    assert_eq!(impacts(&h), 1);
    assert!(!h.state.pets.player().present());
    assert!(h.state.magic.mana <= 2);
    assert_eq!(
        (
            h.state.career.xp_of(Job::Summoner),
            h.state.wallet,
            h.state.progression.wins
        ),
        rewards
    );
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::SummonAvatar(Summon::Odin)));
    assert_eq!(h.checkpoint(), before);
}

#[test]
fn summoner_trial_actual_paid_avatar_hit_wins_owner_once_and_reports_earned_cap75() {
    let mut h = maat_host();
    let own = summon(&mut h, Summon::Carbuncle);
    // Trusted existing defensive-effect baseline isolates NPC payment and the
    // winning owner impact; this fixture does not certify earned fight balance.
    h.state
        .summoner_wards
        .apply(0, Effect::PerfectDefense, 90, 10000);
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    assert!(send(&mut h, Command::PetOrder(crate::pets::Command::Stay)));
    // Isolate the actual paid pact as the winning owner impact. These bounded
    // combat baselines are not a claim of a human-earned fight or balance.
    h.state.auto_attack = None;
    h.state.practice.as_mut().unwrap().player_swing = None;
    // Let the independent opponent use and resolve its first real healing Ward;
    // otherwise a correctly queued NPC heal could reverse the near-concession
    // test boundary before the player's own paid impact lands.
    h.state.practice.as_mut().unwrap().enemy_hp = stars::SUMMONER_TRIAL.hp / 2;
    for _ in 0..600 {
        step(&mut h, 1);
        if h.state.maat.summoner_pact_recast(true) > 0
            && h.state.maat.summoner_paid_pact().is_none()
        {
            break;
        }
    }
    assert!(h.state.maat.summoner_flow_used());
    assert!(h.state.maat.summoner_pact_recast(true) > 0);
    assert!(h.state.maat.mp() < 800);
    assert!(h.state.health.hp > 0);
    h.state.practice.as_mut().unwrap().enemy_hp = stars::SUMMONER_TRIAL.hp / 5 + 1;
    let rewards = (
        h.state.career.xp_of(Job::Summoner),
        h.state.wallet,
        h.state.progression.wins,
    );
    let mp = h.state.magic.mana;
    assert_eq!(h.state.summoner_pact_blocker(Id(516)), None);
    assert!(send(&mut h, Command::UseBloodPact(Id(516))));
    assert_eq!(h.state.magic.mana, mp - Id(516).definition().mp);
    step(&mut h, 91);
    assert_eq!(h.state.stars.phase(), stars::Phase::Won);
    assert!(h.state.stars.won(Job::Summoner));
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (
            h.state.career.xp_of(Job::Summoner),
            h.state.wallet,
            h.state.progression.wins
        ),
        rewards
    );
    assert!(h.state.summoner.rage_recast() > 0);
    let arena = *world::for_job(Job::Summoner);
    assert!(h
        .exit_stars_with_withdrawal(arena.lobby, 0., false)
        .unwrap());
    assert!(h.state.stars.report(&mut h.state.career).unwrap());
    assert_eq!(
        crate::job_content::rules_for(h.state.career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(h.state.career.xp_of(Job::Summoner), rewards.0);
    let before = h.checkpoint();
    assert!(!h.state.stars.report(&mut h.state.career).unwrap());
    assert_eq!(h.checkpoint(), before);
}

#[test]
fn summoner_trial_paid_retry_has_new_independent_avatar_generation_without_player_pet_grants() {
    let mut h = maat_host();
    let own = summon(&mut h, Summon::FireSpirit);
    h.state.pets.player_mut().receive_damage(50);
    h.state.pets.player_mut().grant_tp(600);
    h.state.pets.player_mut().pay_clock(6, 1200);
    let pools = (
        h.state.pets.player().hp(),
        h.state.pets.player().mp(),
        h.state.pets.player().tp(),
    );
    let rewards = (
        h.state.career.xp_of(Job::Summoner),
        h.state.wallet,
        h.state.progression.wins,
    );
    assert!(h.admit_stars_trial().unwrap());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let npc = h.state.pets.hostile().generation();
    assert_eq!(h.state.maat.summoner_pet_generation(), Some(npc));
    let arena = *world::for_job(Job::Summoner);
    assert!(h.exit_stars_with_withdrawal(arena.lobby, 0., true).unwrap());
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (
            h.state.pets.player().hp(),
            h.state.pets.player().mp(),
            h.state.pets.player().tp()
        ),
        pools
    );
    assert_eq!(h.state.inventory.count(Item::SummonerTestimony), 0);
    let source = stars::SUMMONER_SOURCE_ROW;
    assert_eq!(
        stars::acquire(
            h.state.stars,
            source.ordinal,
            source.actor,
            source.kind,
            0,
            &mut h.state.inventory,
            Default::default()
        ),
        Some((Item::SummonerTestimony, true))
    );
    assert!(h.state.stars.invite(h.state.career, h.state.inventory));
    assert!(h
        .admit_stars_with_arrival(Some((arena.arrival, 0.)))
        .unwrap());
    assert_eq!(h.state.stars.attempts(), 2);
    assert_eq!(h.state.inventory.count(Item::SummonerTestimony), 0);
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (
            h.state.pets.player().hp(),
            h.state.pets.player().mp(),
            h.state.pets.player().tp()
        ),
        pools
    );
    assert!(h.state.pets.player().recast(6) > 0);
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    assert!(h.state.pets.hostile().generation() > npc);
    assert_eq!(
        h.state.maat.summoner_pet_generation(),
        Some(h.state.pets.hostile().generation())
    );
    h.state
        .maat
        .validate(Some(Job::Summoner), h.state.stars.attempts(), true, true)
        .unwrap();
    assert!(h
        .state
        .maat
        .validate(
            Some(Job::Summoner),
            h.state.stars.attempts() - 1,
            true,
            true
        )
        .is_err());
    assert_eq!(
        (
            h.state.career.xp_of(Job::Summoner),
            h.state.wallet,
            h.state.progression.wins
        ),
        rewards
    );
    let cp = h.checkpoint();
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.checkpoint(), cp);
}

#[test]
fn summoner_cancelled_terminal_sleep_retires_once_and_continue_cannot_replay_paid_defense() {
    let mut h = fixture();
    h.state.summoner_rewards.learn(Summon::Alexander);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AstralFlow)
    ));
    let paid_mp = h.state.magic.mana;
    assert!(send(&mut h, Command::SummonAvatar(Summon::Alexander)));
    step(&mut h, 61);
    let source = h.state.pets.player();
    assert!(source.placed());
    assert_eq!(source.pending().unwrap().action, Id(671).action());
    assert_eq!(h.state.summoner.payment().unwrap().paid_mp, paid_mp);
    let master_mp = h.state.magic.mana;
    let special = h.state.summoner.shared_special_recast();
    // The actual shared Sleep consumer cancels the already-started PET action.
    assert!(h
        .state
        .pets
        .player_mut()
        .apply_status(crate::pets::Status::Sleep, 300, 0));
    assert!(h.state.pets.player().pending().is_none());
    summoner_actions::reconcile(&mut h.state).unwrap();
    assert!(h.state.summoner.payment().is_none());
    assert!(!h.state.pets.player().present());
    assert_eq!(h.state.magic.mana, master_mp);
    assert_eq!(h.state.summoner.shared_special_recast(), special);
    assert_eq!(
        h.state
            .summoner_wards
            .effect(0, Effect::PerfectDefense)
            .remaining,
        0
    );
    let cancelled = h.checkpoint();
    let mut continued = fixture();
    continued.restore(cancelled.clone()).unwrap();
    assert_eq!(continued.checkpoint(), cancelled);
    step(&mut h, 360);
    step(&mut continued, 360);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert_eq!(
        h.state
            .summoner_wards
            .effect(0, Effect::PerfectDefense)
            .remaining,
        0
    );
    assert!(!h.state.pets.player().present());
}

#[test]
fn summoner_blocked_terminal_admission_never_errors_or_bypasses_its_paid_cancellation() {
    let mut h = fixture();
    h.state.summoner_rewards.learn(Summon::Alexander);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AstralFlow)
    ));
    assert!(send(&mut h, Command::SummonAvatar(Summon::Alexander)));
    // Drive the existing master receipt to its actual completion boundary, then
    // stage the same real admission while withholding only the placement pass.
    let windup = h.state.summoner.summon().unwrap().remaining;
    for _ in 0..windup {
        h.state.summoner.tick();
    }
    let paid = h.state.summoner.take_ready_summon().unwrap();
    let (scene, pop) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .admit(
            crate::pets::Admission::called(
                crate::pets::Owner::Player,
                Summon::Alexander.profile(),
                75,
                scene,
                pop
            )
            .unwrap()
        )
        .unwrap());
    avatar_actions::prepare_terminal(&mut h.state, paid).unwrap();
    let at = h.state.player.position + Vec3::X * 2.;
    assert!(h.state.pets.player_mut().place(scene, pop, at, 0.));
    assert!(h
        .state
        .pets
        .player_mut()
        .apply_status(crate::pets::Status::Stun, 60, 0));
    avatar_actions::after_movement(&mut h.state).unwrap();
    summoner_actions::reconcile(&mut h.state).unwrap();
    assert!(!h.state.pets.player().present());
    assert!(h.state.summoner.payment().is_none());
    assert_eq!(
        h.state
            .summoner_wards
            .effect(0, Effect::PerfectDefense)
            .remaining,
        0
    );
    assert_eq!(h.state.magic.mana, 0);
}

#[test]
fn summoner_maat_pacts_get_real_free_action_windows_after_melee_and_interruption_saves_immediately()
{
    let mut h = maat_host();
    h.state
        .summoner_wards
        .apply(0, Effect::PerfectDefense, 90, 10000);
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SUMMONER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    h.state.auto_attack = None;
    h.state.practice.as_mut().unwrap().player_swing = None;
    step(&mut h, 300);
    assert!(h.state.health.hp > 0);
    assert_eq!(h.state.maat.mp(), 800 - Id(597).definition().mp);
    assert_eq!(h.state.maat.summoner_paid_pact(), None);
    // Normal Garuda melee is now active between the two real60s Rage windows.
    // The next window must preempt another melee admission rather than starve.
    for _ in 0..4000 {
        step(&mut h, 1);
        if h.state.maat.mp() < 800 - Id(597).definition().mp
            && h.state.maat.summoner_paid_pact().is_some()
        {
            break;
        }
    }
    let source = h.state.pets.hostile();
    let (id, mp) = h
        .state
        .maat
        .summoner_paid_pact()
        .expect("second actual independently paid NPC pact");
    assert_eq!(id, Id(597));
    assert_eq!(mp, id.definition().mp);
    assert_eq!(h.state.maat.mp(), 800 - 2 * mp);
    assert_eq!(source.pending().unwrap().action, id.action());
    let wallet = h.state.maat.mp();
    let clock = h.state.maat.summoner_pact_recast(false);
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_status(crate::pets::Status::Sleep, 300, 0));
    assert!(h.state.pets.hostile().pending().is_none());
    summoner_actions::reconcile(&mut h.state).unwrap();
    assert!(h.state.maat.summoner_paid_pact().is_none());
    assert_eq!(h.state.maat.mp(), wallet);
    assert_eq!(h.state.maat.summoner_pact_recast(false), clock);
    let cancelled = h.checkpoint();
    let mut continued = maat_host();
    continued.restore(cancelled.clone()).unwrap();
    assert_eq!(continued.checkpoint(), cancelled);
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
}

#[test]
fn summoner_companion_wards_and_favor_phase_survive_arrival_unplacement_and_continue_without_aura_gifts(
) {
    let mut h = maat_host();
    let member = Member::SanDoriaHealer;
    summon(&mut h, Summon::Carbuncle);
    assert!(h.state.party_battle.actor(member).placed);
    assert!(send(&mut h, Command::UseBloodPact(Id(514))));
    step(&mut h, 91);
    assert_eq!(
        h.state
            .summoner_wards
            .effect(member as u8, Effect::Defense)
            .power,
        10
    );
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(Ability::AvatarsFavor)
    ));
    step(&mut h, 60);
    let before = h.state.summoner_wards.effect(member as u8, Effect::Defense);
    let phase = h.state.summoner_wards.pulse_phase(member as u8);
    assert!(phase > 0);
    // This is the ordinary party arrival operation used by local/cross-scene
    // transports. It removes poses and actions, not living earned Ward effects.
    h.state.party_battle.arrive();
    assert!(!h.state.party_battle.actor(member).placed);
    let cp = h.checkpoint();
    let mut continued = maat_host();
    continued.restore(cp.clone()).unwrap();
    assert_eq!(continued.checkpoint(), cp);
    let resources = (
        h.state.party_battle.actor(member).hp,
        h.state.party_battle.actor(member).mp,
    );
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert!(h.state.party_battle.actor(member).placed);
    let after = h.state.summoner_wards.effect(member as u8, Effect::Defense);
    assert_eq!((after.power, after.remaining), (10, before.remaining - 1));
    assert_eq!(h.state.summoner_wards.pulse_phase(member as u8), phase);
    assert_eq!(
        (
            h.state.party_battle.actor(member).hp,
            h.state.party_battle.actor(member).mp
        ),
        resources
    );
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    assert_eq!(h.state.summoner_wards.pulse_phase(member as u8), phase - 1);

    // Actual death and actual roster dismissal still remove the retained row.
    h.state.party_battle.hurt(member, u16::MAX);
    assert_eq!(h.state.party_battle.actor(member).hp, 0);
    summoner_actions::reconcile(&mut h.state).unwrap();
    assert_eq!(
        h.state
            .summoner_wards
            .effect(member as u8, Effect::Defense)
            .remaining,
        0,
        "same-frame KO may not carry Wards into a checkpoint/arrival"
    );
    step(&mut h, 1);
    assert_eq!(
        h.state
            .summoner_wards
            .effect(member as u8, Effect::Defense)
            .remaining,
        0
    );
    let mut inactive = maat_host();
    inactive.restore(cp.clone()).unwrap();
    assert!(inactive.state.career.dismiss_companion(member).unwrap());
    summoner_actions::reconcile(&mut inactive.state).unwrap();
    assert_eq!(
        inactive
            .state
            .summoner_wards
            .effect(member as u8, Effect::Defense)
            .remaining,
        0,
        "dismissal settles before the next frame"
    );
    step(&mut inactive, 1);
    assert_eq!(
        inactive
            .state
            .summoner_wards
            .effect(member as u8, Effect::Defense)
            .remaining,
        0
    );
    assert_eq!(inactive.state.summoner_wards.pulse_phase(member as u8), 0);
}
