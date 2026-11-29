//! Optional adaptive damage uses actual typed packets and independent Volt RNG.
use super::*;
use super::{puppetmaster_actions as old, puppetmaster_feedback_actions as feedback};
use crate::{
    pets::{Kind, Owner, Target},
    puppetmaster as pup,
    puppetmaster_damage::{self as pdm, Actor, DamageFlavor, IncomingV2, PacketRole},
    puppetmaster_damage_catalog as catalog,
    puppetmaster_effects::{AttackKind, DamageKind},
    skillchains::Element,
    spellbook::Spell,
};

fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_damage.hostile
    } else {
        s.puppetmaster_damage.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_damage.hostile
    } else {
        &mut s.puppetmaster_damage.player
    }
}
fn side(p: crate::pets::State) -> bool {
    matches!(p.owner(), Some(Owner::Hostile(_)))
}
fn eligible(s: &State, p: crate::pets::State) -> bool {
    s.puppetmaster_damage.adopted()
        && p.alive()
        && p.kind() == Some(Kind::Automaton)
        && old::compatible(s, side(p))
        && old::pet(s, side(p)).recipient() == p.recipient()
}
fn steam_enabled(s: &State, h: bool) -> bool {
    old::assembly(s, h).attachment(2414)
        && old::runtime(s, h).stacks(5) > 0
        && old::runtime(s, h).overload == 0
}
pub(super) fn reconcile(s: &mut State) {
    if !s.puppetmaster_damage.adopted() {
        return;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
            continue;
        }
        let p = old::pet(s, h);
        let assembly = old::assembly(s, h).assembly();
        actor_mut(s, h).bind(p, assembly);
        if !steam_enabled(s, h) {
            actor_mut(s, h).steam = None;
        }
    }
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    reconcile(s);
    s.puppetmaster_damage.validate()
}
/// PAX calls this after avoidance/ordinary reduction and before lethal rescue.
pub(super) fn preview(s: &State, p: crate::pets::State, i: IncomingV2) -> u16 {
    if !eligible(s, p) || !matches!(i.base.kind, DamageKind::Physical | DamageKind::Magical) {
        return i.base.amount;
    }
    let h = side(p);
    if !steam_enabled(s, h) {
        return i.base.amount;
    }
    let Some(family) = i.flavor.steam_family() else {
        return i.base.amount;
    };
    let assembly = old::assembly(s, h);
    let memory = if actor(s, h).bound(p, assembly.assembly()) {
        actor(s, h).steam
    } else {
        None
    };
    let reduction = pdm::steam_percent(
        memory,
        family,
        old::runtime(s, h).stacks(5) as u8,
        puppetmaster_effects_actions::optic(assembly) as u8,
    );
    old::percent(i.base.amount, 100 - reduction)
}
pub(super) fn observe(s: &mut State, p: crate::pets::State, i: IncomingV2, actual: u16) {
    if actual == 0
        || !matches!(i.base.kind, DamageKind::Physical | DamageKind::Magical)
        || !s.puppetmaster_damage.adopted()
    {
        return;
    }
    reconcile(s);
    if !eligible(s, p) || !steam_enabled(s, side(p)) {
        return;
    }
    let h = side(p);
    let current = old::pet(s, h);
    if !current.alive() {
        return;
    }
    actor_mut(s, h).observe(i.flavor.steam_family(), actual);
}
pub(super) fn smoke_accuracy(s: &State, p: crate::pets::State, accuracy: u16) -> u16 {
    if !eligible(s, p) || !old::assembly(s, side(p)).attachment(2329) {
        return accuracy;
    }
    old::percent(
        accuracy,
        100 - catalog::smoke_penalty(old::runtime(s, side(p)).stacks(7) as u8),
    )
}
pub(super) fn smoke_evasion(s: &State, p: crate::pets::State, evasion: u16) -> u16 {
    if !eligible(s, p) || !old::assembly(s, side(p)).attachment(2329) {
        return evasion;
    }
    evasion.saturating_add(catalog::smoke_evasion(
        old::runtime(s, side(p)).stacks(7) as u8,
        puppetmaster_effects_actions::optic(old::assembly(s, side(p))) as u8,
    ))
}
fn active_smoke(s: &State, target: Target) -> bool {
    let p = match target {
        Target::Friendly(r) if s.pets.player().admits(r) => s.pets.player(),
        Target::Friendly(r) if s.pets.hostile().admits(r) => s.pets.hostile(),
        _ => return false,
    };
    eligible(s, p)
        && old::assembly(s, side(p)).attachment(2329)
        && old::runtime(s, side(p)).stacks(7) > 0
}
/// Affected actual checks have a saved stream without adopting tactical skills.
pub(super) fn roll_accuracy(s: &mut State, source: Target, target: Target, chance: u8) -> bool {
    if !s.tactical.skills.enabled() && (active_smoke(s, source) || active_smoke(s, target)) {
        s.puppetmaster_damage.roll_accuracy(chance)
    } else {
        s.circuits_roll_accuracy(source, chance)
    }
}
fn element_spell(element: Element) -> Spell {
    match element {
        Element::Fire => Spell::Fire,
        Element::Ice => Spell::Blizzard,
        Element::Wind => Spell::Aero,
        Element::Earth => Spell::Stone,
        Element::Lightning => Spell::Thunder,
        Element::Water => Spell::Water,
        Element::Light => Spell::Banish,
        Element::Darkness => Spell::Bio,
    }
}
pub(super) fn elemental_additional_amount(
    s: &State,
    source: Target,
    target: Target,
    element: Element,
    raw: u16,
) -> u16 {
    if raw == 0 {
        return 0;
    }
    let (Some(caster), Some(level)) = (
        feedback::target_level(s, source),
        feedback::target_level(s, target),
    ) else {
        return 0;
    };
    let id = match target {
        Target::Enemy(id) => id,
        Target::Friendly(r) if s.pets.hostile().admits(r) => match s.pets.hostile().owner() {
            Some(Owner::Hostile(id)) => id,
            _ => 0,
        },
        _ => 0,
    };
    let spell = element_spell(element);
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        s.clock.ticks(),
        spell,
        id,
        caster,
        level,
        feedback::target_threshold_adjustment(s, target, spell),
    );
    if divisor == 0 {
        0
    } else {
        raw / u16::from(divisor)
    }
}
/// Called once only after a committed positive ordinary melee HP contact.
pub(super) fn volt(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    target: Target,
) -> Result<(), String> {
    if !eligible(s, p)
        || side(p) != h
        || !old::pet(s, h).alive()
        || !old::assembly(s, h).attachment(2255)
        || feedback::target_level(s, target).is_none()
    {
        return Ok(());
    }
    let Some(source) = p.recipient().map(Target::Friendly) else {
        return Ok(());
    };
    reconcile(s);
    let thunder = old::runtime(s, h).stacks(4) as u8;
    if !actor_mut(s, h).roll_percent(catalog::volt_chance(thunder)) {
        return Ok(());
    }
    let raw = catalog::volt_raw(
        p.level(),
        thunder,
        puppetmaster_effects_actions::optic(old::assembly(s, h)) as u8,
    );
    let amount = elemental_additional_amount(s, source, target, Element::Lightning, raw);
    feedback::packet_v2(
        s,
        source,
        target,
        amount,
        true,
        2255,
        AttackKind::Unknown,
        false,
        false,
        DamageFlavor::Magical(Some(Element::Lightning)),
        PacketRole::Additional,
    )?;
    Ok(())
}
pub(super) fn validate_checkpoint(cp: &Checkpoint) -> Result<(), String> {
    cp.puppetmaster_damage.validate()?;
    if !cp.puppetmaster_damage.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_circuits.adopted() || !cp.puppetmaster_rewards.starter_earned() {
        return Err("PDM requires prior circuits and earned Starter".into());
    }
    for h in [false, true] {
        let actor = if h {
            cp.puppetmaster_damage.hostile
        } else {
            cp.puppetmaster_damage.player
        };
        if actor.generation == 0 {
            continue;
        }
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PDM hostile profile missing")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        let runtime = if h {
            cp.puppetmaster.hostile
        } else {
            cp.puppetmaster.player
        };
        if !p.alive()
            || p.kind() != Some(Kind::Automaton)
            || !actor.bound(p, config.assembly())
            || actor.scene != 0 && actor.population != cp.area_identity
        {
            return Err("PDM actor binding differs from actual automaton".into());
        }
        if actor.steam.is_some()
            && (!config.attachment(2414) || runtime.stacks(5) == 0 || runtime.overload > 0)
        {
            return Err("PDM Steam memory lacks qualified Water attachment".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pets::{Order, Recipient},
        puppetmaster::{Ability, Frame, Head},
        puppetmaster_damage::{PhysicalForm, SteamFamily, SteamMemory},
        puppetmaster_effects::Incoming,
        puppetmaster_rewards::Component,
    };
    fn setup(ids: &[u16]) -> Authority {
        let mut a = old::fixture(75);
        a.state
            .puppetmaster_rewards
            .acquire_component(Component::ValoredgeKit)
            .unwrap();
        a.state
            .puppetmaster
            .configure(
                Head::Valoredge,
                Frame::Valoredge,
                a.state.puppetmaster_rewards.owned_heads(),
                a.state.puppetmaster_rewards.owned_frames(),
                false,
            )
            .unwrap();
        for (slot, id) in ids.iter().copied().enumerate() {
            a.state.puppetmaster_rewards.learn_attachment(id).unwrap();
            a.state
                .puppetmaster
                .equip_attachment(
                    slot as u8,
                    id,
                    a.state.puppetmaster_rewards.owned_attachments(),
                    false,
                )
                .unwrap();
        }
        for _ in 0..300 {
            a.state.puppetmaster.award_skill(0, 75);
        }
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        a.state.puppetmaster_feedback.adopt();
        a.state.puppetmaster_circuits.adopt();
        a.state.puppetmaster_damage.adopt();
        assert!(a.use_puppetmaster_ability(Ability::Activate).unwrap());
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        let (scene, population) = pet_actions::scene(&a.state);
        let position = pet_actions::target_position(&a.state, target).unwrap() + Vec3::X;
        assert!(a
            .state
            .pets
            .player_mut()
            .place(scene, population, position, 0.));
        assert!(a.state.pets.player_mut().set_target(Some(target)));
        assert!(a.state.pets.player_mut().set_order(Order::Attack));
        feedback::reconcile(&mut a.state).unwrap();
        reconcile(&mut a.state);
        a
    }
    fn incoming(a: &Authority, flavor: DamageFlavor, amount: u16) -> IncomingV2 {
        IncomingV2 {
            base: Incoming {
                source: a.state.pets.player().target(),
                action: 701,
                attack: AttackKind::Special,
                event: a.state.clock.ticks().saturating_add(1),
                kind: if matches!(flavor, DamageFlavor::Magical(_)) {
                    DamageKind::Magical
                } else {
                    DamageKind::Physical
                },
                amount,
                area: false,
                retaliation: false,
            },
            flavor,
            role: PacketRole::Primary,
        }
    }
    fn hit(a: &mut Authority, i: IncomingV2) -> u16 {
        let pet = a.state.pets.player();
        pet_actions::apply_pet_damage_v2(&mut a.state, pet, i).unwrap()
    }
    #[test]
    fn puppetmaster_damage_real_packets_train_per_packet_and_unknown_positive_resets() {
        let mut a = setup(&[2414, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(5, false));
        let i = incoming(&a, DamageFlavor::Physical(PhysicalForm::Slashing), 100);
        let before = a.checkpoint();
        for _ in 0..8 {
            assert_eq!(preview(&a.state, a.state.pets.player(), i), 100);
        }
        assert_eq!(a.checkpoint(), before);
        assert_eq!(
            [hit(&mut a, i), hit(&mut a, i), hit(&mut a, i)],
            [100, 100, 67]
        );
        assert_eq!(
            a.state.puppetmaster_damage.player.steam,
            Some(SteamMemory {
                family: SteamFamily::Slashing,
                count: 3
            })
        );
        let unknown = incoming(&a, DamageFlavor::Unknown, 10);
        let zero = IncomingV2 {
            base: Incoming {
                amount: 0,
                ..unknown.base
            },
            ..unknown
        };
        assert_eq!(hit(&mut a, zero), 0);
        assert!(a.state.puppetmaster_damage.player.steam.is_some());
        a.state
            .pets
            .player_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 3600,
                pool: 10,
            });
        assert_eq!(hit(&mut a, unknown), 0);
        assert!(a.state.puppetmaster_damage.player.steam.is_some());
        assert_eq!(hit(&mut a, unknown), 10);
        assert!(a.state.puppetmaster_damage.player.steam.is_none());
        let fire = incoming(&a, DamageFlavor::Magical(Some(Element::Fire)), 10);
        let thunder = incoming(&a, DamageFlavor::Magical(Some(Element::Lightning)), 10);
        assert_eq!(hit(&mut a, fire), 10);
        assert_eq!(hit(&mut a, thunder), 10);
        assert_eq!(
            a.state.puppetmaster_damage.player.steam,
            Some(SteamMemory {
                family: SteamFamily::Magic,
                count: 2
            })
        );
        let periodic = IncomingV2 {
            base: Incoming {
                kind: DamageKind::Periodic,
                ..unknown.base
            },
            ..unknown
        };
        assert_eq!(hit(&mut a, periodic), 10);
        assert_eq!(a.state.puppetmaster_damage.player.steam.unwrap().count, 2);
        validate_checkpoint(&a.checkpoint()).unwrap();
    }
    #[test]
    fn puppetmaster_damage_steam_precedes_schurzen_and_old_static_magic_is_removed() {
        let mut a = setup(&[2414, 2350, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(5, false));
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        let i = incoming(&a, DamageFlavor::Physical(PhysicalForm::Slashing), 100);
        assert_eq!(hit(&mut a, i), 100);
        assert_eq!(hit(&mut a, i), 100);
        let cost = a.state.pets.player().hp() - 320;
        assert!(a.state.pets.player_mut().pay_hp_cost(cost));
        assert_eq!(
            old::incoming_damage(&a.state, a.state.pets.player(), 100, true),
            100
        );
        let lethal_without_steam = IncomingV2 {
            base: Incoming {
                amount: 450,
                ..i.base
            },
            ..i
        };
        assert_eq!(hit(&mut a, lethal_without_steam), 301);
        assert_eq!(a.state.pets.player().hp(), 19);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 1);
    }
    #[test]
    fn puppetmaster_damage_combined_policies_dispatch_real_blink_and_spikes_with_optional_pfd_pin()
    {
        for action in [
            crate::puppetmaster_effects::REPLICATOR,
            crate::puppetmaster_triggers::REACTIVE_SHIELD,
        ] {
            for through_controller in [false, true] {
                let mut a = setup(&[2411, 2347]);
                let enemy = a.state.pets.player().target().unwrap();
                let enemy_key = feedback::key(&mut a.state, enemy).unwrap().unwrap();
                if action == crate::puppetmaster_effects::REPLICATOR {
                    assert!(a.state.puppetmaster.player.maneuver(2, false));
                    let cost = a.state.pets.player().hp() - 1;
                    assert!(a.state.pets.player_mut().pay_hp_cost(cost));
                } else {
                    assert!(a.state.puppetmaster.player.maneuver(0, false));
                }
                if through_controller {
                    assert!(old::begin_ready_action(&mut a.state, false).unwrap());
                    assert_eq!(
                        a.state.puppetmaster_feedback.player.channel.unwrap().action,
                        action
                    );
                } else {
                    assert!(
                        puppetmaster_effects_actions::begin_ready_action(&mut a.state, false)
                            .unwrap()
                    );
                    assert!(a.state.puppetmaster_feedback.player.channel.is_none());
                }
                assert_eq!(a.state.pets.player().pending().unwrap().action, action);
                for _ in 0..60 {
                    a.state.clock.tick();
                    a.state.pets.player_mut().tick();
                    old::tick(&mut a.state).unwrap();
                    puppetmaster_effects_actions::tick(&mut a.state).unwrap();
                    puppetmaster_triggers_actions::tick(&mut a.state).unwrap();
                    feedback::tick(&mut a.state).unwrap();
                    puppetmaster_circuits_actions::tick(&mut a.state).unwrap();
                    tick(&mut a.state).unwrap();
                }
                let q = a.state.pets.player_mut().take_ready_action().unwrap();
                let p = a.state.pets.player();
                // A trigger cannot erase a different channel's lifetime proof.
                let real_pin = a.state.puppetmaster_feedback.player.channel;
                let unrelated = crate::puppetmaster_feedback::Channel {
                    action: 400,
                    key: enemy_key,
                };
                a.state.puppetmaster_feedback.player.channel = Some(unrelated);
                let proofs = (
                    a.state.puppetmaster.player.pending,
                    a.state.puppetmaster_effects,
                    a.state.puppetmaster_triggers,
                );
                assert!(!feedback::impact(&mut a.state, false, p, q).unwrap());
                assert_eq!(
                    a.state.puppetmaster_feedback.player.channel,
                    Some(unrelated)
                );
                assert_eq!(
                    (
                        a.state.puppetmaster.player.pending,
                        a.state.puppetmaster_effects,
                        a.state.puppetmaster_triggers
                    ),
                    proofs
                );
                a.state.puppetmaster_feedback.player.channel = real_pin;
                assert!(old::impact(&mut a.state, false, p, q).unwrap());
                assert!(a.state.puppetmaster_feedback.player.channel.is_none());
                assert!(a.state.puppetmaster.player.pending.is_none());
                assert!(a.state.puppetmaster_effects.player.pending.is_none());
                if action == crate::puppetmaster_effects::REPLICATOR {
                    assert_eq!(a.state.puppetmaster_effects.player.shadows, 2);
                    assert_eq!(a.state.puppetmaster_effects.player.shadow_duration, 3600);
                    assert!(a.state.puppetmaster_triggers.player.wind.is_none());
                    assert!(a.state.puppetmaster_triggers.player.replicator_recast > 0);
                } else {
                    assert_eq!(a.state.puppetmaster_triggers.player.spikes_duration, 3600);
                    assert_eq!(a.state.puppetmaster_triggers.player.spikes_power, 10);
                    assert!(a.state.puppetmaster_triggers.player.spikes.is_none());
                    assert!(a.state.puppetmaster_triggers.player.spikes_recast > 0);
                }
            }
        }
    }
    #[test]
    fn puppetmaster_damage_smoke_changes_accuracy_once_and_common_evasion() {
        let mut a = setup(&[2329, 2353]);
        // Activation begins at burden45. Let its real decay admit all three
        // Dark maneuvers without the third triggering an unrelated overload.
        for _ in 0..1200 {
            a.state.clock.tick();
            old::tick(&mut a.state).unwrap();
        }
        let p = a.state.pets.player();
        let base = pet_actions::fighter_without_smoke_accuracy(&a.state, p).unwrap();
        for _ in 0..3 {
            assert!(a.state.puppetmaster.player.maneuver(7, false));
        }
        assert_eq!(a.state.puppetmaster.player.stacks(7), 3);
        assert_eq!(a.state.puppetmaster.player.overload, 0);
        let plain = pet_actions::fighter_without_smoke_accuracy(&a.state, p).unwrap();
        let affected = pet_actions::fighter_with_effects(&a.state, p).unwrap();
        assert_eq!(plain.evasion, base.evasion + 30);
        assert_eq!(affected.evasion, plain.evasion);
        assert_eq!(affected.accuracy, old::percent(plain.accuracy, 85));
        let before = a.checkpoint();
        for _ in 0..8 {
            smoke_accuracy(&a.state, p, 200);
            smoke_evasion(&a.state, p, 200);
        }
        assert_eq!(a.checkpoint(), before);
    }
    #[test]
    fn puppetmaster_damage_steam_resets_on_loss_and_arrival_preserves_only_volt_stream() {
        let mut a = setup(&[2414, 2255]);
        assert!(a.state.puppetmaster.player.maneuver(5, false));
        let i = incoming(&a, DamageFlavor::Physical(PhysicalForm::HandToHand), 1);
        assert_eq!(hit(&mut a, i), 1);
        assert!(
            a.state.puppetmaster_damage.player.roll_percent(50)
                || a.state.puppetmaster_damage.player.volt_rng != 0
        );
        let rng = a.state.puppetmaster_damage.player.volt_rng;
        a.state.puppetmaster_damage.arrive();
        assert!(a.state.puppetmaster_damage.player.steam.is_none());
        assert_eq!(a.state.puppetmaster_damage.player.volt_rng, rng);
        reconcile(&mut a.state);
        assert_eq!(hit(&mut a, i), 1);
        a.state.puppetmaster.player.maneuvers = pup::Actor::default().maneuvers;
        tick(&mut a.state).unwrap();
        assert!(a.state.puppetmaster_damage.player.steam.is_none());
        assert_eq!(a.state.puppetmaster_damage.player.volt_rng, rng);
    }
    #[test]
    fn puppetmaster_damage_volt_actual_lightning_resistance_and_no_extra_tp_or_burst() {
        let mut a = setup(&[2255, 2353]);
        let p = a.state.pets.player();
        let target = p.target().unwrap();
        let source = Target::Friendly(p.recipient().unwrap());
        let positive = feedback::packet_v2(
            &mut a.state,
            source,
            target,
            1,
            false,
            400,
            AttackKind::Melee,
            false,
            false,
            catalog::pup_melee(Frame::Valoredge),
            PacketRole::Primary,
        )
        .unwrap();
        assert_eq!(positive.actual, 1);
        let seed = (1..10000u64)
            .find(|seed| {
                let mut actor = a.state.puppetmaster_damage.player;
                actor.volt_rng = *seed;
                actor.roll_percent(catalog::volt_chance(0))
            })
            .unwrap();
        a.state.puppetmaster_damage.player.volt_rng = seed;
        let raw = catalog::volt_raw(75, 0, 2);
        for _ in 0..1000 {
            if elemental_additional_amount(&a.state, source, target, Element::Lightning, raw) > 0 {
                break;
            }
            a.state.clock.tick();
        }
        let target_key = feedback::key(&mut a.state, target).unwrap().unwrap();
        let cell = a.state.puppetmaster_feedback.find_mut(target_key).unwrap();
        cell.burst = Some(crate::skillchains::Chain::Impaction);
        cell.burst_remaining = 180;
        assert!(feedback::burst(&a.state, target_key, Spell::Thunder).is_some());
        a.state.puppetmaster_feedback.validate().unwrap();
        let before_tp = a.state.pets.player().tp();
        let before_target_tp = a
            .state
            .dark_magic
            .enemy_tp(p.scene(), a.state.practice.unwrap().opponent.npc_id());
        let before_feedback = a.state.puppetmaster_feedback;
        let before_hp = a.state.practice.unwrap().enemy_hp;
        let expected = elemental_additional_amount(
            &a.state,
            source,
            target,
            Element::Lightning,
            catalog::volt_raw(75, 0, 2),
        );
        assert!(expected > 0);
        volt(&mut a.state, false, p, target).unwrap();
        assert_eq!(before_hp - a.state.practice.unwrap().enemy_hp, expected);
        assert_eq!(a.state.pets.player().tp(), before_tp);
        assert_eq!(
            a.state
                .dark_magic
                .enemy_tp(p.scene(), a.state.practice.unwrap().opponent.npc_id()),
            before_target_tp
        );
        assert_eq!(a.state.puppetmaster_feedback, before_feedback);
        let rng_after = a.state.puppetmaster_damage.player.volt_rng;
        a.state.puppetmaster_damage.player.volt_rng = seed;
        let mut round = a.state.practice.unwrap();
        round.set_barrier(crate::shadow_battle::Barrier::Magic);
        store_control_round(&mut a.state, round).unwrap();
        let hp = a.state.practice.unwrap().enemy_hp;
        volt(&mut a.state, false, p, target).unwrap();
        assert_eq!(a.state.practice.unwrap().enemy_hp, hp);
        assert_eq!(a.state.puppetmaster_damage.player.volt_rng, rng_after);
        let dead = Target::Friendly(Recipient::PlayerPet {
            generation: p.generation() + 1,
        });
        let before = a.state.puppetmaster_damage;
        volt(&mut a.state, false, p, dead).unwrap();
        assert_eq!(a.state.puppetmaster_damage, before);
    }
    #[test]
    fn puppetmaster_damage_volt_partial_lightning_resistance_shell_and_finite_pool_once() {
        let mut a = setup(&[2255, 2353]);
        let victim = puppetmaster_effects_actions::fixture_hostile_shadow(&mut a);
        a.state.puppetmaster_effects.hostile.shadows = 0;
        a.state.puppetmaster_effects.hostile.shadow_duration = 0;
        reconcile(&mut a.state);
        let p = a.state.pets.player();
        let source = Target::Friendly(p.recipient().unwrap());
        let target = Target::Friendly(victim);
        let raw = catalog::volt_raw(p.level(), 0, 2);
        for _ in 0..2000 {
            let amount =
                elemental_additional_amount(&a.state, source, target, Element::Lightning, raw);
            if amount > 0 && amount < raw {
                break;
            }
            a.state.clock.tick();
        }
        let resisted =
            elemental_additional_amount(&a.state, source, target, Element::Lightning, raw);
        assert!(resisted > 0 && resisted < raw);
        let seed = (1..10000u64)
            .find(|seed| {
                let mut actor = a.state.puppetmaster_damage.player;
                actor.volt_rng = *seed;
                actor.roll_percent(catalog::volt_chance(0))
            })
            .unwrap();
        let shell = crate::pets::Benefit {
            spell: Some(Spell::ShellIV),
            remaining: 3600,
            pool: 0,
        };
        assert!(a.state.pets.hostile_mut().apply_benefit(shell));
        assert!(a
            .state
            .pets
            .hostile_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 3600,
                pool: 100
            }));
        a.state.pets.hostile_mut().grant_tp(777);
        let after_shell = a.state.pets.hostile().magical_damage(resisted);
        assert!(after_shell > 0 && after_shell < resisted);
        let hp = a.state.pets.hostile().hp();
        let tp = (a.state.pets.player().tp(), a.state.pets.hostile().tp());
        a.state.puppetmaster_damage.player.volt_rng = seed;
        volt(&mut a.state, false, p, target).unwrap();
        assert_eq!(a.state.pets.hostile().hp(), hp);
        assert_eq!(
            a.state.pets.hostile().benefit(Spell::Stoneskin).pool,
            100 - after_shell
        );
        assert_eq!(
            (a.state.pets.player().tp(), a.state.pets.hostile().tp()),
            tp
        );
        a.state.pets.hostile_mut().clear_benefits();
        assert!(a.state.pets.hostile_mut().apply_benefit(shell));
        a.state.puppetmaster_damage.player.volt_rng = seed;
        volt(&mut a.state, false, p, target).unwrap();
        assert_eq!(hp - a.state.pets.hostile().hp(), after_shell);
        assert_eq!(
            (a.state.pets.player().tp(), a.state.pets.hostile().tp()),
            tp
        );
    }
}
