//! The side systems in play (`crate::side_systems`): what a person or an
//! object of theirs offers is a menu of the warp-site kind added to its
//! dialogue ([`State::side_menu`]); a row taken is `Command::Warp` with
//! `Choice::Side` and its number, which the authority looks up again in the
//! same list.
use super::*;
use crate::side_systems::{armor_trades as at, caskets, clamming as cl, guild_points, Event};
use crate::warp_network as wn;

mod apparatus_actions;
pub(super) mod appraisal_actions;
mod armor_trade_actions;
pub(super) mod casket_actions;
#[cfg(test)]
mod challenge_tests;
pub(super) mod chart_actions;
mod clamming_actions;
mod curio_actions;
pub(super) mod digging_actions;
mod domain_actions;
pub(super) mod garrison_actions;
mod giver_actions;
mod guild_actions;
pub(super) mod hunt_actions;
mod porter_actions;
mod renter_actions;
#[cfg(test)]
mod tests;
mod treasure_actions;
pub(super) mod valor_actions;

/// What a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Casket(casket_actions::Act),
    Curio(curio_actions::Act),
    Armor(armor_trade_actions::Act),
    Clam(clamming_actions::Act),
    Valor(valor_actions::Act),
    Guild(guild_actions::Act),
    Porter(porter_actions::Act),
    Treasure(treasure_actions::Act),
    Rent,
    Hunt(hunt_actions::Act),
    Giver(giver_actions::Act),
    Garrison(garrison_actions::Act),
    Chart(chart_actions::Act),
    /// An unappraised item.
    Appraise(u16),
    /// An abjuration bought with Domain points.
    Domain(u16),
    Apparatus(apparatus_actions::Act),
}

struct Row {
    label: String,
    act: Act,
    blocker: Option<String>,
}

impl Row {
    fn new(label: impl Into<String>, act: Act) -> Self {
        Self {
            label: label.into(),
            act,
            blocker: None,
        }
    }
    fn unless(mut self, blocker: Option<String>) -> Self {
        self.blocker = blocker;
        self
    }
}

/// What an actor offers now: the lines above its rows and the rows.
#[derive(Default)]
struct Page {
    lines: Vec<String>,
    rows: Vec<Row>,
}

pub(super) fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, event: Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Side(event));
}

/// The draws of one act of `id` now.
fn draws(state: &State, id: u32) -> impl FnMut() -> u64 {
    let mut n = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(13);
    move || {
        n = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
        crate::treasure::mix(n)
    }
}

/// Item `id` handed over: what the log says of it. `false`: no room.
fn give(state: &mut State, id: u16, count: u16) -> bool {
    let given = state.fish_give(id, count);
    let words = match (given, count) {
        (true, 1) => "You obtain: {item0}.",
        (true, _) => "You obtain: {1} {item0}.",
        (false, _) => "You have no room for: {item0}.",
    };
    log(
        state,
        Event::new(words, [i32::from(id), i32::from(count), 0, 0]),
    );
    given
}

/// "2 Beastcoin": the things of a list `state` lacks, or none.
fn lacking(state: &State, takes: &[(u16, u16)]) -> Option<String> {
    let lack: Vec<String> = takes
        .iter()
        .filter(|(i, n)| state.fish_held(*i) < *n)
        .map(|(i, n)| amount(*i, *n))
        .collect();
    (!lack.is_empty()).then(|| format!("Needs {}", lack.join(", ")))
}

fn amount(item: u16, count: u16) -> String {
    let name = crate::side_systems::item_name(item);
    if count == 1 {
        name
    } else {
        format!("{count} {name}")
    }
}

/// Trade `takes` for `gives`: all or nothing, room for the reward first.
fn exchange(state: &mut State, takes: &[(u16, u16)], gives: u16) -> bool {
    if lacking(state, takes).is_some() {
        return false;
    }
    let mut trial = state.clone();
    if !takes.iter().all(|(i, n)| trial.fish_take(*i, *n)) || !trial.fish_give(gives, 1) {
        give_refused(state, gives);
        return false;
    }
    for (i, n) in takes {
        state.fish_take(*i, *n);
    }
    give(state, gives, 1)
}

fn give_refused(state: &mut State, item: u16) {
    log(
        state,
        Event::new("You have no room for: {item0}.", [i32::from(item), 0, 0, 0]),
    );
}

fn page(state: &State, id: u32) -> Option<Page> {
    let zone = zone_of(state)?;
    if caskets::is_casket(zone, id) {
        return casket_actions::page(state, id);
    }
    if crate::side_systems::curio::is_moogle(id) {
        return Some(curio_actions::page(state, zone));
    }
    if (zone, id) == at::ALPHOLLON {
        let lifts = armor_trade_actions::abjurations(state);
        return Some(domain_actions::offer(state, lifts));
    }
    if zone == cl::ZONE && (id == cl::KEEPER || cl::point(id).is_some()) {
        return Some(clamming_actions::page(state, id));
    }
    if let Some(book) = crate::regimes::book(zone, id) {
        // A book of an area's own field practice offers no regimes.
        let own = state.area.as_ref().is_some_and(|a| a.actor(id).is_some());
        return (!own).then(|| valor_actions::page(state, book));
    }
    if let Some(guild) = guild_points::representative(id) {
        return Some(guild_actions::page(state, guild));
    }
    if porter_actions::is_porter(id) {
        return Some(porter_actions::page(state));
    }
    if renter_actions::is_renter(id) {
        return renter_actions::page(state, id);
    }
    if treasure_actions::is_actor(id) {
        return treasure_actions::page(state, zone, id);
    }
    if crate::side_systems::strange_apparatus::site(id).is_some() {
        return apparatus_actions::page(state, id);
    }
    if chart_actions::is_actor(zone, id) {
        return chart_actions::page(state, zone, id);
    }
    if (zone, id) == crate::side_systems::appraisal::APPRAISER {
        return Some(appraisal_actions::page(state));
    }
    if (zone, id) == at::SAGHEERA {
        return armor_trade_actions::sagheera(state);
    }
    if (zone, id) == crate::znm::RYO {
        return Some(hunt_actions::ryo(state));
    }
    if (zone, id) == crate::znm::SANRAKU {
        return Some(hunt_actions::sanraku(state));
    }
    let garrison = garrison_actions::rows(state, id);
    if !garrison.is_empty() {
        return Some(Page {
            lines: Vec::new(),
            rows: garrison,
        });
    }
    giver_actions::page(state, zone, id)
}

impl State {
    /// `base` (the open dialogue's own site menu) with the side systems'
    /// rows of its actor.
    pub(super) fn side_menu(&self, base: Option<wn::Menu>) -> Option<wn::Menu> {
        let Some(id) = self.conversation.npc_id() else {
            return base;
        };
        let Some(offer) = page(self, id).filter(|p| !p.rows.is_empty()) else {
            return base;
        };
        let mut menu = match base {
            Some(menu) => menu,
            None => {
                let npc = self.npcs.iter().find(|n| n.id == id)?;
                wn::Menu {
                    site: id,
                    title: npc.name.clone(),
                    lines: npc.pages.last().cloned().into_iter().collect(),
                    entries: Vec::new(),
                }
            }
        };
        menu.lines.extend(offer.lines);
        let busy = self.warp_lifecycle_blocker();
        for (i, row) in offer.rows.into_iter().take(200).enumerate() {
            menu.entries.push(wn::Entry {
                choice: wn::Choice::Side(i as u8),
                label: row.label,
                fee: 0,
                blocker: busy.map(Into::into).or(row.blocker),
            });
        }
        Some(menu)
    }

    fn side_row(&self, index: u8) -> Option<Row> {
        page(self, self.conversation.npc_id()?)?
            .rows
            .into_iter()
            .nth(usize::from(index))
    }

    /// Why row `index` cannot be taken now.
    pub(super) fn side_blocker(&self, index: u8) -> Option<String> {
        match self.side_row(index) {
            Some(row) => row.blocker,
            None => Some("That is not offered now".into()),
        }
    }
}

/// Take row `index`. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(state: &mut State, index: u8) -> Result<bool, String> {
    let (Some(id), Some(row)) = (state.conversation.npc_id(), state.side_row(index)) else {
        return Ok(false);
    };
    if row.blocker.is_some() {
        return Ok(false);
    }
    Ok(match row.act {
        Act::Casket(act) => casket_actions::take(state, id, act),
        Act::Curio(act) => curio_actions::take(state, act),
        Act::Armor(act) => armor_trade_actions::take(state, act),
        Act::Clam(act) => clamming_actions::take(state, id, act),
        Act::Valor(act) => valor_actions::take(state, id, act)?,
        Act::Porter(act) => porter_actions::take(state, act),
        Act::Rent => super::chocobo_actions::hire(state, id, 0),
        Act::Treasure(act) => treasure_actions::take(state, id, act),
        Act::Guild(act) => guild_points::representative(id)
            .is_some_and(|guild| guild_actions::take(state, guild, act)),
        Act::Hunt(act) => hunt_actions::take(state, act),
        Act::Giver(act) => giver_actions::take(state, act),
        Act::Apparatus(act) => apparatus_actions::take(state, id, act),
        Act::Chart(act) => chart_actions::take(state, id, act),
        Act::Appraise(item) => appraisal_actions::take(state, item),
        Act::Domain(item) => domain_actions::take(state, item),
        Act::Garrison(act) => garrison_actions::take(state, id, act),
    })
}

/// Talking to or examining `actor`: `true` when the side systems have
/// something to offer there now (its page is set and its menu shows with
/// the dialogue); else its own talk goes on.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    state.side_run.caskets.tens = None;
    state.side_run.slip = None;
    state.side_run.curio = None;
    if caskets::is_casket(zone, actor) {
        return casket_actions::examine(state, actor);
    }
    if zone == cl::ZONE && (actor == cl::KEEPER || cl::point(actor).is_some()) {
        let words = clamming_actions::words(state, actor);
        set_page(state, actor, words);
        return true;
    }
    if renter_actions::is_renter(actor) {
        let words = renter_actions::words(state, actor);
        set_page(state, actor, words);
        return true;
    }
    if treasure_actions::is_actor(actor) {
        let words = treasure_actions::words(state, zone, actor);
        set_page(state, actor, words);
        return true;
    }
    if crate::side_systems::strange_apparatus::site(actor).is_some() {
        let words = apparatus_actions::words(state, actor);
        set_page(state, actor, words);
        return true;
    }
    if chart_actions::is_actor(zone, actor) {
        // Zaldon goes on with his own talk when no fish is brought.
        let offers = page(state, actor).is_some_and(|p| !p.rows.is_empty());
        if offers || actor != crate::side_systems::charts::ZALDON.1 {
            let words = chart_actions::words(state, actor);
            set_page(state, actor, words);
            return true;
        }
        return false;
    }
    let offers = page(state, actor).is_some_and(|p| !p.rows.is_empty());
    if offers && !wn::is_site(zone, actor) {
        let words = if crate::side_systems::curio::is_moogle(actor) {
            curio_actions::WORDS
        } else if (zone, actor) == at::ALPHOLLON {
            armor_trade_actions::abjurer(state)
        } else if guild_points::representative(actor).is_some() {
            guild_actions::WORDS
        } else if porter_actions::is_porter(actor) {
            porter_actions::WORDS
        } else if (zone, actor) == crate::side_systems::appraisal::APPRAISER {
            appraisal_actions::WORDS
        } else if (zone, actor) == crate::znm::RYO {
            hunt_actions::RYO
        } else if (zone, actor) == crate::znm::SANRAKU {
            hunt_actions::SANRAKU
        } else if let Some(words) = giver_actions::words(zone, actor) {
            words
        } else {
            return false;
        };
        set_page(state, actor, words.into());
    }
    offers
}

/// Whether actor `id` of `zone` can have a side system's menu: an NPC with no
/// words of its own is answered only when the area's build knows it here.
pub(super) fn person(zone: u16, id: u32) -> bool {
    crate::side_systems::curio::is_moogle(id)
        || (zone, id) == at::ALPHOLLON
        || (zone, id) == at::SAGHEERA
        || (zone, id) == crate::znm::RYO
        || (zone, id) == crate::znm::SANRAKU
        || zone == cl::ZONE && (id == cl::KEEPER || cl::point(id).is_some())
        || guild_points::representative(id).is_some()
        || porter_actions::is_porter(id)
        || renter_actions::is_renter(id)
        || treasure_actions::is_actor(id)
        || crate::side_systems::strange_apparatus::site(id).is_some()
        || chart_actions::is_actor(zone, id)
        || (zone, id) == crate::side_systems::appraisal::APPRAISER
        || giver_actions::words(zone, id).is_some()
}

fn set_page(state: &mut State, actor: u32, words: String) {
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![words];
    }
}

/// The objects of `zone` the side systems place (undrawn until they show).
pub(super) fn markers(collision: &crate::collision::CollisionWorld, zone: u16) -> Vec<super::Npc> {
    let mut out = casket_actions::markers(zone);
    out.extend(clamming_actions::markers(collision, zone));
    out.extend(treasure_actions::markers(collision, zone));
    out.extend(apparatus_actions::markers(collision, zone));
    out.extend(chart_actions::markers(collision, zone));
    out
}

/// Whether actor `id` is a side system's object that does not show now.
pub(super) fn hidden(state: &State, id: u32) -> bool {
    zone_of(state).is_some_and(|z| {
        caskets::is_casket(z, id) && state.side_run.caskets.get(id).is_none()
            || treasure_actions::hidden(state, z, id)
    })
}

/// A field fight won against `id`.
pub(super) fn defeated(state: &mut State, id: u32) {
    casket_actions::defeated(state, id);
    garrison_actions::defeated(state, id);
    chart_actions::defeated(state, id);
    domain_actions::defeated(state);
}

/// The level cap a Garrison or a chart holds the character at (0: none).
pub(super) fn level_cap(state: &State) -> u8 {
    garrison_actions::level_cap(state).max(chart_actions::level_cap(state))
}

/// The kept part goes along into the next area.
pub(super) fn carry(next: &mut State, previous: &State) {
    next.side = previous.side.clone();
    next.side_run.digging.arrived = next.clock.ticks();
}

pub(super) fn tick(state: &mut State) {
    casket_actions::tick(state);
    garrison_actions::tick(state);
    chart_actions::tick(state);
}
