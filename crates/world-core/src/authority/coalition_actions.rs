//! re839: Coalition Assignments in the authority (`crate::coalition`,
//! ENGINE-AUTHORED; the record is `soa::Record`'s desk).
//!
//! A coalition's Task Delegator is a warp-network site
//! (`warp_network::Role::Coalition`): speaking to it sets its pages (the
//! owned desk text; the first visit gives the imprimaturs) and, while its
//! dialogue is open, its menu ([`State::coalition_menu`]) offers the
//! coalition's assignments, the report and the cancellation as
//! `Command::Warp(Choice::Coalition(_))` rows. The objectives are met in
//! the field: a defeat of the named species ([`defeat`]), standing at the
//! place ([`tick`]) or a `/cheer` there ([`cheer`]); a delivery's items are
//! taken at the report.
use super::*;
use crate::coalition::{self as co, Coalition};
use crate::warp_network as wn;

fn coalition(site: &wn::Site) -> Option<Coalition> {
    let wn::Role::Coalition(i) = site.role else {
        return None;
    };
    Coalition::ALL.get(usize::from(i)).copied()
}

fn log(state: &mut State, events: Vec<crate::soa::Event>) {
    for e in events {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::Adoulin(e));
    }
}

/// How many of the held delivery's item the bag holds (0 for the others).
fn carried(state: &State) -> u16 {
    match state.soa.desk().held().map(|a| a.task) {
        Some(co::Task::Deliver { item, .. }) => state.inventory.count(item),
        _ => 0,
    }
}

/// Speaking to `actor`: a coalition's Task Delegator sets its pages.
/// `true` when it was one.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(c) = Coalition::of_delegator(zone, actor) else {
        return false;
    };
    if state.career.campaign().is_none() || wn::site_for(zone, actor).is_none() {
        return false;
    }
    let mut record = state.soa;
    let pages = record.desk_pages(c);
    state.soa = record;
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = pages;
    }
    true
}

impl State {
    /// re839: the menu of a coalition desk whose dialogue is open (`None`
    /// before the Pioneer's Badge: its pages say why).
    pub fn coalition_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        let c = coalition(site)?;
        if !self.soa.has(crate::soa::Key::PioneersBadge) {
            return None;
        }
        let mut entries = Vec::new();
        let held = self.soa.desk().held().filter(|a| a.coalition == c);
        if held.is_some() {
            for (code, line, engine) in [
                (co::REPORT, co::lines::ROW_REPORT, co::text::ROW_REPORT),
                (co::CANCEL, co::lines::ROW_CANCEL, co::text::ROW_CANCEL),
            ] {
                let choice = wn::Choice::Coalition(code);
                let label = co::say(c, &[line], &Default::default());
                entries.push(wn::Entry {
                    choice,
                    label: if label.is_empty() {
                        engine.into()
                    } else {
                        label
                    },
                    fee: 0,
                    blocker: self.coalition_blocker(site, choice),
                });
            }
        }
        for a in co::assignments(c) {
            let choice = wn::Choice::Coalition(a.id);
            entries.push(wn::Entry {
                choice,
                label: format!("{} {} | 1 imprimatur", a.label(), a.brief),
                fee: 0,
                blocker: self.coalition_blocker(site, choice),
            });
        }
        // The desk's latest two pages (the menu shows two lines; the
        // stock is in the title): its greeting and offer, the first
        // visit's imprimaturs, the held assignment, or what a row did.
        let pages = self
            .npcs
            .iter()
            .find(|n| n.id == site.id)
            .map(|n| n.pages.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| {
                let mut pages = vec![
                    co::greeting(c),
                    co::say(c, &[co::lines::OFFER], &Default::default()),
                ];
                pages.retain(|p| !p.is_empty());
                pages
            });
        let lines = pages[pages.len().saturating_sub(2)..].to_vec();
        Some(wn::Menu {
            site: site.id,
            title: format!(
                "{} | Task Delegator | {} imprimatur{}",
                c.name(),
                self.soa.desk().stock,
                if self.soa.desk().stock == 1 { "" } else { "s" }
            ),
            lines,
            entries,
        })
    }
    /// re839: why a coalition desk row cannot be taken now.
    pub fn coalition_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason.into());
        }
        if self.career.campaign().is_none() {
            return Some("Coalition assignments require a campaign character".into());
        }
        let (Some(c), wn::Choice::Coalition(code)) = (coalition(site), choice) else {
            return Some("This desk does not offer that".into());
        };
        if code != co::REPORT
            && code != co::CANCEL
            && co::assignment(code).is_none_or(|a| a.coalition != c)
        {
            return Some("This desk does not offer that".into());
        }
        self.soa.desk_blocker(c, code, carried(self))
    }
}

/// Take a desk row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.coalition_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let (Some(c), wn::Choice::Coalition(code)) = (coalition(site), choice) else {
        return Ok(false);
    };
    let mut record = state.soa;
    let mut events = Vec::new();
    let Ok((pages, take)) = record.desk_choose(c, code, carried(state), &mut events) else {
        return Ok(false);
    };
    if let Some((item, n)) = take {
        if !state.inventory.remove(item, u16::from(n)) {
            return Ok(false);
        }
    }
    state.soa = record;
    log(state, events);
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == site.id) {
        npc.pages = pages;
    }
    Ok(true)
}

/// A field fight won against actor `id`: a held patrol or clearing counts
/// it when it is a field spawn of the named species in its area.
pub(super) fn defeat(state: &mut State, id: u32) {
    if state.career.campaign().is_none() || state.soa.desk().held == 0 {
        return;
    }
    let Some(s) = crate::field_spawns::spawn(id) else {
        return;
    };
    let mut record = state.soa;
    let mut events = Vec::new();
    if record.desk_defeat(s.zone, &s.name, &mut events) {
        state.soa = record;
        log(state, events);
    }
}

fn place(state: &mut State, cheer: bool) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    if state.career.campaign().is_none() || state.soa.desk().held == 0 {
        return;
    }
    let mut record = state.soa;
    let mut events = Vec::new();
    if record.desk_place(zone, state.player.position, cheer, &mut events) {
        state.soa = record;
        log(state, events);
    }
}

/// Each tick: a held survey or frontline support met where the character
/// stands.
pub(super) fn tick(state: &mut State) {
    if !matches!(
        state.soa.desk().held().map(|a| a.task),
        Some(co::Task::Reach { .. } | co::Task::Survey { .. })
    ) {
        return;
    }
    place(state, false);
}

/// A `/cheer` began: a held morale boost met where the character stands.
pub(super) fn cheer(state: &mut State) {
    place(state, true);
}
