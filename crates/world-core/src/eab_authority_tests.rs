use super::*;
use crate::{party::Member, party_abilities::Ability as PartyAbility};

fn eab_fixture(home: bool, job: Job, level: u8, adopted: bool) -> Authority {
    let mut h = fixture(home, true);
    h.state.career = ranged_career(h.state.career, job, level);
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.inventory = crate::inventory::Bag::default();
    h.state
        .inventory
        .enable_loadout(h.state.career, h.state.journey)
        .unwrap();
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    h.state.party_abilities_available = true;
    if adopted {
        h.state
            .party_abilities
            .adopt(
                h.state.career,
                h.state.party_battle.physical,
                h.state.tactical.abilities,
                true,
            )
            .unwrap();
    }
    h
}

// Edit only a public codec's position fields, retaining every independent
// adopted context. No test-only production setter or fabricated actor identity.
fn eab_position(h: &mut Authority, member: Member, position: Vec3) {
    let original = h.state.party_battle;
    let mut b = original.encode_prefix();
    let at = 32 + (member as usize - 1) * 52;
    assert_eq!(b[at + 22], 1, "fixture actor must actually be placed");
    for (i, value) in position.to_array().into_iter().enumerate() {
        b[at + 24 + i * 4..at + 28 + i * 4].copy_from_slice(&value.to_le_bytes());
        b[at + 40 + i * 4..at + 44 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut next = crate::party_battle::State::decode_with_toolkit(
        &b,
        h.state.career,
        h.state.practice,
        &original.encode_recovery(),
        &original.encode_toolkit(),
    )
    .unwrap();
    next.restore_additional(
        &original.encode_additional(),
        h.state.career,
        h.state.practice,
    )
    .unwrap();
    next.absorption = original.absorption;
    next.enhancing = original.enhancing;
    next.attributes = original.attributes;
    next.race_attributes = original.race_attributes;
    next.physical = original.physical;
    h.state.party_battle = next;
}

fn eab_binding(h: &Authority) -> (u64, u64) {
    let area = h.state.area.as_ref().unwrap();
    (area.binding().scene, area.identity())
}

#[test]
fn eab1_authority_home_adoption_private_held_input_and_unknown_wire_are_atomic() {
    let mut h = eab_fixture(true, Job::Warrior, 50, false);
    assert_eq!(h.party_ability_adoption_blocker(), None);
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::X,
            yaw: 0.
        }
    ));
    assert_eq!(h.state.party_ability_adoption_blocker(), None);
    assert_eq!(
        h.party_ability_adoption_blocker(),
        Some("Stop moving first")
    );
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::AdoptPartyAbilities));
    assert_eq!(h.checkpoint(), before);
    let valid = Request {
        sequence: h.next_sequence(),
        command: Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: Some(Member::SanDoriaGuardian),
        },
    }
    .encode()
    .unwrap();
    assert_eq!(valid[9], 96);
    assert_eq!(&valid[20..22], &4u16.to_le_bytes());
    assert_eq!(valid[22], Member::SanDoriaGuardian as u8);
    assert_eq!(
        Request::decode(&valid).unwrap().command,
        Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: Some(Member::SanDoriaGuardian)
        }
    );
    for (offset, bytes) in [(20, vec![255, 255]), (22, vec![7]), (23, vec![1])] {
        let mut bad = valid;
        bad[offset..offset + bytes.len()].copy_from_slice(&bytes);
        let sequence = h.next_sequence();
        assert!(h.receive(&bad).is_err());
        assert_eq!(h.next_sequence(), sequence);
        assert_eq!(h.checkpoint(), before);
    }
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.
        }
    ));
    let before = h.checkpoint();
    assert!(send(&mut h, Command::AdoptPartyAbilities));
    assert!(h.state.party_abilities.enabled());
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected
            .party_abilities
            .adopt(
                expected.career,
                expected.party_battle.physical,
                expected.tactical.abilities,
                true,
            )
            .unwrap();
    }
    assert_eq!(h.checkpoint(), expected);
    assert!(!send(&mut h, Command::AdoptPartyAbilities));
    assert_eq!(h.checkpoint(), expected);
    let wire = Request {
        sequence: h.next_sequence(),
        command: Command::AdoptPartyAbilities,
    }
    .encode()
    .unwrap();
    assert_eq!(wire[9], 95);
    let mut away = eab_fixture(false, Job::Warrior, 50, false);
    let before = away.checkpoint();
    assert!(!send(&mut away, Command::AdoptPartyAbilities));
    assert_eq!(away.checkpoint(), before);
}

#[test]
fn eab1_authority_provoke_fresh_pull_has_real_hate_without_attack_or_resource_cost_and_pause_freezes(
) {
    let mut h = eab_fixture(false, Job::Warrior, 50, true);
    assert!(h.state.practice.is_none());
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    let before = h.checkpoint();
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Provoke,
            member: None
        }
    ));
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((2, 1800))); // initial pull1 + action1
    assert_eq!(
        h.state.party_abilities.cooldown(PartyAbility::Provoke),
        1800
    );
    let round = h.state.practice.unwrap();
    assert!(round.active());
    assert!(round.player_swing.is_none());
    assert!(h.state.auto_attack.is_none());
    assert_eq!(h.state.health, before.health);
    assert_eq!(h.state.magic, before.magic);
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.career, before.career);
    assert_eq!(h.state.tactical, before.tactical);
    let paid = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Provoke,
            member: None
        }
    ));
    assert_eq!(h.checkpoint(), paid);
    assert!(send(&mut h, Command::TogglePause));
    let frozen = h.checkpoint();
    step(&mut h, 30);
    assert_eq!(h.checkpoint(), frozen);
    assert!(send(&mut h, Command::TogglePause));
    step(&mut h, 1);
    assert_eq!(
        h.state.party_abilities.cooldown(PartyAbility::Provoke),
        1799
    );
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((2, 1799)));
    assert!(h.state.auto_attack.is_none());
}

#[test]
fn eab1_authority_warcry_changes_actual_melee_stats_only_for_near_active_recipients() {
    let mut h = eab_fixture(true, Job::Warrior, 50, true);
    step(&mut h, 1);
    let near = Member::SanDoriaGuardian;
    let far = Member::SanDoriaHealer;
    let bench = Member::SanDoriaMage;
    assert!(h.state.party_battle.actor(near).placed);
    let far_position = h.state.player.position + Vec3::X * 20.;
    eab_position(&mut h, far, far_position);
    assert!(send(&mut h, Command::DismissCompanion(bench)));
    let player = crate::physical::player(&h.state);
    let guardian = crate::physical::companion(&h.state, near);
    let healer = crate::physical::companion(&h.state, far);
    let before = h.checkpoint();
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Warcry,
            member: None
        }
    ));
    let n = 17u32; // authored WAR50 interpolant, not a final damage multiplier
    assert_eq!(
        crate::physical::player(&h.state).attack,
        player.attack + (u32::from(player.attack) * n / 256) as u16
    );
    assert_eq!(
        crate::physical::companion(&h.state, near).attack,
        guardian.attack + (u32::from(guardian.attack) * n / 256) as u16
    );
    assert_eq!(
        crate::physical::companion(&h.state, far).attack,
        healer.attack
    );
    assert_eq!(h.state.party_abilities.remaining(0), 1800);
    assert_eq!(h.state.party_abilities.remaining(near as u8), 1800);
    assert_eq!(h.state.party_abilities.remaining(far as u8), 0);
    assert_eq!(h.state.party_abilities.remaining(bench as u8), 0);
    assert_eq!(h.state.health, before.health);
    assert_eq!(h.state.magic, before.magic);
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.tactical, before.tactical);
    assert!(send(&mut h, Command::DismissCompanion(near)));
    assert_eq!(
        h.state.party_abilities.remaining(near as u8),
        1800,
        "benign bench cannot delete a received buff"
    );
}

#[test]
fn eab1_authority_thief_stable_friend_transfer_clips_and_shares_timer_with_atomic_target_gate() {
    let mut h = eab_fixture(false, Job::Thief, 65, true);
    step(&mut h, 1);
    let friend = Member::SanDoriaGuardian;
    assert!(h.state.party_battle.actor(friend).placed);
    h.state.practice =
        Some(Round::for_career(Opponent::Area(ENEMY), h.state.health.hp, h.state.career).unwrap());
    let (scene, population) = eab_binding(&h);
    h.state
        .enmity
        .claim(ENEMY, friend as u8, 103, 51, scene, population)
        .unwrap();
    h.state
        .enmity
        .claim(ENEMY, 0, 9990, 9999, scene, population)
        .unwrap();
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.
        }
    ));
    let before = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: None
        }
    ));
    assert_eq!(h.checkpoint(), before);
    assert!(!send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: Some(Member::SanDoriaRanger)
        }
    ));
    assert_eq!(h.checkpoint(), before);
    let original_position = h.state.party_battle.actor(friend).position;
    let far_position = h.state.player.position + Vec3::X * 20.;
    eab_position(&mut h, friend, far_position);
    let far = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: Some(friend)
        }
    ));
    assert_eq!(h.checkpoint(), far);
    eab_position(&mut h, friend, original_position);
    let before = h.checkpoint();
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Collaborator,
            member: Some(friend)
        }
    ));
    assert_eq!(h.state.enmity.entry(ENEMY, friend as u8), Some((78, 39)));
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((10000, 10000)));
    assert_eq!(
        h.state.party_abilities.cooldown(PartyAbility::Collaborator),
        3600
    );
    assert_eq!(
        h.state.party_abilities.cooldown(PartyAbility::Accomplice),
        3600
    );
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.tactical, before.tactical);
    assert_eq!(h.state.health, before.health);
    let paid = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Accomplice,
            member: Some(friend)
        }
    ));
    assert_eq!(h.checkpoint(), paid);
}

#[test]
fn eab1_authority_actual_guardian_recipient_does_not_borrow_player_absorption_sleep_or_tp() {
    let mut h = eab_fixture(false, Job::Warrior, 50, true);
    enable_defenses(&mut h);
    step(&mut h, 1);
    let friend = Member::SanDoriaGuardian;
    assert!(h.state.party_battle.actor(friend).placed);
    eab_position(&mut h, friend, Vec3::new(0.5, 0., 1.));
    h.state.player.heading = std::f32::consts::FRAC_PI_2;
    h.state.maat.sleep_player();
    assert!(h.state.apply_absorption(0, 350, 18000));
    let mut round =
        Round::for_career(Opponent::Area(ENEMY), h.state.health.hp, h.state.career).unwrap();
    round.enemy_swing = Some(14);
    h.state.practice = Some(round);
    let (scene, population) = eab_binding(&h);
    h.state
        .enmity
        .claim(ENEMY, 0, 1, 0, scene, population)
        .unwrap();
    h.state
        .enmity
        .claim(ENEMY, friend as u8, 9000, 0, scene, population)
        .unwrap();
    let mut selected = None;
    for _ in 0..512 {
        let mut probe = h.state.clone();
        if crate::melee_skills::enemy_check(&mut probe, round, Some(friend), true, false) {
            let out = crate::physical::duel(&probe, round, Some(friend))
                .unwrap()
                .resolve_defended(false, &mut probe.tactical.skills);
            if out.damage > 0 {
                selected = Some(out.damage);
                break;
            }
        }
        h.state.tactical.skills.roll(100);
    }
    let damage = selected.expect("bounded seed must exercise actual companion HP loss");
    let player_hp = h.state.health.hp;
    let player_tp = h.state.tactical.amount();
    let hp = h.state.party_battle.actor(friend).hp;
    let cap = h.state.party_battle.member_caps(friend).hp;
    step(&mut h, 1);
    let actual = hp - h.state.party_battle.actor(friend).hp;
    assert_eq!(actual, damage.min(hp));
    assert!(actual > 0);
    assert_eq!(h.state.health.hp, player_hp);
    assert_eq!(h.state.tactical.amount(), player_tp);
    assert!(
        h.state.player_asleep(),
        "another recipient's HP loss woke the player"
    );
    assert_eq!(
        h.state.enmity.entry(ENEMY, friend as u8).unwrap().0,
        9000 - (1800 * u32::from(actual) / u32::from(cap)) as u16
    );
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((1, 0)));
}

#[test]
fn eab1_authority_paid_heal_attributes_only_actual_clamped_hp_on_completion() {
    let mut h = eab_fixture(false, Job::WhiteMage, 50, true);
    step(&mut h, 1);
    h.state.practice =
        Some(Round::for_career(Opponent::Area(ENEMY), h.state.health.hp, h.state.career).unwrap());
    assert!(h.state.battle_group.controls.apply(ENEMY, Spell::Sleep, 1));
    let (scene, population) = eab_binding(&h);
    h.state
        .enmity
        .claim(ENEMY, 0, 1, 0, scene, population)
        .unwrap();
    let cap = h.state.resource_caps().hp;
    h.state.health.hp = cap - 7;
    let mana = h.state.magic.mana;
    assert!(send(&mut h, Command::CastReal(Spell::CureII)));
    assert!(
        h.state.magic.mana < mana,
        "spell must use its existing paid channel"
    );
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((1, 0)),
        "a paid start is not completed healing"
    );
    let ticks = h.state.real_magic.definition(Spell::CureII).casting_ticks;
    step(&mut h, ticks);
    assert_eq!(h.state.health.hp, cap);
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((9, 21)),
        "base1CE plus actual7HP, rather than nominal CureII potency"
    );
    for friend in Member::ALL {
        assert_eq!(
            h.state.enmity.entry(ENEMY, friend as u8),
            None,
            "player completion borrowed companion attribution"
        );
    }
}

fn eab_two_enemy_fixture() -> Authority {
    arena_actions::UNCAPPED.set(true);
    let seed = eab_fixture(false, Job::Warrior, 50, true);
    let mut cp = seed.checkpoint();
    let formation = crate::battle_group::builtin().unwrap().current(2).unwrap();
    assert_eq!(formation.members, [0x01090001, 0x01090002]);
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: formation.scene,
                area_ordinal: formation.area,
                entity_slot: 6851,
                entity_source: 91,
                area_source: 92,
            },
            formation
                .members
                .iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id: *id,
                    source_row: i as u32 + 1,
                    name: format!("Formation two enemy {i}"),
                    role: Role::Hostile,
                    home: Vec3::new(if i == 0 { 1.7 } else { -1.7 }, 0., 0.8),
                    radius: 0.3,
                    height: 1.8,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    cp.position = Vec3::ZERO;
    cp.practice = None;
    cp.battle_group = Default::default();
    cp.enmity.clear();
    {
        let cp = cp.data_mut();
        cp.party_battle = cp.party_battle.without_poses();
    }
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        Vec2::ZERO,
        formation.scene,
        area,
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
    .with_party_ability_content(true)
    .unwrap();
    h.restore(cp.clone()).unwrap();
    enable_defenses(&mut h);
    step(&mut h, 1);
    eab_position(&mut h, Member::SanDoriaGuardian, Vec3::new(0.5, 0., 1.));
    let mut primary = Round::for_career(
        Opponent::Area(formation.members[0]),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    primary.enemy_swing = Some(14);
    h.state.practice = Some(primary);
    h.state.battle_group =
        crate::battle_group::Group::begin(formation, primary, h.state.career).unwrap();
    let mut secondary = h.state.round_for_actor(formation.members[1]).unwrap();
    secondary.enemy_swing = Some(14);
    h.state.battle_group.update_enemy(secondary);
    let (scene, population) = eab_binding(&h);
    for (target, actor, score) in [
        (formation.members[0], 0, 1),
        (formation.members[0], Member::SanDoriaGuardian as u8, 1000),
        (formation.members[1], 0, 9000),
        (formation.members[1], Member::SanDoriaGuardian as u8, 1),
    ] {
        h.state
            .enmity
            .claim(target, actor, score, 0, scene, population)
            .unwrap();
    }
    h
}

#[test]
fn eab1_authority_two_enemies_use_distinct_actual_recipients_and_provoke_peels_one_table() {
    let mut h = eab_two_enemy_fixture();
    let a = 0x01090001;
    let b = 0x01090002;
    let friend = Member::SanDoriaGuardian;
    assert_eq!(h.state.enmity.victim(a, 127), Some(friend as u8));
    assert_eq!(h.state.enmity.victim(b, 127), Some(0));
    h.state.maat.sleep_player();
    assert!(h.state.apply_absorption(0, 350, 18000));
    let original = h.state.clone();
    let cap = h.state.party_battle.member_caps(friend).hp;
    let mut exercised = false;
    // Controlled finite seed fixture. It executes actual fixed ticks; it does
    // not simulate recipients with the helper that this test is meant to cover.
    for offset in 0..512 {
        h.state = original.clone();
        h.accumulator = 0.;
        for _ in 0..offset {
            h.state.tactical.skills.roll(100);
        }
        let hp = h.state.party_battle.actor(friend).hp;
        let player_hp = h.state.health.hp;
        let player_tp = h.state.tactical.amount();
        step(&mut h, 1);
        let actual = hp.saturating_sub(h.state.party_battle.actor(friend).hp);
        if actual == 0 || h.state.party_battle.absorption.at(0).capacity == 350 {
            continue;
        }
        exercised = true;
        assert_eq!(
            h.state.health.hp, player_hp,
            "secondary player's own absorption must protect only player"
        );
        assert_eq!(
            h.state.tactical.amount(),
            player_tp,
            "another actor's damage or absorbed player hit granted player TP"
        );
        assert!(
            h.state.player_asleep(),
            "companion HP loss or zero player HP loss woke player"
        );
        assert_eq!(
            h.state.enmity.entry(a, friend as u8),
            Some((
                1000u16.saturating_sub((1800 * u32::from(actual) / u32::from(cap)) as u16),
                0
            )),
            "primary actual HP loss must decrement that enemy/recipient CE exactly once"
        );
        assert_eq!(h.state.enmity.entry(a, 0), Some((1, 0)));
        assert_eq!(
            h.state.enmity.entry(b, 0),
            Some((9000, 0)),
            "fully absorbed secondary hit cannot lose player CE"
        );
        assert_eq!(
            h.state.enmity.entry(b, friend as u8),
            Some((1, 0)),
            "secondary damage was charged to primary's companion victim"
        );
        break;
    }
    assert!(
        exercised,
        "bounded actual ticks must exercise both incoming channels"
    );
    assert!(h.state.maat.wake_player());
    assert!(send(&mut h, Command::SelectTarget(Some(a))));
    let other = h.state.enmity.entry(b, 0);
    let friend_other = h.state.enmity.entry(b, friend as u8);
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Provoke,
            member: None
        }
    ));
    assert_eq!(h.state.enmity.victim(a, 127), Some(0));
    assert_eq!(h.state.enmity.entry(a, 0), Some((2, 1800)));
    assert_eq!(h.state.enmity.entry(b, 0), other);
    assert_eq!(h.state.enmity.entry(b, friend as u8), friend_other);
}

// Proposed additive tests INSIDE the existing eab1_authority_tests include.
// Reuses its legal eab_fixture/eab_position/eab_binding/send/step helpers.
// Not compiled or inserted during the global freeze.
fn eab_spell_target() -> Authority {
    let mut h = eab_fixture(false, Job::WhiteMage, 50, true);
    step(&mut h, 1);
    h.state.practice =
        Some(Round::for_career(Opponent::Area(ENEMY), h.state.health.hp, h.state.career).unwrap());
    assert!(h.state.battle_group.controls.apply(ENEMY, Spell::Sleep, 1));
    let (scene, population) = eab_binding(&h);
    h.state
        .enmity
        .claim(ENEMY, 0, 1, 0, scene, population)
        .unwrap();
    h
}

#[test]
fn eab1_paid_friendly_cure_topped_up_before_completion_keeps_zero_heal_base_once() {
    let mut h = eab_spell_target();
    let cap = h.state.resource_caps().hp;
    h.state.health.hp = cap - 7;
    let mana = h.state.magic.mana;
    assert!(send(
        &mut h,
        Command::CastFriendly {
            spell: Spell::CureII,
            member: None
        }
    ));
    let paid = h.state.magic.mana;
    assert!(
        paid < mana,
        "real paid admission must precede the other heal"
    );
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((1, 0)));
    // A separate healer can top up this recipient during the already-paid cast.
    h.state.health.hp = cap;
    h.state.practice.as_mut().unwrap().player_hp = cap;
    let ticks = h.state.real_magic.definition(Spell::CureII).casting_ticks;
    step(&mut h, ticks);
    assert_eq!(h.state.health.hp, cap);
    assert_eq!(h.state.magic.mana, paid);
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((2, 0)),
        "valid paid zero-heal is one baseCE, no HP contribution"
    );
    step(&mut h, 1);
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((2, 0)),
        "resolved cast cannot replay its base"
    );
}

#[test]
fn eab1_paid_friendly_cure_invalid_final_recipient_does_not_gain_zero_heal_base() {
    for dead in [false, true] {
        let mut h = eab_spell_target();
        let member = Member::SanDoriaGuardian;
        h.state.party_battle.hurt(member, 7);
        assert!(send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::CureII,
                member: Some(member)
            }
        ));
        let paid = h.state.magic.mana;
        let ticks = h.state.real_magic.definition(Spell::CureII).casting_ticks;
        step(&mut h, ticks - 1);
        // Change only at the final tick, so ordinary following cannot bring
        // a far recipient back into range before the completion is checked.
        if dead {
            h.state.party_battle.hurt(member, u16::MAX);
        } else {
            let far = h.state.player.position + Vec3::X * 35.;
            eab_position(&mut h, member, far);
        }
        step(&mut h, 1);
        assert_eq!(
            h.state.magic.mana,
            paid + h.state.real_magic.definition(Spell::CureII).mp,
            "a lost target returns the MP"
        );
        assert_eq!(
            h.state.enmity.entry(ENEMY, 0),
            Some((1, 0)),
            "far/dead completion must not masquerade as a valid capped zero-heal"
        );
    }
}

#[test]
fn eab1_paid_curaga_sums_actual_hp_across_recipients_and_adds_one_base() {
    let mut h = eab_spell_target();
    let cap = h.state.resource_caps().hp;
    let member = Member::SanDoriaGuardian;
    h.state.health.hp = cap - 7;
    h.state.party_battle.hurt(member, 5);
    let member_hp = h.state.party_battle.actor(member).hp;
    let mana = h.state.magic.mana;
    assert!(send(
        &mut h,
        Command::CastFriendly {
            spell: Spell::Curaga,
            member: None
        }
    ));
    let paid = h.state.magic.mana;
    assert!(paid < mana);
    let ticks = h.state.real_magic.definition(Spell::Curaga).casting_ticks;
    step(&mut h, ticks);
    assert_eq!(h.state.health.hp, cap);
    assert_eq!(h.state.party_battle.actor(member).hp - member_hp, 5);
    assert_eq!(h.state.magic.mana, paid);
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((14, 36)),
        "initial1 + onebase1 + actual12HP CE; actual12HP*3 VE"
    );
    for friend in Member::ALL {
        assert_eq!(
            h.state.enmity.entry(ENEMY, friend as u8),
            None,
            "healing recipient must not become the source caster"
        );
    }
}

// Suggested addition ONLY after the active serial check is terminal and root
// opens a repair window. Intended module: physical_authority_tests::eab_authority_tests.
//
// Scope: pure trusted Warp checkpoint staging and independently strict Book/Field
// validation. eab_fixture does NOT carry the full Stars/item-supply catalog. The
// item-use book below is explicitly trusted test setup; this test must NOT claim
// a valid full character snapshot, ordinary UseInstantWarp admission, full restore,
// durable item payment or checked cross-world arrival. Those remain host fixtures.

#[test]
fn eab1_authority_paid_warp_staging_retires_local_hate_preserves_book_and_is_pure() {
    let mut h = eab_fixture(false, Job::Warrior, 50, true);
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Warcry,
            member: None,
        },
    ));
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(
        &mut h,
        Command::UsePartyAbility {
            ability: PartyAbility::Provoke,
            member: None,
        },
    ));
    assert!(h.state.practice.is_some_and(|r| r.active()));
    let (scene, population) = eab_binding(&h);
    h.state
        .party_abilities
        .validate(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.abilities,
        )
        .unwrap();
    h.state
        .enmity
        .validate(
            true,
            scene,
            population,
            &[ENEMY],
            crate::enmity::actor_mask(h.state.career, h.state.health.hp, h.state.party_battle),
        )
        .unwrap();
    assert!(!h.state.enmity.is_empty());
    assert_eq!(h.state.party_abilities.remaining(0), 1800);

    // Complete only the existing paid channel directly, without advancing world
    // time, refreshing EAB1 clocks or pretending this fixture has Stars admission.
    h.state.item_use.adopt(h.state.career, true).unwrap();
    assert!(h
        .state
        .inventory
        .add(crate::inventory::Item::InstantWarp, 1));
    assert!(h.state.item_use.begin(h.state.inventory));
    for _ in 0..crate::item_use::WARP_TICKS {
        h.state.item_use.tick(false);
    }
    let nonce = h.state.item_use.ready().unwrap();
    let original = h.checkpoint();
    let sequence = h.next_sequence();
    assert!(h.paid_warp_checkpoint(nonce + 1).is_err());
    assert_eq!(h.checkpoint(), original);
    assert_eq!(h.next_sequence(), sequence);

    let staged = h.paid_warp_checkpoint(nonce).unwrap();
    assert_eq!(
        h.checkpoint(),
        original,
        "staging published state or consumed the live item"
    );
    assert_eq!(h.next_sequence(), sequence);
    assert_eq!(staged.party_abilities, original.party_abilities);
    assert!(staged.party_abilities.enabled());
    assert!(staged.enmity.is_empty());
    assert!(staged.weapon_skill_effects.is_empty());
    assert!(staged.practice.is_none());
    assert!(!staged.battle_group.active());
    staged
        .enmity
        .validate(
            staged.party_abilities.enabled(),
            scene,
            population,
            &[],
            crate::enmity::actor_mask(staged.career, staged.health.hp, staged.party_battle),
        )
        .unwrap();
    assert_eq!(staged.health, original.health);
    assert_eq!(staged.magic, original.magic);
    assert_eq!(staged.career, original.career);
    assert_eq!(
        staged.tactical, original.tactical,
        "staging reset TP, JAB clocks or skill RNG"
    );
    for member in Member::ALL {
        let before = original.party_battle.actor(member);
        let after = staged.party_battle.actor(member);
        assert_eq!(
            (after.hp, after.mp, after.tp),
            (before.hp, before.mp, before.tp)
        );
    }
    let mut paid_bag = original.inventory;
    assert!(paid_bag.remove(crate::inventory::Item::InstantWarp, 1));
    assert_eq!(staged.inventory, paid_bag);
    assert_eq!(
        h.state.inventory.count(crate::inventory::Item::InstantWarp),
        1
    );
    assert_eq!(
        staged.inventory.count(crate::inventory::Item::InstantWarp),
        0
    );
    assert_eq!(staged.item_use.ready(), None);
    assert_eq!(
        h.paid_warp_checkpoint(nonce).unwrap(),
        staged,
        "pure staging was not repeatable"
    );
    assert_eq!(h.checkpoint(), original);
}

#[test]
fn eab1_authority_actual_guardian_provoke_uses_own_clock_and_primary_table_only() {
    let mut h = eab_two_enemy_fixture();
    let primary = 0x01090001;
    let secondary = 0x01090002;
    let guardian = Member::SanDoriaGuardian;
    assert_eq!(crate::party_battle::job(guardian), Job::Warrior);
    assert!(h.state.party_battle.level() >= 5);
    assert!(h.state.career.party().is_active(guardian));
    let actor = h.state.party_battle.actor(guardian);
    assert!(actor.placed && actor.hp > 0);
    assert_eq!(actor.provoke_recast, 0);
    assert_eq!(
        h.state.afflictions.remaining(
            guardian as u8,
            crate::friendly_afflictions::Effect::Paralyze
        ),
        0
    );
    assert_eq!(h.state.party_abilities.cooldown(PartyAbility::Provoke), 0);

    // Remove ready incoming HP loss from this test, not its actual enemy list.
    assert!(h
        .state
        .battle_group
        .controls
        .apply(primary, Spell::Sleep, 1));
    assert!(h
        .state
        .battle_group
        .controls
        .apply(secondary, Spell::Sleep, 1));
    assert!(send(
        &mut h,
        Command::PartyOrder(crate::party_battle::Order::Assist)
    ));
    assert!(send(&mut h, Command::SelectTarget(Some(secondary))));
    let (scene, population) = eab_binding(&h);
    h.state.enmity.clear();
    h.state
        .enmity
        .claim(primary, 0, 1, 0, scene, population)
        .unwrap();
    h.state
        .enmity
        .claim(secondary, 0, 1, 0, scene, population)
        .unwrap();
    let count = |h: &Authority| {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(e.kind, crate::battle::Kind::CompanionAction(
            crate::party_battle::Event::Provoke(member)) if member == guardian)
            })
            .count()
    };
    let before = count(&h);
    let hp = h.state.health.hp;
    step(&mut h, 1);
    assert_eq!(
        count(&h),
        before + 1,
        "actual Guardian producer did not execute"
    );
    assert_eq!(h.state.party_battle.actor(guardian).provoke_recast, 1800);
    assert_eq!(
        h.state.party_abilities.cooldown(PartyAbility::Provoke),
        0,
        "companion consumed player Book clock"
    );
    assert_eq!(
        h.state.enmity.entry(primary, guardian as u8),
        Some((1, 1800))
    );
    assert_eq!(
        h.state.enmity.entry(secondary, guardian as u8),
        None,
        "selected secondary stole companion primary-target attribution"
    );
    assert_eq!(h.state.enmity.entry(primary, 0), Some((1, 0)));
    assert_eq!(h.state.enmity.entry(secondary, 0), Some((1, 0)));
    assert_eq!(h.state.health.hp, hp);

    step(&mut h, 1);
    assert_eq!(
        count(&h),
        before + 1,
        "presentation replay/repeated producer minted Provoke"
    );
    assert_eq!(h.state.party_battle.actor(guardian).provoke_recast, 1799);
    assert_eq!(
        h.state.enmity.entry(primary, guardian as u8),
        Some((1, 1799))
    );
    assert_eq!(h.state.enmity.entry(secondary, guardian as u8), None);
    assert_eq!(h.state.party_abilities.cooldown(PartyAbility::Provoke), 0);
}
