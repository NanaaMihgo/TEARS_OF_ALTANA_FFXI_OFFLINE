//! Actual command/impact acceptance in a bounded resource laboratory. Prior
//! progression, named quest victory receipts, skill training and resources are
//! explicit fixture inputs; no landed damage, proc, death or Won is injected.
//! These tests do not claim a native route playthrough or disk CAS coverage.
use super::puppetmaster_auxiliary_acceptance_tests as aux;
use super::*;
use crate::{
    area::{Actor, Definition, Role},
    artifact_chains::Piece,
    attributes::Attribute,
    inventory::Item,
    loadout::Slot,
    pets::{Recipient, Status, Target},
    puppetmaster::Ability,
    puppetmaster_damage::{DamageFlavor, PacketRole, PhysicalForm},
    puppetmaster_effects::AttackKind,
    puppetmaster_gear as gear, puppetmaster_gear_effects as pge,
    puppetmaster_toolkit::NativeSpell,
    spellbook::Spell,
    weapon_skills::Id,
};
use std::sync::Arc;

const PRIEST: u32 = 0x0109719f;
fn send(h: &mut Authority, command: Command) -> bool {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    let bytes = request.encode().unwrap();
    if command == Command::AdoptPuppetmasterGearEffects {
        assert_eq!(bytes[9], 197);
    }
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    h.receive(&bytes).unwrap()
}
fn base() -> Authority {
    let mut h = aux::base();
    h.state.puppetmaster_gear_effects_available = true; // trusted complete policy fixture
    h
}
fn adopted() -> Authority {
    let mut h = base();
    assert!(send(&mut h, Command::AdoptPuppetmasterGearEffects));
    h
}
fn equip(h: &mut Authority, slot: Slot, item: Option<Item>) {
    // Bag copies here are analytical owned-gear inputs. The separate acquisition
    // case proves actual source payment/report/duplicate behavior.
    if let Some(item) = item {
        if h.state.inventory.count(item) == 0 {
            assert!(h.state.inventory.add(item, 1));
        }
    }
    if h.state.inventory.equipped(slot) != item {
        assert_eq!(
            h.state.slot_equipment_blocker(slot, item),
            None,
            "actual equipment readiness for {slot:?} {item:?} at level{}",
            crate::melee_skills::career_level(h.state.career),
        );
        assert!(
            send(h, Command::EquipSlot { slot, item }),
            "{slot:?} {item:?}"
        );
    }
}
fn activate(h: &mut Authority) {
    equip(h, Slot::Range, Some(Item::Animator));
    assert_eq!(
        h.state.puppetmaster_ability_blocker(Ability::Activate),
        None
    );
    assert!(send(h, Command::UsePuppetmasterAbility(Ability::Activate)));
    let (scene, population) = pet_actions::scene(&h.state);
    let position = h.state.player.position + Vec3::X;
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, position, 0.));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_toolkit_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_gear_effects_actions::reconcile(&mut h.state);
}
fn train_magic(h: &mut Authority) {
    // Finite learned-skill eligibility input, not a claim of ordinary skilling.
    for _ in 0..225 {
        h.state.puppetmaster.award_skill(2, 75);
    }
}
fn begin_cure(h: &mut Authority) {
    train_magic(h);
    assert!(puppetmaster_toolkit_actions::begin_spell(
        &mut h.state,
        false,
        NativeSpell::Common(Spell::Cure),
        Target::Friendly(Recipient::Player)
    )
    .unwrap());
    assert!(h.state.pets.player().pending().is_some());
    assert!(h.state.puppetmaster_toolkit.player.pending.is_some());
}
fn finish_spell(h: &mut Authority) {
    let ticks = h.state.pets.player().pending().unwrap().remaining;
    // Advance real paid PET/PTK clocks, with autonomous selection excluded.
    for _ in 0..ticks {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
        puppetmaster_actions::tick(&mut h.state).unwrap();
        puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
        puppetmaster_toolkit_actions::tick(&mut h.state).unwrap();
        puppetmaster_gear_effects_actions::tick(&mut h.state);
    }
    let source = h.state.pets.player();
    let paid = h.state.pets.player_mut().take_ready_action().unwrap();
    assert!(puppetmaster_actions::impact(&mut h.state, false, source, paid).unwrap());
}
fn ws(h: &mut Authority, tp: u16) {
    // One finite external TP allocation per fork; ordinary TP farming is not
    // simulated. Actual payment and real damage are always authoritative.
    let amount = tp.checked_sub(h.state.tactical.amount()).unwrap();
    h.state.tactical.weapon_skill_return(amount);
    h.state.battle = Default::default();
    assert_eq!(h.state.weapon_skill_blocker(Id::PupShoulderTackle), None);
    assert!(send(h, Command::UseWeaponSkill(Id::PupShoulderTackle)));
    assert!(h.state.tactical.amount() < 1000);
}
fn supplier(h: &mut Authority) {
    let area = h.state.area.as_ref().unwrap();
    let mut actors = area.actors().to_vec();
    if !actors.iter().any(|a| a.id == gear::SUPPLIER) {
        actors.push(Actor {
            id: gear::SUPPLIER,
            source_row: 128,
            name: "Valeriano".into(),
            home: Vec3::new(1., 0., 0.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        });
    }
    let area = Arc::new(Definition::new_with_spawn(area.binding(), actors, Vec3::ZERO).unwrap());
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
}

#[test]
fn puppetmaster_gear_effects_wire197_quiet_source_and_no_resource_grant() {
    let mut h = base();
    let inventory = h.state.inventory;
    let health = h.state.health;
    let mp = h.state.magic.mana;
    let rewards = h.state.puppetmaster_rewards;
    let recasts = h.state.puppetmaster;
    assert!(send(&mut h, Command::AdoptPuppetmasterGearEffects));
    assert_eq!(h.state.inventory, inventory);
    assert_eq!(h.state.health, health);
    assert_eq!(h.state.magic.mana, mp);
    assert_eq!(h.state.puppetmaster_rewards, rewards);
    assert_eq!(h.state.puppetmaster, recasts);
    assert!(h.state.puppetmaster_gear_effects.adopted());
    assert!(!send(&mut h, Command::AdoptPuppetmasterGearEffects));
    let request = Request {
        sequence: 1,
        command: Command::AdoptPuppetmasterGearEffects,
    };
    let bytes = request.encode().unwrap();
    for index in 20..32 {
        let mut bad = bytes;
        bad[index] = 1;
        assert!(Request::decode(&bad).is_err());
    }
    // re794: opcode 255 is the merit menu; an unknown merit is refused.
    let mut bad = bytes;
    bad[9] = 255;
    bad[21..23].copy_from_slice(&274u16.to_le_bytes());
    assert!(Request::decode(&bad).is_err());
    for condition in 0..4 {
        let mut bad = base();
        match condition {
            0 => bad.state.player.position += Vec3::X * 30.,
            1 => bad.state.puppetmaster_gear_effects_available = false,
            2 => bad.state.puppetmaster_toolkit = Default::default(),
            _ => bad.state.paused = true,
        }
        let before = bad.state.inventory;
        assert!(!send(&mut bad, Command::AdoptPuppetmasterGearEffects));
        assert!(!bad.state.puppetmaster_gear_effects.adopted());
        assert_eq!(bad.state.inventory, before);
    }
}

#[test]
fn puppetmaster_gear_effects_actual_af_reports_commissions_and_animator_purchase() {
    // Independent legal main66 source fixture, before the PUP75 trial. No final
    // trial outcome is manufactured while rebuilding artifact prerequisites.
    let mut h = puppetmaster_trial_source_actions::test_fixture();
    h.state.wallet = crate::currency::Wallet::default().prepare();
    assert!(h.state.wallet.credit(90_000));
    h.state.puppetmaster_rewards = Default::default();
    h.state
        .puppetmaster_rewards
        .acquire_component(crate::puppetmaster_rewards::Component::Starter)
        .unwrap();
    for piece in [Piece::Weapon, Piece::Legs, Piece::Head] {
        let step = gear::step(piece);
        // The actual accept/report commands surround an explicitly seeded
        // named-victory receipt. No claim of fighting that route is made here.
        assert!(send(&mut h, Command::ClaimPuppetmasterArtifact(piece)));
        h.state.clock.tick();
        assert!(h
            .state
            .puppetmaster_rewards
            .record_victory(step.area, step.actor, h.state.clock.ticks())
            .unwrap());
        assert!(send(&mut h, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(h.state.inventory.count(step.item), 1);
        assert!(!send(&mut h, Command::ClaimPuppetmasterArtifact(piece)));
    }
    supplier(&mut h);
    for piece in [Piece::Body, Piece::Hands, Piece::Feet] {
        let step = gear::step(piece);
        let before = h.state.wallet.gil();
        assert!(send(&mut h, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(h.state.wallet.gil(), before - step.price);
        assert_eq!(h.state.inventory.count(step.item), 1);
        assert!(!send(&mut h, Command::ClaimPuppetmasterArtifact(piece)));
        assert_eq!(h.state.wallet.gil(), before - step.price);
    }
    // Initial lost-control-item condition: ordinary source repurchase pays its
    // real cost; it does not grant Starter or an upgraded animator for free.
    equip(&mut h, Slot::Range, None);
    assert!(h.state.inventory.remove(Item::Animator, 1));
    let row = gear::supply(Item::Animator).unwrap();
    let before = h.state.wallet.gil();
    assert!(send(&mut h, Command::BuyPuppetmasterSupply(Item::Animator)));
    assert_eq!(h.state.wallet.gil(), before - row.price);
    assert_eq!(h.state.inventory.count(Item::Animator), 1);
    // A full bag takes no more.
    let room = h.state.inventory.capacity() - h.state.inventory.used();
    assert!(h.state.inventory.add(Item::Animator, room as u16));
    assert!(!send(
        &mut h,
        Command::BuyPuppetmasterSupply(Item::Animator)
    ));
}

#[test]
fn puppetmaster_gear_effects_actual_equip_stats_caps_and_removal_never_refill() {
    let mut h = adopted();
    let attrs = h.state.player_attributes();
    let caps = h.state.resource_caps();
    let hp = h.state.health.hp;
    for (slot, item) in [
        (Slot::Head, Item::PuppetryTaj),
        (Slot::Body, Item::PuppetryTobe),
        (Slot::Hands, Item::PuppetryDastanas),
        (Slot::Legs, Item::PuppetryChuridars),
        (Slot::Feet, Item::PuppetryBabouches),
    ] {
        equip(&mut h, slot, Some(item));
    }
    assert_eq!(
        h.state.health.hp, hp,
        "equipping extra maximum HP never heals"
    );
    assert_eq!(h.state.resource_caps().hp, caps.hp + 55);
    for (attribute, extra) in [
        (Attribute::Strength, 3),
        (Attribute::Dexterity, 3),
        (Attribute::Agility, 3),
        (Attribute::Mind, 3),
        (Attribute::Charisma, 3),
    ] {
        assert_eq!(
            h.state.player_attributes().get(attribute),
            attrs.get(attribute) + extra
        );
    }
    activate(&mut h);
    let p = h.state.pets.player();
    let old_hp = p.hp();
    let old_mp = p.mp();
    let initial = puppetmaster_actions::effective_caps(&h.state, p);
    equip(&mut h, Slot::Range, Some(Item::AnimatorPlusOne));
    let larger = puppetmaster_actions::effective_caps(&h.state, h.state.pets.player());
    assert_eq!((larger.hp - initial.hp, larger.mp - initial.mp), (50, 50));
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().mp()),
        (old_hp, old_mp)
    );
    assert_eq!(
        h.state.player_attributes().get(Attribute::Dexterity),
        attrs.get(Attribute::Dexterity) + 7
    );
    equip(&mut h, Slot::Body, None);
    equip(&mut h, Slot::Range, Some(Item::Animator));
    let smaller = puppetmaster_actions::effective_caps(&h.state, h.state.pets.player());
    assert!(h.state.pets.player().hp() <= smaller.hp && h.state.pets.player().mp() <= smaller.mp);
    assert!(h.state.pets.player().hp() <= old_hp);
    let encoded = h.checkpoint();
    assert_eq!(
        encoded.puppetmaster_gear_effects,
        h.state.puppetmaster_gear_effects
    );
}

#[test]
fn puppetmaster_gear_effects_actual_maneuver_capture_survives_swap_and_consumption() {
    let mut h = adopted();
    activate(&mut h);
    equip(&mut h, Slot::Hands, Some(Item::PuppetryDastanas));
    let original = pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap();
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    let generation = h.state.pets.player().generation();
    assert_eq!(h.state.puppetmaster_gear_effects.captures()[2].bonus, 1);
    let enhanced = pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap();
    assert_eq!(
        enhanced.stats.get(Attribute::Strength),
        original.stats.get(Attribute::Strength) + 7
    );
    equip(&mut h, Slot::Hands, None);
    assert_eq!(
        pet_actions::fighter_with_effects(&h.state, h.state.pets.player())
            .unwrap()
            .stats,
        enhanced.stats,
        "paid attribute survives unequip"
    );
    assert_eq!(
        puppetmaster_effects_actions::consume(&mut h.state.puppetmaster.player, 0, 1),
        1
    );
    puppetmaster_gear_effects_actions::reconcile(&mut h.state);
    assert_eq!(
        h.state.puppetmaster_gear_effects.captures(),
        [pge::Capture::default(); 3]
    );
    assert_eq!(h.state.puppetmaster_gear_effects.generation(), generation);
    assert_eq!(
        pet_actions::fighter_with_effects(&h.state, h.state.pets.player())
            .unwrap()
            .stats,
        original.stats
    );
}

#[test]
fn puppetmaster_gear_effects_actual_overload_boundary_admits_only_equipped_glove_capture() {
    let mut base = adopted();
    activate(&mut base);
    // Explicit burden initial condition isolates the real producer's threshold;
    // no maneuver, overload outcome or capture is inserted by this fixture.
    base.state.puppetmaster.player.burdens[0] = 80;
    let mut glove = aux::fork(&base);
    equip(&mut glove, Slot::Hands, Some(Item::PuppetryDastanas));
    assert!(send(
        &mut base,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    assert!(send(
        &mut glove,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    assert_eq!(base.state.puppetmaster.player.burdens[0], 105);
    assert_eq!(glove.state.puppetmaster.player.burdens[0], 105);
    assert!(base.state.puppetmaster.player.overload > 0);
    assert_eq!(glove.state.puppetmaster.player.overload, 0);
    assert_eq!(base.state.puppetmaster.player.stacks(0), 0);
    assert_eq!(glove.state.puppetmaster.player.stacks(0), 1);
    assert_eq!(
        base.state.puppetmaster_gear_effects.captures(),
        [pge::Capture::default(); 3]
    );
    assert_eq!(glove.state.puppetmaster_gear_effects.captures()[2].bonus, 1);
}

#[test]
fn puppetmaster_gear_effects_actual_repair_pays_oil_and_cleanses_one_supported_status() {
    let mut h = adopted();
    activate(&mut h);
    equip(&mut h, Slot::Feet, Some(Item::PuppetryBabouches));
    equip(&mut h, Slot::Ammo, Some(Item::decode(18731).unwrap()));
    // Explicit initial ailment preconditions; Repair is the actual paid producer
    // of the asserted removal, and does not heal HP immediately.
    h.state
        .pets
        .player_mut()
        .apply_status(Status::Petrify, 600, 0);
    h.state
        .pets
        .player_mut()
        .apply_status(Status::Silence, 600, 0);
    h.state
        .pets
        .player_mut()
        .apply_status(Status::Poison, 600, 5);
    let hp = h.state.pets.player().hp();
    let mp = h.state.pets.player().mp();
    let oil = h.state.inventory.count(Item::decode(18731).unwrap());
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Repair)
    ));
    assert_eq!(
        h.state.inventory.count(Item::decode(18731).unwrap()),
        oil - 1
    );
    assert_eq!(h.state.pets.player().remaining(Status::Petrify), 0);
    assert_eq!(h.state.pets.player().remaining(Status::Silence), 600);
    assert_eq!(h.state.pets.player().remaining(Status::Poison), 600);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().mp()),
        (hp, mp)
    );
    let paid = h.state.puppetmaster.player.repair;
    assert_eq!(
        (paid.power, paid.phase, paid.remaining, paid.oil),
        (10, 180, 5400, 18731)
    );
    assert!(!send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Repair)
    ));
    assert_eq!(h.state.puppetmaster.player.repair, paid);
}

#[test]
fn puppetmaster_gear_effects_actual_paid_cure_live_legs_at_impact() {
    let mut h = adopted();
    activate(&mut h);
    // Initial missing HP guarantees room for the full ordinary Cure amount.
    h.state.health.hp = h.state.health.hp.saturating_sub(200);
    let before_hp = h.state.health.hp;
    let before_mp = h.state.pets.player().mp();
    begin_cure(&mut h);
    let paid_mp = h.state.pets.player().mp();
    assert!(paid_mp < before_mp);
    let mut plain = aux::fork(&h);
    let mut legs = aux::fork(&h);
    // Equip at impact through the real slot command, without replacing or
    // clearing either actual paid spell receipt to make equipment acceptable.
    equip(&mut legs, Slot::Legs, Some(Item::PuppetryChuridars));
    assert_eq!(
        legs.state.pets.player().pending(),
        h.state.pets.player().pending()
    );
    finish_spell(&mut plain);
    finish_spell(&mut legs);
    let normal = plain.state.health.hp - before_hp;
    assert!(normal > 0);
    assert_eq!(
        legs.state.health.hp - before_hp,
        (u32::from(normal) * 105 / 100) as u16
    );
    assert_eq!(plain.state.pets.player().mp(), paid_mp);
    assert_eq!(legs.state.pets.player().mp(), paid_mp);
}

fn injury(h: &mut Authority, amount: u16, role: PacketRole, retaliation: bool) -> u16 {
    let target = Target::Friendly(h.state.pets.player().recipient().unwrap());
    puppetmaster_feedback_actions::packet_v2(
        &mut h.state,
        Target::Enemy(PRIEST),
        target,
        amount,
        false,
        0,
        AttackKind::Melee,
        retaliation,
        false,
        DamageFlavor::Physical(PhysicalForm::Blunt),
        role,
    )
    .unwrap()
    .actual
}
#[test]
fn puppetmaster_gear_effects_actual_injury_cancel_uses_one_draw_without_refund() {
    let mut base = adopted();
    aux::native(&mut base);
    activate(&mut base);
    base.state.health.hp = base.state.health.hp.saturating_sub(200);
    begin_cure(&mut base);
    let paid_mp = base.state.pets.player().mp();
    let paid_tp = base.state.pets.player().tp();
    let recovery = base.state.pets.player().recovery();
    let mut stream = base.state.tactical.skills;
    let mut observed = false;
    for _ in 0..256 {
        let mut quote = stream;
        let hit25 = quote.roll(25);
        let mut low = stream;
        let hit15 = low.roll(15);
        if hit25 && !hit15 {
            for role in [PacketRole::Primary, PacketRole::Additional] {
                let mut nolegs = aux::fork(&base);
                let mut legs = aux::fork(&base);
                equip(&mut legs, Slot::Legs, Some(Item::PuppetryChuridars));
                nolegs.state.tactical.skills = stream;
                legs.state.tactical.skills = stream;
                assert!(injury(&mut nolegs, 20, role, false) > 0);
                assert!(injury(&mut legs, 20, role, false) > 0);
                assert!(nolegs.state.pets.player().pending().is_none());
                assert!(nolegs.state.puppetmaster_toolkit.player.pending.is_none());
                assert!(legs.state.pets.player().pending().is_some());
                assert_eq!(nolegs.state.tactical.skills, quote);
                assert_eq!(legs.state.tactical.skills, quote);
                assert_eq!(
                    (
                        nolegs.state.pets.player().mp(),
                        nolegs.state.pets.player().tp()
                    ),
                    (paid_mp, paid_tp)
                );
                assert_eq!(nolegs.state.pets.player().recovery(), recovery);
            }
            observed = true;
            break;
        }
        stream.roll(100);
    }
    assert!(observed, "finite saved stream must distinguish25 from15");
    for (amount, role, retaliation) in [
        (0, PacketRole::Primary, false),
        (20, PacketRole::Retaliation, true),
        (20, PacketRole::Skillchain, false),
    ] {
        let mut h = aux::fork(&base);
        let before = h.state.tactical.skills;
        injury(&mut h, amount, role, retaliation);
        assert_eq!(h.state.tactical.skills, before);
        assert!(h.state.pets.player().pending().is_some());
    }
    let mut dead = aux::fork(&base);
    let before = dead.state.tactical.skills;
    injury(&mut dead, u16::MAX, PacketRole::Primary, false);
    assert!(!dead.state.pets.player().alive());
    assert_eq!(dead.state.tactical.skills, before, "KO has no injury roll");
}

// Actual full-owner Rest1200/600, disk Continue and travel acceptance belongs
// to the host PGE cases. The pure module separately proves exact clock/codec
// behavior; no standalone core ancestor fixture is claimed as verified here.

#[test]
fn puppetmaster_gear_effects_actual_shoulder_anchors_npc_pet_one_draw_and_legacy() {
    for pet in [false, true] {
        for tp in [1000, 2000, 3000] {
            let mut base = adopted();
            aux::native(&mut base);
            let recipient = if pet {
                let r = aux::hostile_pet(&mut base, PRIEST, false);
                if let Recipient::HostilePet { owner, generation } = r {
                    assert!(send(
                        &mut base,
                        Command::SelectHostilePet { owner, generation }
                    ));
                }
                Some(r)
            } else {
                None
            };
            let mut stream = base.state.tactical.skills;
            let mut success = false;
            let mut failure = false;
            for _ in 0..256 {
                let mut actual = aux::fork(&base);
                let mut legacy = aux::fork(&base);
                actual.state.tactical.skills = stream;
                legacy.state.tactical.skills = stream;
                legacy.state.puppetmaster_gear_effects = Default::default();
                let hp = if pet {
                    base.state.pets.hostile().hp()
                } else {
                    base.state.practice.unwrap().enemy_hp
                };
                ws(&mut legacy, tp);
                ws(&mut actual, tp);
                let remaining = if pet {
                    actual.state.pets.hostile().hp()
                } else {
                    actual.state.practice.unwrap().enemy_hp
                };
                if remaining > 0 && remaining < hp {
                    let mut expected = legacy.state.tactical.skills;
                    let proc = expected.roll(pge::shoulder_chance(tp));
                    assert_eq!(
                        actual.state.tactical.skills, expected,
                        "exactly one post-contact draw"
                    );
                    let stunned = if let Some(r) = recipient {
                        assert_eq!(actual.state.pets.hostile().recipient(), Some(r));
                        actual.state.pets.hostile().remaining(Status::Stun) > 0
                    } else {
                        actual
                            .state
                            .mixed
                            .control
                            .stunned(&actual.state.battle_group.controls, PRIEST)
                    };
                    assert_eq!(stunned, proc);
                    assert_eq!(
                        actual.state.tactical.amount(),
                        legacy.state.tactical.amount()
                    );
                    if pet {
                        assert_eq!(
                            actual.state.pets.hostile().hp(),
                            legacy.state.pets.hostile().hp()
                        );
                        assert_eq!(legacy.state.pets.hostile().remaining(Status::Stun), 120);
                    } else {
                        assert_eq!(
                            actual.state.practice.unwrap().enemy_hp,
                            legacy.state.practice.unwrap().enemy_hp
                        );
                        assert!(legacy
                            .state
                            .mixed
                            .control
                            .stunned(&legacy.state.battle_group.controls, PRIEST));
                    }
                    success |= proc;
                    failure |= !proc;
                } else {
                    assert_eq!(
                        actual.state.tactical.skills, legacy.state.tactical.skills,
                        "miss/zero/lethal has no effect draw"
                    );
                }
                if success && failure {
                    break;
                }
                stream.roll(100);
            }
            assert!(
                success && failure,
                "bounded real Shoulder contacts must show both TP{tp} outcomes pet{pet}"
            );
        }
    }
}

#[test]
fn puppetmaster_gear_effects_actual_shoulder_finishing_hit_has_no_proc_draw() {
    let mut h = adopted();
    // Existing actual level2/HP60 Ronfaure rabbit. The separate native72/PET
    // anchor case proves nonlethal procs; this finite real foe isolates KO.
    const FINISHING_FOE: u32 = 0x01064007;
    puppetmaster_stringing_acceptance_tests::native(&mut h, FINISHING_FOE, 100);
    // Bounded external TP laboratory: each next encounter state comes only from
    // the preceding actual paid contact; no enemy HP or outcome is injected.
    let mut finished = false;
    for _ in 0..32 {
        let mut legacy = aux::fork(&h);
        legacy.state.puppetmaster_gear_effects = Default::default();
        let before = h.state.practice.unwrap().enemy_hp;
        ws(&mut legacy, 1000);
        ws(&mut h, 1000);
        let remaining = h.state.practice.unwrap().enemy_hp;
        assert_eq!(remaining, legacy.state.practice.unwrap().enemy_hp);
        if remaining == 0 {
            assert!(before > 0);
            assert_eq!(h.state.tactical.skills, legacy.state.tactical.skills);
            assert!(!h
                .state
                .mixed
                .control
                .stunned(&h.state.battle_group.controls, FINISHING_FOE));
            finished = true;
            break;
        }
        aux::lab_ticks(&mut h, 60);
    }
    assert!(
        finished,
        "finite actual paid Shoulder contacts must defeat the native foe"
    );
}
