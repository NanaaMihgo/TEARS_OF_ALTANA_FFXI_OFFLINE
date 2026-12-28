//! The Strange Apparatus in play
//! (`crate::side_systems::strange_apparatus`).
use super::*;
use crate::side_systems::strange_apparatus::{self as sa, Site};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Password,
    Insert,
}

fn act(a: Act) -> super::Act {
    super::Act::Apparatus(a)
}

fn here(state: &State, id: u32) -> Option<(usize, &'static Site)> {
    sa::site(id).filter(|(_, s)| zone_of(state) == Some(s.zone))
}

fn knows(state: &State, n: usize) -> bool {
    let today = crate::side_systems::day(state.clock.ticks());
    state.side.apparatus.knows(n, today)
}

pub(super) fn markers(
    collision: &crate::collision::CollisionWorld,
    zone: u16,
) -> Vec<super::super::Npc> {
    sa::table()
        .sites
        .iter()
        .filter(|s| s.zone == zone)
        .filter_map(|s| {
            Some(super::super::Npc {
                id: s.id,
                name: "Strange Apparatus".into(),
                position: crate::helm::floor(collision, s.at)?,
                pages: vec![String::new()],
            })
        })
        .collect()
}

pub(super) fn words(state: &State, id: u32) -> String {
    match here(state, id) {
        Some((n, _)) if knows(state, n) => "The apparatus knows you.",
        _ => "The apparatus hums. It does not know you.",
    }
    .into()
}

pub(super) fn page(state: &State, id: u32) -> Option<Page> {
    let (n, site) = here(state, id)?;
    let mut out = Page::default();
    if !knows(state, n) {
        out.rows
            .push(Row::new("Enter your password", act(Act::Password)));
    }
    let takes = [(sa::CORE, 1), (site.chip, 1)];
    out.rows.push(
        Row::new(
            format!(
                "Insert {} and {}",
                amount(sa::CORE, 1),
                amount(site.chip, 1)
            ),
            act(Act::Insert),
        )
        .unless(lacking(state, &takes)),
    );
    Some(out)
}

pub(super) fn take(state: &mut State, id: u32, a: Act) -> bool {
    let Some((n, site)) = here(state, id) else {
        return false;
    };
    match a {
        Act::Password => {
            let today = crate::side_systems::day(state.clock.ticks());
            state.side.apparatus.learn(n, today);
            log(
                state,
                Event::new("The apparatus will know you for a while.", [0; 4]),
            );
        }
        Act::Insert => {
            let takes = [(sa::CORE, 1), (site.chip, 1)];
            if lacking(state, &takes).is_some() {
                return false;
            }
            let (item, count) = site.prize(knows(state, n), draws(state, id)());
            let mut trial = state.clone();
            for (i, c) in takes {
                trial.fish_take(i, c);
            }
            if !trial.fish_give(item, count) {
                give_refused(state, item);
                return false;
            }
            for (i, c) in takes {
                state.fish_take(i, c);
            }
            give(state, item, count);
        }
    }
    true
}
