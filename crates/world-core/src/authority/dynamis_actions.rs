//! Dynamis in the authority (`crate::dynamis`): the Xarcabard unlock, the
//! Vial of Shrouded Sand at a city's Trail Markings, the goblins' Prismatic
//! Hourglass, the entry NPCs' passages, the hour inside and its ejection,
//! the Somnial Thresholds' way out, and the beastmen's ancient currency.
//!
//! The entry NPCs, thresholds and goblins are warp sites
//! (`warp_network::Network::Dynamis`): examining one sets its page, and its
//! menu offers the passage (or the hourglass); the host carries a passage
//! out as any warp. The ejection is a passage the clock asks for itself (no
//! menu). The hour is session state: an entry taken starts it, the host
//! carries it into the area (`Authority::with_session`), and a character
//! in Dynamis without it is sent out.
//!
//! The visit's statues and called monsters (`crate::dynamis_spawns`) are
//! quest monsters (caller `Dynamis`): the run (`State::dynamis_run`) is
//! drawn as the hour begins, and `Authority::settle_dynamis` brings the
//! standing ones into the live population and sends the fallen away. The
//! ??? are undrawn markers at LandSandBoat's spots. The goblins of the
//! hourglass also change currency and sell their shops' items.
use super::*;
use crate::dynamis as dy;
use crate::dynamis_spawns as ds;
use crate::warp_network as wn;

fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, event: dy::Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Dynamis(event));
}

impl State {
    /// Why entry row `e` cannot carry this character in, on its own terms.
    fn dynamis_entry_reason(&self, e: &dy::Entry) -> Option<String> {
        if !self.dynamis.hourglass() {
            return Some("Requires the Prismatic Hourglass".into());
        }
        if self.warp_level() < dy::LEVEL {
            return Some(dy::text::LEVEL.replace("{n}", &dy::LEVEL.to_string()));
        }
        let beaten = |bits: &[u8]| bits.iter().all(|b| self.dynamis.beaten(*b));
        let met = match dy::requirement(e.bit) {
            dy::Requirement::None => true,
            dy::Requirement::CityLords => beaten(&[1, 2, 3, 4]),
            dy::Requirement::Beaucedine => beaten(&[5]),
            dy::Requirement::Promathia => self.cop.completed() > dy::DARKNESS_NAMED,
            dy::Requirement::Slivers => beaten(&[7, 8, 9]),
        };
        if !met {
            return Some(dy::text::NOT_YET.into());
        }
        if !wn::carried(e.dynamis) {
            return Some("This build does not carry that area".into());
        }
        self.warp_gate(e.dynamis).map(Into::into)
    }

    /// The menu of a Dynamis site whose dialogue is open: an entry NPC's
    /// passage (only with the hourglass), a Somnial Threshold's way out, a
    /// goblin's hourglass (only with the vial and without the hourglass).
    pub fn dynamis_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        let mut entries = Vec::new();
        let mut lines = Vec::new();
        match site.role {
            wn::Role::DynamisEntry(i) => {
                let e = dy::entries().get(usize::from(i))?;
                if !self.dynamis.hourglass() {
                    return None;
                }
                let key = dy::entry_key(usize::from(i))?;
                lines.push(format!(
                    "{} | {} minutes (Earth time)",
                    dy::area_name(e.dynamis),
                    dy::MINUTES
                ));
                entries.push(wn::Entry {
                    choice: wn::Choice::Go(key),
                    label: format!("Enter {}", dy::area_name(e.dynamis)),
                    fee: 0,
                    blocker: self.dynamis_blocker(site, wn::Choice::Go(key)),
                });
            }
            wn::Role::DynamisThreshold(i) => {
                let e = dy::ejects().get(usize::from(i))?;
                let key = dy::eject_key(e.dynamis)?;
                lines.push(dy::text::THRESHOLD.into());
                if let Some(v) = self.dynamis_visit.filter(|v| v.zone == e.dynamis) {
                    lines.push(format!(
                        "{} minutes (Earth time) remain in Dynamis.",
                        v.seconds().div_ceil(60)
                    ));
                }
                entries.push(wn::Entry {
                    choice: wn::Choice::Go(key),
                    label: format!("Leave Dynamis | {}", wn::zone_label(e.arrival.zone)),
                    fee: 0,
                    blocker: self.dynamis_blocker(site, wn::Choice::Go(key)),
                });
            }
            wn::Role::DynamisVendor(_) => {
                if !self.dynamis.vial() {
                    return None;
                }
                lines.push(dy::text::VENDOR.into());
                lines.push(format!("{} gil on hand", self.wallet.gil()));
                if !self.dynamis.hourglass() {
                    let choice = wn::Choice::Dynamis(dy::BUY_HOURGLASS);
                    entries.push(wn::Entry {
                        choice,
                        label: format!("Prismatic Hourglass | {} gil", dy::HOURGLASS_PRICE),
                        fee: dy::HOURGLASS_PRICE,
                        blocker: self.dynamis_blocker(site, choice),
                    });
                }
                if let Some(ex) = dy::exchange(site.at.zone) {
                    let rate = exchange_rate(ex);
                    for held in ex.tiers {
                        lines.push(format!(
                            "{} on hand: {}",
                            label(held),
                            self.craft_held(held)
                        ));
                    }
                    for (action, text) in [
                        (
                            dy::EXCHANGE_SINGLES,
                            format!("{rate} {} | 1 {}", label(ex.tiers[0]), label(ex.tiers[1])),
                        ),
                        (
                            dy::EXCHANGE_HUNDREDS,
                            format!("{rate} {} | 1 {}", label(ex.tiers[1]), label(ex.tiers[2])),
                        ),
                        (
                            dy::BREAK_TEN_THOUSAND,
                            format!("1 {} | {rate} {}", label(ex.tiers[2]), label(ex.tiers[1])),
                        ),
                    ] {
                        let choice = wn::Choice::Dynamis(action);
                        entries.push(wn::Entry {
                            choice,
                            label: text,
                            fee: 0,
                            blocker: self.dynamis_blocker(site, choice),
                        });
                    }
                    for (i, row) in dy::shop(site.at.zone).enumerate() {
                        let choice = wn::Choice::Dynamis(dy::SHOP + i as u8);
                        entries.push(wn::Entry {
                            choice,
                            label: format!(
                                "{} | {} {}",
                                label(row.item),
                                row.price,
                                label(ex.tiers[1])
                            ),
                            fee: 0,
                            blocker: self.dynamis_blocker(site, choice),
                        });
                    }
                }
            }
            _ => return None,
        }
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | {}", wn::zone_label(site.at.zone), site.name),
            lines,
            entries,
        })
    }

    /// Why a Dynamis row cannot be taken now.
    pub fn dynamis_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        match (site.role, choice) {
            (wn::Role::DynamisEntry(i), wn::Choice::Go(key)) => {
                if dy::entry_key(usize::from(i)) != Some(key) {
                    return Some("This site does not offer that warp".into());
                }
                self.dynamis_entry_reason(dy::entries().get(usize::from(i))?)
            }
            (wn::Role::DynamisThreshold(i), wn::Choice::Go(key)) => {
                let e = dy::ejects().get(usize::from(i))?;
                if dy::eject_key(e.dynamis) != Some(key) {
                    return Some("This site does not offer that warp".into());
                }
                (zone_of(self) != Some(e.dynamis)).then(|| "You are not in Dynamis".into())
            }
            (wn::Role::DynamisVendor(_), wn::Choice::Dynamis(action))
                if action != dy::BUY_HOURGLASS =>
            {
                if !self.dynamis.vial() {
                    return Some("Requires the Vial of Shrouded Sand".into());
                }
                let Some((take, count, give, gets)) =
                    dy::exchange(site.at.zone).and_then(|ex| trade(ex, action))
                else {
                    return Some("This site does not offer that".into());
                };
                if crate::inventory::Item::decode(u32::from(give)).is_err() {
                    return Some("The engine does not carry that item".into());
                }
                if self.craft_held(take) < count {
                    return Some(format!("Requires {count} {}", label(take)));
                }
                let mut probe = self.clone();
                (!(probe.craft_take(take, count) && probe.craft_give(give, gets)))
                    .then(|| "You cannot carry that".into())
            }
            (wn::Role::DynamisVendor(_), wn::Choice::Dynamis(dy::BUY_HOURGLASS)) => {
                if !self.dynamis.vial() {
                    Some("Requires the Vial of Shrouded Sand".into())
                } else if self.dynamis.hourglass() {
                    Some("You already hold the Prismatic Hourglass".into())
                } else if self.wallet.gil() < dy::HOURGLASS_PRICE {
                    Some(format!("Requires {} gil", dy::HOURGLASS_PRICE))
                } else {
                    None
                }
            }
            _ => Some("This site does not offer that".into()),
        }
    }
}

/// Examining a Dynamis site: its page (a city's Trail Markings hand over
/// the Vial of Shrouded Sand after the unlock). `true` when `actor` is one.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let Some(site) = wn::site_for(zone, actor) else {
        return false;
    };
    let page = match site.role {
        wn::Role::DynamisEntry(i) => {
            let Some(e) = dy::entries().get(usize::from(i)) else {
                return true;
            };
            let level = state.warp_level() >= dy::LEVEL;
            if e.city() && level && state.dynamis.take_vial() {
                log(state, dy::Event::Vial);
                dy::text::OBTAINED_VIAL.to_string()
            } else if state.dynamis.hourglass() && !level {
                dy::text::LEVEL.replace("{n}", &dy::LEVEL.to_string())
            } else {
                e.page.to_string()
            }
        }
        wn::Role::DynamisThreshold(_) => dy::text::THRESHOLD.to_string(),
        wn::Role::DynamisVendor(_) => dy::text::VENDOR.to_string(),
        _ => return false,
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

/// Take a Dynamis row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.dynamis_blocker(site, choice).is_some() {
        return Ok(false);
    }
    match (site.role, choice) {
        (wn::Role::DynamisVendor(_), wn::Choice::Dynamis(dy::BUY_HOURGLASS)) => {
            let mut record = state.dynamis;
            if !record.take_hourglass() || !state.wallet.debit(dy::HOURGLASS_PRICE) {
                return Ok(false);
            }
            state.dynamis = record;
            log(state, dy::Event::Hourglass);
        }
        (wn::Role::DynamisVendor(_), wn::Choice::Dynamis(action)) => {
            let Some((take, count, give, gets)) =
                dy::exchange(site.at.zone).and_then(|ex| trade(ex, action))
            else {
                return Ok(false);
            };
            if !state.craft_take(take, count) {
                return Ok(false);
            }
            if !state.craft_give(give, gets) {
                state.craft_give(take, count);
                return Ok(false);
            }
            if action >= dy::SHOP {
                log(state, dy::Event::Bought(give));
            } else {
                log(
                    state,
                    dy::Event::Exchanged {
                        item: give,
                        count: gets,
                    },
                );
            }
            // The menu stays open for the next exchange.
            return Ok(true);
        }
        (wn::Role::DynamisEntry(i), wn::Choice::Go(key))
        | (wn::Role::DynamisThreshold(i), wn::Choice::Go(key)) => {
            let scene = state
                .area
                .as_ref()
                .ok_or("Warp source missing")?
                .binding()
                .scene;
            if let wn::Role::DynamisEntry(_) = site.role {
                let e = dy::entries()
                    .get(usize::from(i))
                    .ok_or("Missing Dynamis entry")?;
                state.dynamis.visit(e.bit);
                state.dynamis_visit = Some(dy::Visit::enter(e.dynamis));
            }
            state.warp_request = Some(wn::Request {
                key,
                scene,
                site: site.id,
                home: state.player.position,
                fee: 0,
            });
            state.moving = false;
        }
        _ => return Ok(false),
    }
    state.conversation.close();
    Ok(true)
}

/// Each authority tick: Xarcabard's unlock; in Dynamis, the hour's clock
/// and the ejection when it runs out (or when there is none).
pub(super) fn tick(state: &mut State) {
    let Some(zone) = zone_of(state) else {
        return;
    };
    if zone == dy::XARCABARD
        && state.career.campaign().is_some()
        && state.warp_level() >= dy::LEVEL
        && super::field_drop_actions::nation_rank(state).1 >= dy::RANK
        && state.dynamis.unlock()
    {
        log(state, dy::Event::Unlocked);
    }
    if !dy::is_dynamis(zone) {
        // An entry taken here waits for its passage.
        if state.warp_request.is_none() {
            state.dynamis_visit = None;
        }
        state.dynamis_run = None;
        return;
    }
    // A passage (or the ejection) under way holds the clock until it lands.
    if state.warp_request.is_some() {
        return;
    }
    let mut visit = match state.dynamis_visit {
        Some(v) if v.zone == zone => v,
        _ => dy::Visit::without_time(zone),
    };
    let event = visit.tick();
    state.dynamis_visit = Some(visit);
    if let Some(e) = event {
        log(state, e);
    }
    // The visit's statues are drawn as its hour begins.
    if visit.begun && !visit.expired && state.dynamis_run.as_ref().is_none_or(|r| r.zone != zone) {
        let seed = draw(state, u32::from(zone));
        state.dynamis_run = Some(ds::Run::begin(zone, seed));
    }
    if !visit.expired || state.career.campaign().is_none() {
        return;
    }
    if let (Some(key), Some(scene)) = (
        dy::eject_key(zone),
        state.area.as_ref().map(|a| a.binding().scene),
    ) {
        state.warp_request = Some(wn::Request {
            key,
            scene,
            site: 0,
            home: state.player.position,
            fee: 0,
        });
        state.moving = false;
    }
}

/// A Dynamis beastman or Kindred defeated in Dynamis: its family's ancient
/// currency (`dynamis::coins`), to the bag.
pub(super) fn defeated(state: &mut State, id: u32) {
    let Some(zone) = zone_of(state).filter(|z| dy::is_dynamis(*z)) else {
        return;
    };
    run_fall(state, zone, id);
    if let Some(m) = ds::mob(id).filter(|m| m.zone == zone) {
        // A called beastman's currency (its dynamis_beastmen mixin).
        if let Some(family) = m.coin {
            pay_coins(state, id, family, m.levels.1.min(75), m.notorious);
        }
        return;
    }
    let Some(spawn) = crate::field_spawns::spawn(id).filter(|s| s.zone == zone) else {
        return;
    };
    let Some(point) = spawn
        .lsb
        .and_then(|l| crate::lsb_mobs::tables().ok()?.spawn(l))
    else {
        return;
    };
    let Ok(tables) = crate::lsb_mobs::tables() else {
        return;
    };
    let Some(pool) = tables.pool(point) else {
        return;
    };
    // LandSandBoat gives its currency mixin (`mixins/dynamis_beastmen.lua`)
    // to the Dynamis beastmen and Kindred: its `dynamis_*` species.
    if !pool.species.starts_with("dynamis_") {
        return;
    }
    let notorious = tables.notorious(point);
    pay_coins(state, id, &pool.family, spawn.level, notorious);
}

/// The ancient currency a beastman of `family` pays (`dynamis::coins`), to
/// the bag.
fn pay_coins(state: &mut State, id: u32, family: &str, level: u8, notorious: bool) {
    let mut seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id);
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1000) as u32
    };
    let coins = dy::coins(family, level, notorious, &mut draw);
    let now = state.clock.ticks();
    for coin in coins {
        if let Ok(item) = crate::inventory::Item::decode(u32::from(coin)) {
            let events =
                state
                    .treasure
                    .deliver(item, &mut state.inventory, &state.mog_room.bags, now);
            for e in events {
                state.battle.push(now, crate::battle::Kind::FieldDrop(e));
            }
        }
    }
}

fn label(item: u16) -> &'static str {
    crate::inventory::Item::decode(u32::from(item)).map_or("item", |i| i.label())
}

/// The exchange rate the engine pays: LandSandBoat's, at most what one
/// stack of the bag holds (ENGINE-AUTHORED: the engine's bag keeps one
/// stack of 99 pieces of a kind, so LandSandBoat's 100 is paid as 99).
pub fn exchange_rate(ex: dy::Exchange) -> u16 {
    let cap = crate::inventory::Item::decode(u32::from(ex.tiers[0]))
        .ok()
        .and_then(crate::inventory::drop_items::drop_item)
        .map_or(99, |d| d.stack);
    ex.rate.min(cap)
}

/// What a goblin's row takes and gives: (item taken, count, item given,
/// count).
fn trade(ex: dy::Exchange, action: u8) -> Option<(u16, u16, u16, u16)> {
    let rate = exchange_rate(ex);
    match action {
        dy::EXCHANGE_SINGLES => Some((ex.tiers[0], rate, ex.tiers[1], 1)),
        dy::EXCHANGE_HUNDREDS => Some((ex.tiers[1], rate, ex.tiers[2], 1)),
        dy::BREAK_TEN_THOUSAND => Some((ex.tiers[2], 1, ex.tiers[1], rate)),
        a if a >= dy::SHOP => {
            let row = dy::shop(ex.zone).nth(usize::from(a - dy::SHOP))?;
            Some((ex.tiers[1], row.price, row.item, 1))
        }
        _ => None,
    }
}

/// A uniform draw for `id` at this tick and win count.
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(41);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A fall in the run: a placeholder's lottery, a statue's granule or
/// refill, a megaboss's win.
fn run_fall(state: &mut State, zone: u16, id: u32) {
    let now = state.clock.ticks();
    let d = draw(state, id);
    let Some(mut run) = state.dynamis_run.take().filter(|r| r.zone == zone) else {
        return;
    };
    let called = if crate::field_spawns::spawn(id).is_some() {
        run.placeholder_fell(id, now, d)
    } else {
        Vec::new()
    };
    let fell = run.fell(id, now, d);
    state.dynamis_run = Some(run);
    for m in called {
        log(state, dy::Event::Called(m));
    }
    match fell {
        ds::Fell::Nothing => {}
        ds::Fell::Time(n, new) => {
            if !new {
                return;
            }
            let minutes = dy::time_extensions()
                .iter()
                .filter(|t| t.dynamis == zone)
                .nth(usize::from(n))
                .map_or(0, |t| t.minutes);
            log(state, dy::Event::Granule(n));
            if let Some(v) = state.dynamis_visit.as_mut().filter(|v| v.zone == zone) {
                v.extend(minutes);
                log(state, dy::Event::Extended { minutes });
            }
        }
        ds::Fell::Refill(eye) => {
            let near = state
                .npcs
                .iter()
                .find(|n| n.id == id)
                .is_none_or(|n| n.position.distance(state.player.position) < ds::REFILL_REACH);
            if !near || eye == ds::Eye::Red || state.health.hp == 0 {
                return;
            }
            let caps = state.resource_caps();
            let event = if eye == ds::Eye::Green {
                let amount = u32::from(caps.hp.saturating_sub(state.health.hp));
                state.health.hp = caps.hp;
                dy::Event::Refilled { hp: true, amount }
            } else {
                let amount = u32::from(caps.mp.saturating_sub(state.magic.mana));
                state.magic.mana = caps.mp;
                dy::Event::Refilled { hp: false, amount }
            };
            log(state, event);
        }
        ds::Fell::Lord => {
            if let Some(bit) = dy::entry_into(zone).map(|e| e.bit) {
                if !state.dynamis.beaten(bit) {
                    state.dynamis.beat(bit);
                    log(state, dy::Event::Won(bit));
                }
            }
        }
    }
}

/// The ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    if !dy::is_dynamis(zone) {
        return Vec::new();
    }
    ds::markers(zone)
        .filter_map(|(id, at)| {
            let at = Vec3::new(at[0], -at[1], at[2]);
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            let q = ds::qm(zone, id).next()?;
            ((g.height - at.y).abs() <= 2.5).then(|| Npc {
                id,
                name: "???".into(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![ds::hint(q)],
            })
        })
        .collect()
}

/// Examine `actor`: a ??? of Dynamis. `true` when it is one.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    if !ds::actor(zone, actor) {
        return false;
    }
    let d = draw(state, actor);
    let examined = match state.dynamis_run.take() {
        Some(mut run) if run.zone == zone => {
            let e = run.examine(actor, |item| state.craft_held(item) > 0, d);
            state.dynamis_run = Some(run);
            e
        }
        other => {
            state.dynamis_run = other;
            ds::Examined::Nothing
        }
    };
    let page = match examined {
        ds::Examined::Nothing => dy::text::NOTHING.to_string(),
        ds::Examined::Asks(q) => ds::hint(q),
        ds::Examined::Calls(q, monster) => {
            // No trade window: the items are handed over as the ??? is
            // examined.
            for item in &q.items {
                state.craft_take(*item, 1);
                log(state, dy::Event::Handed(*item));
            }
            log(state, dy::Event::Called(monster));
            dy::Event::Called(monster).text()
        }
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

/// Whether Dynamis monster `id` stands (the run stands it).
pub(super) fn up(state: &State, id: u32) -> bool {
    state
        .dynamis_run
        .as_ref()
        .is_some_and(|r| r.up(id, state.clock.ticks()))
}

/// Where a Dynamis monster stands: beside the ??? that called it, else at
/// its spot (engine frame).
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    state
        .dynamis_run
        .as_ref()
        .and_then(|r| r.spot(id))
        .or_else(|| ds::mob(id).map(ds::Mob::spot))
}

impl Authority {
    /// Dynamis's statues and calls settle once nothing fights: the fallen
    /// leave the population, and a monster the run stands joins it.
    pub(super) fn settle_dynamis(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = zone_of(state) else {
            return;
        };
        if !dy::is_dynamis(zone)
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        let fallen = crate::quest_spawns::zone_spawns(zone).any(|s| {
            s.caller == crate::quest_spawns::Caller::Dynamis
                && state.quest_spawn_present(s.id)
                && !up(state, s.id)
        });
        if fallen && self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_ref();
        let Some(run) = state.dynamis_run.as_ref() else {
            return;
        };
        let now = state.clock.ticks();
        let missing: Vec<u32> = run
            .standing(now)
            .filter(|m| !state.quest_spawn_present(*m))
            .collect();
        if missing.is_empty() || !state.area_combat.enabled() {
            return;
        }
        // A monster no owned floor bears is never stood (its call is lost).
        let unplaced: Vec<u32> = missing
            .iter()
            .copied()
            .filter(|m| {
                let Some(s) = crate::quest_spawns::spawn(*m) else {
                    return true;
                };
                let at = spot(state, *m).unwrap_or(s.at);
                let Some(g) = state.collision.ground(Vec2::new(at.x, at.z), at.y + 2.) else {
                    return true;
                };
                let actor = s.actor(Vec3::new(at.x, g.height, at.z));
                super::crystal_war_actions::stand_near(&state.collision, &actor, &[]).is_none()
            })
            .collect();
        if let Some(run) = self.state.as_mut().dynamis_run.as_mut() {
            for m in &unplaced {
                run.unplace(*m);
            }
        }
        if missing.len() > unplaced.len() && self.summon_quest_spawns().is_err() {
            if let Some(run) = self.state.as_mut().dynamis_run.as_mut() {
                for m in missing {
                    run.unplace(m);
                }
            }
        }
    }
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
        Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap()
    }

    /// A San d'Oria Warrior of `level` (at most 70: the four limit breaks
    /// below the Stars are done).
    fn character(h: &mut Authority, level: u8) {
        use crate::jobs::Career;
        let mut c = Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
        ] {
            unlock(&mut c).unwrap();
        }
        if level > 1 {
            c.award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                crate::job_content::rules_for(c).unwrap(),
            )
            .unwrap();
        }
        h.state.career = c;
        assert_eq!(h.state.warp_level(), level);
    }

    fn bastok_mines() -> Authority {
        let e = dy::entries().iter().find(|e| e.zone == 234).unwrap();
        area(234, e.position)
    }

    #[test]
    fn the_vial_the_hourglass_and_the_entry_follow_the_unlock() {
        let mut h = bastok_mines();
        character(&mut h, 70);
        let entry = dy::entries().iter().position(|e| e.zone == 234).unwrap();
        let e = &dy::entries()[entry];
        let site = wn::site_for(234, e.id).unwrap().clone();
        // Before the unlock: the markings' own page, no menu.
        assert!(examine(h.state.as_mut(), e.id));
        assert!(!h.state.dynamis.vial());
        assert_eq!(h.state.dynamis_menu(&site), None);
        // After it: the vial.
        assert!(h.state.as_mut().dynamis.unlock());
        assert!(examine(h.state.as_mut(), e.id));
        assert!(h.state.dynamis.vial());
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|l| matches!(l.kind, crate::battle::Kind::Dynamis(dy::Event::Vial))));
        // A goblin sells the hourglass for 50,000 gil.
        let lootblox = &dy::vendors()[0];
        let vendor = wn::site_for(lootblox.zone, lootblox.id).unwrap().clone();
        let buy = wn::Choice::Dynamis(dy::BUY_HOURGLASS);
        h.state.as_mut().wallet = h.state.wallet.prepare();
        assert_eq!(
            h.state.dynamis_blocker(&vendor, buy).as_deref(),
            Some("Requires 50000 gil")
        );
        assert!(h.state.as_mut().wallet.credit(60_000));
        assert_eq!(h.state.dynamis_blocker(&vendor, buy), None);
        assert!(choose(h.state.as_mut(), &vendor, buy).unwrap());
        assert!(h.state.dynamis.hourglass());
        assert_eq!(h.state.wallet.gil(), 10_000);
        assert!(!choose(h.state.as_mut(), &vendor, buy).unwrap());
        // The markings now offer Dynamis - Bastok.
        let menu = h.state.dynamis_menu(&site).unwrap();
        let key = dy::entry_key(entry).unwrap();
        assert_eq!(menu.entries[0].choice, wn::Choice::Go(key));
        assert_eq!(menu.entries[0].blocker, None);
        assert!(choose(h.state.as_mut(), &site, wn::Choice::Go(key)).unwrap());
        assert_eq!(h.state.warp_request.unwrap().key, key);
        assert_eq!(h.state.dynamis_visit, Some(dy::Visit::enter(186)));
        assert!(h.state.dynamis.visited(e.bit));
        // The request holds the entry while it waits.
        tick(h.state.as_mut());
        assert!(h.state.dynamis_visit.is_some());
    }

    #[test]
    fn entry_asks_the_level_and_each_areas_terms() {
        let mut h = bastok_mines();
        character(&mut h, 60);
        let mut r = dy::Record::default();
        r.unlock();
        r.take_vial();
        r.take_hourglass();
        h.state.as_mut().dynamis = r;
        let e = dy::entries().iter().find(|e| e.zone == 234).unwrap();
        assert_eq!(
            h.state.dynamis_entry_reason(e).as_deref(),
            Some("Players who have not reached level 65 are prohibited from entering Dynamis.")
        );
        character(&mut h, 65);
        assert_eq!(h.state.dynamis_entry_reason(e), None);
        let beaucedine = dy::entry_into(134).unwrap();
        assert_eq!(
            h.state.dynamis_entry_reason(beaucedine).as_deref(),
            Some(dy::text::NOT_YET)
        );
        for bit in 1..=4 {
            h.state.as_mut().dynamis.beat(bit);
        }
        assert_eq!(h.state.dynamis_entry_reason(beaucedine), None);
        let valkurm = dy::entry_into(39).unwrap();
        assert_eq!(
            h.state.dynamis_entry_reason(valkurm).as_deref(),
            Some(dy::text::NOT_YET)
        );
        let tavnazia = dy::entry_into(42).unwrap();
        assert_eq!(
            h.state.dynamis_entry_reason(tavnazia).as_deref(),
            Some(dy::text::NOT_YET)
        );
    }

    #[test]
    fn the_hour_runs_out_and_a_character_without_one_is_sent_out() {
        let out = dy::eject(186).unwrap();
        let mut h = area(186, out.position);
        character(&mut h, 70);
        // No hour (a save made inside): sent out at once.
        tick(h.state.as_mut());
        assert_eq!(
            h.state.warp_request.unwrap().key,
            dy::eject_key(186).unwrap()
        );
        let mut h = area(186, out.position);
        character(&mut h, 70);
        h.state.as_mut().dynamis_visit = Some(dy::Visit::enter(186));
        tick(h.state.as_mut());
        assert!(h.state.battle.entries().iter().any(|l| matches!(
            l.kind,
            crate::battle::Kind::Dynamis(dy::Event::Began { minutes: 60 })
        )));
        assert!(h.state.warp_request.is_none());
        h.state.as_mut().dynamis_visit.as_mut().unwrap().ticks = 2;
        tick(h.state.as_mut());
        assert!(h.state.warp_request.is_none());
        tick(h.state.as_mut());
        assert_eq!(
            h.state.warp_request.unwrap().key,
            dy::eject_key(186).unwrap()
        );
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|l| matches!(l.kind, crate::battle::Kind::Dynamis(dy::Event::Expired))));
        // The Somnial Threshold's way out.
        let mut h = area(186, out.position);
        character(&mut h, 70);
        h.state.as_mut().dynamis_visit = Some(dy::Visit::enter(186));
        tick(h.state.as_mut());
        let site = wn::site_for(186, out.id).unwrap().clone();
        let menu = h.state.dynamis_menu(&site).unwrap();
        let key = dy::eject_key(186).unwrap();
        assert_eq!(menu.entries[0].choice, wn::Choice::Go(key));
        assert_eq!(menu.entries[0].blocker, None);
        assert!(choose(h.state.as_mut(), &site, wn::Choice::Go(key)).unwrap());
        assert_eq!(h.state.warp_request.unwrap().key, key);
    }

    #[test]
    fn xarcabard_opens_the_way_at_rank_six() {
        let e = dy::entry_into(135).unwrap();
        let mut h = area(dy::XARCABARD, e.position);
        character(&mut h, 70);
        tick(h.state.as_mut());
        // A new San d'Oria character is rank 1.
        assert!(!h.state.dynamis.unlocking());
    }

    #[test]
    fn a_quadav_of_dynamis_bastok_drops_byne_bills() {
        use crate::inventory::Item;
        let out = dy::eject(186).unwrap();
        let mut h = area(186, out.position);
        character(&mut h, 70);
        let quadav = crate::field_spawns::zone_spawns(186)
            .find(|s| s.name == "Vanguard Vigilante")
            .unwrap()
            .id;
        let nightmare = crate::field_spawns::zone_spawns(39)
            .find(|s| s.name.starts_with("Nightmare"))
            .unwrap()
            .id;
        // At 10 % a kill, two hundred kills drop some.
        for _ in 0..200 {
            h.state.as_mut().clock.tick();
            defeated(h.state.as_mut(), quadav);
            // Another area's monster pays nothing here.
            defeated(h.state.as_mut(), nightmare);
        }
        let bills = h.state.inventory.count(Item::OneByneBill);
        assert!((1..=60).contains(&bills), "{bills}");
        assert_eq!(h.state.inventory.count(Item::OrdelleBronzepiece), 0);
        assert_eq!(h.state.inventory.count(Item::TukukuWhiteshell), 0);
        // Outside Dynamis nothing drops.
        let mut town = bastok_mines();
        defeated(town.state.as_mut(), quadav);
        assert_eq!(town.state.inventory.count(Item::OneByneBill), 0);
    }

    #[test]
    fn the_wire_carries_dynamis_rows() {
        for choice in [
            wn::Choice::Dynamis(dy::BUY_HOURGLASS),
            wn::Choice::Go(dy::entry_key(1).unwrap()),
            wn::Choice::Go(dy::eject_key(39).unwrap()),
        ] {
            let (kind, index) = super::super::warp_choice_bytes(choice);
            assert_eq!(super::super::warp_choice_decode(kind, index), Ok(choice));
        }
        assert!(super::super::warp_choice_decode(13, 0).is_err());
    }
}
