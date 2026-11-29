//! Live equipped Bard modifiers. Printed fields are distinct from earned raw
//! proficiencies and from the armor DEF/attributes already counted by loadout.
use crate::{
    bard_gear::{self, Stats},
    inventory::Bag,
    jobs::{Career, Job},
    loadout::Slot,
};

fn enabled(adopted: bool, career: Career) -> bool {
    adopted && career.main() == Some(Job::Bard)
}
fn add(out: &mut Stats, s: Stats) {
    out.defense = out.defense.saturating_add(s.defense);
    out.hp = out.hp.saturating_add(s.hp);
    for (a, b) in out.attributes.iter_mut().zip(s.attributes) {
        *a = a.saturating_add(b);
    }
    for (a, b) in out.resistance.iter_mut().zip(s.resistance) {
        *a = a.saturating_add(b);
    }
    out.singing = out.singing.saturating_add(s.singing);
    out.wind = out.wind.saturating_add(s.wind);
    out.string = out.string.saturating_add(s.string);
    out.evasion = out.evasion.saturating_add(s.evasion);
    out.parry_skill = out.parry_skill.saturating_add(s.parry_skill);
    out.enmity = out.enmity.saturating_add(s.enmity);
}
/// All eligible equipped printed modifiers. DEF and armor attributes must use
/// their existing ordinary projection exactly once, not be added again wholesale.
pub fn master(adopted: bool, career: Career, bag: Bag) -> Stats {
    let mut out = Stats::default();
    if !enabled(adopted, career) {
        return out;
    }
    let level = crate::melee_skills::career_level(career);
    if let Some(item) = bag.equipped(Slot::Range).filter(|i| bag.count(*i) > 0) {
        if let Some(row) = bard_gear::INSTRUMENTS
            .iter()
            .find(|r| u32::from(r.native) == item as u32 && r.level <= level)
        {
            add(&mut out, row.stats);
        }
    }
    for row in bard_gear::ARTIFACTS {
        if row.level <= level
            && bag
                .equipped(row.piece.slot())
                .is_some_and(|item| item as u32 == u32::from(row.native) && bag.count(item) > 0)
        {
            add(&mut out, row.stats);
        }
    }
    out
}
/// Only fields omitted by generic Armor.modifiers (native main/range items).
pub fn extra_attributes(adopted: bool, career: Career, bag: Bag) -> [i16; 7] {
    let mut out = Stats::default();
    if !enabled(adopted, career) {
        return out.attributes;
    }
    let level = crate::melee_skills::career_level(career);
    for slot in [Slot::Main, Slot::Range] {
        let Some(item) = bag.equipped(slot).filter(|i| bag.count(*i) > 0) else {
            continue;
        };
        if slot == Slot::Range {
            if let Some(row) = bard_gear::INSTRUMENTS
                .iter()
                .find(|r| u32::from(r.native) == item as u32 && r.level <= level)
            {
                add(&mut out, row.stats);
            }
        } else if let Some(row) = bard_gear::ARTIFACTS.iter().find(|r| {
            r.piece == crate::artifact_chains::Piece::Weapon
                && u32::from(r.native) == item as u32
                && r.level <= level
        }) {
            add(&mut out, row.stats);
        }
    }
    out.attributes
}
