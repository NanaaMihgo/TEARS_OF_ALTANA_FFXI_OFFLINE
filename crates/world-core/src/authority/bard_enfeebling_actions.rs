//! Actual typed resistance bonuses and one eligible buff removal.
use super::*;
use crate::{
    bard_catalog::{Element, Family},
    bard_music::Source,
    pets::{Recipient, Target},
    spellbook::Spell,
};

pub(super) fn element_bonus(s: &State, target: Target, element: Element) -> i16 {
    if !s.bard_enfeebling_available {
        return 0;
    }
    s.bard_effects
        .expanded(&s.mixed.bard)
        .harmful_effects()
        .find_map(|(key, song, origin)| {
            (key.target == target
                && origin.source == Source::Player
                && crate::bard_catalog::definition(song).family == Family::Threnody
                && bard_hostile_actions::live(s, key))
            .then(|| {
                s.bard_effects
                    .expanded(&s.mixed.bard)
                    .element_down(key, element)
                    .min(i16::MAX as u16) as i16
            })
        })
        .unwrap_or(0)
}
pub(super) fn threshold_bonus(s: &State, target: Target, spell: Spell) -> i16 {
    if !s.bard_enfeebling_available {
        return 0;
    }
    crate::bard_enfeebling::spell_element(spell).map_or(0, |e| element_bonus(s, target, e))
}
pub(super) fn dark_bonus(s: &State, target: Target, spell: crate::dark_magic::Spell) -> i16 {
    if spell.hostile() {
        element_bonus(s, target, Element::Dark)
    } else {
        0
    }
}

pub(super) fn dispel_target(s: &mut State, target: Target, roll: u16) -> bool {
    if !s.bard_enfeebling_available {
        return false;
    }
    match target {
        Target::Enemy(id) if bard_hostile_actions::native_live(s, id) => {
            if s.maat_opponent(id) && s.maat.dispel(roll).is_some() {
                return true;
            }
            // Frozen complete-magic validation permits its beneficial rows
            // only for player/companions. Do not invent native buff records.
            let key = s
                .bard_effects
                .expanded(&s.mixed.bard)
                .keys()
                .find(|key| key.target == target && bard_hostile_actions::live(s, *key));
            key.is_some_and(|key| {
                bard_fx!(s).dispel_one(crate::bard_effects::BuffTarget::Enemy(key))
            }) || super::monster_skill_actions::dispel(s, id)
        }
        Target::Friendly(r @ Recipient::HostilePet { .. })
            if pet_offense::recipient_pet(s, r).is_some() =>
        {
            s.pets.hostile_mut().dispel_benefit().is_some()
        }
        // Enemy Bard Finale on the player's own beneficial songs.
        Target::Friendly(Recipient::Player) if s.health.hp > 0 => {
            bard_fx!(s).dispel_one(crate::bard_effects::BuffTarget::Friendly(Recipient::Player))
        }
        _ => false,
    }
}

impl Authority {
    pub fn with_bard_enfeebling_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Bard enfeebling before creation or restore".into());
        }
        if available {
            if !self.state.bard_available || !self.state.bard_hostile_available {
                return Err("Bard enfeebling requires all Bard primitives and hostile v1".into());
            }
            crate::bard_enfeebling::validate_definition()?;
        }
        self.state.bard_enfeebling_available = available;
        Ok(self)
    }
}

/// Restore enforces the Elegy policy for saved Elegy effects and casts.
pub fn validate_elegy_checkpoint(cp: &Checkpoint, available: bool) -> Result<(), String> {
    if available {
        return Ok(());
    }
    let elegy = |song: crate::bard_catalog::SongId| {
        crate::bard_catalog::definition(song).family == crate::bard_catalog::Family::Elegy
    };
    if cp
        .bard_effects
        .expanded(&cp.mixed.bard)
        .harmful_songs()
        .any(|(_, song)| elegy(song))
        || cp
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some_and(|p| elegy(p.quote.song))
    {
        return Err("Saved Elegy requires its captured-recovery policy; preserve save".into());
    }
    Ok(())
}
/// Elegy's live attack-speed reduction (percent) on a native enemy.
pub(super) fn elegy_power(s: &State, id: u32) -> u16 {
    if !s.bard_elegy_available {
        return 0;
    }
    let view = s.bard_effects.expanded(&s.mixed.bard);
    view.keys()
        .filter(|key| key.target == crate::pets::Target::Enemy(id))
        .filter(|key| super::bard_hostile_actions::live(s, *key))
        .map(|key| view.slow(key))
        .max()
        .unwrap_or(0)
}
