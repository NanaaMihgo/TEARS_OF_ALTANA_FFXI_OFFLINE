//! re775: the Mog House (`crate::mog_house`), the LandSandBoat resident
//! shops and the Auction House (`crate::lsb_shops`).
//!
//! Entering: the viewer sees the player's movement cross one of the zone's
//! configured owned entrances and asks `MogHouseCommand::Enter`; the host
//! checks the player stands at that entrance and is free to go, then keeps
//! the player at the entrance's arrival point in the street while the visit
//! is open (the room is presentation). Inside, only the room's own intents,
//! the job change, equipment and the storages are taken; leaving ends the
//! visit where the player stands.
use super::*;
use crate::mog_house as mh;

/// The intents the host takes while the player is inside the Mog House.
pub(super) fn allowed_inside(command: Command) -> bool {
    matches!(
        command,
        Command::MogHouse(_)
            // re876: retail players craft in their rooms.
            | Command::Craft(_)
            // re878: the fishing gear and supplies (a cast is refused).
            | Command::Fish(_)
            // Players sit and emote in their rooms. ENGINE: the room walk
            // is the viewer's, so it asks for the stand itself.
            | Command::Emote(_)
            | Command::Input { .. }
            | Command::TogglePause
            | Command::CloseDialogue
            | Command::SelectJob(_)
            | Command::SelectSupportJob(_)
            | Command::StorageTransfer { .. }
            | Command::EquipWeapon(_)
            | Command::EquipSlot { .. }
            | Command::DiscardItem { .. }
            | Command::SelectTarget(None)
            | Command::SetAutoAttack(false)
            | Command::DebugGrant(crate::debug_grants::Grant::Item { .. })
    )
}

impl State {
    /// The Nomad Moogle in reach (`lsb_npcs::is_nomad_moogle`): outside the
    /// Mog House it keeps the Mog Safe, the delivery box and job changes; not
    /// the home storage, the furniture or the flowerpots.
    pub fn nomad_moogle(&self) -> Option<u32> {
        if self.mog_house.inside() {
            return None;
        }
        self.npcs
            .iter()
            .filter(|n| crate::lsb_npcs::is_nomad_moogle(n.id))
            .find(|n| {
                n.position.distance_squared(self.player.position)
                    <= crate::lsb_npcs::talk_reach(n.id, n.position).powi(2)
                    && self.npc_visible(n.id)
                    && crate::interaction::in_sight(&self.collision, self.player.position, n)
            })
            .map(|n| n.id)
    }
    /// Whether the player is with a moogle that keeps their things: in the
    /// Mog House, or beside a Nomad Moogle.
    pub fn with_moogle(&self) -> bool {
        self.mog_house.inside() || self.nomad_moogle().is_some()
    }
    /// Whether `actor` opens the Auction House for this character: Tavnazian
    /// Safehold's auctioneers only after Darkness Named.
    pub fn trades_auctions(&self, actor: u32) -> bool {
        crate::lsb_shops::opens_auction(actor)
            && ((actor >> 12) & 0xfff != u32::from(crate::lsb_shops::TAVNAZIAN_SAFEHOLD)
                || self.cop.completed() > crate::promathia_zones::DARKNESS_NAMED)
    }
    /// The configured owned entrance `entrance` of the current zone.
    pub fn mog_house_entrance(&self, entrance: u8) -> Option<&mh::Entrance> {
        let zone = self.area.as_ref()?.binding().area_ordinal;
        self.mog_houses.zone(zone).find(|e| e.entrance == entrance)
    }
    /// The configured entrance whose trigger the player's feet are at.
    pub fn mog_house_entrance_here(&self) -> Option<&mh::Entrance> {
        let zone = self.area.as_ref()?.binding().area_ordinal;
        let feet = self.player.position;
        self.mog_houses
            .zone(zone)
            .find(|e| e.near(feet, mh::ENTRANCE_REACH))
    }
    /// Why the player cannot enter through `entrance` now.
    pub fn mog_house_enter_blocker(&self, entrance: u8) -> Option<&'static str> {
        if self.mog_house.inside() {
            return Some("Already in the Mog House");
        }
        if self.career.campaign().is_none() {
            return Some("The Mog House requires a campaign character");
        }
        let Some(e) = self.mog_house_entrance(entrance) else {
            return Some("No Mog House entrance here");
        };
        if !e.near(self.player.position, mh::ENTRANCE_REACH) {
            return Some("Walk to the Mog House entrance");
        }
        // The player walks in: moving is how the entrance is reached.
        if let Some(reason) = self
            .lifecycle_blocker(false)
            .filter(|r| *r != "Stop moving first")
        {
            return Some(reason);
        }
        if self.puppetmaster_instance.active() {
            return Some("Use the checked Puppetmaster trial exit first");
        }
        if self.health.hp == 0 {
            return Some("Cannot enter while incapacitated");
        }
        if self.shop.is_some() || self.warp_request.is_some() || self.event_placement_pending() {
            return Some("Finish what you are doing first");
        }
        if self.auto_attack.is_some()
            || self.battle_group.active()
            || self.practice.is_some_and(|r| r.active())
        {
            return Some("Cannot enter the Mog House during combat");
        }
        None
    }
    fn event_placement_pending(&self) -> bool {
        self.mission_pending.is_some()
    }
    /// Why a Mog Safe transfer cannot happen now.
    pub fn mog_safe_blocker(
        &self,
        item: crate::inventory::Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if !self.with_moogle() {
            return Some("Speak with the moogle in your Mog House");
        }
        if self.career.campaign().is_none() {
            return Some("The Mog Safe requires a campaign character");
        }
        if let Some(reason) = self.projectile_equipment_blocker() {
            return Some(reason);
        }
        self.mog_house
            .safe_blocker(self.inventory, item, count, expected, deposit)
    }
    /// Why `count` of `item` cannot move between the inventory and the
    /// carried bag `bag` (`crate::mog_bags`) now.
    pub fn mog_bag_blocker(
        &self,
        bag: u8,
        item: crate::inventory::Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if self.career.campaign().is_none() {
            return Some("The Mog bags require a campaign character");
        }
        if let Some(reason) = self.equipment_context_blocker() {
            return Some(reason);
        }
        // The save's own rules allow one across the inventory and storage.
        if !deposit && item.single_owned() && self.storage.count(item) > 0 {
            return Some("You can hold only one of these");
        }
        self.mog_room.bags.blocker(
            usize::from(bag),
            &self.inventory,
            item,
            count,
            expected,
            deposit,
        )
    }
    /// Why `item` cannot be worn in `slot` from the Mog Wardrobes, as far as
    /// can be told before it is fetched (the full check follows then).
    pub fn wardrobe_blocker(
        &self,
        slot: crate::loadout::Slot,
        item: crate::inventory::Item,
    ) -> Option<&'static str> {
        if let Some(reason) = self.equipment_context_blocker() {
            return Some(reason);
        }
        if !self.inventory.loadout.enabled() {
            return Some("Upgrade campaign equipment rules first");
        }
        if self.mog_room.bags.wardrobe_count(item) == 0 {
            return Some("No Mog Wardrobe holds that");
        }
        if item.single_owned() && self.storage.count(item) > 0 {
            return Some("You can hold only one of these");
        }
        if !crate::gear_mods::race_allows(item, self.party_battle.race_attributes.race()) {
            return Some("Your race cannot equip this item");
        }
        let allowed = if slot == crate::loadout::Slot::Main {
            crate::equipment::allowed(self.career, item)
        } else {
            crate::loadout::allowed(self.career, slot, item)
        };
        (!allowed).then_some("Your job or level cannot equip this")
    }
    /// re775: the resident shop (`lsb_shops`) `actor` keeps, when the
    /// session offers retail shops.
    pub fn resident_shop(&self, actor: u32) -> Option<&'static crate::lsb_shops::Shop> {
        if !self.session_rules.retail_shops() {
            return None;
        }
        let zone = self.area.as_ref()?.binding().area_ordinal;
        crate::lsb_shops::shop_for(actor).filter(|s| s.zone == zone)
    }
    /// re775: a closed guild's reason at this Vana'diel hour and weekday.
    pub fn guild_closed(&self, actor: u32) -> Option<&'static str> {
        let shop = self.resident_shop(actor)?;
        let minutes = self.clock.ticks() / crate::clock::TICKS_PER_MINUTE;
        shop.closed(((minutes / 60) % 24) as u8, ((minutes / 1440) % 8) as u8)
    }
    /// re811: the main job and its level the Auction House stocks for.
    pub fn auction_bracket_now(&self) -> (Option<crate::jobs::Job>, u8) {
        (
            self.career.main(),
            crate::melee_skills::career_level(self.career),
        )
    }
    /// The dropped equipment in the bag a counter buys (bag order; one row a
    /// kind).
    pub(super) fn auction_gear_now(&self) -> Vec<crate::inventory::Item> {
        self.inventory
            .stacks
            .iter()
            .filter_map(|s| s.item)
            .filter(|i| crate::drop_gear::sell_price(*i).is_some())
            .collect()
    }
    /// The menu wording of a resident shop or the Auction House.
    pub fn resident_shop_label(&self, actor: u32) -> Option<&'static str> {
        if self.trades_auctions(actor) && self.session_rules.auction_house() {
            return Some("Auction House");
        }
        self.resident_shop(actor).map(|s| s.label())
    }
}

impl Authority {
    /// re775: trusted session configuration, the owned Mog House entrances
    /// (`FFXI_MOG_HOUSES`). Never a command, save or checkpoint field.
    pub fn with_mog_houses(mut self, catalog: std::sync::Arc<mh::Catalog>) -> Self {
        self.state.mog_houses = catalog;
        self
    }
    /// re775: the resident shops and the Auction House counters of the area
    /// (`lsb_shops`), as session shops beside the town shopkeepers'.
    pub(super) fn resident_session_shops(
        &self,
        area: &crate::area::Definition,
    ) -> Vec<std::sync::Arc<crate::area_shop::Definition>> {
        let zone = area.binding().area_ordinal;
        let rules = self.state.session_rules;
        self.state
            .npcs
            .iter()
            .filter(|n| area.actor(n.id).is_none())
            .filter(|n| crate::town_vendors::vendor_for(n.id).is_none())
            .filter_map(|n| {
                let offers = if crate::lsb_shops::opens_auction(n.id) {
                    if !rules.auction_house() || !self.state.trades_auctions(n.id) {
                        return None;
                    }
                    let (job, level) = self.state.auction_bracket;
                    crate::lsb_shops::auction_stock_for(job, level, &self.state.auction_gear)
                } else {
                    if !rules.retail_shops() {
                        return None;
                    }
                    let shop = crate::lsb_shops::shop_for(n.id).filter(|s| s.zone == zone)?;
                    shop.offers.clone()
                };
                crate::area_shop::Definition::for_resident(area, n.id, offers)
                    .ok()
                    .map(std::sync::Arc::new)
            })
            .collect()
    }
    /// re811: rebuild the Auction House counters' stock when the main job
    /// or its level differs from the one it was built for (session shops
    /// only; an open Auction House keeps its window with the new list).
    pub(super) fn refresh_auction_stock(&mut self) {
        // Auctioneers the story has just opened.
        if self.state.session_rules.auction_house()
            && self.state.npcs.iter().any(|n| {
                crate::lsb_shops::is_auctioneer(n.id)
                    && self.state.trades_auctions(n.id)
                    && self
                        .state
                        .area
                        .as_ref()
                        .is_some_and(|a| a.actor(n.id).is_none())
                    && self.state.shop_def(n.id).is_none()
            })
        {
            self.refresh_vendor_shops();
            return;
        }
        let now = self.state.auction_bracket_now();
        let gear = self.state.auction_gear_now();
        if now == self.state.auction_bracket && gear == self.state.auction_gear {
            return;
        }
        self.state.auction_bracket = now;
        self.state.auction_gear = gear;
        if !self.state.session_rules.auction_house()
            || !self
                .state
                .vendor_shops
                .iter()
                .any(|d| crate::lsb_shops::opens_auction(d.actor()))
        {
            return;
        }
        let Some(area) = self.state.area.clone() else {
            return;
        };
        let offers = crate::lsb_shops::auction_stock_for(now.0, now.1, &self.state.auction_gear);
        let state = self.state.as_mut();
        for d in &mut state.vendor_shops {
            if !crate::lsb_shops::opens_auction(d.actor()) {
                continue;
            }
            if let Ok(next) =
                crate::area_shop::Definition::for_resident(&area, d.actor(), offers.clone())
            {
                *d = std::sync::Arc::new(next);
            }
        }
    }
    pub(super) fn mog_house_command(&mut self, intent: MogHouseCommand) -> Result<bool, String> {
        match intent {
            MogHouseCommand::Enter(entrance) => {
                if self.state.mog_house_enter_blocker(entrance).is_some() {
                    return Ok(false);
                }
                let zone = self
                    .state
                    .area
                    .as_ref()
                    .map(|a| a.binding().area_ordinal)
                    .ok_or("Mog House needs an area")?;
                let e = *self
                    .state
                    .mog_house_entrance(entrance)
                    .ok_or("Mog House entrance vanished")?;
                let exit = mh::exit(zone, entrance).ok_or("Unknown Mog House exit")?;
                let model = exit.model(self.state.career.campaign());
                // The owned arrival marker (a box over the street: its floor
                // up to 3 m below), else LandSandBoat's exit point.
                let marker_floor = self
                    .state
                    .collision
                    .ground(glam::Vec2::new(e.arrival.x, e.arrival.z), e.arrival.y + 0.5)
                    .filter(|g| e.arrival.y - g.height <= 3.)
                    .map(|g| Vec3::new(e.arrival.x, g.height, e.arrival.z));
                let (back, heading) = marker_floor
                    .map(|p| (p, e.arrival_heading))
                    .into_iter()
                    .chain([(exit.position, exit.heading)])
                    .find_map(|(p, h)| {
                        let h = (h + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        self.state
                            .supported_destination(p, false)
                            .ok()
                            .map(|p| (p, h))
                    })
                    .ok_or("No standable Mog House arrival")?;
                self.state.conversation.close();
                self.travel_within_area(back, heading)?;
                self.state.mog_house.visit = Some(mh::Visit {
                    zone,
                    entrance,
                    model,
                    back,
                    back_heading: heading,
                });
                Ok(true)
            }
            MogHouseCommand::Moogle => {
                if self.state.mog_house.visit.is_none() {
                    return Ok(false);
                }
                Ok(amk_actions::moogle(self.state.as_mut()))
            }
            MogHouseCommand::Leave => {
                let Some(visit) = self.state.mog_house.visit else {
                    return Ok(false);
                };
                if self.state.paused {
                    return Ok(false);
                }
                self.state.mog_house.visit = None;
                let back = self.state.player.position;
                self.relocate_within_area(back, visit.back_heading)?;
                Ok(true)
            }
            MogHouseCommand::Safe {
                item,
                count,
                expected,
                deposit,
            } => {
                if self
                    .state
                    .mog_safe_blocker(item, count, expected, deposit)
                    .is_some()
                {
                    return Ok(false);
                }
                let state = self.state.as_mut();
                Ok(state.mog_house.safe.transfer(
                    &mut state.inventory,
                    item,
                    count,
                    expected,
                    deposit,
                ))
            }
            MogHouseCommand::Bag {
                bag,
                item,
                count,
                expected,
                deposit,
            } => {
                if self
                    .state
                    .mog_bag_blocker(bag, item, count, expected, deposit)
                    .is_some()
                {
                    return Ok(false);
                }
                let state = self.state.as_mut();
                Ok(state.mog_room.bags.transfer(
                    usize::from(bag),
                    &mut state.inventory,
                    item,
                    count,
                    expected,
                    deposit,
                ))
            }
            MogHouseCommand::Wear { slot, item } => {
                if self.state.wardrobe_blocker(slot, item).is_some() {
                    return Ok(false);
                }
                let state = self.state.as_mut();
                let before = (state.inventory, state.mog_room.bags.clone());
                let worn = state
                    .mog_room
                    .bags
                    .fetch(&mut state.inventory, slot, item)
                    .is_ok()
                    && state.slot_equipment_blocker(slot, Some(item)).is_none()
                    && state.inventory.equip_slot(slot, Some(item), state.career);
                if !worn {
                    (state.inventory, state.mog_room.bags) = before;
                }
                Ok(worn)
            }
            MogHouseCommand::Bank {
                key,
                count,
                deposit,
                ..
            } => Ok(self.bank_command(key, count, deposit)),
            other => Ok(mog_room_actions::command(self.state.as_mut(), other)),
        }
    }
}
