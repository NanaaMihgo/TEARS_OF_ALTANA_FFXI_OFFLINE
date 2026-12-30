//! Conquest in the authority (`crate::conquest`): the conquest guards'
//! stock and the outpost warps paid in conquest points.
//!
//! A gate or embassy guard (`warp_network::Role::Guard`) and an outpost's
//! Conquest Overseer (`Role::Overseer`) of the character's own nation offer,
//! while their dialogue is open, the nation's stock as
//! `Command::Warp(Choice::Conquest(row))` rows; an outpost teleporter
//! (`Role::Teleporter`) adds, beside its gil warps, a warp to each
//! registered outpost for a tenth of its fee in points
//! (`Choice::Conquest(conquest::WARP + region)`). The warp leaves the
//! ordinary request (no gil fee) and the points are spent with the
//! committed arrival (`Authority::paid_warp_network_checkpoint`). Signet and
//! the points a defeat earns are `field_drop_actions`'.
use super::*;
use crate::conquest as cq;
use crate::warp_network as wn;

/// The nation whose stock a site sells to this character: its own
/// nation's guard or outpost overseer.
fn seller(state: &State, site: &wn::Site) -> Option<u8> {
    state.career.campaign()?;
    let (nation, _) = super::field_drop_actions::nation_rank(state);
    let of = match site.role {
        wn::Role::Guard(n) => n,
        wn::Role::Overseer(_, n) => n as u8,
        _ => return None,
    };
    (of == nation || of == cq::EVERY_NATION).then_some(nation)
}

fn log(state: &mut State, event: cq::Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Conquest(event));
}

impl State {
    /// The conquest rows of the site whose dialogue is open: a guard's or
    /// overseer's stock, a teleporter's warps for points. `None` when the
    /// site offers none to this character.
    pub fn conquest_entries(&self, site: &wn::Site) -> Option<Vec<wn::Entry>> {
        if let wn::Role::Teleporter(_) = site.role {
            self.career.campaign()?;
            let entries: Vec<wn::Entry> = wn::destinations()
                .iter()
                .filter(|d| d.key.network == wn::Network::Outpost)
                .filter(|d| self.warp_book.registered(d.key) && wn::carried(d.arrival.zone))
                .filter_map(|d| {
                    let choice = wn::Choice::Conquest(cq::WARP.checked_add(d.key.index)?);
                    Some(wn::Entry {
                        choice,
                        label: format!("{} | {} conquest points", d.label, cq::warp_points(d.fee)),
                        fee: 0,
                        blocker: self.conquest_blocker(site, choice),
                    })
                })
                .collect();
            return Some(entries);
        }
        let nation = seller(self, site)?;
        // A guard takes crystals for rank points; an outpost's overseer
        // does not.
        let donations = match site.role {
            wn::Role::Guard(_) => self.donation_rows(),
            _ => Vec::new(),
        };
        let donations = donations.into_iter().map(|(code, label)| {
            let choice = wn::Choice::Conquest(code);
            wn::Entry {
                choice,
                label,
                fee: 0,
                blocker: self.conquest_blocker(site, choice),
            }
        });
        let stock = cq::offers(nation);
        Some(
            donations
                .chain(stock.iter().enumerate().filter_map(|(code, o)| {
                    let choice = wn::Choice::Conquest(u8::try_from(code).ok()?);
                    Some(wn::Entry {
                        choice,
                        label: format!(
                            "{}{} | {} conquest points",
                            o.label(),
                            if o.bag() { "" } else { " (crafting satchel)" },
                            o.cp
                        ),
                        fee: 0,
                        blocker: self.conquest_blocker(site, choice),
                    })
                }))
                .collect(),
        )
    }
    /// The menu of a gate or embassy guard whose dialogue is open.
    pub fn guard_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        let entries = self.conquest_entries(site)?;
        let nation = seller(self, site)?;
        Some(wn::Menu {
            site: site.id,
            title: format!(
                "{} | {} | {} conquest points",
                wn::zone_label(site.at.zone),
                site.name,
                self.conquest.points(nation)
            ),
            lines: [self.signet_line()]
                .into_iter()
                .chain(self.rank_line())
                .chain([cq::text::OVERSEER.into(), cq::text::DONATE.into()])
                .collect(),
            entries,
        })
    }
    /// The Signet's time left, for a menu.
    pub fn signet_line(&self) -> String {
        let left = self.conquest.signet_left();
        if left == 0 {
            return "No Signet.".into();
        }
        let minutes = left.div_ceil(60 * 60);
        format!("Signet: {}:{:02} left.", minutes / 60, minutes % 60)
    }
    fn band_week(&self) -> u32 {
        crate::objectives::week(crate::crystal_war::vanadiel_day(self.clock))
    }
    /// Why a guard sells no `item` now, when it is an experience band: the
    /// character has one, or has had this week's.
    fn band_blocker(&self, item: u16) -> Option<&'static str> {
        cq::band(item)?;
        if cq::BANDS.iter().any(|(band, _)| self.keeps(*band)) {
            return Some(cq::text::BAND_HELD);
        }
        self.conquest
            .band_taken(self.band_week())
            .then_some(cq::text::BAND_WEEK)
    }
    /// Why a conquest row cannot be taken now.
    pub fn conquest_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason.into());
        }
        let wn::Choice::Conquest(code) = choice else {
            return Some("This site does not offer that".into());
        };
        if let wn::Role::Teleporter(_) = site.role {
            if self.career.campaign().is_none() {
                return Some("Teleports require a campaign character".into());
            }
            let region = code.checked_sub(cq::WARP)?;
            let key = wn::Key {
                network: wn::Network::Outpost,
                index: region,
            };
            // The gil warp's rules (registered, carried, level, the area
            // gate), its gil aside.
            let gate = |zone| self.warp_gate(zone);
            let maw = |n| self.maw_open(n);
            let ctx = wn::Context {
                book: self.warp_book,
                gil: u32::MAX,
                white: false,
                level: self.warp_level(),
                gate: &gate,
                maw_open: &maw,
            };
            if let Some(reason) = self
                .warp_lifecycle_blocker()
                .map(str::to_owned)
                .or_else(|| wn::blocker(site, wn::Choice::Go(key), &ctx))
            {
                return Some(reason);
            }
            let points = cq::warp_points(wn::destination(key)?.fee);
            let (nation, _) = super::field_drop_actions::nation_rank(self);
            return (self.conquest.points(nation) < points)
                .then(|| format!("Requires {points} conquest points"));
        }
        let Some(nation) = seller(self, site) else {
            return Some("Only a conquest guard of your nation sells for conquest points".into());
        };
        if matches!(site.role, wn::Role::Guard(_))
            && [cq::DONATE_ALL, cq::DONATE_NEED].contains(&code)
        {
            return (self.rank_bar() >= crate::rank_points::CAP)
                .then(|| cq::text::RANK_FULL.into());
        }
        let Some(offer) = cq::offer(nation, code) else {
            return Some("This guard does not offer that".into());
        };
        // Gear in the bag needs the equipment rules, as a shop's does.
        if crate::inventory::Item::decode(u32::from(offer.item))
            .is_ok_and(crate::kept_gear::is_gear)
            && !self.inventory.loadout.enabled()
        {
            return Some("Upgrade campaign equipment rules first".into());
        }
        if let Some(why) = self.band_blocker(offer.item) {
            return Some(why.into());
        }
        let (_, rank) = super::field_drop_actions::nation_rank(self);
        cq::purchase_blocker(self.conquest, nation, rank, offer)
    }
}

/// Take a conquest row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.conquest_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let wn::Choice::Conquest(code) = choice else {
        return Ok(false);
    };
    if let wn::Role::Teleporter(_) = site.role {
        let Some(region) = code.checked_sub(cq::WARP) else {
            return Ok(false);
        };
        let scene = state
            .area
            .as_ref()
            .ok_or("Warp source missing")?
            .binding()
            .scene;
        let home = state
            .npcs
            .iter()
            .find(|n| n.id == site.id)
            .ok_or("Missing warp site actor")?
            .position;
        // No gil fee: the points are spent with the committed arrival.
        state.warp_request = Some(wn::Request {
            key: wn::Key {
                network: wn::Network::Outpost,
                index: region,
            },
            scene,
            site: site.id,
            home,
            fee: 0,
        });
        state.moving = false;
        state.conversation.close();
        return Ok(true);
    }
    let Some(nation) = seller(state, site) else {
        return Ok(false);
    };
    if [cq::DONATE_ALL, cq::DONATE_NEED].contains(&code) {
        super::rank_point_actions::choose(state, code);
        return Ok(true);
    }
    let Some(offer) = cq::offer(nation, code) else {
        return Ok(false);
    };
    buy(state, nation, offer);
    Ok(true)
}

/// The guard's event ended with row `option` of its menu.
pub(super) fn chosen(state: &mut State, option: i32) {
    let (nation, rank) = super::field_drop_actions::nation_rank(state);
    let refused = match cq::by_option(nation, option) {
        None => cq::text::NOT_CARRIED,
        Some(o) if o.rank.is_some_and(|r| rank < r) => cq::text::LOW_RANK,
        Some(o) if state.conquest.points(nation) < o.cp => cq::text::NO_POINTS,
        Some(o)
            if crate::inventory::Item::decode(u32::from(o.item))
                .is_ok_and(crate::kept_gear::is_gear)
                && !state.inventory.loadout.enabled() =>
        {
            cq::text::NO_GEAR_RULES
        }
        Some(o) => match state.band_blocker(o.item) {
            Some(why) => why,
            None => return buy(state, nation, o),
        },
    };
    log(state, cq::Event::Refused(refused));
}

/// Hand over `offer` for its points; a full bag refuses it.
fn buy(state: &mut State, nation: u8, offer: &cq::Offer) {
    // The item must fit before the points are spent. A kept piece of gear
    // goes into the bag (kept beside the save), even where the crafting
    // table also lists its id as a satchel material.
    let kept = crate::inventory::Item::decode(u32::from(offer.item))
        .ok()
        .filter(|i| i.kept_beside());
    let given = match kept {
        Some(item) => state.inventory.add(item, 1),
        None => state.craft_give(offer.item, 1),
    };
    if !given {
        log(state, cq::Event::Refused(cq::text::BAG_FULL));
        return;
    }
    if !state.conquest.debit(nation, offer.cp) {
        // Unreachable after the blocker; take the item back.
        match kept {
            Some(item) => state.inventory.remove(item, 1),
            None => state.craft_take(offer.item, 1),
        };
        log(state, cq::Event::Refused(cq::text::NO_POINTS));
        return;
    }
    if cq::band(offer.item).is_some() {
        let week = state.band_week();
        state.conquest.take_band(week);
    }
    log(
        state,
        cq::Event::Bought {
            item: offer.item,
            cp: offer.cp,
        },
    );
}

/// A trade to a guard or overseer of the character's own nation that offers
/// an experience band: its spent charges come back for points. `true` when
/// it did (a refusal too).
pub(super) fn recharge(state: &mut State) -> bool {
    let Some((item, each)) = state.trade_offer.and_then(|offer| {
        offer
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .find_map(|(i, _)| Some((i, cq::band(i)?)))
    }) else {
        return false;
    };
    let Some(row) = crate::item_uses::enchantment(item) else {
        return false;
    };
    let (nation, _) = super::field_drop_actions::nation_rank(state);
    let charges = row.charges - state.item_uses.charges_left(row);
    let cp = each * u32::from(charges);
    let week = state.band_week();
    let event = if state.conquest.band_taken(week) {
        cq::Event::Refused(cq::text::BAND_WEEK)
    } else if charges == 0 {
        cq::Event::Refused(cq::text::BAND_FULL)
    } else if !state.conquest.debit(nation, cp) {
        cq::Event::Refused(cq::text::NO_POINTS)
    } else {
        state.item_uses.recharge(item);
        state.conquest.take_band(week);
        cq::Event::Recharged { item, charges, cp }
    };
    log(state, event);
    true
}

/// The points a committed outpost warp spends: an outpost warp without a
/// gil fee is the teleporter's warp paid in points (a gil warp to an
/// outpost always has its fee).
pub(super) fn warp_points(request: wn::Request) -> Option<u32> {
    // A Return or Homing Ring's request comes from no site and costs none.
    (request.key.network == wn::Network::Outpost && request.fee == 0 && request.site != 0)
        .then(|| wn::destination(request.key).map(|d| cq::warp_points(d.fee)))
        .flatten()
}
