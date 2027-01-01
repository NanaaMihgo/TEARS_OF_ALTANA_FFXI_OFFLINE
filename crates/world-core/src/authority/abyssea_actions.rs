//! re803: Abyssea in the authority (`crate::abyssea`): the maws of La
//! Theine Plateau, Konschtat Highlands and Tahrongi Canyon and their Abyssea
//! twins, the visit's clock (hidden time, visitant status, the searing ward
//! and the eject), the Conflux Surveyor, the Veridical Confluxes, cruor from
//! kills, and "A Journey Begins" / "The Truth Beckons" at Joachim in Port
//! Jeuno.
//!
//! The maws and confluxes are warp sites (`warp_network::Network::Abyssea`):
//! examining one names its owned event for presentation (`State::maw_event`)
//! and its menu offers the passage; the host carries a passage out as any
//! warp. The eject and the searing-ward return are passages the clock asks
//! for itself (no menu). The visit is session state: the host carries it
//! across a warp within the same area (`Authority::carry_abyssea`), and a
//! character entering an Abyssea area any other way starts a fresh visit.
//!
//! re810: atma and lights (`crate::abyssea_atma`): a notorious monster's
//! defeat gives its atma, the Atma Infusionist's menu infuses held atma
//! (cruor, Lunar Abyssite slots) and purges them, the Cruor Prospectors of
//! the Scars of Abyssea areas sell the first Lunar Abyssite, and a defeat
//! can make the body emit a light by how the killing blow landed.
use super::*;
use crate::abyssea as ab;
use crate::abyssea_atma as atma;
use crate::owned_text::Fill;
use crate::warp_network as wn;

/// A conflux's owned question with the cruor balance.
fn conflux_ask(cruor: u32) -> String {
    ab::say(
        ab::lines::CONFLUX_ASK,
        &Fill::default().with_slot(8, cruor.min(i32::MAX as u32) as i32),
    )
}

/// The Conflux Surveyor's owned greeting (it names the stones).
fn surveyor() -> String {
    ab::say(
        ab::lines::SURVEYOR,
        &Fill::default().with_name(&ab::stones_name(2)),
    )
}

/// The Cruor Prospector's owned greeting, then (ENGINE) the cruor
/// balance.
fn prospector(cruor: u32) -> String {
    let greeting = ab::say(ab::lines::PROSPECTOR, &Fill::default());
    format!("{greeting} (Cruor balance: {cruor})")
        .trim()
        .to_owned()
}

/// The owned "not enough cruor" line.
fn not_enough_cruor() -> String {
    ab::say(ab::lines::NOT_ENOUGH_CRUOR, &Fill::default())
}

impl State {
    fn abyssea_zone(&self) -> Option<u16> {
        self.area.as_ref().map(|a| a.binding().area_ordinal)
    }
    /// re803: the menu of an Abyssea site whose dialogue is open.
    pub fn abyssea_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        let zone = site.at.zone;
        let cruor = self.abyssea.cruor();
        let mut entries = Vec::new();
        let mut lines = Vec::new();
        match site.role {
            wn::Role::AbysseaMaw(i) => {
                let m = ab::maws().get(usize::from(i))?;
                if m.side == ab::Side::Entrance && self.warp_level() < ab::LEVEL {
                    return None;
                }
                let key = ab::maw_key(usize::from(i))?;
                lines.push(ab::maw_draw(zone));
                entries.push(wn::Entry {
                    choice: wn::Choice::Go(key),
                    label: format!("{} | no fee", wn::destination(key)?.label),
                    fee: 0,
                    blocker: self.abyssea_blocker(site, wn::Choice::Go(key)),
                });
            }
            wn::Role::Conflux(i) => {
                let c = ab::confluxes().get(usize::from(i))?;
                lines.push(conflux_ask(cruor));
                if !self.abyssea.activated(zone, c.n) {
                    let choice = wn::Choice::Abyssea(ab::ACTIVATE);
                    entries.push(wn::Entry {
                        choice,
                        label: format!("Activate Conflux #{:02} | {} cruor", c.n, c.cost()),
                        fee: 0,
                        blocker: self.abyssea_blocker(site, choice),
                    });
                } else {
                    for (j, d) in ab::confluxes().iter().enumerate() {
                        if d.zone != zone || d.n == c.n || !self.abyssea.activated(zone, d.n) {
                            continue;
                        }
                        let key = ab::conflux_key(j)?;
                        entries.push(wn::Entry {
                            choice: wn::Choice::Go(key),
                            label: format!("Warp to Conflux #{:02} | {} cruor", d.n, d.cost()),
                            fee: 0,
                            blocker: self.abyssea_blocker(site, wn::Choice::Go(key)),
                        });
                    }
                }
            }
            wn::Role::AbysseaService(i)
                if ab::services()
                    .get(usize::from(i))
                    .is_some_and(|s| s.role != ab::Role::Surveyor) =>
            {
                return self.atma_menu(site, usize::from(i));
            }
            wn::Role::AbysseaService(i) => {
                let s = ab::services().get(usize::from(i))?;
                if s.role != ab::Role::Surveyor {
                    return None;
                }
                let visit = self.abyssea_visit.filter(|v| v.zone == zone);
                let visitant = visit.is_some_and(|v| v.visitant);
                lines.push(surveyor());
                if visitant {
                    lines.push(format!(
                        "Visitant status: {} minutes remaining.",
                        visit.map_or(0, |v| v.seconds() / 60)
                    ));
                } else if self.abyssea.stored() > 0 {
                    lines.push(ab::say(
                        ab::lines::STORED,
                        &Fill::numbers(&[(self.abyssea.stored() / 60).min(i32::MAX as u32) as i32]),
                    ));
                    let choice = wn::Choice::Abyssea(ab::TAKE_STORED);
                    entries.push(wn::Entry {
                        choice,
                        label: format!(
                            "Set to remaining time: {} min.",
                            self.abyssea.stored() / 60
                        ),
                        fee: 0,
                        blocker: self.abyssea_blocker(site, choice),
                    });
                }
                for n in 1..=ab::STONE_CAP {
                    let choice = wn::Choice::Abyssea(n);
                    if n > self.abyssea.stones() {
                        break;
                    }
                    let minutes = self.abyssea_granted(zone, n) / 60;
                    entries.push(wn::Entry {
                        choice,
                        label: format!(
                            "{n} Traverser Stone{}: {minutes} min.",
                            if n == 1 { "" } else { "s" }
                        ),
                        fee: 0,
                        blocker: self.abyssea_blocker(site, choice),
                    });
                }
                if self.abyssea.stones() == 0 {
                    lines.push(ab::say(
                        ab::lines::SEEK_JOACHIM,
                        &Fill::default().with_name(&ab::stones_name(2)),
                    ));
                }
                lines.push(format!("Traverser Stones held: {}", self.abyssea.stones()));
                // re810: the surveyor shows the visit's lights (LandSandBoat's
                // `displayAbysseaLights`).
                if visitant {
                    lines.extend(atma::intensity_lines(visit.map_or([0; 7], |v| v.lights)));
                }
            }
            _ => return None,
        }
        Some(wn::Menu {
            site: site.id,
            title: format!(
                "{} | {}",
                wn::area_name(zone).unwrap_or("Abyssea"),
                site.name
            ),
            lines,
            entries,
        })
    }
    /// re810: the Cruor Prospector's and Atma Infusionist's menus.
    fn atma_menu(&self, site: &wn::Site, i: usize) -> Option<wn::Menu> {
        let s = ab::services().get(i)?;
        let zone = site.at.zone;
        let mut lines = Vec::new();
        let mut entries = Vec::new();
        let row = |choice: wn::Choice, label: String| wn::Entry {
            choice,
            label,
            fee: 0,
            blocker: self.abyssea_blocker(site, choice),
        };
        match s.role {
            ab::Role::Prospector => {
                lines.push(prospector(self.abyssea.cruor()));
                if atma::LUNAR_ZONES.contains(&zone) && !self.abyssea.first_lunar() {
                    lines.push(atma::say(atma::lines::LUNAR));
                    entries.push(row(
                        wn::Choice::Abyssea(atma::BUY_LUNAR),
                        format!("Lunar Abyssite | {} cruor", atma::LUNAR_PRICE),
                    ));
                }
            }
            ab::Role::Infusionist => {
                let visit = self.abyssea_visit.filter(|v| v.zone == zone && v.visitant);
                let Some(visit) = visit else {
                    lines.push(ab::say(ab::lines::VISITANT_NEEDED, &Fill::default()));
                    return Some(self.service_page(site, lines, entries));
                };
                if self.abyssea.lunar() == 0 {
                    lines.push(atma::say(atma::lines::NOT_CLEARED));
                }
                let infused: Vec<_> = visit.atma.iter().filter_map(|a| atma::atma(*a)).collect();
                lines.push(format!(
                    "Atma infused: {}/{}{}",
                    infused.len(),
                    self.abyssea.lunar(),
                    if infused.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " ({})",
                            infused
                                .iter()
                                .map(|a| a.name)
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }
                ));
                if self.abyssea.held_atma().next().is_none() {
                    lines.push("You do not possess any atma.".into());
                }
                for a in self.abyssea.held_atma() {
                    if visit.atma.contains(&a.index) {
                        continue;
                    }
                    entries.push(row(
                        wn::Choice::Abyssea(atma::ATMA_BASE + a.index),
                        format!("Infuse {} | {} cruor", a.name, atma::ATMA_PRICE),
                    ));
                }
                if !infused.is_empty() {
                    entries.push(row(
                        wn::Choice::Abyssea(atma::PURGE),
                        "Purge all atma".into(),
                    ));
                }
            }
            _ => return None,
        }
        Some(self.service_page(site, lines, entries))
    }
    fn service_page(
        &self,
        site: &wn::Site,
        lines: Vec<String>,
        entries: Vec<wn::Entry>,
    ) -> wn::Menu {
        wn::Menu {
            site: site.id,
            title: format!(
                "{} | {}",
                wn::area_name(site.at.zone).unwrap_or("Abyssea"),
                site.name
            ),
            lines,
            entries,
        }
    }
    /// re810: why a Prospector's or Infusionist's row cannot be taken now.
    fn atma_blocker(&self, role: ab::Role, zone: u16, action: u8) -> Option<String> {
        let visit = self.abyssea_visit.filter(|v| v.zone == zone && v.visitant);
        match (role, action) {
            (ab::Role::Prospector, atma::BUY_LUNAR) => {
                if !atma::LUNAR_ZONES.contains(&zone) {
                    Some("This Cruor Prospector does not offer that".into())
                } else if self.abyssea.first_lunar() {
                    Some("You already have the Lunar Abyssite".into())
                } else {
                    (self.abyssea.cruor() < atma::LUNAR_PRICE).then(not_enough_cruor)
                }
            }
            (ab::Role::Infusionist, _) if visit.is_none() => {
                Some(ab::say(ab::lines::NO_VISITANT, &Fill::default()))
            }
            (ab::Role::Infusionist, atma::PURGE) => visit
                .filter(|v| v.atma.iter().all(|a| *a == 0))
                .map(|_| "No atma is infused".into()),
            (ab::Role::Infusionist, code) if code > atma::ATMA_BASE => {
                let index = code - atma::ATMA_BASE;
                let v = visit?;
                if !self.abyssea.has_atma(index) {
                    Some("You do not possess that atma".into())
                } else if v.atma.contains(&index) {
                    Some(atma::say(atma::lines::ALREADY))
                } else if self.abyssea.lunar() == 0 {
                    Some(atma::say(atma::lines::NOT_CLEARED))
                } else if v.atma.iter().filter(|a| **a != 0).count()
                    >= usize::from(self.abyssea.lunar())
                {
                    Some(crate::owned_text::text(
                        atma::lines::TOO_MANY,
                        &Fill::numbers(&[i32::from(self.abyssea.lunar())]),
                    ))
                } else {
                    (self.abyssea.cruor() < atma::ATMA_PRICE).then(not_enough_cruor)
                }
            }
            _ => Some("Unknown choice".into()),
        }
    }
    /// re810: what the infused atma give (in their Abyssea area only).
    pub fn atma_effects(&self) -> atma::Effects {
        let zone = self.abyssea_zone();
        self.abyssea_visit
            .filter(|v| Some(v.zone) == zone)
            .map_or_else(atma::Effects::default, |v| atma::Effects::of(v.atma))
    }
    /// The visitant seconds spending `stones` would set (the time held now,
    /// or the stored time when no visitant status is held, plus 30 minutes a
    /// stone, at most 120 minutes).
    fn abyssea_granted(&self, zone: u16, stones: u8) -> u32 {
        let base = match self.abyssea_visit.filter(|v| v.zone == zone) {
            Some(v) if v.visitant => v.seconds(),
            _ => self.abyssea.stored(),
        };
        (base + ab::STONE_SECONDS * u32::from(stones)).min(ab::VISITANT_CAP)
    }
    /// re803: why an Abyssea row cannot be taken now.
    pub fn abyssea_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        let zone = site.at.zone;
        match (site.role, choice) {
            (wn::Role::AbysseaMaw(i), wn::Choice::Go(key)) => {
                if ab::maw_key(usize::from(i)) != Some(key) {
                    return Some("This site does not offer that warp".into());
                }
                let m = ab::maws().get(usize::from(i))?;
                if !ab::maw_carried(m) {
                    return Some("This build does not carry that area".into());
                }
                if m.side == ab::Side::Entrance && self.warp_level() < ab::LEVEL {
                    return Some(format!("Requires level {}", ab::LEVEL));
                }
                self.warp_gate(m.destination.zone).map(Into::into)
            }
            (wn::Role::Conflux(i), wn::Choice::Abyssea(ab::ACTIVATE)) => {
                let c = ab::confluxes().get(usize::from(i))?;
                if self.abyssea.activated(zone, c.n) {
                    return Some("This conflux is already activated".into());
                }
                (self.abyssea.cruor() < c.cost()).then(not_enough_cruor)
            }
            (wn::Role::Conflux(i), wn::Choice::Go(key)) => {
                let c = ab::confluxes().get(usize::from(i))?;
                let j = ab::confluxes()
                    .iter()
                    .enumerate()
                    .position(|(j, _)| ab::conflux_key(j) == Some(key))?;
                let d = ab::confluxes().get(j)?;
                if d.zone != zone
                    || d.n == c.n
                    || !self.abyssea.activated(zone, c.n)
                    || !self.abyssea.activated(zone, d.n)
                {
                    return Some("Not yet activated".into());
                }
                (self.abyssea.cruor() < d.cost()).then(not_enough_cruor)
            }
            (wn::Role::AbysseaService(i), wn::Choice::Abyssea(action))
                if ab::services()
                    .get(usize::from(i))
                    .is_some_and(|s| s.role != ab::Role::Surveyor) =>
            {
                let s = ab::services().get(usize::from(i))?;
                if self.abyssea_zone() != Some(zone) || !atma::action(action) {
                    return Some("Speak with a Conflux Surveyor".into());
                }
                self.atma_blocker(s.role, zone, action)
            }
            (wn::Role::AbysseaService(i), wn::Choice::Abyssea(action)) => {
                let s = ab::services().get(usize::from(i))?;
                if s.role != ab::Role::Surveyor || self.abyssea_zone() != Some(zone) {
                    return Some("Speak with a Conflux Surveyor".into());
                }
                let visitant = self
                    .abyssea_visit
                    .is_some_and(|v| v.zone == zone && v.visitant);
                match action {
                    ab::TAKE_STORED if visitant || self.abyssea.stored() == 0 => {
                        Some("No visitant time is stored".into())
                    }
                    ab::TAKE_STORED => None,
                    n if (1..=ab::STONE_CAP).contains(&n) => {
                        if n > self.abyssea.stones() {
                            Some("Not enough Traverser Stones".into())
                        } else if visitant
                            && self
                                .abyssea_visit
                                .is_some_and(|v| v.seconds() >= ab::VISITANT_CAP)
                        {
                            Some(ab::say(ab::lines::NOT_EXTENDED, &Fill::default()))
                        } else {
                            None
                        }
                    }
                    _ => Some("Unknown choice".into()),
                }
            }
            _ => Some("This site does not offer that".into()),
        }
    }
}

/// Examining an Abyssea site or Joachim: its page, its owned event named
/// for presentation, and its menu (`State::abyssea_menu`). `true` when
/// `actor` is one of them.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.abyssea_zone() else {
        return false;
    };
    if zone == ab::PORT_JEUNO && actor == ab::JOACHIM {
        joachim(state);
        return true;
    }
    let Some(site) = wn::site_for(zone, actor) else {
        return false;
    };
    let (page, event) = match site.role {
        wn::Role::AbysseaMaw(i) => {
            let Some(m) = ab::maws().get(usize::from(i)) else {
                return true;
            };
            if m.side == ab::Side::Entrance && state.warp_level() < ab::LEVEL {
                (crate::shadowreign::NOTHING.to_string(), None)
            } else {
                let params = match m.side {
                    ab::Side::Entrance => [0, 1, 0, 0, 0, 0, 0, 0],
                    ab::Side::Exit => [0; 8],
                };
                (ab::maw_draw(zone), Some((m.event, params)))
            }
        }
        wn::Role::Conflux(i) => {
            let Some(c) = ab::confluxes().get(usize::from(i)) else {
                return true;
            };
            (
                conflux_ask(state.abyssea.cruor()),
                Some((c.event, conflux_params(state, c))),
            )
        }
        wn::Role::AbysseaService(i) => {
            let Some(s) = ab::services().get(usize::from(i)) else {
                return true;
            };
            let visit = state.abyssea_visit.filter(|v| v.zone == zone);
            let visitant = visit.is_some_and(|v| v.visitant);
            match s.role {
                ab::Role::Surveyor => (
                    surveyor(),
                    Some((
                        s.event,
                        [
                            if visitant { 3 } else { 0 },
                            visit
                                .filter(|v| v.visitant)
                                .map_or(0, |v| v.seconds() as i32),
                            if visitant {
                                0
                            } else {
                                state.abyssea.stored() as i32
                            },
                            i32::from(state.abyssea.stones()),
                            0,
                            0,
                            0,
                            0,
                        ],
                    )),
                ),
                // Not served: the other wares (see `abyssea`'s notes); re810:
                // the first Lunar Abyssite (`State::atma_menu`).
                ab::Role::Prospector => (prospector(state.abyssea.cruor()), None),
                ab::Role::Fabricant | ab::Role::Infusionist if !visitant => {
                    (ab::say(ab::lines::VISITANT_NEEDED, &Fill::default()), None)
                }
                // re810: the Infusionist's menu (`State::atma_menu`).
                ab::Role::Infusionist if state.abyssea.held_atma().next().is_some() => (
                    ab::say(ab::lines::INFUSIONIST, &Fill::default().with_name("atma")),
                    None,
                ),
                ab::Role::Fabricant | ab::Role::Infusionist => {
                    ("You do not possess any atma.".into(), None)
                }
            }
        }
        _ => return false,
    };
    if let Some((event, params)) = event {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, event, serial, Some(params)));
    }
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

/// LandSandBoat's conflux event parameters: the eight costs packed in
/// pairs, then (activated) the other activated confluxes, 9, 1 and the
/// cruor, or (not activated) 0, the conflux's bit, 2 and the cruor.
fn conflux_params(state: &State, c: &ab::Conflux) -> [i32; 8] {
    let [p0, p1, p2, p3] = ab::packed_costs(c.costs);
    let cruor = state.abyssea.cruor().min(i32::MAX as u32) as i32;
    let bit = i32::from(c.bit());
    if state.abyssea.activated(c.zone, c.n) {
        // re810: #00 (bit 8) counts where the area has one.
        let mask = ab::confluxes()
            .iter()
            .filter(|d| d.zone == c.zone && d.n != c.n && state.abyssea.activated(c.zone, d.n))
            .fold(0, |m, d| m | 1 << d.bit());
        [p0, p1, p2, p3, mask, 9, 1, cruor]
    } else {
        [p0, p1, p2, p3, 0, bit, 2, cruor]
    }
}

/// Joachim: "A Journey Begins" (325), "The Truth Beckons" before (326) and
/// after (327) entering Abyssea; from then on his stone menu (328).
fn joachim(state: &mut State) {
    let level = state.warp_level();
    let today = today(state);
    let (event, params, page) =
        if state.abyssea.journey() == ab::JOURNEY_ARRIVED && level >= ab::LEVEL {
            state.abyssea.journey_done();
            state.abyssea.stones_from(today);
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::Abyssea(ab::Event::JourneyBegins),
            );
            (Some(ab::JOURNEY_EVENT), [0; 8], ab::lines::JOACHIM_GREETING)
        } else if state.abyssea.truth() == ab::TRUTH_ACCEPTED {
            (Some(ab::TRUTH_WAIT_EVENT), [0; 8], ab::lines::JOACHIM_WAIT)
        } else if state.abyssea.truth() == ab::TRUTH_ENTERED {
            state.abyssea.truth_done();
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::Abyssea(ab::Event::TruthBeckons),
            );
            (
                Some(ab::TRUTH_EVENT),
                [0, 0, i32::from(ab::STONE_CAP), 0, 0, 0, 0, 0],
                ab::lines::JOACHIM_WAIT,
            )
        } else if state.abyssea.truth() == ab::TRUTH_DONE {
            (
                Some(ab::STONES_EVENT),
                ab::stones_menu(state.abyssea.stones_ready(today), state.abyssea.stones()),
                ab::lines::JOACHIM_WAIT,
            )
        } else {
            (None, [0; 8], ab::lines::JOACHIM_WAIT)
        };
    if let Some(event) = event {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((ab::PORT_JEUNO, event, serial, Some(params)));
        if event == ab::STONES_EVENT {
            super::event_answer_actions::expect(
                state,
                ab::JOACHIM,
                crate::event_answer::Keeps::Is(ab::STONES_TAKEN),
                crate::event_answer::Otherwise::TraverserStones,
            );
        }
    }
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == ab::JOACHIM) {
        // The player's name as the host knows it at the table (the
        // character's own name is the presenter's).
        npc.pages = vec![ab::say(page, &Fill::default().with_player("adventurer"))];
    }
}

/// The Vana'diel day.
fn today(state: &State) -> u16 {
    let day = state.clock.ticks() / crate::clock::TICKS_PER_MINUTE / 1440;
    u16::try_from(day).unwrap_or(u16::MAX)
}

/// Joachim's stones taken from his menu.
pub(super) fn take_stones(state: &mut State) {
    let today = today(state);
    let taken = state.abyssea.take_stones(today);
    if taken > 0 {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::Abyssea(ab::Event::Stones(taken)),
        );
    }
}

/// Take an Abyssea row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.abyssea_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let zone = site.at.zone;
    match (site.role, choice) {
        (wn::Role::Conflux(i), wn::Choice::Abyssea(ab::ACTIVATE)) => {
            let c = ab::confluxes()
                .get(usize::from(i))
                .ok_or("Missing conflux")?;
            let cost = c.cost();
            if !state.abyssea.spend_cruor(cost) || !state.abyssea.activate(zone, c.n) {
                return Ok(false);
            }
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::Abyssea(ab::Event::Spent { cruor: cost }),
            );
        }
        (wn::Role::AbysseaService(i), wn::Choice::Abyssea(action))
            if ab::services()
                .get(usize::from(i))
                .is_some_and(|s| s.role != ab::Role::Surveyor) =>
        {
            choose_atma(state, zone, action)?;
        }
        (wn::Role::AbysseaService(_), wn::Choice::Abyssea(action)) => {
            let stones = if action == ab::TAKE_STORED { 0 } else { action };
            let seconds = state.abyssea_granted(zone, stones);
            if stones > 0 && !state.abyssea.spend_stones(stones) {
                return Ok(false);
            }
            let visit = state
                .abyssea_visit
                .get_or_insert_with(|| ab::Visit::arrive(zone));
            if !visit.visitant {
                state.abyssea.take_stored();
            }
            visit.zone = zone;
            visit.visitant = true;
            visit.expired = false;
            visit.tether = None;
            visit.ticks = seconds * ab::TICKS_PER_SECOND;
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::Abyssea(ab::Event::Granted {
                    stones,
                    minutes: seconds / 60,
                }),
            );
        }
        (_, wn::Choice::Go(key)) => {
            let scene = state
                .area
                .as_ref()
                .ok_or("Warp source missing")?
                .binding()
                .scene;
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

/// re810: a Prospector's or Infusionist's row (its blocker already passed).
pub(super) fn choose_atma(state: &mut State, zone: u16, action: u8) -> Result<(), String> {
    let tick = state.clock.ticks();
    match action {
        atma::BUY_LUNAR => {
            if !state.abyssea.spend_cruor(atma::LUNAR_PRICE) || !state.abyssea.gain_lunar() {
                return Err("Lunar Abyssite purchase refused".into());
            }
            state.battle.push(
                tick,
                crate::battle::Kind::Abyssea(ab::Event::Spent {
                    cruor: atma::LUNAR_PRICE,
                }),
            );
            state
                .battle
                .push(tick, crate::battle::Kind::Abyssea(ab::Event::Lunar));
        }
        atma::PURGE => {
            let visit = state
                .abyssea_visit
                .as_mut()
                .filter(|v| v.zone == zone)
                .ok_or("No Abyssea visit")?;
            visit.atma = [0; atma::SLOTS];
            state
                .battle
                .push(tick, crate::battle::Kind::Abyssea(ab::Event::Purged));
        }
        code => {
            let index = code - atma::ATMA_BASE;
            let visit = state
                .abyssea_visit
                .as_mut()
                .filter(|v| v.zone == zone)
                .ok_or("No Abyssea visit")?;
            let slot = visit
                .atma
                .iter()
                .position(|a| *a == 0)
                .ok_or("No free atma slot")?;
            if !state.abyssea.spend_cruor(atma::ATMA_PRICE) {
                return Err("Infusion refused".into());
            }
            visit.atma[slot] = index;
            state.battle.push(
                tick,
                crate::battle::Kind::Abyssea(ab::Event::Infused(index)),
            );
        }
    }
    Ok(())
}

/// The cruor a passage costs (a conflux warp: its destination's cost).
pub(super) fn passage_cruor(key: wn::Key) -> u32 {
    ab::confluxes()
        .iter()
        .enumerate()
        .find(|(j, _)| ab::conflux_key(*j) == Some(key))
        .map_or(0, |(_, d)| d.cost())
}

/// The quest ledger follows the record's Abyssea quests (`ab::LEDGER_QUESTS`;
/// a save older than the quest log's Abyssea line catches up here).
pub(super) fn sync_ledger(state: &mut State) {
    for (log, id, status) in state.abyssea.ledger_marks() {
        state.quest_log.mark(log, id, status);
    }
}

/// An Abyssea area's quest (`ab::ZONE_QUESTS`) just completed: the key item
/// the count of completed area quests pays (LandSandBoat's
/// `getZoneKIReward`), kept as a Lunar Abyssite bit or in the quest ledger.
/// Returns it (the closing event's update names it).
pub(super) fn zone_quest_reward(state: &mut State, chain: &crate::quest_log::Chain) -> Option<u16> {
    if chain.log != ab::QUEST_LOG || !ab::ZONE_QUESTS.contains(&chain.id) {
        return None;
    }
    let done = ab::ZONE_QUESTS
        .iter()
        .filter(|q| {
            state.quest_log.status(ab::QUEST_LOG, **q) == crate::quest_log::Status::Completed
        })
        .count();
    let key = *ab::ZONE_REWARDS.get(done.checked_sub(1)?)?;
    let new = if matches!(key, ab::LUNAR_ABYSSITE2 | ab::LUNAR_ABYSSITE3) {
        state.abyssea.gain_lunar_key(key)
    } else {
        state.quest_log.give_key(key)
    };
    if new {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::Abyssea(ab::Event::KeyItem(key)),
        );
    }
    Some(key)
}

/// The visit's clock, each authority tick: a fresh visit on entering an
/// Abyssea area ("The Truth Beckons" advances), the warnings, the searing
/// ward and the eject; Port Jeuno's "A Journey Begins" arrival event.
pub(super) fn tick(state: &mut State) {
    let Some(zone) = state.abyssea_zone() else {
        return;
    };
    sync_ledger(state);
    if zone == ab::PORT_JEUNO
        && state.abyssea.journey() == ab::JOURNEY_NONE
        && state.career.campaign().is_some()
        && state.warp_level() >= ab::LEVEL
        && state.abyssea.journey_arrived()
    {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, ab::JOURNEY_ARRIVAL_EVENT, serial, Some([0; 8])));
    }
    if !ab::is_abyssea(zone) {
        state.abyssea_visit = None;
        return;
    }
    if state.abyssea_visit.is_none_or(|v| v.zone != zone) {
        state.abyssea_visit = Some(ab::Visit::arrive(zone));
        state.abyssea.truth_entered();
    }
    let Some(mut visit) = state.abyssea_visit else {
        return;
    };
    // A passage (or the eject) under way holds the clock until it lands.
    if state.warp_request.is_some() {
        return;
    }
    let event = visit.tick(state.player.position);
    state.abyssea_visit = Some(visit);
    if let Some(e) = event {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::Abyssea(e));
    }
    let key = if visit.expired {
        ab::eject_key(zone)
    } else if event == Some(ab::Event::Returned) {
        ab::ward_key(zone)
    } else {
        None
    };
    if let (Some(key), None) = (key, state.warp_request) {
        if let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) {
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
}

/// A won fight in Abyssea pays cruor (ENGINE-AUTHORED, `abyssea::kill_cruor`).
pub(super) fn kill(state: &mut State, level: u8) {
    let Some(zone) = state.abyssea_zone().filter(|z| ab::is_abyssea(*z)) else {
        return;
    };
    let visitant = state
        .abyssea_visit
        .is_some_and(|v| v.zone == zone && v.visitant);
    let gained = ab::kill_cruor(level, visitant);
    if gained == 0 {
        return;
    }
    let total = state.abyssea.add_cruor(gained);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::Abyssea(ab::Event::Cruor { gained, total }),
    );
}

/// re810: how the killing blow on `opponent` landed (the battle log since
/// the fight started: the last outgoing damage).
pub(super) fn killing_blow(state: &State, opponent: crate::practice::Opponent) -> atma::Kill {
    use crate::battle::{Kind, Source};
    for e in state.battle.entries().iter().rev() {
        match e.kind {
            Kind::Started(o) if o == opponent => break,
            Kind::Hit {
                opponent: o,
                outgoing: true,
                source,
                ..
            } if o == opponent => {
                return match source {
                    Source::WeaponSkill(id) => atma::Kill::of_weapon_skill(id.id()),
                    Source::FastBlade
                    | Source::HeavySwing
                    | Source::WaspSting
                    | Source::Combo
                    | Source::ThousandNeedles => atma::Kill::WeaponSkill,
                    Source::Real(_)
                    | Source::Lingering(_)
                    | Source::Prototype(_)
                    | Source::BardSong => atma::Kill::Magical,
                    _ => atma::Kill::Physical,
                }
            }
            Kind::SamuraiWeaponSkill { id, .. } => return atma::Kill::of_weapon_skill(id.id()),
            Kind::BlueMagicHit { opponent: o, .. } | Kind::NinjutsuDamage { opponent: o, .. }
                if o == opponent =>
            {
                return atma::Kill::Magical
            }
            Kind::HelixHit { .. } | Kind::QuickDraw { .. } | Kind::MagicBurst { .. } => {
                return atma::Kill::Magical
            }
            _ => {}
        }
    }
    atma::Kill::Physical
}

/// re810: a field monster defeated in Abyssea: a notorious monster's atma
/// (LandSandBoat's `giveNMDrops`: the claimer receives each it lacks) and
/// the body's light (`abyssea_atma::light_drop`, the authority's seeded
/// draws).
pub(super) fn defeat(state: &mut State, npc: u32, kill: atma::Kill) {
    let Some(zone) = state.abyssea_zone().filter(|z| ab::is_abyssea(*z)) else {
        return;
    };
    // A field monster, or a notorious monster a ??? called
    // (`crate::abyssea_nms`).
    let (name, notorious) =
        if let Some(spawn) = crate::field_spawns::spawn(npc).filter(|s| s.zone == zone) {
            (spawn.name.clone(), spawn.condition.notorious())
        } else if let Some(spawn) = crate::quest_spawns::spawn(npc)
            .filter(|s| s.zone == zone && s.caller == crate::quest_spawns::Caller::Abyssea)
        {
            (spawn.name.clone(), true)
        } else {
            return;
        };
    let tick = state.clock.ticks();
    if notorious {
        for a in atma::yields(zone, &name) {
            if state.abyssea.gain_atma(a.index) {
                state
                    .battle
                    .push(tick, crate::battle::Kind::Abyssea(ab::Event::Atma(a.index)));
            }
        }
        // Its key items, one time in five each (`crate::abyssea_nms`).
        super::abyssea_nm_actions::key_items(state, npc, &name);
    }
    if state.abyssea_visit.is_none_or(|v| v.zone != zone) {
        return;
    }
    let rng = &mut state.tactical.skills;
    let drop = atma::light_drop(zone, &name, kill, |n| {
        (rng.sample_below(u32::from(n.max(1))) + 1) as u8
    });
    if let (Some((light, amount)), Some(visit)) = (drop, state.abyssea_visit.as_mut()) {
        atma::add(&mut visit.lights, light, amount);
        state.battle.push(
            tick,
            crate::battle::Kind::Abyssea(ab::Event::Light {
                light,
                tier: atma::tier(light, amount),
            }),
        );
    }
}

impl Authority {
    /// re803: carry the Abyssea visit of the area the character leaves into
    /// this (prepared) area when it is the same area (a conflux warp or the
    /// searing-ward return); anything else starts afresh on the next tick.
    pub fn carry_abyssea(&mut self, visit: Option<ab::Visit>) {
        let zone = self.state.abyssea_zone();
        let state = self.state.as_mut();
        state.abyssea_visit = visit
            .filter(|v| Some(v.zone) == zone)
            .map(|v| ab::Visit { tether: None, ..v });
    }
}
