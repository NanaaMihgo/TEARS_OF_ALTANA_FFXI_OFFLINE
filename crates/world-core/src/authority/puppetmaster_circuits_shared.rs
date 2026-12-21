//! Shared actual combat consumers for optional PCT target statuses.
use super::*;
use crate::pets::{Recipient, Target};
fn key(s: &State, target: Target) -> Option<crate::puppetmaster_feedback::Key> {
    s.puppetmaster_circuits.adopted().then_some(())?;
    s.pfd_key(target)
}
pub(super) fn stunned(s: &State, recipient: Recipient) -> bool {
    key(s, Target::Friendly(recipient))
        .is_some_and(|k| s.puppetmaster_circuits.expanded(&s.mixed.circuits).stun(k) > 0)
}
pub(super) fn flash_accuracy(s: &State, target: Target, accuracy: u16) -> u16 {
    accuracy.saturating_sub(key(s, target).map_or(0, |k| {
        s.puppetmaster_circuits.expanded(&s.mixed.circuits).flash(k)
    }))
}
pub(super) fn slow_power(s: &State, target: Target) -> u16 {
    key(s, target).map_or(0, |k| {
        s.puppetmaster_circuits.expanded(&s.mixed.circuits).slow(k)
    })
}
/// Legacy Slow I pauses one frame in six (20% extra delay), II one in three
/// (50%). A stronger PCT Slow replaces that cadence without replacing its buff.
pub(super) fn slow_pause(s: &State, id: u32) -> bool {
    let native = s
        .mixed
        .control
        .buff_for(&s.battle_group.controls, id, crate::spellbook::Spell::Slow)
        .spell
        .map_or(0, |spell| {
            if spell == crate::spellbook::Spell::SlowII {
                50
            } else {
                20
            }
        });
    // The strongest of Control Slow, PCT Slow and Bard Elegy sets the cadence.
    let power =
        slow_power(s, Target::Enemy(id)).max(super::bard_enfeebling_actions::elegy_power(s, id));
    if power > native {
        weighted_pause(power, s.clock.ticks())
    } else {
        s.mixed
            .control
            .slow_pause(&s.battle_group.controls, id, s.clock.ticks())
    }
}
fn weighted_pause(power: u16, tick: u64) -> bool {
    let period = 100 + u64::from(power);
    (tick % period * u64::from(power)) % period < u64::from(power)
}
pub(super) fn slow_cycle(s: &State, target: Target, base: u16) -> u16 {
    let power = slow_power(s, target);
    if power == 0 {
        return base;
    }
    let native = match target {
        // NPC Slow is consumed once by the shared melee frame cadence above.
        Target::Enemy(_) => return base,
        Target::Friendly(r) if s.pets.player().admits(r) || s.pets.hostile().admits(r) => {
            let pet = if s.pets.player().admits(r) {
                s.pets.player()
            } else {
                s.pets.hostile()
            };
            // Native PET Slow already lengthens its cycle more than this policy.
            if pet.remaining(crate::pets::Status::Slow) > 0 {
                return base;
            }
            0
        }
        Target::Friendly(Recipient::Player) if s.pet_effects.slow_remaining(0) > 0 => 15,
        Target::Friendly(Recipient::Companion(m)) if s.pet_effects.slow_remaining(m as u8) > 0 => {
            15
        }
        _ => 0,
    };
    (u32::from(base) * (100 + u32::from(power.max(native))))
        .div_ceil(100)
        .min(u32::from(u16::MAX)) as u16
}
pub(super) fn interrupt_stunned(s: &mut State, recipient: Recipient) {
    match recipient {
        Recipient::Player => {
            s.magic.interrupt();
            s.real_magic.interrupt();
            s.dark_magic.cancel();
            s.dark_knight.clear_sealed_cast();
            if s.paladin.cancel_reprisal() {
                s.magic.owe(crate::paladin::REPRISAL_MP);
            }
            s.summoner.cancel_summon();
            s.projectile.cancel();
            s.ranged_weapon_skill.clear();
            s.ranger.clear_channel();
            s.samurai.clear_payment();
            s.dragoon.cancel_master();
            for caster in [
                pet_offense::PET_SPELL,
                pet_offense::PET_PROJECTILE,
                pet_offense::PET_DARK,
            ] {
                s.pets.clear_cast(caster);
            }
            if let Some(r) = s.practice.as_mut() {
                r.park_player();
            }
            s.bard_tempo.retire(crate::bard_tempo::Channel::PlayerMelee);
            s.moving = false;
            s.item_use.cancel();
            s.medicine.cancel(0);
        }
        Recipient::Companion(m) => {
            // The existing helper cancels actions/motion; it does not create Sleep.
            s.party_battle.sleep_member(m);
            s.medicine.cancel(m as u8);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_circuits_npc_slow_uses_stronger_actual_cadence_without_stacking() {
        let mut h = super::super::puppetmaster_actions::fixture(75);
        h.state.puppetmaster_feedback.adopt();
        h.state.puppetmaster_circuits.adopt();
        let id = h.state.practice.unwrap().opponent.npc_id();
        let target = Target::Enemy(id);
        h.state.puppetmaster_feedback.scene = 1;
        h.state.puppetmaster_feedback.population = 1;
        let key = h.state.puppetmaster_feedback.allocate(target).unwrap();
        h.state.puppetmaster_circuits.scene = 1;
        h.state.puppetmaster_circuits.population = 1;
        let cell = h.state.puppetmaster_circuits.allocate_cell(key).unwrap();
        cell.slow_remaining = 600;
        cell.slow_power = 40;
        let ready_frames = |s: &mut State| {
            (0..420)
                .filter(|_| {
                    s.clock.tick();
                    !s.circuits_slow_pause(id)
                })
                .count()
        };
        assert_eq!(ready_frames(&mut h.state), 300);
        h.state
            .battle_group
            .controls
            .apply(id, crate::spellbook::Spell::Slow, 1);
        let slow = h.state.mixed.control.buff_for(
            &h.state.battle_group.controls,
            id,
            crate::spellbook::Spell::Slow,
        );
        assert_eq!(
            ready_frames(&mut h.state),
            300,
            "weaker native Slow cannot stack"
        );
        assert_eq!(
            h.state.mixed.control.buff_for(
                &h.state.battle_group.controls,
                id,
                crate::spellbook::Spell::Slow
            ),
            slow
        );
        h.state
            .puppetmaster_circuits
            .find_mut(key)
            .unwrap()
            .slow_power = 15;
        assert_eq!(
            ready_frames(&mut h.state),
            350,
            "stronger native Slow I keeps its own cadence"
        );
        h.state
            .puppetmaster_circuits
            .find_mut(key)
            .unwrap()
            .slow_power = 40;
        h.state
            .battle_group
            .controls
            .apply(id, crate::spellbook::Spell::SlowII, 1);
        assert_eq!(
            ready_frames(&mut h.state),
            280,
            "native Slow II remains stronger"
        );
        assert_eq!(
            slow_cycle(&h.state, target, 210),
            210,
            "frame cadence cannot also scale recovery"
        );
    }
}
