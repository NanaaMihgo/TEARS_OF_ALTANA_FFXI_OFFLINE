//! Dancer Waltz consumers on an analytical Dancer career. Dancer stays gated.
use super::*;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn dancer(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    assert!(career
        .change_main(
            crate::jobs::Job::Dancer,
            crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap());
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.dancer_available = true;
    h.restore(cp).unwrap();
    h
}

#[test]
fn curing_waltz_spends_tp_heals_through_the_shared_heal_and_shares_its_recast() {
    use crate::dancer::Waltz;
    let mut h = dancer(50);
    h.state.tactical.weapon_skill_return(1000);
    h.state.health.hp = 10;
    let tp = h.state.tactical.amount();
    assert!(send(&mut h, Command::UseWaltz(Waltz::CuringWaltzII)));
    assert_eq!(h.state.tactical.amount(), tp - Waltz::CuringWaltzII.tp());
    assert!(h.state.health.hp > 10);
    assert!(
        !send(&mut h, Command::UseWaltz(Waltz::CuringWaltz)),
        "shared recast"
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert!(refuse.restore(cp).unwrap_err().contains("Dancer policy"));
    // Short of TP, below level or off-policy: refused, nothing paid.
    let mut poor = dancer(50);
    assert!(!send(&mut poor, Command::UseWaltz(Waltz::CuringWaltz)));
    assert!(!poor.state.dancer_state.used());
    let mut low = dancer(40);
    low.state.tactical.weapon_skill_return(1000);
    assert!(!send(&mut low, Command::UseWaltz(Waltz::CuringWaltzIII)));
    let r = Request {
        sequence: 2,
        command: Command::UseWaltz(Waltz::DivineWaltz),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn drain_samba_spends_tp_persists_and_returns_a_share_of_landed_melee() {
    use crate::dancer::Samba;
    let mut h = dancer(40);
    assert!(!send(&mut h, Command::UseSamba(Samba::DrainSamba)), "no TP");
    h.state.tactical.weapon_skill_return(1000);
    assert!(send(&mut h, Command::UseSamba(Samba::DrainSambaII)));
    assert_eq!(h.state.dancer_state.samba(), Some(Samba::DrainSambaII));
    assert!(
        !send(&mut h, Command::UseSamba(Samba::DrainSamba)),
        "recast"
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert_eq!(dancer_actions::drain_percent(&h.state.dancer_state), 15);
    // A level-75 Dancer with a knife engages; a landed hit at reduced HP
    // drains back.
    let mut h = dancer(75);
    h.state.tactical.weapon_skill_return(1000);
    assert!(send(&mut h, Command::UseSamba(Samba::DrainSambaIII)));
    assert!(h
        .state
        .inventory
        .add(crate::inventory::Item::BronzeKnife, 1));
    assert!(send(
        &mut h,
        Command::EquipWeapon(Some(crate::inventory::Item::BronzeKnife))
    ));
    h.state.health.hp = crate::resources::caps(h.state.career).hp / 2;
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    let mut drained = false;
    for _ in 0..6000 {
        h.advance(1. / 60.).unwrap();
        if h.state.battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                crate::battle::Kind::Healed {
                    source: crate::battle::Source::Strike,
                    ..
                }
            )
        }) {
            drained = true;
            break;
        }
        if h.state.health.hp == 0 {
            break;
        }
    }
    assert!(drained, "an actual landed hit drained HP back");
    // A KO ends the Samba; its recast stays.
    h.state.health.hp = 0;
    dancer_actions::tick(&mut h.state);
    assert_eq!(h.state.dancer_state.samba(), None);
}

#[test]
fn quickstep_lowers_the_engaged_enemys_shared_evasion_and_grants_a_finishing_move() {
    use crate::dancer::Step;
    let mut h = dancer(75);
    h.state.tactical.weapon_skill_return(3000);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let round = h.state.practice.unwrap();
    let before = crate::physical::enemy(&h.state, round).evasion;
    let tp = h.state.tactical.amount();
    // Steps can miss on the shared draw; keep stepping until one lands.
    let mut landed = false;
    for _ in 0..10 {
        while h.state.dancer_state.step_recast() > 0 {
            h.advance(1. / 60.).unwrap();
        }
        if !send(&mut h, Command::UseStep(Step::Quickstep)) {
            break;
        }
        if h.state.dancer_state.step().is_some() {
            landed = true;
            break;
        }
    }
    assert!(landed, "a Quickstep landed");
    assert!(h.state.tactical.amount() < tp, "TP paid");
    let round = h.state.practice.unwrap();
    let after = crate::physical::enemy(&h.state, round).evasion;
    assert_eq!(after, before.saturating_sub(5));
    assert_eq!(h.state.dancer_state.finishing_moves(), 1);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // No engaged target: refused.
    let mut idle = dancer(75);
    idle.state.tactical.weapon_skill_return(1000);
    assert!(!send(&mut idle, Command::UseStep(Step::Quickstep)));
    let r = Request {
        sequence: 8,
        command: Command::UseStep(Step::BoxStep),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn desperate_flourish_spends_a_finishing_move_into_the_shared_control_store() {
    use crate::dancer::{Flourish, Step};
    let mut h = dancer(75);
    h.state.tactical.weapon_skill_return(3000);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    assert!(
        !send(&mut h, Command::UseFlourish(Flourish::DesperateFlourish)),
        "no Finishing Move"
    );
    // Earn Finishing Moves with Steps.
    for _ in 0..20 {
        if h.state.dancer_state.finishing_moves() >= 3 {
            break;
        }
        while h.state.dancer_state.step_recast() > 0 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(send(&mut h, Command::UseStep(Step::Quickstep)));
    }
    let moves = h.state.dancer_state.finishing_moves();
    assert!(moves >= 1);
    let mut applied_any = false;
    let mut spent = 0;
    while h.state.dancer_state.finishing_moves() > 0 {
        assert!(send(
            &mut h,
            Command::UseFlourish(Flourish::DesperateFlourish)
        ));
        spent += 1;
        let applied = h
            .state
            .battle
            .entries()
            .iter()
            .rev()
            .find_map(|e| match e.kind {
                crate::battle::Kind::FlourishResolved { applied, .. } => Some(applied),
                _ => None,
            });
        if applied == Some(true) {
            applied_any = true;
            break;
        }
    }
    assert!(spent >= 1);
    assert_eq!(h.state.dancer_state.finishing_moves(), moves - spent);
    let gravity = h
        .state
        .mixed
        .control
        .buffs(&h.state.battle_group.controls, 0x0107c006)
        .iter()
        .any(|b| b.spell == Some(crate::spellbook::Spell::Gravity));
    assert_eq!(gravity, applied_any, "the store agrees with the log");
    let r = Request {
        sequence: 4,
        command: Command::UseFlourish(Flourish::ViolentFlourish),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn trance_makes_waltzes_and_steps_free_and_shares_the_two_hour_special() {
    use crate::dancer::Waltz;
    let mut h = dancer(50);
    h.state.health.hp = 10;
    assert!(
        !send(&mut h, Command::UseWaltz(Waltz::CuringWaltz)),
        "no TP"
    );
    assert!(send(&mut h, Command::UseTrance));
    assert_eq!(
        h.state.shared_special_recast(),
        crate::dancer::TRANCE_RECAST
    );
    assert!(
        send(&mut h, Command::UseWaltz(Waltz::CuringWaltz)),
        "free under Trance"
    );
    assert_eq!(h.state.tactical.amount(), 0);
    assert!(h.state.health.hp > 10);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Another job's two-hour special blocks Trance.
    let mut both = dancer(50);
    both.state.ninja_runtime.pay_mijin();
    assert!(!send(&mut both, Command::UseTrance));
    let r = Request {
        sequence: 1,
        command: Command::UseTrance,
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn chocobo_jig_lengthens_the_actual_movement_stride_and_restores() {
    let walk = |jig: bool| {
        let mut h = dancer(60);
        if jig {
            assert!(send(&mut h, Command::UseChocoboJig));
        }
        let start = h.state.player.position;
        assert!(send(
            &mut h,
            Command::Input {
                movement: glam::Vec2::new(0., 1.),
                yaw: 0.,
            }
        ));
        for _ in 0..30 {
            h.advance(1. / 60.).unwrap();
        }
        (h.state.player.position.xz() - start.xz()).length()
    };
    let (plain, jig) = (walk(false), walk(true));
    assert!(plain > 0.);
    assert!(jig > plain * 1.2, "plain {plain} jig {jig}");
    let mut h = dancer(60);
    assert!(send(&mut h, Command::UseChocoboJig));
    assert!(!send(&mut h, Command::UseChocoboJig), "recast");
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(!send(&mut dancer(54), Command::UseChocoboJig), "level 55");
}

#[test]
fn dancer_merits_shorten_waltz_recast_raise_step_accuracy_and_refund() {
    use crate::dancer::{Merit, Waltz};
    let mut h = dancer(75);
    assert!(
        !send(&mut h, Command::SpendDancerMerit(Merit::FanDance)),
        "no points"
    );
    h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 12);
    let points = h.state.merits.points();
    for _ in 0..5 {
        assert!(send(&mut h, Command::SpendDancerMerit(Merit::FanDance)));
    }
    assert!(
        !send(&mut h, Command::SpendDancerMerit(Merit::SaberDance)),
        "group 2 total"
    );
    for _ in 0..5 {
        assert!(send(&mut h, Command::SpendDancerMerit(Merit::StepAccuracy)));
    }
    assert!(
        !send(&mut h, Command::SpendDancerMerit(Merit::StepAccuracy)),
        "row cap"
    );
    assert_eq!(h.state.dancer_state.step_accuracy(), 15);
    assert_eq!(h.state.merits.points(), points - 10);
    // A real Waltz: the shared recast is 25% shorter.
    h.state.tactical.weapon_skill_return(1000);
    h.state.health.hp = 10;
    assert!(send(&mut h, Command::UseWaltz(Waltz::CuringWaltz)));
    assert_eq!(
        h.state.dancer_state.waltz_recast(),
        crate::dancer::WALTZ_RECAST - crate::dancer::WALTZ_RECAST / 20 * 5
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.dancer_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(send(&mut h, Command::RespecDancerMerits));
    assert_eq!(h.state.merits.points(), points);
    assert_eq!(h.state.dancer_state.merits_spent(), 0);
    let mut low = dancer(60);
    low.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2);
    assert!(!send(
        &mut low,
        Command::SpendDancerMerit(Merit::StepAccuracy)
    ));
    let r = Request {
        sequence: 1,
        command: Command::SpendDancerMerit(Merit::SaberDance),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

/// The Dancer at the authored Endracion quest placement (synthetic
/// Southern San d'Oria binding; analytical), as the Blue Mage fixture.
fn at_endracion(level: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let mut h = dancer(level);
    // The artifact hoop is saved ranged content (catalog and RSK1 rules).
    h.state.ranged_available = true;
    h.state.defenses_available = true;
    h.state.combat_families_available = true;
    let career = h.state.career;
    let skills = &mut h.state.tactical.skills;
    skills.adopt_extension(career, true).unwrap();
    skills.adopt_defense(career, true).unwrap();
    skills.adopt_ranged(career, true).unwrap();
    let area = h.state.area.as_ref().unwrap();
    let binding = Binding {
        scene: crate::campaign::SOUTHERN_SAN_DORIA,
        area_ordinal: 230,
        ..area.binding()
    };
    let actors = vec![Actor {
        id: 0x010e6061,
        source_row: 1,
        name: "Endracion".into(),
        home: Vec3::new(0., 0., 2.),
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    }];
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|actor| Npc {
            id: actor.id,
            name: actor.name.clone(),
            position: actor.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.player.position = Vec3::ZERO;
    h
}

#[test]
fn a_level_40_dancer_earns_the_war_hoop_once_at_the_quest_placement() {
    use crate::{artifact_chains::Piece, inventory::Item, loadout::Slot};
    let mut h = at_endracion(40);
    assert_eq!(h.state.dancer_artifact_blocker(Piece::Weapon), None);
    assert!(send(&mut h, Command::ClaimDancerArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::WarHoop), 1);
    assert!(h.state.dancer_state.artifact_claimed(Piece::Weapon));
    assert!(!send(&mut h, Command::ClaimDancerArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::WarHoop), 1);
    // The hoop occupies Range, never Main, and throws as a returning weapon.
    assert!(!crate::loadout::supports_slot(Slot::Main, Item::WarHoop));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::WarHoop),
        }
    ));
    assert_eq!(h.state.inventory.equipped(Slot::Range), Some(Item::WarHoop));
    let shot = crate::ranged_gear::shot(Some(Item::WarHoop), None, h.state.career).unwrap();
    assert_eq!(shot.skill, crate::melee_skills::Skill::Throwing);
    assert_eq!(shot.launcher_delay, 286);
    let cp = h.checkpoint();
    let mut cold = at_endracion(40);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert_eq!(
        at_endracion(39)
            .state
            .dancer_artifact_blocker(Piece::Weapon),
        Some("Main job level is below this Dancer artifact")
    );
    let r = Request {
        sequence: 5,
        command: Command::ClaimDancerArtifact(Piece::Head),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn dancer_artifacts_need_the_policy_route_and_level_and_never_duplicate() {
    use crate::artifact_chains::Piece;
    // Level 40 is below every armor piece; the hostile fixture is no
    // artifact area.
    let mut h = dancer(40);
    assert!(h.state.dancer_artifact_blocker(Piece::Weapon).is_some());
    assert!(!send(&mut h, Command::ClaimDancerArtifact(Piece::Feet)));
    assert_eq!(
        at_endracion(55).state.dancer_artifact_blocker(Piece::Feet),
        Some("Main job level is below this Dancer artifact")
    );
    let mut no_ranged = at_endracion(40);
    no_ranged.state.ranged_available = false;
    assert_eq!(
        no_ranged.state.dancer_artifact_blocker(Piece::Weapon),
        Some("Adopt complete ranged rules first")
    );
    let mut off = dancer(40);
    off.state.dancer_available = false;
    assert_eq!(
        off.state.dancer_artifact_blocker(Piece::Feet),
        Some("This catalog lacks the Dancer policy")
    );
    // A claimed piece persists through the DNC1 record and refuses again.
    let mut rt = h.state.dancer_state;
    assert!(rt.claim_artifact(Piece::Feet));
    assert_eq!(
        crate::dancer::State::decode(&rt.encode().unwrap()).unwrap(),
        rt
    );
    h.state.dancer_state = rt;
    assert_eq!(
        h.state.dancer_artifact_blocker(Piece::Feet),
        Some("This Dancer artifact is already earned")
    );
    let cp = h.checkpoint();
    let mut cold = dancer(40);
    cold.restore(cp.clone()).unwrap();
    assert!(cold.state.dancer_state.artifact_claimed(Piece::Feet));
}

#[test]
fn dancer_subtle_blow_trait_reaches_the_shared_player_subtle_blow() {
    let low = dancer(4);
    let high = dancer(75);
    assert_eq!(crate::dancer::subtle_blow(low.state.career), 0);
    assert_eq!(crate::dancer::subtle_blow(high.state.career), 15);
    assert_eq!(
        super::player_subtle_blow(&high.state),
        super::player_subtle_blow(&low.state) + 15
    );
}
