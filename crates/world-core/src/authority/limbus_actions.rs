//! Limbus in the authority (`crate::limbus`): the cards Al'Taieu's
//! Aw'euvhi give as they fall, and Sagheera's Cosmo-Cleanse.
//!
//! Sagheera is a menu site (`warp_network::Role::LimbusVendor`): speaking to
//! her sets her page, and her menu's one row buys the Cosmo-Cleanse. The
//! cards and the Cosmo-Cleanse are key items of the quest ledger.
use super::*;
use crate::limbus as lb;
use crate::warp_network as wn;

fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, line: lb::Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Limbus(line));
}

/// A defeated monster: an Aw'euvhi of Al'Taieu gives its card when it is
/// not held (campaign play only, as the field drops).
pub(super) fn defeated(state: &mut State, id: u32) {
    if state.career.campaign().is_none() {
        return;
    }
    let Some(key) = zone_of(state).and_then(|zone| lb::card(zone, id)) else {
        return;
    };
    if state.quest_log.give_key(key) {
        log(state, lb::Log::Obtained(key));
    }
}

impl State {
    fn cosmo_cleanse_mauve(&self) -> bool {
        self.quest_log.has_key(lb::RHAPSODY_IN_MAUVE)
    }

    /// Sagheera's menu: the Cosmo-Cleanse, once Chains of Promathia has
    /// reached Garden of Antiquity.
    pub fn limbus_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        if site.role != wn::Role::LimbusVendor
            || self.cop.completed() < crate::mission_line::GARDEN_OF_ANTIQUITY
        {
            return None;
        }
        let price = lb::cosmo_cleanse_price(self.cosmo_cleanse_mauve());
        let choice = wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE);
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | {}", wn::zone_label(site.at.zone), site.name),
            lines: vec![
                lb::text::SAGHEERA.into(),
                format!("{} gil on hand", self.wallet.gil()),
            ],
            entries: vec![wn::Entry {
                choice,
                label: format!("Cosmo-Cleanse | {price} gil"),
                fee: price,
                blocker: self.limbus_blocker(site, choice),
            }],
        })
    }

    /// Why a Limbus row cannot be taken now.
    pub fn limbus_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        match (site.role, choice) {
            (wn::Role::LimbusVendor, wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE)) => {
                lb::cosmo_cleanse_blocker(
                    self.cop.completed(),
                    self.quest_log.has_key(lb::COSMO_CLEANSE),
                    self.wallet.gil(),
                    self.cosmo_cleanse_mauve(),
                )
            }
            _ => Some("This site does not offer that".into()),
        }
    }
}

/// Speaking to Sagheera: her page. `true` when `actor` is she.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let Some(site) = wn::site_for(zone, actor).filter(|s| s.role == wn::Role::LimbusVendor) else {
        return false;
    };
    let page = if state.cop.completed() < crate::mission_line::GARDEN_OF_ANTIQUITY {
        lb::text::NOT_YET
    } else {
        lb::text::SAGHEERA
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == site.id) {
        npc.pages = vec![page.into()];
    }
    true
}

/// Take a Limbus row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.limbus_blocker(site, choice).is_some() {
        return Ok(false);
    }
    match (site.role, choice) {
        (wn::Role::LimbusVendor, wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE)) => {
            let price = lb::cosmo_cleanse_price(state.cosmo_cleanse_mauve());
            if !state.wallet.debit(price) {
                return Ok(false);
            }
            state.quest_log.give_key(lb::COSMO_CLEANSE);
            log(state, lb::Log::Paid(price));
            log(state, lb::Log::Obtained(lb::COSMO_CLEANSE));
        }
        _ => return Ok(false),
    }
    state.conversation.close();
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(zone: u16, at: glam::Vec3) -> Authority {
        const H: f32 = 40.;
        let (x, y, z) = (at.x, at.y, at.z);
        let collision = CollisionWorld::new([
            [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
            [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
        ]);
        let scene = wn::scene(zone).unwrap();
        let definition = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6720 + u32::from(zone),
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                at,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap();
        h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h
    }

    /// Chains of Promathia with `completed` missions done.
    fn cop_at(completed: u8) -> crate::mission_line::PromathiaProgress {
        use crate::mission_line::{Line, Promathia, PromathiaProgress, RECORD_SIZE};
        let mut b = [0u8; RECORD_SIZE];
        b[..8].copy_from_slice(&Promathia::MAGIC);
        b[8] = completed;
        b[9..11].copy_from_slice(&Promathia::BRANCHES.to_le_bytes());
        PromathiaProgress::decode(&b).unwrap()
    }

    fn obtained(h: &Authority, key: u16) -> usize {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|l| l.kind == crate::battle::Kind::Limbus(lb::Log::Obtained(key)))
            .count()
    }

    /// Each Aw'euvhi of Al'Taieu gives its card once; a held card is not
    /// given again, and another monster gives none.
    #[test]
    fn the_aweuvhi_give_their_cards() {
        let mut h = area(lb::AL_TAIEU, glam::Vec3::new(300., 0., 440.));
        defeated(h.state.as_mut(), 0x0102_11ab);
        assert!(h.state.quest_log.has_key(lb::WHITE_CARD));
        assert_eq!(obtained(&h, lb::WHITE_CARD), 1);
        defeated(h.state.as_mut(), 0x0102_11af);
        assert_eq!(obtained(&h, lb::WHITE_CARD), 1);
        defeated(h.state.as_mut(), 0x0102_11b3);
        defeated(h.state.as_mut(), 0x0102_11bb);
        assert!(h.state.quest_log.has_key(lb::RED_CARD));
        assert!(h.state.quest_log.has_key(lb::BLACK_CARD));
        // An Om'aern gives nothing.
        let before = h.state.quest_log;
        defeated(h.state.as_mut(), 0x0102_1003);
        assert_eq!(h.state.quest_log, before);
    }

    /// Sagheera sells the Cosmo-Cleanse once Chains of Promathia has
    /// reached Garden of Antiquity, for 15,000 gil, while it is not held.
    #[test]
    fn sagheera_sells_the_cosmo_cleanse() {
        let (_, _, at) = lb::vendor().unwrap();
        let mut h = area(lb::PORT_JEUNO, at.position);
        let site = wn::site_for(lb::PORT_JEUNO, lb::SAGHEERA).unwrap().clone();
        assert_eq!(site.role, wn::Role::LimbusVendor);
        let buy = wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE);
        // Before 8-1: her page says so, and she has no menu.
        assert!(examine(h.state.as_mut(), lb::SAGHEERA));
        assert_eq!(h.state.limbus_menu(&site), None);
        assert!(h.state.limbus_blocker(&site, buy).is_some());
        h.state.as_mut().cop = cop_at(crate::mission_line::GARDEN_OF_ANTIQUITY);
        h.state.as_mut().wallet = h.state.wallet.prepare();
        assert!(h.state.as_mut().wallet.credit(20_000));
        let menu = h.state.limbus_menu(&site).unwrap();
        assert_eq!(menu.entries.len(), 1);
        assert_eq!(menu.entries[0].choice, buy);
        assert_eq!(menu.entries[0].fee, lb::COSMO_CLEANSE_PRICE);
        assert_eq!(menu.entries[0].blocker, None);
        assert!(choose(h.state.as_mut(), &site, buy).unwrap());
        assert!(h.state.quest_log.has_key(lb::COSMO_CLEANSE));
        assert_eq!(h.state.wallet.gil(), 5_000);
        assert_eq!(obtained(&h, lb::COSMO_CLEANSE), 1);
        // Held: not sold again.
        assert_eq!(
            h.state.limbus_blocker(&site, buy).as_deref(),
            Some("You already hold the Cosmo-Cleanse")
        );
        assert!(!choose(h.state.as_mut(), &site, buy).unwrap());
        assert_eq!(h.state.wallet.gil(), 5_000);
        // Not enough gil.
        assert!(h.state.as_mut().quest_log.spend_key(lb::COSMO_CLEANSE));
        assert_eq!(
            h.state.limbus_blocker(&site, buy).as_deref(),
            Some("Requires 15000 gil")
        );
    }
}
