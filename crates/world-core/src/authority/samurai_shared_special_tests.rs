//! Shared two-hour admission across actual paid job changes and legacy clocks.
use super::samurai_weapon_skill_tests::{fixture, send, step};
use super::*;
use crate::{
    jobs::{ChangeContext, Job},
    loadout::Slot,
    samurai::Ability,
};

/// Stage a genuine Career change at its permitted station context, then apply
/// the same equipment/eligibility/resource clamps before a real host restore.
/// Paid recasts remain untouched; neither HP/MP nor TP is refilled.
fn change_job(h: &mut Authority, job: Job) {
    // Continue already suspends autoattack; Disengage is a real intent only
    // when its normal blocker allows it. Finish the staged encounter through
    // Round's ordinary stopped lifecycle before adopting another job.
    if h.state.disengage_blocker().is_none() {
        assert!(send(h, Command::Disengage));
    }
    let mut cp = h.checkpoint();
    if let Some(round) = cp.practice.as_mut().filter(|r| r.active()) {
        round.finish(crate::practice::Outcome::Stopped);
    }
    // Publish the genuine stopped outcome into its population recovery before
    // discarding the old job's round. Existing positive recovery is retained.
    {
        let cp = cp.data_mut();
        cp.area_combat.resolve(cp.practice);
    }
    for slot in [Slot::Main, Slot::Sub, Slot::Range, Slot::Ammo] {
        if cp.inventory.equipped(slot).is_some() {
            {
                let cp = cp.data_mut();
                assert!(cp.inventory.equip_slot(slot, None, cp.career));
            }
        }
    }
    let rules = crate::job_content::rules_for(cp.career).unwrap();
    assert!(cp
        .career
        .change_main(
            job,
            ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    cp.practice = None;
    cp.battle_group = Default::default();
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(
            h.state.area.as_ref().unwrap(),
            &cp.area_combat,
            None,
        );
    }
    cp.battle_magic = Default::default();
    cp.enmity = Default::default();
    cp.weapon_skill_effects = Default::default();
    cp.skillchains = Default::default();
    cp.tactical.clear();
    {
        let cp = cp.data_mut();
        cp.party_battle.reconcile_level(cp.career);
    }
    cp.party_battle.arrive();
    let caps = crate::resources::caps(cp.career);
    {
        let cp = cp.data_mut();
        cp.health.hp = cp.health.hp.min(caps.hp);
    }
    {
        let cp = cp.data_mut();
        cp.magic.mana = cp.magic.mana.min(caps.mp);
    }
    {
        let cp = cp.data_mut();
        cp.samurai
            .reconcile(cp.career, cp.health.hp > 0, cp.samurai_rewards.merits());
    }
    {
        let cp = cp.data_mut();
        cp.ranger
            .reconcile(cp.career, cp.health.hp > 0, cp.ranger_rewards.merits());
    }
    {
        let cp = cp.data_mut();
        cp.dark_knight
            .reconcile(cp.career, cp.health.hp > 0, cp.dark_knight_rewards.merits());
    }
    {
        let cp = cp.data_mut();
        cp.paladin
            .reconcile(cp.career, cp.health.hp > 0, cp.paladin_rewards.merits());
    }
    {
        let cp = cp.data_mut();
        cp.special
            .reconcile(cp.career, cp.health.hp > 0, cp.party_battle);
    }
    crate::melee_skills::project_studies(&mut cp);
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state.career.main(), Some(job));
}
fn refuses_blood_weapon(h: &mut Authority, paid_clock: u32) {
    assert_eq!(
        h.state
            .dark_knight
            .recast(crate::dark_knight::Ability::BloodWeapon),
        0
    );
    assert_eq!(h.state.shared_special_recast(), paid_clock);
    assert_eq!(
        h.state
            .dark_knight_ability_blocker(crate::dark_knight::Ability::BloodWeapon),
        Some("Shared special ability cooldown")
    );
    let before = h.checkpoint();
    assert!(!send(
        h,
        Command::UseDarkKnightAbility(crate::dark_knight::Ability::BloodWeapon)
    ));
    assert_eq!(
        h.checkpoint(),
        before,
        "refused second SP must publish no payment or resource mutation"
    );
}
fn refuses_meikyo(h: &mut Authority, paid_clock: u32) {
    assert_eq!(h.state.samurai.recast(Ability::MeikyoShisui), 0);
    assert_eq!(h.state.shared_special_recast(), paid_clock);
    assert_eq!(
        h.state.samurai_ability_blocker(Ability::MeikyoShisui),
        Some("Shared special ability cooldown")
    );
    let before = h.checkpoint();
    assert!(!send(h, Command::UseSamuraiAbility(Ability::MeikyoShisui)));
    assert_eq!(h.checkpoint(), before);
}
#[test]
fn samurai_paid_meikyo_blocks_blood_weapon_after_a_valid_change_to_dark_knight() {
    let mut h = fixture();
    assert!(send(
        &mut h,
        Command::UseSamuraiAbility(Ability::MeikyoShisui)
    ));
    assert_eq!(h.state.tactical.amount(), 3000);
    let clock = h.state.samurai.recast(Ability::MeikyoShisui);
    assert!(clock > 0);
    change_job(&mut h, Job::DarkKnight);
    assert!(!h.state.samurai.active(Ability::MeikyoShisui));
    assert_eq!(
        h.state.tactical.amount(),
        0,
        "ordinary job change does not retain the granted combat TP"
    );
    refuses_blood_weapon(&mut h, clock);
    let paid = h.checkpoint();
    let mut continued = fixture();
    continued.restore(paid.clone()).unwrap();
    refuses_blood_weapon(&mut continued, clock);
}
#[test]
fn ranger_actual_paid_eagle_eye_blocks_blood_weapon_after_cancel_and_job_change() {
    let mut h = super::ranger_combat_tests::fixture(3);
    assert!(send(
        &mut h,
        Command::UseRangerAbility(crate::ranger::Ability::EagleEyeShot)
    ));
    assert_eq!(
        h.state.inventory.count(crate::inventory::Item::StoneArrow),
        2
    );
    assert!(send(&mut h, Command::CancelRanged));
    for _ in 0..600 {
        if !h.state.projectile.busy() {
            break;
        }
        step(&mut h, 1);
    }
    assert!(!h.state.projectile.busy());
    let clock = h.state.ranger.recast(crate::ranger::Ability::EagleEyeShot);
    assert!(clock > 0);
    change_job(&mut h, Job::DarkKnight);
    assert_eq!(
        h.state.inventory.count(crate::inventory::Item::StoneArrow),
        2,
        "cancel and job change cannot refund a real paid arrow"
    );
    refuses_blood_weapon(&mut h, clock);
}
#[test]
fn samurai_meikyo_refuses_a_real_retained_dark_knight_blood_weapon_payment() {
    let mut h = fixture();
    change_job(&mut h, Job::DarkKnight);
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(crate::dark_knight::Ability::BloodWeapon)
    ));
    let clock = h
        .state
        .dark_knight
        .recast(crate::dark_knight::Ability::BloodWeapon);
    assert!(clock > 0);
    change_job(&mut h, Job::Samurai);
    assert!(!h
        .state
        .dark_knight
        .active(crate::dark_knight::Ability::BloodWeapon));
    refuses_meikyo(&mut h, clock);
}
#[test]
fn samurai_meikyo_refuses_an_actual_original_actor_special_payment() {
    let mut h = fixture();
    change_job(&mut h, Job::Warrior);
    assert!(send(
        &mut h,
        Command::UseSpecial(crate::special_abilities::Ability::MightyStrikes)
    ));
    let clock = h.state.special.actor(0).recast();
    assert!(clock > 0);
    change_job(&mut h, Job::Samurai);
    assert!(h.state.special.actor(0).active().is_none());
    refuses_meikyo(&mut h, clock);
}
#[test]
fn samurai_meikyo_reads_genuine_legacy_career_benediction_and_manafont_clocks() {
    for job in [Job::WhiteMage, Job::BlackMage] {
        let mut h = fixture();
        change_job(&mut h, job);
        // A pre-adoption legacy character has no original-six actor record;
        // an adopted record must mirror the Career clock and is not this case.
        h.state.special = Default::default();
        // Exercise the public legacy Career admission itself: this isolates its
        // paid clock from the later original-six special actor record.
        let clock = if job == Job::WhiteMage {
            assert!(h.state.career.begin_benediction());
            h.state.career.benediction_cooldown()
        } else {
            assert!(h.state.career.begin_manafont());
            h.state.career.manafont_cooldown()
        };
        assert!(clock > 0);
        assert_eq!(
            h.state.special.actor(0).recast(),
            0,
            "test must specifically require the legacy Career clock"
        );
        change_job(&mut h, Job::Samurai);
        refuses_meikyo(&mut h, clock);
    }
}
