//! Clamming in play (`crate::side_systems::clamming`).
use super::*;
use crate::side_systems::clamming::{self as cl, lines, Dug, Kit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Borrow a kit.
    Borrow,
    /// Give it back for the bucket's contents.
    Finish,
    Grow,
    /// The clams she still holds.
    Owed,
    Dig,
}

fn act(a: Act) -> super::Act {
    super::Act::Clam(a)
}

/// The points of the bay where their spots stand on this collision.
pub(super) fn markers(
    collision: &crate::collision::CollisionWorld,
    zone: u16,
) -> Vec<super::super::Npc> {
    if zone != cl::ZONE {
        return Vec::new();
    }
    cl::table()
        .points
        .iter()
        .filter_map(|p| {
            Some(super::super::Npc {
                id: p.id,
                name: "Clamming Point".into(),
                position: crate::helm::floor(collision, p.spot)?,
                pages: vec![String::new()],
            })
        })
        .collect()
}

/// What Toh Zonikki or a point says.
pub(super) fn words(state: &State, id: u32) -> String {
    let kit = &state.side.clams;
    if id != cl::KEEPER {
        return Event::owned(
            &lines::LITTERED,
            "Pieces of broken shells lie about here.",
            [0; 4],
        )
        .line();
    }
    if kit.broken {
        Event::owned(&lines::BUSTED, "The bucket has a hole in it!", [0; 4])
    } else if kit.size > 0 {
        Event::owned(&lines::ENOUGH, "Have you clammed enough?", [0; 4])
    } else if !kit.items.is_empty() {
        Event::owned(&lines::READY, "Here are your clams.", [0; 4])
    } else {
        Event::owned(
            &lines::WELCOME,
            "Would you like to try clamming? It costs {0} gil.",
            [cl::PRICE as i32, 0, 0, 0],
        )
    }
    .line()
}

pub(super) fn page(state: &State, id: u32) -> Page {
    let kit = &state.side.clams;
    let mut out = Page::default();
    if kit.size > 0 {
        out.lines.push(if kit.broken {
            "The bucket is broken.".into()
        } else {
            format!("Bucket: {} of {} ponzes", kit.weight, kit.size)
        });
        for (item, n) in &kit.items {
            out.lines.push(amount(*item, *n));
        }
    }
    if id != cl::KEEPER {
        if kit.size > 0 {
            let wait = state.clock.ticks() < state.side_run.clam_at;
            let why = if kit.broken {
                Some("The bucket is broken")
            } else {
                wait.then_some("Someone has just dug here")
            };
            out.rows
                .push(Row::new("Dig here", act(Act::Dig)).unless(why.map(Into::into)));
        }
    } else if kit.size > 0 {
        out.rows
            .push(Row::new("Return the clamming kit", act(Act::Finish)));
        if kit.grows() {
            out.rows.push(Row::new(
                format!("Take a bucket for {} ponzes", kit.size + cl::SMALLEST),
                act(Act::Grow),
            ));
        }
    } else if !kit.items.is_empty() {
        out.rows.push(Row::new("Take your clams", act(Act::Owed)));
    } else {
        let short = state.wallet.gil() < cl::PRICE;
        out.rows.push(
            Row::new(
                format!("Borrow a clamming kit | {} gil", cl::PRICE),
                act(Act::Borrow),
            )
            .unless(short.then(|| "Not enough gil".into())),
        );
    }
    out
}

/// Hand over what she holds, as far as there is room.
fn hand_over(state: &mut State) {
    let mut left = Vec::new();
    for (item, n) in std::mem::take(&mut state.side.clams.items) {
        for i in 0..n {
            if !state.fish_give(item, 1) {
                left.push((item, n - i));
                break;
            }
        }
        let got = n - left.last().filter(|l| l.0 == item).map_or(0, |l| l.1);
        if got > 0 {
            log(
                state,
                Event::new(
                    "You obtain: {1} {item0}.",
                    [i32::from(item), i32::from(got), 0, 0],
                ),
            );
        }
    }
    if !left.is_empty() {
        log(
            state,
            Event::owned(
                &lines::NO_ROOM,
                "You have no room for the rest: she keeps it for you.",
                [0; 4],
            ),
        );
    }
    state.side.clams.items = left;
}

pub(super) fn take(state: &mut State, id: u32, act: Act) -> bool {
    match act {
        Act::Borrow => {
            if !state.wallet.debit(cl::PRICE) {
                return false;
            }
            state.side.clams = Kit::new();
            log(state, Event::new("You borrow a clamming kit.", [0; 4]));
        }
        Act::Finish => {
            let kit = &mut state.side.clams;
            (kit.size, kit.weight, kit.broken) = (0, 0, false);
            log(state, Event::new("You return the clamming kit.", [0; 4]));
            hand_over(state);
        }
        Act::Owed => hand_over(state),
        Act::Grow => {
            state.side.clams.size += cl::SMALLEST;
            log(
                state,
                Event::new(
                    "Your bucket now holds {0} ponzes.",
                    [i32::from(state.side.clams.size), 0, 0, 0],
                ),
            );
        }
        Act::Dig => {
            let Some(point) = cl::point(id) else {
                return false;
            };
            let mut draw = draws(state, id);
            let Some(dug) = state.side.clams.dig(point, 10, &mut draw) else {
                return false;
            };
            state.side_run.clam_at = state.clock.ticks() + cl::WAIT;
            log(
                state,
                match dug {
                    Dug::Found(i) => Event::new(
                        "You find: {item0}, and toss it into your bucket.",
                        [i32::from(i), 0, 0, 0],
                    ),
                    Dug::Broke(i) => Event::new(
                        "You find: {item0}, but it is too heavy and the bucket breaks! All in it is lost.",
                        [i32::from(i), 0, 0, 0],
                    ),
                    Dug::Jumped => Event::owned(
                        &lines::JUMPS,
                        "Something jumps into the bucket and breaks it! All in it is lost.",
                        [0; 4],
                    ),
                },
            );
            return true;
        }
    }
    set_page(state, id, words(state, id));
    true
}
