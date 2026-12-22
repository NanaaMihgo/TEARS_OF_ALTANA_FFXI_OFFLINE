//! Paid commands and actual landed-impact boundaries for the DRK toolkit.
use super::*;
use crate::{
    dark_knight::{Ability, Merits},
    dark_knight_rewards::Merit,
    dark_magic::Spell as DarkSpell,
    inventory::Item,
    jobs::{Career, Job},
    practice::{Opponent, Round},
    spellbook::{Scroll, Spell},
};
const TARGET: u32 = 0x01093199;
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
fn advance(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn fixture() -> Authority {
    let previous = crate::steal::tests::authority_fixture();
    let area = previous.state().area.clone().unwrap();
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        area.binding().scene,
        area,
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
    .with_party_ability_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap();
    let mut cp = previous.checkpoint();
    let mut career =
        Career::start_campaign_encounters(Job::DarkKnight, crate::campaign::Campaign::SanDoria)
            .unwrap();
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
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    cp.career = career;
    cp.limit_break = crate::limit_break::completed_fixture_progress();
    cp.stars = Default::default();
    cp.stars.adopt(career, true, true).unwrap();
    assert!(cp.stars.accept(career, true).unwrap());
    assert!(cp.inventory.add(Item::DarkKnightTestimony, 1));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(career, cp.inventory));
    }
    {
        let cp = cp.data_mut();
        assert!(cp.stars.admit(&mut cp.career, 139, &mut cp.inventory));
    }
    assert!(cp.stars.engage());
    assert!(cp.stars.damage_resolved(true, 500));
    {
        let cp = cp.data_mut();
        assert!(cp.stars.leave(&mut cp.career).unwrap());
    }
    {
        let cp = cp.data_mut();
        assert!(cp.stars.report(&mut cp.career).unwrap());
    }
    let rules = crate::job_content::rules_for(cp.career).unwrap();
    {
        let cp = cp.data_mut();
        cp.career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    .saturating_sub(cp.career.xp_of(Job::DarkKnight)),
                rules,
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.inventory.equip(None, cp.career);
    }
    cp.inventory.add(Item::BronzeZaghnal, 1);
    {
        let cp = cp.data_mut();
        assert!(cp.inventory.equip(Some(Item::BronzeZaghnal), cp.career));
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
    // The ordinary Field Practice result recruits this roster entry; the
    // fixture records that completed prerequisite without inviting a fighter.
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
        cp.weapon_skills
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.skills,
                true,
            )
            .unwrap();
    }
    crate::melee_skills::project_studies(&mut cp);
    {
        let cp = cp.data_mut();
        cp.special.adopt(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.health.hp = crate::resources::caps(cp.career).hp;
    }
    {
        let cp = cp.data_mut();
        cp.magic.mana = crate::resources::caps(cp.career).mp;
    }
    cp.position = Vec3::new(-10., 0., 0.);
    h.restore(cp.clone()).unwrap();
    h
}
fn allocate(h: &mut Authority, merit: Merit, ranks: u8) {
    h.state
        .merits
        .earn(u32::from(ranks) * crate::merits::POINTS_PER_EXCESS);
    for _ in 0..ranks {
        h.state
            .dark_knight_rewards
            .spend(h.state.career, &mut h.state.merits, merit)
            .unwrap();
    }
}
fn arm_outgoing(h: &mut Authority, enemy_hp: Option<u16>) {
    h.state.player.position = Vec3::new(0.8, 0., 0.);
    assert!(send(h, Command::SelectTarget(Some(TARGET))));
    assert!(send(h, Command::Engage));
    // Let the ordinary engine initialize weapon damage/cadence and face the
    // defender before selecting a saved stream which also clears parry/guard.
    advance(h, 1);
    let round = h.state.practice.as_mut().unwrap();
    assert!(round.player_swing.is_some());
    round.player_swing = Some(14);
    round.cooldown = round.cycle_ticks - 14;
    round.enemy_swing = None;
    if let Some(hp) = enemy_hp {
        round.enemy_hp = hp;
    }
    let round = *round;
    for _ in 0..512 {
        let mut probe = h.state.clone();
        let accuracy = crate::melee_skills::player_checks(&mut probe, round, true);
        if accuracy[0] {
            let duel = crate::physical::duel(&probe, round, None).unwrap();
            if duel
                .resolve_defended(true, &mut probe.tactical.skills)
                .damage
                > 0
            {
                return;
            }
        }
        h.state.tactical.skills.roll(100);
    }
    panic!("fixture stream has no final landed physical melee hit");
}

fn arm_incoming(h: &mut Authority) {
    h.state.player.position = Vec3::new(0.8, 0., 0.);
    let mut round =
        Round::for_career(Opponent::Area(TARGET), h.state.health.hp, h.state.career).unwrap();
    round.enemy_swing = Some(14);
    h.state.practice = Some(round);
    for _ in 0..512 {
        let mut probe = h.state.clone();
        if crate::melee_skills::enemy_check(&mut probe, round, None, true, false) {
            return;
        }
        h.state.tactical.skills.roll(100);
    }
    panic!("fixture saved stream has no landed enemy hit");
}
fn spikes() -> Authority {
    let mut h = fixture();
    assert!(h
        .state
        .inventory
        .add(DarkSpell::DreadSpikes.scroll_item(), 1));
    assert!(send(
        &mut h,
        Command::LearnDarkScroll(DarkSpell::DreadSpikes)
    ));
    assert!(send(&mut h, Command::CastDark(DarkSpell::DreadSpikes)));
    advance(&mut h, DarkSpell::DreadSpikes.definition().cast_ticks);
    assert!(h.state.dark_magic.dread_pool() > 0);
    h
}

#[test]
fn dark_knight_and_paladin_nonlethal_bashes_cannot_publish_kill_rewards() {
    for paladin in [false, true] {
        let mut h = fixture();
        if paladin {
            let mut cp = h.checkpoint();
            let rules = crate::job_content::rules_for(cp.career).unwrap();
            cp.career
                .change_main(
                    Job::Paladin,
                    crate::jobs::ChangeContext {
                        alive: true,
                        at_job_change_location: true,
                        ..Default::default()
                    },
                    rules,
                )
                .unwrap();
            cp.career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(75)
                        .unwrap(),
                    rules,
                )
                .unwrap();
            {
                let cp = cp.data_mut();
                cp.inventory.equip(None, cp.career);
            }
            assert!(cp.inventory.add(Item::BronzeSword, 1));
            {
                let cp = cp.data_mut();
                assert!(cp.inventory.equip(Some(Item::BronzeSword), cp.career));
            }
            assert!(cp.inventory.add(Item::LauanShield, 1));
            {
                let cp = cp.data_mut();
                assert!(cp.inventory.equip_slot(
                    crate::loadout::Slot::Sub,
                    Some(Item::LauanShield),
                    cp.career
                ));
            }
            {
                let cp = cp.data_mut();
                cp.tactical
                    .abilities
                    .reconcile(cp.career, true, cp.party_battle);
            }
            {
                let cp = cp.data_mut();
                cp.party_battle.reconcile_level(cp.career);
            }
            let caps = crate::resources::caps(cp.career);
            cp.health.hp = caps.hp;
            cp.magic.mana = caps.mp;
            h.restore(cp.clone()).unwrap();
        }
        h.state.player.position = Vec3::new(0.8, 0., 0.);
        assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
        let before = (
            h.state.career,
            h.state.progression,
            h.state.wallet,
            h.state.inventory,
        );
        let won_events = h
            .state
            .battle
            .entries()
            .iter()
            .filter(|entry| matches!(entry.kind, crate::battle::Kind::Won { .. }))
            .count();
        let command = if paladin {
            Command::UsePaladinAbility(crate::paladin::Ability::ShieldBash)
        } else {
            Command::UseDarkKnightAbility(Ability::WeaponBash)
        };
        assert!(send(&mut h, command));
        assert!(
            h.state.practice.unwrap().active(),
            "fixture Bash is nonlethal"
        );
        assert_eq!(
            (
                h.state.career,
                h.state.progression,
                h.state.wallet,
                h.state.inventory
            ),
            before,
            "a nonlethal Bash pays no kill reward"
        );
        assert_eq!(
            h.state
                .battle
                .entries()
                .iter()
                .filter(|entry| matches!(entry.kind, crate::battle::Kind::Won { .. }))
                .count(),
            won_events
        );
    }
}

#[test]
fn dark_knight_dark_seal_paid_cast_refusal_and_continue_bind_exact_original_spell() {
    let mut h = fixture();
    allocate(&mut h, Merit::DarkSeal, 1);
    assert!(h.state.inventory.add(Scroll::Drain.item(), 1));
    assert!(send(&mut h, Command::LearnRealScroll(Scroll::Drain)));
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::DarkSeal)
    ));
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    let mana = h.state.magic.mana;
    h.state.magic.mana = 0;
    assert!(!send(&mut h, Command::CastReal(Spell::Drain)));
    assert!(h.state.dark_knight.active(Ability::DarkSeal));
    h.state.magic.mana = mana;
    assert!(send(&mut h, Command::CastReal(Spell::Drain)));
    assert!(!h.state.dark_knight.active(Ability::DarkSeal));
    assert!(
        h.state
            .dark_seal_resistance_adjustment(Spell::Drain, TARGET)
            > 0
    );
    assert_eq!(
        h.state
            .dark_seal_resistance_adjustment(Spell::Drain, TARGET + 1),
        0
    );
    assert_eq!(
        h.state.dark_seal_resistance_adjustment(Spell::Fire, TARGET),
        0
    );
    let paid = h.state.magic.mana;
    assert!(paid < mana);
    let mut saved = h.checkpoint();
    {
        let saved = saved.data_mut();
        saved.dark_knight = crate::dark_knight::State::decode(&saved.dark_knight.encode()).unwrap();
    }
    let cast = saved.real_magic.cast().unwrap();
    let remaining = cast.spell.definition().casting_ticks - cast.elapsed;
    let mut continued = fixture();
    continued.restore(saved.clone()).unwrap();
    assert_eq!(continued.state.magic.mana, paid);
    assert!(
        continued
            .state
            .dark_seal_resistance_adjustment(Spell::Drain, TARGET)
            > 0
    );
    advance(&mut continued, remaining);
    assert!(continued.state.real_magic.cast().is_none());
    assert_eq!(
        continued
            .state
            .dark_seal_resistance_adjustment(Spell::Drain, TARGET),
        0
    );
    assert_eq!(continued.state.magic.mana, paid);
}

#[test]
fn dark_knight_souleater_and_blood_weapon_settle_actual_normal_overkill_and_immunity() {
    let mut h = fixture();
    h.state.health.hp -= 200;
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::Souleater)
    ));
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::BloodWeapon)
    ));
    arm_outgoing(&mut h, Some(1));
    let before = h.state.health.hp;
    let cost = h
        .state
        .dark_knight
        .sacrifice(h.state.career, before)
        .hp_cost;
    advance(&mut h, 1);
    assert_eq!(
        h.state.practice.unwrap().enemy_hp,
        0,
        "the scheduled final physical hit must remove the last HP: {:?}",
        h.state.battle.entries()
    );
    assert_eq!(
        h.state.health.hp,
        before - cost + 1,
        "overkill heals only the one actual enemy HP removed; feed {:?}",
        h.state.battle.entries()
    );
    let mut immune = fixture();
    immune.state.health.hp -= 200;
    assert!(send(
        &mut immune,
        Command::UseDarkKnightAbility(Ability::Souleater)
    ));
    assert!(send(
        &mut immune,
        Command::UseDarkKnightAbility(Ability::BloodWeapon)
    ));
    arm_outgoing(&mut immune, None);
    immune
        .state
        .practice
        .as_mut()
        .unwrap()
        .set_barrier(crate::shadow_battle::Barrier::Physical);
    let hp = immune.state.health.hp;
    let enemy = immune.state.practice.unwrap().enemy_hp;
    advance(&mut immune, 1);
    assert_eq!(
        immune.state.health.hp, hp,
        "physical immunity pays no Souleater HP and heals no Blood Weapon HP"
    );
    assert_eq!(immune.state.practice.unwrap().enemy_hp, enemy);
}

#[test]
fn dark_knight_blood_weapon_never_heals_weapon_skill_damage() {
    let mut h = fixture();
    h.state.health.hp -= 200;
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::BloodWeapon)
    ));
    let hp = h.state.health.hp;
    let mut round = Round::for_career(Opponent::Area(TARGET), hp, h.state.career).unwrap();
    let mut actual = round.apply_extra_damage(50);
    assert_eq!(
        dark_knight_player_impact(
            &mut round,
            &mut actual,
            h.state.dark_knight,
            h.state.career,
            h.state.resource_caps().hp,
            100,
            false
        ),
        0
    );
    assert_eq!(
        round.player_hp, hp,
        "same production impact callback excludes WS from Blood Weapon"
    );
    assert_eq!(actual, 50);
}

#[test]
fn dark_knight_paid_scythe_weapon_skill_keeps_blood_weapon_from_healing() {
    use crate::{melee_skills::Skill, weapon_skills::Id};
    let mut h = fixture();
    h.state.health.hp -= 200;
    for _ in 0..2048 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Scythe)
            >= 5
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Skill::Scythe, 75);
    }
    assert!(
        h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Scythe)
            >= 5
    );
    h.state.player.position = Vec3::new(0.8, 0., 0.);
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::BloodWeapon)
    ));
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(Ability::WeaponBash)
    ));
    let round = h.state.practice.unwrap();
    h.state.tactical.weapon_skill_return(2000);
    for index in 0..512 {
        let mut probe = h.state.tactical.skills;
        let hit = crate::weapon_skills::resolve_hit(
            Id::Slice,
            0,
            2000,
            crate::physical::player(&h.state),
            crate::physical::enemy(&h.state, round),
            Default::default(),
            &mut probe,
        );
        if hit.landed && hit.defense.damage > 0 {
            break;
        }
        assert!(index < 511, "fixture stream has no landed weapon skill");
        h.state.tactical.skills.roll(100);
    }
    let hp = h.state.health.hp;
    let enemy = h.state.practice.unwrap().enemy_hp;
    assert!(
        send(&mut h, Command::UseWeaponSkill(Id::Slice)),
        "{:?}",
        h.state.weapon_skill_blocker(Id::Slice)
    );
    // Melee WS resolves in the accepted command, including earned hit TP return.
    assert!(h.state.tactical.amount() < 2000);
    for _ in 0..64 {
        if h.state.battle.entries().iter().any(|entry| {
            matches!(
                entry.kind,
                crate::battle::Kind::Hit {
                    outgoing: true,
                    source: crate::battle::Source::WeaponSkill(Id::Slice),
                    ..
                }
            )
        }) {
            break;
        }
        advance(&mut h, 1);
    }
    assert!(h.state.practice.unwrap().enemy_hp < enemy);
    assert_eq!(
        h.state.health.hp, hp,
        "a real paid WS grants no Blood Weapon healing"
    );
    let returned = h.state.tactical.amount();
    let expected = crate::weapon_skills::tp_return(
        0,
        crate::melee_skills::player_delay(h.state.career, h.state.inventory),
    );
    assert!(
        returned > 0 && returned <= expected && returned < 2000,
        "only a bounded earned first-hit TP return survives the paid WS"
    );
}

#[test]
fn dark_knight_dread_spikes_spends_finite_pool_and_cannot_reverse_lethal_damage() {
    let h = spikes();
    let mut magic = h.state.dark_magic;
    let max = h.state.resource_caps().hp;
    let mut round = Round::for_career(Opponent::Area(TARGET), max - 100, h.state.career).unwrap();
    let pool = magic.dread_pool();
    let mut reflected = 0;
    while magic.dread_pool() > 0 {
        round.player_hp = max - 100;
        let before = magic.dread_pool();
        let (healed, damage) =
            dark_knight_incoming_impact(&mut round, &mut magic, 100, max, 100, 0);
        assert!(damage > 0 && damage <= before);
        assert_eq!(healed, damage);
        reflected += damage;
    }
    assert_eq!(reflected, pool);
    assert_eq!(
        dark_knight_incoming_impact(&mut round, &mut magic, 100, max, 100, 0),
        (0, 0)
    );
    let mut lethal = spikes();
    lethal.state.health.hp = 1;
    arm_incoming(&mut lethal);
    advance(&mut lethal, 1);
    assert_eq!(
        lethal.state.health.hp, 0,
        "Dread Spikes cannot revive a lethal incoming strike"
    );
    assert!(!lethal.state.battle.entries().iter().any(|event| matches!(
        event.kind,
        crate::battle::Kind::Healed {
            source: crate::battle::Source::Real(Spell::Drain),
            ..
        }
    )));
}

#[test]
fn dark_knight_dread_spikes_uses_final_active_tick_before_expiry() {
    let mut h = spikes();
    h.state.health.hp -= 100;
    let mut effect = h.state.dark_magic.encode();
    effect[100..102].copy_from_slice(&1u16.to_le_bytes());
    h.state.dark_magic = crate::dark_magic::State::decode(&effect).unwrap();
    arm_incoming(&mut h);
    let enemy = h.state.practice.unwrap().enemy_hp;
    advance(&mut h, 1);
    assert!(
        h.state.practice.unwrap().enemy_hp < enemy,
        "last active Dread tick reflects the landed hit"
    );
    assert_eq!(h.state.dark_magic.dread_remaining(), 0);
    assert_eq!(h.state.dark_magic.dread_pool(), 0);
}

#[test]
fn dark_knight_earned_desperate_blows_changes_saved_twohand_attack_cadence() {
    let mut plain = fixture();
    let mut quick = fixture();
    allocate(&mut quick, Merit::DesperateBlows, 5);
    assert_eq!(quick.state.dark_knight_rewards.spent(), 5);
    assert_eq!(quick.state.merits.points(), 0);
    for h in [&mut plain, &mut quick] {
        assert!(send(h, Command::UseDarkKnightAbility(Ability::LastResort)));
        h.state.player.position = Vec3::new(0.8, 0., 0.);
        assert!(send(h, Command::SelectTarget(Some(TARGET))));
        assert!(send(h, Command::Engage));
        advance(h, 1);
    }
    assert!(quick.state.attack_cycle() < plain.state.attack_cycle());
    assert!(quick.state.strike_delay() < plain.state.strike_delay());
    let fast = quick.state.practice.unwrap();
    let slow = plain.state.practice.unwrap();
    assert!(
        fast.cycle_ticks < slow.cycle_ticks,
        "ordinary autoattack records the earned faster cycle"
    );
    assert!(fast.cycle_ticks >= 30);
    crate::weapon_timing::validate_with_dark_knight(
        &fast,
        quick.state.career,
        quick.state.inventory,
        quick.state.special,
        quick.state.real_magic.support_enabled(),
        quick.state.dark_knight,
        quick.state.dark_knight_rewards.merits(),
    )
    .unwrap();
    let saved = quick.checkpoint();
    let mut continued = fixture();
    continued.restore(saved.clone()).unwrap();
    assert_eq!(continued.state.practice, Some(fast));
    assert_eq!(
        continued.state.dark_knight_rewards.merits().desperate_blows,
        5
    );
}

#[test]
fn dark_knight_earned_native_scythe_and_greatsword_thresholds_have_job_permissions() {
    use crate::{melee_skills::Skill, weapon_skills::Id};
    let mut h = fixture();
    for (family, item, skills) in [
        (
            Skill::Scythe,
            Item::BronzeZaghnal,
            [
                Id::Slice,
                Id::SecondScythe,
                Id::QuestedScythe,
                Id::MasterScythe,
            ],
        ),
        (
            Skill::GreatSword,
            Item::decode(16583).unwrap(),
            [
                Id::HardSlash,
                Id::SecondGreatSword,
                Id::QuestedGreatSword,
                Id::MasterGreatSword,
            ],
        ),
    ] {
        h.state.inventory.equip(None, h.state.career);
        if h.state.inventory.count(item) == 0 {
            assert!(h.state.inventory.add(item, 1));
        }
        assert!(h.state.inventory.equip(Some(item), h.state.career));
        for _ in 0..16384 {
            if h.state.tactical.skills.effective(h.state.career, family) >= 250 {
                break;
            }
            h.state.tactical.skills.train(h.state.career, family, 75);
        }
        assert!(h.state.tactical.skills.effective(h.state.career, family) >= 250);
        for id in skills {
            assert_eq!(
                crate::weapon_skills::eligibility(
                    id,
                    h.state.career,
                    h.state.inventory,
                    h.state.tactical.skills
                ),
                None,
                "{} earned DRK family permission",
                id.name()
            );
        }
    }
    assert_eq!(Merits::default().desperate_blows, 0);
}

#[test]
fn absorb_spells_train_dark_magic_and_use_its_skill() {
    use crate::{dark_magic::Spell as Dark, magic_skills::Skill};
    let mut h = fixture();
    let spell = Dark::AbsorbStr;
    assert!(h.state.dark_magic.learn(h.state.career, spell));
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    let start = h.checkpoint();
    let raw = |h: &Authority, s| h.state.magic_skills.raw(h.state.career, s);
    let (dark, healing) = (raw(&h, Skill::Dark), raw(&h, Skill::Healing));
    assert_eq!(
        super::magic_skill_penalty(&h.state, spell.definition().spell_id),
        h.state.magic_skills.penalty(h.state.career, Skill::Dark)
    );
    let mut lines = 0;
    for _ in 0..12 {
        let mut again = start.clone();
        again.data_mut().magic_skills = h.state.magic_skills;
        h.restore(again).unwrap();
        assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
        assert_eq!(h.state.dark_magic_cast_blocker(spell), None);
        assert!(send(&mut h, Command::CastDark(spell)));
        while h.state.dark_magic.cast().is_some() {
            advance(&mut h, 1);
        }
        lines += h
            .state
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    crate::battle::Kind::MagicSkillUp {
                        skill: Skill::Dark,
                        ..
                    }
                )
            })
            .count();
    }
    assert!(raw(&h, Skill::Dark) > dark);
    assert_eq!(raw(&h, Skill::Healing), healing);
    assert!(lines > 0, "a rise is reported");
}
