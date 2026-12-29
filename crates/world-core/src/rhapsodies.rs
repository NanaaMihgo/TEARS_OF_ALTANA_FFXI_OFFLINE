//! What the key items of Rhapsodies of Vana'diel (`crate::rov`) do.
//!
//! SOURCE: BG-WIKI, facts only (read 2026-12-28):
//! <https://www.bg-wiki.com/ffxi/Rhapsody_in_White> and the pages of the
//! Rhapsodies in Umber, Azure, Crimson, Emerald, Mauve, Fuchsia, Puce and
//! Ochre; the home point and Survival Guide fees and the books' prices are
//! LandSandBoat's too.
//!
//! - White, Umber, Azure, Crimson, Emerald and Mauve: 30 % more experience
//!   and limit points each.
//! - Fuchsia, Puce and Ochre: 30 % more capacity points each.
//! - White, Crimson and Fuchsia: 100 % more combat and magic skill each.
//! - White: warps by Home Points and Survival Guides for a fifth, the
//!   support of the Fields and Grounds of Valor for fewer tabs, one more
//!   alter ego at once (`crate::trust::call_limit`; Crimson: another).
//! - Mauve: a cheaper Cosmo-Cleanse (`crate::limbus`).
//! - All of them: more of the Curio Vendor Moogles' stock
//!   (`crate::side_systems::curio`).
//!
//! ENGINE: the shares add up (30 % and 30 % are 60 %) and count for won
//! fights; a book's or an objective's experience is as it stands.
//!
//! **Left out**, the engine having no such feature or no figures: the
//! waits, prices and tokens of Dynamis, Assault, Salvage, Einherjar,
//! Voidwatch, Legion, Abyssea's stones, Campaign, Meeble Burrows, the Moblin
//! Maze Mongers, Unity, Walk of Echoes and Adoulin; the alter egos' stats and
//! haste with the Rhapsody in Fuchsia; alter egos in the limit break fights
//! with the Rhapsody in Umber (they are solo trials here).
use crate::quest_log::Ledger;
use crate::rov::*;

const EXPERIENCE: [u16; 6] = [
    RHAPSODY_IN_WHITE,
    RHAPSODY_IN_UMBER,
    RHAPSODY_IN_AZURE,
    RHAPSODY_IN_CRIMSON,
    RHAPSODY_IN_EMERALD,
    RHAPSODY_IN_MAUVE,
];
const CAPACITY: [u16; 3] = [RHAPSODY_IN_FUCHSIA, RHAPSODY_IN_PUCE, RHAPSODY_IN_OCHRE];
const SKILL: [u16; 3] = [RHAPSODY_IN_WHITE, RHAPSODY_IN_CRIMSON, RHAPSODY_IN_FUCHSIA];
/// How many times the skill rate all of them make it.
pub const MOST_SKILL_RATE: u16 = 1 + SKILL.len() as u16;

fn held(keys: &Ledger, which: &[u16]) -> u32 {
    which.iter().filter(|k| keys.has_key(**k)).count() as u32
}
pub fn white(keys: &Ledger) -> bool {
    keys.has_key(RHAPSODY_IN_WHITE)
}
/// A won fight's experience or limit points with what the key items add.
pub fn experience(keys: &Ledger, amount: u32) -> u32 {
    let percent = 100 + 30 * held(keys, &EXPERIENCE);
    (u64::from(amount) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
}
/// The percent the key items add to capacity points.
pub fn capacity_percent(keys: &Ledger) -> u32 {
    30 * held(keys, &CAPACITY)
}
/// The skill-up rate `percent` with the key items.
pub fn skill_rate(keys: &Ledger, percent: u16) -> u16 {
    percent.saturating_mul(1 + held(keys, &SKILL) as u16)
}
/// A warp's fee with the Rhapsody in White: a fifth of it.
pub fn warp_fee(fee: u32) -> u32 {
    fee / 5
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_key_items_add_up() {
        let mut keys = Ledger::default();
        assert_eq!(experience(&keys, 100), 100);
        assert_eq!(skill_rate(&keys, 100), 100);
        assert!(keys.give_key(RHAPSODY_IN_WHITE));
        assert_eq!(experience(&keys, 100), 130);
        assert_eq!(skill_rate(&keys, 1000), 2000);
        assert_eq!(capacity_percent(&keys), 0);
        for k in 2885..=2892 {
            assert!(keys.give_key(k));
        }
        assert_eq!(experience(&keys, 100), 280);
        assert_eq!(skill_rate(&keys, 100), 400);
        assert_eq!(capacity_percent(&keys), 90);
        for k in 2884..=2887 {
            assert!(crate::quest_log::key_item_name(k).starts_with("Rhapsody in "));
        }
    }
}
