//! Ordinary paid Ranger commands and actual projectile/defense/RNG boundaries.
use super::*;
use crate::{
    battle::{Kind, Source},
    inventory::Item,
    jobs::{Career, Job},
    melee_skills::Skill,
    practice::{Opponent, Round},
    ranger::{Ability, Channel},
    ranger_rewards::Merit,
    weapon_skills::Id,
};
const TARGET: u32 = physical_authority_tests::ENEMY;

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
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}

pub(super) fn fixture(arrows: u16) -> Authority {
    // Reuse the adopted actual-ID ranged fixture, then complete the same
    // admission/report proof as DRK before exercising level75 and Continue.
    let mut source =
        physical_authority_tests::ranged_fixture(Job::Ranger, 50, Some(17152), Some(17330), arrows);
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
    let mut h = Authority::new_area(collision, spawn.xz(), area.binding().scene, area.clone())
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
        .unwrap();
    let mut c = Career::start_campaign_encounters(Job::Ranger, crate::campaign::Campaign::SanDoria)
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
    assert!(cp.inventory.add(Item::RangerTestimony, 1));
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
        .damage_resolved(true, crate::limit_break::stars::RANGER_TRIAL.hp / 5));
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
                target - cp.career.xp_of(Job::Ranger),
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
        cp.health.hp = crate::resources::caps(cp.career).hp;
    }
    cp.magic.mana = 0;
    {
        let cp = cp.data_mut();
        cp.practice =
            Some(Round::for_career(Opponent::Area(TARGET), cp.health.hp, cp.career).unwrap());
    }
    cp.position = Vec3::new(0., 0., -8.);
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
fn allocate(h: &mut Authority, row: Merit, ranks: u8) {
    h.state
        .merits
        .earn(u32::from(ranks) * crate::merits::POINTS_PER_EXCESS);
    for _ in 0..ranks {
        assert!(h
            .state
            .ranger_rewards
            .spend(h.state.career, &mut h.state.merits, row)
            .unwrap());
    }
}
fn equip_shot(h: &Authority) -> crate::ranged_gear::Shot {
    crate::ranged_gear::shot(
        h.state.inventory.loadout.get(crate::loadout::Slot::Range),
        h.state.inventory.loadout.get(crate::loadout::Slot::Ammo),
        h.state.career,
    )
    .unwrap()
}
fn finish_aim(h: &mut Authority) {
    for _ in 0..600 {
        if !h.state.projectile.aiming() {
            return;
        }
        step(h, 1);
    }
    panic!("bounded native projectile aim did not resolve");
}
fn finish_recovery(h: &mut Authority) {
    for _ in 0..600 {
        if !h.state.projectile.busy() {
            return;
        }
        step(h, 1);
    }
    panic!("bounded native projectile recovery did not finish");
}
fn impacts(h: &Authority, channel: Channel) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|event| match event.kind {
            Kind::Hit {
                outgoing: true,
                source: Source::Ranged,
                amount,
                ..
            } if channel.ws == 0 => Some(amount),
            Kind::Hit {
                outgoing: true,
                source: Source::WeaponSkill(id),
                amount,
                ..
            } if id.id() == channel.ws => Some(amount),
            _ => None,
        })
        .collect()
}
fn fill_bag(h: &mut Authority) -> Item {
    let mut removable = None;
    for spell in crate::spellbook::Spell::EXTENDED {
        let item = spell.definition().scroll.item();
        if h.state.inventory.count(item) == 0 && h.state.inventory.add(item, 1) {
            removable = Some(item);
        }
        if h.state.inventory.used() == h.state.inventory.capacity() {
            break;
        }
    }
    assert_eq!(h.state.inventory.used(), h.state.inventory.capacity());
    removable.expect("fixture supplies a removable carried scroll")
}
struct Released {
    channel: Channel,
    before: u16,
    admitted: u16,
    hits: Vec<u16>,
    seed: crate::melee_skills::State,
    tp_before: u16,
    tp_admitted: u16,
}
/// Search the saved stream using complete authority admission and actual final
/// hit/shield/critical/pDIF resolution. No hit result or defense is fabricated.
fn find_release(
    h: &mut Authority,
    command: Command,
    accepts: impl Fn(&Released, &State) -> bool,
) -> Released {
    let mut base = h.checkpoint();
    for _ in 0..2048 {
        h.restore(base.clone()).unwrap();
        h.state.battle = Default::default();
        let seed = h.state.tactical.skills;
        let before = h.state.inventory.count(Item::StoneArrow);
        let tp_before = h.state.tactical.amount();
        assert!(send(h, command));
        let channel = h
            .state
            .ranger
            .channel()
            .expect("native Ranger paid channel");
        let admitted = h.state.inventory.count(Item::StoneArrow);
        let tp_admitted = h.state.tactical.amount();
        finish_aim(h);
        let result = Released {
            channel,
            before,
            admitted,
            hits: impacts(h, channel),
            seed,
            tp_before,
            tp_admitted,
        };
        if accepts(&result, &h.state) {
            return result;
        }
        base.tactical.skills.roll(100);
    }
    panic!("bounded saved stream did not exhibit the requested final impact");
}

#[test]
fn ranger_eagle_eye_pays_ammo_and_shared_sp_once_across_reload_and_cancel() {
    let mut h = fixture(5);
    let before_tp = h.state.tactical.amount();
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::EagleEyeShot)
    ));
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 4);
    assert!(h.state.ranger.channel().unwrap().eagle());
    assert_eq!(
        h.state.ranger.recast(Ability::EagleEyeShot),
        crate::ranger::SPECIAL_RECAST
    );
    assert_eq!(
        h.state.shared_special_recast(),
        crate::ranger::SPECIAL_RECAST
    );
    assert_eq!(
        h.state.tactical.amount(),
        before_tp,
        "SP admission is not WS TP spending"
    );
    let paid = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UseRangerAbility(Ability::EagleEyeShot)
    ));
    assert_eq!(h.checkpoint(), paid);
    let mut restored = fixture(5);
    restored.restore(paid.clone()).unwrap();
    step(&mut h, 1);
    step(&mut restored, 1);
    assert_eq!(h.checkpoint(), restored.checkpoint());
    assert_eq!(h.state.ranger.scavenge_loot(), Some((Item::StoneArrow, 1)));
    let released_salvage = h.state.ranger.scavenge_loot();
    assert!(send(&mut h, Command::CancelRanged));
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 4);
    assert!(h.state.ranger.channel().is_none());
    assert!(h.state.shared_special_recast() > 0);
    assert_eq!(
        h.state.ranger.scavenge_loot(),
        released_salvage,
        "canceling recovery preserves the genuinely released arrow ledger"
    );
    // EES releases after one tick. Cancel before advancing to distinguish an
    // unreleased paid reservation from the completed release/reload above.
    let mut canceled = fixture(5);
    assert!(send(
        &mut canceled,
        Command::UseRangerAbility(Ability::EagleEyeShot)
    ));
    assert_eq!(canceled.state.projectile.remaining(), 1);
    assert_eq!(canceled.state.ranger.scavenge_loot(), None);
    assert!(send(&mut canceled, Command::CancelRanged));
    assert_eq!(canceled.state.inventory.count(Item::StoneArrow), 4);
    assert!(canceled.state.ranger.channel().is_none());
    assert_eq!(
        canceled.state.shared_special_recast(),
        crate::ranger::SPECIAL_RECAST
    );
    assert_eq!(
        canceled.state.ranger.scavenge_loot(),
        None,
        "unreleased reservation is not field salvage"
    );
}

#[test]
fn ranger_barrage_pays_every_reservation_but_stops_damage_and_salvage_at_first_miss() {
    let mut h = fixture(20);
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Barrage)));
    let result = find_release(&mut h, Command::FireRanged, |r, s| {
        r.hits.len() > 1
            && r.hits.len() < usize::from(r.channel.shots)
            && r.hits.last() == Some(&0)
            && r.hits[..r.hits.len() - 1].iter().all(|n| *n > 0)
            && s.practice.is_some_and(|round| round.active())
            // Recycle kept no arrow of this volley.
            && r.channel.paid_mask.count_ones() == 6
    });
    assert_eq!(result.channel.shots, 6);
    assert_eq!(result.channel.paid_mask.count_ones(), 6);
    assert_eq!(result.before - result.admitted, 6);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), result.before - 6);
    assert_eq!(
        h.state.ranger.scavenge_loot(),
        Some((Item::StoneArrow, result.hits.len() as u16))
    );
    assert!(!h.state.ranger.active(Ability::Barrage));
}

#[test]
fn ranger_barrage_overkill_discards_unfired_paid_arrows_without_extra_salvage() {
    let mut h = fixture(12);
    h.state.practice.as_mut().unwrap().enemy_hp = 1;
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Barrage)));
    let result = find_release(&mut h, Command::FireRanged, |r, _| {
        r.hits == [1] && r.channel.paid_mask.count_ones() == 6
    });
    assert_eq!(result.channel.shots, 6);
    assert_eq!(result.before - result.admitted, 6);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 6);
    assert_eq!(h.state.ranger.scavenge_loot(), Some((Item::StoneArrow, 1)));
    assert_eq!(
        h.state.practice.unwrap().outcome,
        crate::practice::Outcome::Won
    );
}

#[test]
fn ranger_unlimited_retains_on_a_miss_refunds_one_real_success_and_never_duplicates() {
    let mut h = fixture(10);
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::UnlimitedShot)
    ));
    let miss = find_release(&mut h, Command::FireRanged, |r, _| r.hits == [0]);
    assert_eq!(miss.before - miss.admitted, 1);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 9);
    assert!(h.state.ranger.active(Ability::UnlimitedShot));
    assert_eq!(h.state.ranger.scavenge_loot(), Some((Item::StoneArrow, 1)));
    finish_recovery(&mut h);
    let landed = find_release(&mut h, Command::FireRanged, |r, _| {
        r.hits.len() == 1 && r.hits[0] > 0
    });
    assert_eq!(landed.before - landed.admitted, 1);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), landed.before);
    assert!(!h.state.ranger.active(Ability::UnlimitedShot));
    assert_eq!(
        h.state.ranger.scavenge_loot(),
        Some((Item::StoneArrow, 1)),
        "returned ammunition cannot become a second recovery claim"
    );
    let paid = h.checkpoint();
    let arrows = h.state.inventory.count(Item::StoneArrow);
    let mut restored = fixture(10);
    restored.restore(paid.clone()).unwrap();
    step(&mut restored, 10);
    assert_eq!(restored.state.inventory.count(Item::StoneArrow), arrows);
    assert!(restored.state.ranger.ammo_credit().is_none());
}

#[test]
fn ranger_recycle_cannot_stack_a_second_unlimited_refund_on_unpaid_ammunition() {
    let mut h = fixture(10);
    allocate(&mut h, Merit::Recycle, 5);
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::UnlimitedShot)
    ));
    let result = find_release(&mut h, Command::FireRanged, |r, _| {
        r.channel.paid_mask == 0 && r.hits.len() == 1 && r.hits[0] > 0
    });
    assert_eq!(result.admitted, result.before);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), result.before);
    assert!(!h.state.ranger.active(Ability::UnlimitedShot));
    assert_eq!(h.state.ranger.scavenge_loot(), None);
    assert_eq!(h.state.ranger.ammo_credit(), None);
}

#[test]
fn ranger_unlimited_full_bag_credit_survives_continue_and_delivers_only_once() {
    let mut probe = fixture(1);
    assert!(send(
        &mut probe,
        Command::UseRangerAbility(Ability::UnlimitedShot)
    ));
    let positive = find_release(&mut probe, Command::FireRanged, |r, _| {
        r.hits.len() == 1 && r.hits[0] > 0
    });
    let mut h = fixture(1);
    h.state.tactical.skills = positive.seed;
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::UnlimitedShot)
    ));
    assert!(send(&mut h, Command::FireRanged));
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 0);
    let removable = fill_bag(&mut h);
    finish_aim(&mut h);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 0);
    assert_eq!(h.state.ranger.ammo_credit(), Some(Item::StoneArrow));
    assert_eq!(
        h.state.ranger.scavenge_loot(),
        None,
        "owed return cannot also be scavenged"
    );
    let paid = h.checkpoint();
    let mut restored = fixture(1);
    restored.restore(paid.clone()).unwrap();
    step(&mut restored, 1);
    assert_eq!(restored.state.inventory.count(Item::StoneArrow), 0);
    assert_eq!(restored.state.ranger.ammo_credit(), Some(Item::StoneArrow));
    assert!(restored.state.inventory.remove(removable, 1));
    step(&mut restored, 1);
    assert_eq!(restored.state.inventory.count(Item::StoneArrow), 1);
    assert_eq!(restored.state.ranger.ammo_credit(), None);
    step(&mut restored, 10);
    assert_eq!(restored.state.inventory.count(Item::StoneArrow), 1);
}

#[test]
fn ranger_camouflage_reaches_actual_detection_and_reduces_actual_shot_enmity() {
    let mut plain = fixture(10);
    let normal = find_release(&mut plain, Command::FireRanged, |r, _| {
        r.hits.len() == 1 && r.hits[0] > 0
    });
    let plain_enmity = plain.state.enmity.entry(TARGET, 0).unwrap();
    let mut hidden = fixture(10);
    hidden.state.tactical.skills = normal.seed;
    assert_eq!(
        hidden.state.thf_detect_radius(),
        crate::thf_toolkit::DETECT_METRES
    );
    assert!(send(
        &mut hidden,
        Command::UseRangerAbility(Ability::Camouflage)
    ));
    assert_eq!(
        hidden.state.thf_detect_radius(),
        crate::thf_toolkit::HIDE_DETECT_METRES
    );
    let before = hidden.state.enmity.entry(TARGET, 0).unwrap_or((0, 0));
    assert!(send(&mut hidden, Command::FireRanged));
    let channel = hidden.state.ranger.channel().unwrap();
    assert!(channel.camouflage());
    finish_aim(&mut hidden);
    assert_eq!(
        impacts(&hidden, channel),
        normal.hits,
        "same saved final damage stream"
    );
    let after = hidden.state.enmity.entry(TARGET, 0).unwrap();
    assert!(after.0.saturating_sub(before.0) < plain_enmity.0);
    assert!(after.1.saturating_sub(before.1) < plain_enmity.1);
}

#[test]
fn ranger_shadowbind_stops_actual_pursuit_survives_reload_and_breaks_on_real_damage() {
    let mut h = fixture(10);
    h.state.battle_group.controls.hurt(TARGET, true, true); // remove fixture Sleep only
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Shadowbind)));
    let position = h.state.area_motion.pose(TARGET).unwrap().position;
    let bound = h.checkpoint();
    let mut restored = fixture(10);
    restored.restore(bound.clone()).unwrap();
    step(&mut h, 20);
    step(&mut restored, 20);
    assert_eq!(h.state.area_motion.pose(TARGET).unwrap().position, position);
    assert_eq!(h.checkpoint(), restored.checkpoint());
    assert!(h.state.ranger.bound(TARGET));
    let result = find_release(&mut h, Command::FireRanged, |r, _| {
        r.hits.len() == 1 && r.hits[0] > 0
    });
    assert!(result.hits[0] > 0);
    assert!(!h.state.ranger.bound(TARGET));
    let freed = h.state.area_motion.pose(TARGET).unwrap().position;
    step(&mut h, 60);
    assert!(
        h.state
            .area_motion
            .pose(TARGET)
            .unwrap()
            .position
            .distance(freed)
            > 0.1
    );
}

#[test]
fn ranger_velocity_keeps_its_two_hour_clock_and_modifies_actual_melee_and_paid_ranged_aim() {
    let mut h = fixture(10);
    let attack = crate::physical::player(&h.state).attack;
    let cycle = h.state.attack_cycle();
    let shot = equip_shot(&h);
    let base_aim = crate::ranged_combat::aim_ticks(shot);
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::VelocityShot)
    ));
    assert_eq!(h.state.ranger.remaining(Ability::VelocityShot), 432_000);
    assert!(crate::physical::player(&h.state).attack < attack);
    assert!(h.state.attack_cycle() > cycle);
    let timed = h.checkpoint();
    let mut restored = fixture(10);
    restored.restore(timed.clone()).unwrap();
    step(&mut restored, 1);
    assert_eq!(
        restored.state.ranger.remaining(Ability::VelocityShot),
        431_999
    );
    assert!(send(&mut h, Command::FireRanged));
    let channel = h.state.ranger.channel().unwrap();
    assert!(channel.aim < base_aim);
    assert!(channel.ranged_attack(200) > 200);
    assert_eq!(h.state.projectile.remaining(), channel.aim);
}

#[test]
fn ranger_snapshot_and_rapid_shot_use_saved_admission_rng_and_preserve_paid_ammo() {
    let mut h = fixture(10);
    allocate(&mut h, Merit::Snapshot, 5);
    let expected = crate::ranged_combat::aim_ticks(equip_shot(&h)) * 90 / 100;
    let mut base = h.checkpoint();
    let mut aims = std::collections::BTreeSet::new();
    for _ in 0..256 {
        h.restore(base.clone()).unwrap();
        assert!(send(&mut h, Command::FireRanged));
        let channel = h.state.ranger.channel().unwrap();
        // Recycle keeps some arrows.
        assert_eq!(
            base.inventory.count(Item::StoneArrow) - h.state.inventory.count(Item::StoneArrow),
            channel.paid_mask.count_ones() as u16
        );
        aims.insert(channel.aim);
        if aims.len() == 2 {
            break;
        }
        base.tactical.skills.roll(100);
    }
    assert_eq!(aims, [expected / 2, expected].into_iter().collect());
}

#[test]
fn ranger_scavenge_requires_genuinely_attempted_paid_ammo_and_preserves_it_on_a_full_bag() {
    let mut canceled = fixture(5);
    assert!(send(&mut canceled, Command::FireRanged));
    assert!(send(&mut canceled, Command::CancelRanged));
    assert_eq!(canceled.state.ranger.scavenge_loot(), None);
    let mut h = fixture(1);
    let result = find_release(&mut h, Command::FireRanged, |r, _| r.hits.len() == 1);
    assert_eq!((result.before, result.admitted), (1, 0));
    assert_eq!(h.state.ranger.scavenge_loot(), Some((Item::StoneArrow, 1)));
    let mut arriving = h.state.ranger;
    arriving.arrive();
    assert_eq!(
        arriving.scavenge_loot(),
        None,
        "arrival clears a positive field salvage ledger"
    );
    finish_recovery(&mut h);
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 0);
    let removable = fill_bag(&mut h);
    let full = h.checkpoint();
    assert!(!send(&mut h, Command::UseRangerAbility(Ability::Scavenge)));
    assert_eq!(h.checkpoint(), full);
    assert!(h.state.inventory.remove(removable, 1));
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Scavenge)));
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 1);
    assert_eq!(h.state.ranger.scavenge_loot(), None);
    assert!(!send(&mut h, Command::UseRangerAbility(Ability::Scavenge)));
    assert!(result.channel.paid_mask != 0);
    let recast = h.state.ranger.recast(Ability::Scavenge);
    h.state.ranger.arrive();
    assert_eq!(h.state.ranger.scavenge_loot(), None);
    assert_eq!(
        h.state.ranger.recast(Ability::Scavenge),
        recast,
        "arrival never refunds the search"
    );
}

#[test]
fn ranger_ranged_ws_spends_all_tp_upfront_then_returns_only_its_normal_landed_hit_tp() {
    let mut h = fixture(10);
    for _ in 0..16384 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Archery)
            >= 5
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Skill::Archery, 75);
    }
    h.state.tactical.weapon_skill_return(2400);
    let result = find_release(&mut h, Command::UseWeaponSkill(Id::BowInitiate), |r, s| {
        r.hits.len() == 1 && r.hits[0] > 0 && s.tactical.amount() > 0
    });
    assert_eq!(result.channel.ws, Id::BowInitiate.id());
    assert_eq!(result.tp_before, 2400);
    assert_eq!(
        result.tp_admitted, 0,
        "all TP is spent before aiming resolves"
    );
    assert_eq!(result.before - result.admitted, 1);
    assert_eq!(
        h.state.tactical.amount(),
        crate::ranged_weapon_skills::tp_return(equip_shot(&h))
    );
    assert!(
        h.state.tactical.amount() < 1000,
        "returned hit TP does not restore the upfront2400"
    );
}

#[test]
fn a_rooted_hostile_holds_its_ground_when_engaged_and_others_still_pursue() {
    let mut h = fixture(10);
    h.state.battle_group.controls.hurt(TARGET, true, true); // remove fixture Sleep only
    let position = h.state.area_motion.pose(TARGET).unwrap().position;
    h.state.roam.root([TARGET]);
    step(&mut h, 20);
    assert_eq!(h.state.area_motion.pose(TARGET).unwrap().position, position);
    h.state.roam.root([]);
    step(&mut h, 60);
    assert!(
        h.state
            .area_motion
            .pose(TARGET)
            .unwrap()
            .position
            .distance(position)
            > 0.1
    );
}
