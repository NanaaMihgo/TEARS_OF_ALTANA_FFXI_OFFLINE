//! Real host-frame lifecycle boundaries omitted by ordinary projectile cases.
use super::*;
use crate::{
    battle::{Kind, Source},
    dark_magic::Spell as DarkSpell,
    inventory::Item,
    jobs::{ChangeContext, Job},
    ranger::Ability,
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
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}

fn idle_ranger() -> Authority {
    let mut h = ranger_combat_tests::fixture(8);
    let mut cp = h.checkpoint();
    // Disengage turns off autoattack but leaves the opponent active. Model an
    // ordinary withdrawn encounter with its matching population/motion state.
    cp.practice
        .as_mut()
        .unwrap()
        .finish(crate::practice::Outcome::Stopped);
    {
        let cp = cp.data_mut();
        cp.area_combat.resolve(cp.practice);
    }
    cp.enmity.clear();
    let area = h.state.area.as_ref().unwrap();
    {
        let cp = cp.data_mut();
        cp.area_motion =
            crate::area_motion::Motion::from_population(area, &cp.area_combat, cp.practice);
    }
    {
        let cp = cp.data_mut();
        cp.battle_group
            .controls
            .reconcile(&cp.battle_group.rounds(cp.practice));
    }
    h.restore(cp.clone()).unwrap();
    h.state.auto_attack = None;
    h.state.selected_target = None;
    assert!(!h.state.practice.unwrap().active());
    h
}

#[test]
fn ranger_emote_advances_paid_and_effect_clocks_once_while_pause_freezes_both() {
    let mut h = idle_ranger();
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Camouflage)));
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::VelocityShot)
    ));
    assert!(send(&mut h, Command::Emote(crate::emote::Kind::Wave)));
    let tick = h.state.clock.ticks();
    let camo = h.state.ranger.remaining(Ability::Camouflage);
    let velocity = h.state.ranger.remaining(Ability::VelocityShot);
    let recast = h.state.ranger.recast(Ability::VelocityShot);
    step(&mut h, 60);
    assert!(h.state.emote.is_some());
    assert_eq!(h.state.clock.ticks(), tick + 60);
    assert_eq!(h.state.ranger.remaining(Ability::Camouflage), camo - 60);
    assert_eq!(
        h.state.ranger.remaining(Ability::VelocityShot),
        velocity - 60
    );
    assert_eq!(h.state.ranger.recast(Ability::VelocityShot), recast - 60);
    assert!(send(&mut h, Command::TogglePause));
    let paused = h.checkpoint();
    step(&mut h, 60);
    assert_eq!(h.checkpoint(), paused);
    assert!(send(&mut h, Command::TogglePause));
    step(&mut h, 120);
    assert!(h.state.emote.is_none());
    assert_eq!(
        h.state.ranger.remaining(Ability::VelocityShot),
        velocity - 180
    );
    step(&mut h, 1);
    assert_eq!(
        h.state.ranger.remaining(Ability::VelocityShot),
        velocity - 181
    );
}

#[test]
fn ranger_emote_poison_death_clears_live_effects_without_refunding_paid_recasts() {
    let mut h = idle_ranger();
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Camouflage)));
    assert!(send(
        &mut h,
        Command::UseRangerAbility(Ability::VelocityShot)
    ));
    h.state.health.hp = 1;
    h.state.practice.as_mut().unwrap().player_hp = 1;
    assert!(h
        .state
        .apply_affliction(0, crate::friendly_afflictions::Effect::Poison, 1800));
    let paid = h.state.ranger.recast(Ability::VelocityShot);
    assert!(send(&mut h, Command::Emote(crate::emote::Kind::Wave)));
    step(&mut h, 180);
    assert_eq!(
        h.state.health.hp, 0,
        "actual poison pulse must down the emoting player"
    );
    assert!(Ability::EVERY
        .into_iter()
        .all(|ability| !h.state.ranger.active(ability)));
    assert_eq!(h.state.ranger.recast(Ability::VelocityShot), paid - 180);
    h.state
        .ranger
        .validate(h.state.career, false, h.state.ranger_rewards.merits())
        .unwrap();
}

fn dark_knight_with_earned_ranger_support() -> Authority {
    let mut h = dark_knight_combat_tests::fixture();
    let ctx = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    if !h.state.career.support().unlocked() {
        if !h.state.career.support().accepted() {
            assert!(h.state.career.accept_elder_memories().unwrap());
        }
        while let Some(item) = h.state.career.support().requested() {
            assert!(h.state.inventory.add(item, 1));
            assert_eq!(
                h.state.career.trade_elder_memories(&mut h.state.inventory),
                Some(item)
            );
        }
    }
    if h.state.career.support().pending_zone() {
        assert!(h.state.career.observe_support_zone());
    }
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert!(h.state.career.change_main(Job::Ranger, ctx, rules).unwrap());
    let needed = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap()
        .saturating_sub(h.state.career.xp_of(Job::Ranger));
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    h.state.career.award(needed, rules).unwrap();
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert!(h
        .state
        .career
        .change_main(Job::DarkKnight, ctx, rules)
        .unwrap());
    assert!(h
        .state
        .career
        .select_support(Some(Job::Ranger), ctx)
        .unwrap());
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert_eq!(
        h.state.career.support_level_for_selected(rules).unwrap(),
        Some((Job::Ranger, 37))
    );
    // The common complete DRK fixture predates the ranged opt-in; adopt the
    // same validated catalog/proficiency used by the shared ranged fixture.
    crate::ranged_combat::validate_definition().unwrap();
    h.state.ranged_available = true;
    h.state
        .tactical
        .skills
        .adopt_ranged(h.state.career, true)
        .unwrap();
    for (slot, id, count) in [
        (crate::loadout::Slot::Range, 17216, 1),
        (crate::loadout::Slot::Ammo, 17339, 8),
    ] {
        let item = Item::decode(id).unwrap();
        assert!(h.state.inventory.add(item, count));
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot,
                item: Some(item)
            }
        ));
    }
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(h
        .state
        .inventory
        .add(DarkSpell::DreadSpikes.scroll_item(), 1));
    assert!(send(
        &mut h,
        Command::LearnDarkScroll(DarkSpell::DreadSpikes)
    ));
    assert!(send(&mut h, Command::CastDark(DarkSpell::DreadSpikes)));
    step(&mut h, DarkSpell::DreadSpikes.definition().cast_ticks);
    assert!(h.state.dark_magic.dread_pool() > 0);
    h
}

#[test]
fn ranger_paid_channel_interrupts_on_actual_melee_even_when_dread_restores_all_hp() {
    const TARGET: u32 = 0x01093199;
    let mut h = dark_knight_with_earned_ranger_support();
    h.state.player.position = Vec3::new(0.8, 0., 0.);
    h.state.health.hp -= 100;
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    assert!(send(&mut h, Command::UseRangerAbility(Ability::Camouflage)));
    let item = Item::decode(17339).unwrap();
    let ammunition = h.state.inventory.count(item);
    assert!(send(&mut h, Command::FireRanged));
    assert_eq!(h.state.inventory.count(item), ammunition - 1);
    assert!(h.state.ranger.channel().is_some());
    let round = h.state.practice.unwrap();
    // Resume a canonical due strike through the public saved-record validator.
    let mut record = crate::practice::Round::encode_saved(Some(round));
    record[10..12].copy_from_slice(&14u16.to_le_bytes());
    record[14..16].copy_from_slice(&0u16.to_le_bytes());
    h.state.practice = crate::practice::Round::decode_saved_with_definition(
        &record,
        h.state.resource_caps().hp,
        h.state.career.weapon_timing_enabled(),
        h.state.career.hand_to_hand_enabled(),
        true,
        round.enemy_reference(),
    )
    .unwrap();
    let area = h.state.area.as_ref().unwrap().clone();
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, h.state.practice);
    let paid = h.checkpoint();
    let mut seed = paid.tactical.skills;
    for _ in 0..512 {
        h.restore(paid.clone()).unwrap();
        h.state.tactical.skills = seed;
        h.state.battle = Default::default();
        let hp = h.state.health.hp;
        step(&mut h, 1);
        let actual = h
            .state
            .battle
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                Kind::Hit {
                    outgoing: false,
                    amount,
                    source: Source::Strike,
                    ..
                } if amount > 0 => Some(amount),
                _ => None,
            })
            .sum::<u16>();
        if actual == 0 {
            seed.roll(100);
            continue;
        }
        let healing = h
            .state
            .battle
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                Kind::Healed {
                    amount,
                    source: Source::Real(crate::spellbook::Spell::Drain),
                } => Some(amount),
                _ => None,
            })
            .sum::<u16>();
        assert_eq!(
            healing, actual,
            "Dread must actually restore the incoming hit"
        );
        assert_eq!(
            h.state.health.hp, hp,
            "net HP cannot reveal this actual hit"
        );
        assert!(
            h.state.practice.unwrap().active(),
            "the target survives reflection, so target death cannot cancel the arrow"
        );
        assert!(!h.state.projectile.aiming());
        assert!(h.state.ranger.channel().is_none());
        assert!(!h.state.ranger.hidden());
        assert_eq!(h.state.inventory.count(item), ammunition - 1);
        assert!(
            h.state.ranger.scavenge_loot().is_none(),
            "cancelled reservations are not released ammunition"
        );
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|entry| entry.kind == Kind::RangedCancelled));
        assert!(!h.state.battle.entries().iter().any(|entry| matches!(
            entry.kind,
            Kind::Hit {
                outgoing: true,
                source: Source::Ranged,
                ..
            }
        )));
        return;
    }
    panic!("bounded saved stream did not produce an actual incoming melee hit");
}

#[test]
fn s3r_routine_emotes_take_the_players_nation_job_and_ranged_weapon() {
    use crate::emote::{Kind, Request};
    let mut h = idle_ranger();
    // San d'Oria campaign, Ranger main job, a bow and arrows equipped.
    assert_eq!(h.state.salute_nation(), Some(0));
    assert_eq!(h.state.emote_for(Request::Salute), Ok(Kind::SaluteSanDoria));
    assert_eq!(h.state.emote_for(Request::JobEmote), Ok(Kind::JobRanger));
    assert_eq!(h.state.emote_for(Request::Aim), Ok(Kind::AimBow));
    assert!(h.state.emote_for(Request::TextOnly).is_err());
    // Another nation's salute, job or weapon is refused by the host.
    for kind in [
        Kind::SaluteBastok,
        Kind::JobWarrior,
        Kind::AimGun,
        Kind::ChairHold,
    ] {
        assert!(!send(&mut h, Command::Emote(kind)), "{kind:?}");
    }
    // Not while engaged.
    let opponent = h.state.practice.unwrap().opponent;
    h.state.auto_attack = Some(opponent);
    assert!(!send(&mut h, Command::Emote(Kind::SaluteSanDoria)));
    assert!(!send(&mut h, Command::Emote(Kind::Wave)));
    h.state.auto_attack = None;
    assert!(send(&mut h, Command::Emote(Kind::SaluteSanDoria)));
    step(&mut h, Kind::SaluteSanDoria.ticks());
    assert_eq!(h.state.emote, None);
    assert!(send(&mut h, Command::Emote(Kind::Dance3)));
    step(&mut h, Kind::Dance3.ticks());
    assert!(send(&mut h, Command::Emote(Kind::AimBow)));
    step(&mut h, Kind::AimBow.ticks());
    assert_eq!(h.state.emote, None);
}

#[test]
fn s3r_chair_sits_holds_until_moving_then_stands_before_walking() {
    use crate::emote::{Kind, Request};
    let mut h = idle_ranger();
    assert_eq!(h.state.emote_for(Request::SitChair), Ok(Kind::ChairSit));
    assert!(send(&mut h, Command::Emote(Kind::ChairSit)));
    assert_eq!(h.state.emote_for(Request::SitChair), Ok(Kind::ChairStand));
    step(&mut h, Kind::ChairSit.ticks());
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::ChairHold));
    // The hold outlasts its own window.
    step(&mut h, Kind::ChairHold.ticks() + 5);
    assert_eq!(
        h.state.emote.map(|e| (e.kind, e.elapsed)),
        Some((Kind::ChairHold, 5))
    );
    // Moving stands up first; the held input then walks.
    let start = h.state.player.position;
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::X,
            yaw: 0.,
        },
    ));
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::ChairStand));
    step(&mut h, Kind::ChairStand.ticks() - 1);
    assert_eq!(h.state.player.position, start);
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::ChairStand));
    step(&mut h, 20);
    assert_eq!(h.state.emote, None);
    assert_ne!(h.state.player.position, start);
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    ));
    // `/sitchair` while seated stands up as well.
    step(&mut h, 30);
    assert!(send(&mut h, Command::Emote(Kind::ChairSit)));
    assert!(!send(&mut h, Command::Emote(Kind::ChairSit)));
    assert!(send(&mut h, Command::Emote(Kind::ChairStand)));
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::ChairStand));
    step(&mut h, Kind::ChairStand.ticks());
    assert_eq!(h.state.emote, None);
}

#[test]
fn the_ground_sit_holds_until_moving_then_stands_before_walking() {
    use crate::emote::{Kind, Request};
    let mut h = idle_ranger();
    assert_eq!(Request::from_chat("/sit"), Some(Request::Sit));
    assert_eq!(h.state.emote_for(Request::Sit), Ok(Kind::SitDown));
    assert!(send(&mut h, Command::Emote(Kind::SitDown)));
    assert_eq!(h.state.emote_for(Request::Sit), Ok(Kind::SitUp));
    step(&mut h, Kind::SitDown.ticks());
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::SitHold));
    // The seated loop outlasts its own cycle.
    step(&mut h, Kind::SitHold.ticks() + 7);
    assert_eq!(
        h.state.emote.map(|e| (e.kind, e.elapsed)),
        Some((Kind::SitHold, 7))
    );
    // Moving stands up first; the held input then walks.
    let start = h.state.player.position;
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::X,
            yaw: 0.,
        },
    ));
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::SitUp));
    step(&mut h, Kind::SitUp.ticks() - 1);
    assert_eq!(h.state.player.position, start);
    step(&mut h, 20);
    assert_eq!(h.state.emote, None);
    assert_ne!(h.state.player.position, start);
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    ));
    // `/sit` while seated stands up as well; the hold and the stand are
    // never asked for from standing.
    step(&mut h, 30);
    assert!(!send(&mut h, Command::Emote(Kind::SitHold)));
    assert!(!send(&mut h, Command::Emote(Kind::SitUp)));
    assert!(send(&mut h, Command::Emote(Kind::SitDown)));
    assert!(!send(&mut h, Command::Emote(Kind::SitDown)));
    assert!(send(&mut h, Command::Emote(Kind::SitUp)));
    assert_eq!(h.state.emote.map(|e| e.kind), Some(Kind::SitUp));
    step(&mut h, Kind::SitUp.ticks());
    assert_eq!(h.state.emote, None);
    // A chair sit and a ground sit do not mix.
    assert!(send(&mut h, Command::Emote(Kind::SitDown)));
    assert!(!send(&mut h, Command::Emote(Kind::ChairStand)));
}

#[test]
fn emotes_are_taken_inside_the_mog_house() {
    use crate::emote::Kind;
    assert!(mog_house_actions::allowed_inside(Command::Emote(
        Kind::SitDown
    )));
    assert!(mog_house_actions::allowed_inside(Command::Emote(
        Kind::SitUp
    )));
    assert!(mog_house_actions::allowed_inside(Command::Emote(
        Kind::Wave
    )));
}
