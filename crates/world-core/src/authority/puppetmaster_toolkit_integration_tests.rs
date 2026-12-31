//! Independent parent checks of actual shared PTK consumers and legacy guards.
use super::*;
use crate::{
    jobs::Job,
    loadout::Slot,
    melee_skills::Skill,
    pets::{Owner, Recipient, Target},
    puppetmaster_toolkit as ptk, puppetmaster_toolkit_master as master,
    weapon_skills::Id,
};
fn ready(level: u8) -> Authority {
    let mut h = puppetmaster_actions::fixture(level);
    h.state.puppetmaster_effects.adopt();
    h.state.puppetmaster_triggers.adopt();
    h.state.puppetmaster_feedback.adopt();
    h.state.puppetmaster_circuits.adopt();
    h.state.puppetmaster_damage.adopt();
    h
}
#[test]
fn puppetmaster_toolkit_actual_unarmed_pair_cadence_and_tp_use_earned_pup_trait_without_changing_legacy(
) {
    for (level, reduction) in [
        (1, 0),
        (10, 0),
        (15, 0),
        (20, 0),
        (24, 0),
        (25, 80),
        (30, 80),
        (40, 80),
        (49, 80),
        (50, 100),
        (60, 100),
        (70, 100),
        (74, 100),
        (75, 120),
    ] {
        let mut h = ready(level);
        if h.state.inventory.weapon.is_some() {
            assert!(h.state.inventory.equip(None, h.state.career));
        }
        let old_cycle = crate::weapon_timing::cycle(h.state.career, h.state.inventory);
        let old_hands = crate::campaign_timing::hands(h.state.career, h.state.inventory);
        assert_eq!(h.state.weapon_hands(), old_hands);
        assert!(h.state.puppetmaster_toolkit.adopt());
        assert_eq!(h.state.weapon_hands(), 2);
        let actual =
            crate::weapon_timing::cycle_with_puppetmaster(h.state.career, h.state.inventory, true);
        assert_eq!(actual, 480 - reduction, "level{level}");
        assert_eq!(h.state.strike_delay(), (480 - reduction) / 2);
        assert_eq!(
            crate::weapon_timing::cycle(h.state.career, h.state.inventory),
            old_cycle
        );
        assert_eq!(
            master::martial_arts_reduction(true, h.state.career),
            reduction
        );
    }
}
#[test]
fn puppetmaster_toolkit_evasion_trait_reaches_actual_physical_and_ranged_receivers_once() {
    for (level, bonus) in [
        (1, 0),
        (19, 0),
        (20, 10),
        (39, 10),
        (40, 22),
        (59, 22),
        (60, 35),
        (75, 35),
    ] {
        let mut h = ready(level);
        let before = crate::physical::player(&h.state);
        let ranged = h.state.player_evasion();
        h.state.puppetmaster_toolkit.adopt();
        let after = crate::physical::player(&h.state);
        // The trait counts from the level on, whatever else has started.
        assert_eq!(h.state.gear(crate::gear_mods::Mod::Evasion), bonus);
        assert_eq!(after.evasion, before.evasion);
        assert_eq!(h.state.player_evasion(), ranged);
        assert_eq!(after.attack, before.attack);
        assert_eq!(after.stats, before.stats);
    }
}
#[test]
fn puppetmaster_toolkit_slow_resistance_draws_only_for_actual_qualified_player_and_survives_codec()
{
    let mut h = ready(75);
    h.state.puppetmaster_toolkit.adopt();
    let start = h.state.puppetmaster_toolkit;
    assert!(!h
        .state
        .puppetmaster_resists_slow(Target::Friendly(Recipient::Companion(
            crate::party::Member::ALL[0]
        ))));
    assert!(!h.state.puppetmaster_resists_slow(Target::Enemy(7)));
    assert_eq!(start, h.state.puppetmaster_toolkit);
    let mut resisted = 0;
    for _ in 0..100 {
        resisted += u8::from(
            h.state
                .puppetmaster_resists_slow(Target::Friendly(Recipient::Player)),
        );
    }
    assert!(resisted > 0 && resisted < 100);
    let saved = ptk::Field::decode(&h.state.puppetmaster_toolkit.encode()).unwrap();
    let mut copy = saved;
    assert_eq!(
        copy.roll_resist(30),
        h.state.puppetmaster_toolkit.roll_resist(30)
    );
    h.state.health.hp = 0;
    let before = h.state.puppetmaster_toolkit;
    assert!(!h
        .state
        .puppetmaster_resists_slow(Target::Friendly(Recipient::Player)));
    assert_eq!(h.state.puppetmaster_toolkit, before);
}
#[test]
fn puppetmaster_toolkit_new_master_ids_preserve_wsk_identity_and_remain_earned_and_separately_locked(
) {
    let mut h = ready(75);
    assert_eq!(crate::weapon_skills::Id::ALL.len(), 8);
    for id in master::NATIVE_IDS {
        assert_eq!(Id::from_id(id.id()).unwrap(), id);
        assert!(!Id::ALL.contains(&id));
        assert!(h.state.weapon_skill_blocker(id).is_some());
        assert_eq!(id.family(), Skill::HandToHand);
    }
    let fists = crate::inventory::Item::TerminalCesti;
    assert!(h.state.inventory.add(fists, 1));
    assert!(h
        .state
        .inventory
        .equip_slot(Slot::Main, Some(fists), h.state.career));
    h.state.puppetmaster_toolkit.adopt();
    assert_eq!(
        master::ws_eligibility(
            true,
            Id::PupStringingPummel,
            h.state.career,
            h.state.inventory,
            h.state.tactical.skills,
            false, // PTK alone has no independent Stringing receipt.
            false,
        ),
        Some("Earn the independent Stringing Pummel quest first")
    );
    assert!(crate::job_access::capabilities(Job::Puppetmaster).complete());
}
#[test]
fn puppetmaster_toolkit_pet_poison_and_dia_are_independent_native_slots_and_poisona_preserves_dia()
{
    use crate::{
        pets::{Admission, State as Pet, Status},
        spellbook::Spell,
    };
    let mut p = Pet::default();
    let a = Admission::called(
        Owner::Player,
        crate::puppetmaster::profile(
            crate::puppetmaster::Head::Harlequin,
            crate::puppetmaster::Frame::Harlequin,
        ),
        50,
        42,
        43,
    )
    .unwrap();
    assert!(p.admit(a).unwrap());
    assert!(p.place(42, 43, Vec3::ZERO, 0.));
    assert!(p.apply_status(Status::Poison, 1800, 5));
    assert!(p.apply_dot(Spell::DiaII, 1));
    let saved = Pet::decode(&p.encode()).unwrap();
    assert_eq!(saved, p);
    let dia = p.dot_remaining();
    assert!(p.clear_poison());
    assert_eq!(p.remaining(Status::Poison), 0);
    assert_eq!(p.dot_spell(), Some(Spell::DiaII));
    assert_eq!(p.dot_remaining(), dia);
    assert!(!p.clear_poison());
    for _ in 0..180 {
        assert_eq!(p.tick().poison, 0);
    }
    assert!(p.hp() < saved.hp(), "Real Dia still pulses after Poisona");
}
