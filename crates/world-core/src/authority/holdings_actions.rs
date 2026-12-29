//! The rules a character's items ask for.
//!
//! Several record families of the save start empty and switched off, and a
//! save refuses the items that belong to them until they are on: a Bard's
//! scrolls and instruments, the remedies, the Stoneskin scroll, the Ash
//! Staff and the blade weapons. Any source may hand such an item over (a
//! drop, a quest, a synthesis, the Auction House, another character's
//! parcel), so the rules follow what is carried or stored: they start here
//! after every command and frame. Nothing is granted and nothing is ever
//! switched off. (The loot policy follows the same way:
//! `loot::Pool::for_holdings`.)
use super::*;
use crate::inventory::Item;

pub(super) fn settle(s: &mut State) -> Result<(), String> {
    if !crate::campaign::nation_play(s.career.campaign()) || !s.career.encounters_enabled() {
        return Ok(());
    }
    bard_actions::settle_policy(s);
    let held = |s: &State, item: Item| s.inventory.count(item) > 0 || s.storage.count(item) > 0;
    if s.medicine.enabled() {
        for item in crate::medicine::DAMAGE_ITEMS {
            if !s.medicine.tracked(item) && held(s, item) {
                s.medicine.track(item)?;
            }
        }
    }
    if !s.party_battle.enhancing.enabled()
        && s.real_magic.additional_enabled()
        && held(s, crate::spellbook::Scroll::Stoneskin.item())
    {
        s.party_battle.enhancing.adopt();
    }
    if !s.career.upgrades_enabled() && held(s, Item::AshStaff) {
        s.career.adopt_upgrade_rules(crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        })?;
    }
    if !s.tactical.skills.blades_enabled()
        && s.tactical.skills.extension_enabled()
        && s.party_battle.attributes.enabled()
        && s.party_battle.physical.enabled()
        && crate::blade_gear::owned(s.inventory, s.storage)
    {
        s.tactical.skills.adopt_blades(s.career, true)?;
    }
    Ok(())
}
