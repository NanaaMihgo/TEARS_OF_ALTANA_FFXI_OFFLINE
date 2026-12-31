//! Peddlestox's beastmen's treasure in play
//! (`crate::side_systems::beastman_treasure`).
use super::*;
use crate::side_systems::beastman_treasure::{self as bt, lines::LINES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Ask,
    HandOver,
    Dig,
}

fn act(a: Act) -> super::Act {
    super::Act::Treasure(a)
}

fn is_keeper(id: u32) -> bool {
    bt::table().hunts.iter().any(|h| h.keeper == id)
}

pub(super) fn is_actor(id: u32) -> bool {
    bt::site(id).is_some() || is_keeper(id)
}

/// Peddlestox is away on the other days.
pub(super) fn hidden(state: &State, zone: u16, id: u32) -> bool {
    is_keeper(id)
        && bt::hunt(zone)
            .is_some_and(|(_, h)| !h.open(crate::side_systems::day(state.clock.ticks())))
}

pub(super) fn markers(
    collision: &crate::collision::CollisionWorld,
    zone: u16,
) -> Vec<super::super::Npc> {
    let Some((_, h)) = bt::hunt(zone) else {
        return Vec::new();
    };
    h.sites
        .iter()
        .zip(h.first_site..)
        .filter_map(|(spot, id)| {
            Some(super::super::Npc {
                id,
                name: "???".into(),
                position: crate::helm::floor(collision, *spot)?,
                pages: vec![String::new()],
            })
        })
        .collect()
}

/// The map square of place `n`, for her words and the menu.
fn square(h: &bt::Hunt, n: u8) -> String {
    let [x, y, z] = h.sites[usize::from(n)];
    let at = glam::Vec3::new(x, -y, z);
    let Some(map) = crate::map_grid::map_at(h.zone, at) else {
        return format!("x {x:.0}, z {z:.0}");
    };
    match map.grid.square(at) {
        Some(square) if crate::map_grid::maps(h.zone).len() > 1 => {
            format!("square {square} of map {}", map.number)
        }
        Some(square) => format!("square {square} of the map"),
        None => format!("x {x:.0}, z {z:.0}"),
    }
}

pub(super) fn words(state: &State, zone: u16, id: u32) -> String {
    let Some((at, h)) = bt::hunt(zone) else {
        return String::new();
    };
    let hunts = state.side.hunts;
    if let Some((_, n)) = bt::site(id) {
        return if hunts.place(at) == Some(n) {
            "Something is buried here. A pickaxe could dig it up."
        } else {
            "There is nothing out of the ordinary here."
        }
        .into();
    }
    let say = |n: usize, engine: &'static str| Event::owned(&LINES[at][n], engine, [0; 4]).line();
    if let Some(n) = hunts.place(at) {
        let swear = say(3, "The treasure is buried where I told you.");
        return format!("{swear} ({})", square(h, n));
    }
    if hunts.asked(at) {
        return say(2, "I am no charity. Bring me the four pieces.");
    }
    format!(
        "{} {}",
        say(0, "The beastmen here carry something I want."),
        say(1, "Bring me all four pieces of it."),
    )
}

pub(super) fn page(state: &State, zone: u16, id: u32) -> Option<Page> {
    let (at, h) = bt::hunt(zone)?;
    let hunts = state.side.hunts;
    let mut out = Page::default();
    if let Some((_, n)) = bt::site(id) {
        if hunts.place(at) == Some(n) {
            out.rows.push(
                Row::new("Dig with a pickaxe", act(Act::Dig))
                    .unless(lacking(state, &[(bt::PICKAXE, 1)])),
            );
        }
        return Some(out);
    }
    if hunts.asked(at) {
        let wants = h.wants.map(|i| (i, 1));
        for (i, n) in wants {
            out.lines.push(amount(i, n));
        }
        out.rows.push(
            Row::new("Hand over the four pieces", act(Act::HandOver))
                .unless(lacking(state, &wants)),
        );
    } else if hunts.place(at).is_none() {
        out.rows
            .push(Row::new("Look for the pieces", act(Act::Ask)));
    }
    Some(out)
}

pub(super) fn take(state: &mut State, id: u32, act: Act) -> bool {
    let Some((at, h)) = zone_of(state).and_then(bt::hunt) else {
        return false;
    };
    let mut draw = draws(state, id);
    match act {
        Act::Ask => state.side.hunts.ask(at),
        Act::HandOver => {
            for i in h.wants {
                if !state.fish_take(i, 1) {
                    return false;
                }
            }
            state.side.hunts.name(at, (draw() % 8) as u8);
        }
        Act::Dig => {
            let finds = h.finds(draw);
            // All of it fits, or nothing is dug up.
            let mut trial = state.clone();
            if !trial.fish_take(bt::PICKAXE, 1) {
                return false;
            }
            if let Some(full) = finds.into_iter().find(|i| !trial.fish_give(*i, 1)) {
                give_refused(state, full);
                return false;
            }
            state.fish_take(bt::PICKAXE, 1);
            state.side.hunts.dug(at);
            log(
                state,
                Event::owned(
                    &LINES[at][4],
                    "You dig up a wooden casket. The pickaxe breaks.",
                    [0; 4],
                ),
            );
            for i in finds {
                give(state, i, 1);
            }
            if state.wallet.credit(bt::GIL) {
                log(
                    state,
                    Event::new("You find {0} gil.", [bt::GIL as i32, 0, 0, 0]),
                );
            }
        }
    }
    let words = words(state, h.zone, id);
    set_page(state, id, words);
    true
}
