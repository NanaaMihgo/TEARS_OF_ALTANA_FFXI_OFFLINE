//! Actual earned Samurai Great Katana progression uses ordinary paid WS intents.
use super::*;
use crate::{
    battle::{Kind, Source},
    inventory::Item,
    jobs::{Career, Job},
    melee_skills::Skill,
    practice::{Opponent, Round},
    weapon_skills::Id,
};
const TARGET: u32 = physical_authority_tests::ENEMY;
pub(super) fn send(h: &mut Authority, command: Command) -> bool {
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
pub(super) fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn configured(
    collision: CollisionWorld,
    area: std::sync::Arc<crate::area::Definition>,
) -> Authority {
    Authority::new_area(
        collision,
        area.spawn().unwrap().xz(),
        area.binding().scene,
        area.clone(),
    )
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
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap()
}
pub(super) fn fixture() -> Authority {
    // Reuse the adopted actual-ID ranged fixture, then complete the same
    // admission/report proof as DRK before exercising level75 and Continue.
    let mut source = physical_authority_tests::ranged_fixture(Job::Samurai, 50, None, None, 0);
    assert!(send(&mut source, Command::Engage));
    assert!(send(&mut source, Command::Disengage));
    let mut cp = source.checkpoint();
    let area = source.state.area.as_ref().unwrap().clone();
    // Content builders apply to the fresh host, never to an already-created
    // character or a fixture that has issued equipment/simulation commands.
    let spawn = area.spawn().unwrap();
    let (x, z) = (spawn.x, spawn.z);
    // Reconstruct the same analytical floor as physical_authority_tests.
    let collision = CollisionWorld::new([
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
    ]);
    let mut h = configured(collision, area.clone());
    let mut c =
        Career::start_campaign_encounters(Job::Samurai, crate::campaign::Campaign::SanDoria)
            .unwrap();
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
    cp.career = c;
    cp.limit_break = crate::limit_break::completed_fixture_progress();
    cp.royal_mission.adopt(true, true).unwrap();
    cp.stars = Default::default();
    cp.stars.adopt(c, true, true).unwrap();
    assert!(cp.stars.accept(c, true).unwrap());
    assert!(cp.inventory.add(Item::SamuraiTestimony, 1));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(c, cp.inventory));
    }
    {
        let cp = cp.data_mut();
        assert!(cp.stars.admit(&mut cp.career, 139, &mut cp.inventory));
    }
    assert!(cp.stars.engage());
    assert!(cp
        .stars
        .damage_resolved(true, crate::limit_break::stars::SAMURAI_TRIAL.hp / 5));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.leave(&mut cp.career).unwrap());
    }
    {
        let cp = cp.data_mut();
        assert!(cp.stars.report(&mut cp.career).unwrap());
    }
    let target = crate::campaign::progression()
        .unwrap()
        .threshold(75)
        .unwrap();
    {
        let cp = cp.data_mut();
        cp.career
            .award(
                target - cp.career.xp_of(Job::Samurai),
                crate::job_content::rules_for(cp.career).unwrap(),
            )
            .unwrap();
    }
    cp.real_magic = Default::default();
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true).unwrap();
    }
    cp.career
        .recruit_companion(crate::party::Member::SanDoriaHealer)
        .unwrap();
    {
        let cp = cp.data_mut();
        cp.party_battle = crate::party_battle::State::adopt(cp.career).unwrap();
    }
    cp.party_battle.adopt_tiered_magic().unwrap();
    {
        let cp = cp.data_mut();
        cp.party_battle = cp.party_battle.without_poses();
    }
    cp.party_battle.set_order(crate::party_battle::Order::Hold);
    {
        let cp = cp.data_mut();
        cp.tactical = crate::tactical::Tactical::start(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4]).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_extension(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_defense(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_ranged(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.abilities.adopt(cp.career, true).unwrap();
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
    {
        let cp = cp.data_mut();
        cp.party_abilities
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.abilities,
                true,
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.weapon_skills
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.skills,
                true,
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.special.adopt(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_blades(cp.career, true).unwrap();
    }
    assert!(cp.inventory.add(Item::InitiateGreatKatana, 1));
    {
        let cp = cp.data_mut();
        assert!(cp.inventory.equip_slot(
            crate::loadout::Slot::Main,
            Some(Item::InitiateGreatKatana),
            cp.career
        ));
    }
    {
        let cp = cp.data_mut();
        cp.health.hp = crate::resources::caps(cp.career).hp;
    }
    cp.magic.mana = 0;
    {
        let cp = cp.data_mut();
        cp.wallet = cp.wallet.prepare();
    }
    {
        let cp = cp.data_mut();
        cp.practice =
            Some(Round::for_career(Opponent::Area(TARGET), cp.health.hp, cp.career).unwrap());
    }
    cp.position = Vec3::new(0., 0., -1.5);
    // The reconstructed living round must have the matching engaged motion
    // phase; retain the real source actor, population, geometry and policies.
    {
        let cp = cp.data_mut();
        cp.area_motion =
            crate::area_motion::Motion::from_population(&area, &cp.area_combat, cp.practice);
    }
    crate::melee_skills::project_studies(&mut cp);
    h.restore(cp.clone()).unwrap();
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::Disengage));
    assert!(h
        .state
        .battle_group
        .controls
        .apply(TARGET, crate::spellbook::Spell::Sleep, 1));
    h
}
/// Melee WS requires a live, selected encounter. Observe genuine retreat
/// recovery before re-engaging; Continue suspends autoattack without canceling
/// the valid round or erasing its paid swing/recovery clocks.
pub(super) fn ready(h: &mut Authority) {
    for _ in 0..600 {
        if h.state.area_combat.available(TARGET) {
            break;
        }
        step(h, 1);
    }
    assert!(h.state.area_combat.available(TARGET));
    if h.state.selected_target != Some(TARGET) {
        assert!(send(h, Command::SelectTarget(Some(TARGET))));
    }
    if !h
        .state
        .practice
        .is_some_and(|r| r.active() && r.opponent.npc_id() == TARGET)
    {
        assert!(send(h, Command::Engage));
    }
    let live = h.checkpoint();
    assert!(live.practice.is_some_and(|r| r.active()));
    h.restore(live.clone()).unwrap();
    if h.state.selected_target != Some(TARGET) {
        assert!(send(h, Command::SelectTarget(Some(TARGET))));
    }
    for _ in 0..600 {
        if h.state
            .practice
            .is_some_and(|r| r.active() && r.player_swing.is_none() && r.cooldown == 0)
        {
            return;
        }
        step(h, 1);
    }
    panic!("actual melee swing/recovery did not finish");
}
pub(super) fn train(h: &mut Authority, threshold: u16) {
    for _ in 0..32768 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::GreatKatana)
            >= threshold
        {
            return;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Skill::GreatKatana, 75);
    }
    panic!("actual saved skill training did not reach the earned threshold");
}
fn station(cp: Checkpoint) -> Authority {
    use crate::area::{Binding, Definition};
    let spawn = Vec3::from(crate::campaign::INITIAL_HOME);
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: crate::campaign::SOUTHERN_SAN_DORIA,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    let x = spawn.x;
    let z = spawn.z;
    let collision = CollisionWorld::new([
        [
            [x - 30., 0., z - 30.],
            [x + 30., 0., z + 30.],
            [x + 30., 0., z - 30.],
        ],
        [
            [x - 30., 0., z - 30.],
            [x - 30., 0., z + 30.],
            [x + 30., 0., z + 30.],
        ],
    ]);
    let mut h = configured(collision, area.clone());
    let mut cp = cp.clone();
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    cp.position = spawn;
    cp.practice = None;
    cp.battle_group = Default::default();
    cp.enmity = Default::default();
    cp.battle_magic = Default::default();
    cp.skillchains = Default::default();
    cp.party_battle.arrive();
    h.restore(cp.clone()).unwrap();
    h
}
pub(super) fn successful_ws(h: &mut Authority, id: Id) {
    ready(h);
    let mut base = h.checkpoint();
    base.tactical.clear();
    base.tactical.weapon_skill_return(2400);
    for _ in 0..2048 {
        h.restore(base.clone()).unwrap();
        if h.state.selected_target != Some(TARGET) {
            assert!(send(h, Command::SelectTarget(Some(TARGET))));
        }
        h.state.battle = Default::default();
        assert!(send(h, Command::UseWeaponSkill(id)));
        assert!(
            h.state.tactical.amount() < 1000,
            "only normal landed-hit TP returns after upfront spending"
        );
        if h.state.battle.entries().iter().any(|e| {
            matches!(e.kind,
            Kind::Hit{source:Source::WeaponSkill(s),outgoing:true,amount,..} if s==id && amount>0)
        }) {
            return;
        }
        base.tactical.skills.roll(100);
    }
    panic!("saved final defense/RNG stream never produced a real landed WS");
}
#[test]
fn bard_tempo_actual_samurai_ws_pays_tp_after_ordinary_recovery_and_keeps_fixed60() {
    use crate::bard_tempo::Channel;
    let source = fixture();
    let area = source.state.area.as_ref().unwrap().clone();
    let spawn = area.spawn().unwrap();
    let (x, z) = (spawn.x, spawn.z);
    let collision = CollisionWorld::new([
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
    ]);
    // Configure trusted capabilities on a fresh authority, before restoring the
    // existing typed Samurai fixture. Ordinary Bard job admission stays gated.
    let mut h = configured(collision, area)
        .with_bard_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap();
    h.restore(source.checkpoint()).unwrap();
    bard_tempo_master_tests::prior_march(&mut h);
    ready(&mut h);
    let id = Id::GreatKatanaVeteran;
    train(&mut h, id.required_skill());
    // This is an explicit finite prior TP supply. The actual ordinary hit and
    // subsequent WS payment/return below still run through their real consumers.
    h.state.tactical.clear();
    h.state.tactical.weapon_skill_return(2400);
    assert!(send(&mut h, Command::Attack));
    let retained = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
    assert!(retained.march > 0);
    let tp = h.state.tactical.amount();
    assert_eq!(h.state.weapon_skill_blocker(id), Some("Strike recovery"));
    assert!(!send(&mut h, Command::UseWeaponSkill(id)));
    assert_eq!(h.state.tactical.amount(), tp);
    assert_eq!(
        h.state.bard_tempo.receipt(Channel::PlayerMelee),
        Some(retained)
    );
    for _ in 0..1000 {
        if h.state
            .practice
            .is_some_and(|r| r.active() && r.player_swing.is_none() && r.cooldown == 0)
        {
            break;
        }
        step(&mut h, 1);
    }
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.active() && r.player_swing.is_none() && r.cooldown == 0));
    assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
    assert!(h.state.bard_modifiers(crate::pets::Recipient::Player).haste > 0);
    let tp = h.state.tactical.amount();
    let payment = h.state.samurai.weapon_skill_payment(tp).unwrap();
    assert_eq!(h.state.weapon_skill_blocker(id), None);
    assert!(send(&mut h, Command::UseWeaponSkill(id)));
    assert!(h.state.tactical.amount() < 1000);
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        Kind::SamuraiWeaponSkill { id: actual, cost, effective_tp }
            if actual == id && cost == payment.cost && effective_tp == payment.effective_tp)));
    let paid = h.state.practice.unwrap();
    assert!(
        paid.active(),
        "actual native target must survive to observe paid WS recovery"
    );
    assert_eq!((paid.cycle_ticks, paid.cooldown, paid.hands()), (60, 60, 1));
    h.preflight_restore(h.checkpoint()).unwrap();
    assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
    step(&mut h, 59);
    assert_eq!(h.state.practice.unwrap().cooldown, 1);
    assert_eq!(h.state.effective_melee_remaining(), 1);
    assert!(h.state.bard_tempo.receipt(Channel::PlayerMelee).is_none());
    step(&mut h, 1);
    assert_eq!(h.state.practice.unwrap().cooldown, 0);
    assert!(h.state.bard_modifiers(crate::pets::Recipient::Player).haste > 0);
    assert!(crate::job_access::enabled(Job::Bard));
}
#[test]
fn samurai_higher_ws_use_actual_own_skill_thresholds_and_pay_tp_without_learning_grants() {
    for id in [Id::GreatKatanaVeteran, Id::GreatKatanaMaster] {
        let mut h = fixture();
        ready(&mut h);
        train(&mut h, id.required_skill() - 1);
        assert_eq!(
            h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::GreatKatana),
            id.required_skill() - 1
        );
        h.state.tactical.weapon_skill_return(2400);
        assert_eq!(
            h.state.weapon_skill_blocker(id),
            Some("Earn the required combat skill")
        );
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::UseWeaponSkill(id)));
        assert_eq!(h.checkpoint(), before);
        train(&mut h, id.required_skill());
        let raw = h.state.tactical.skills.raw(Skill::GreatKatana);
        successful_ws(&mut h, id);
        assert_eq!(
            h.state.tactical.skills.raw(Skill::GreatKatana),
            raw,
            "WS cannot train its own threshold"
        );
        assert!(!h.state.samurai_rewards.quested_weapon_skill());
    }
}
#[test]
fn samurai_quested_ws_pays_exact_checked_station_fee_once_and_uses_saved_unlock() {
    let mut field = fixture();
    train(&mut field, 250);
    assert!(field
        .state
        .wallet
        .credit(crate::samurai_weapon_skills::QUEST_FEE));
    let before = field.checkpoint();
    assert!(!send(
        &mut field,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(
        field.checkpoint(),
        before,
        "field cannot substitute for the station"
    );
    field.state.tactical.weapon_skill_return(2400);
    let locked = field.checkpoint();
    assert!(!send(
        &mut field,
        Command::UseWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(field.checkpoint(), locked);
    let mut home = station(field.checkpoint());
    let gil = home.state.wallet.gil();
    assert!(send(
        &mut home,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(
        home.state.wallet.gil(),
        gil - crate::samurai_weapon_skills::QUEST_FEE
    );
    assert!(home.state.samurai_rewards.quested_weapon_skill());
    let paid = home.checkpoint();
    assert!(!send(
        &mut home,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(home.checkpoint(), paid);
    let mut resumed = station(paid.clone());
    assert_eq!(
        resumed.checkpoint(),
        paid,
        "Continue preserves actual paid receipt and gil"
    );
    assert!(!send(
        &mut resumed,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    let mut back = fixture();
    let mut cp = back.checkpoint();
    cp.samurai_rewards = paid.samurai_rewards;
    cp.wallet = paid.wallet;
    cp.tactical = paid.tactical;
    crate::melee_skills::project_studies(&mut cp);
    back.restore(cp.clone()).unwrap();
    successful_ws(&mut back, Id::GreatKatanaQuested);
    assert!(back.state.samurai_rewards.quested_weapon_skill());
}
#[test]
fn samurai_quested_station_requires_the_fee_atomically_even_after_native_skill_is_earned() {
    let mut field = fixture();
    train(&mut field, 250);
    let mut home = station(field.checkpoint());
    let gil = home.state.wallet.gil();
    if gil > 0 {
        assert!(home.state.wallet.debit(gil));
    }
    assert!(home
        .state
        .wallet
        .credit(crate::samurai_weapon_skills::QUEST_FEE - 1));
    let before = home.checkpoint();
    assert!(!send(
        &mut home,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(home.checkpoint(), before);
    assert!(!home.state.samurai_rewards.quested_weapon_skill());
    assert!(home.state.wallet.credit(1));
    assert!(send(
        &mut home,
        Command::LearnWeaponSkill(Id::GreatKatanaQuested)
    ));
    assert_eq!(home.state.wallet.gil(), 0);
}
