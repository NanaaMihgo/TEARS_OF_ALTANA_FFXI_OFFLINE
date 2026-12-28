//! Union representatives in play (`crate::side_systems::guild_points`).
use super::*;
use crate::crafting::{self as craft, Craft};
use crate::side_systems::guild_points as gp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Sign,
    HandIn,
    /// Row of the table's rewards.
    Reward(u16),
    /// A key item the guild sells.
    Key(u16),
}

/// ENGINE-AUTHORED: a representative's page.
pub(super) const WORDS: &str = "The guild has work for its contractors. Bring what it asks today for guild points, and take your reward for them.";

pub(super) fn page(state: &State, guild: Craft) -> Page {
    let act = |a| super::Act::Guild(a);
    let points = state.side.guild;
    let rank = state.crafts.rank(guild);
    let day = crate::side_systems::day(state.clock.ticks());
    let held = points.held[guild.index()];
    let mut out = Page::default();
    out.lines
        .push(format!("{} guild points: {held}", guild.label()));
    let own = points.contract() == Some(guild);
    if own {
        if let Some(w) = gp::wanted(guild, rank, day) {
            let room = points.room(w, day);
            out.lines.push(format!(
                "Wanted today: {} for {} points each",
                crate::side_systems::item_name(w.item),
                w.points
            ));
            let have = state.fish_held(w.item).min(room);
            let why = if room == 0 {
                Some("The guild takes no more today")
            } else {
                (have == 0).then_some("You have none")
            };
            out.rows.push(
                Row::new(
                    format!("Hand in {}", amount(w.item, have.max(1))),
                    act(Act::HandIn),
                )
                .unless(why.map(Into::into)),
            );
        }
    } else {
        let low = rank < gp::CONTRACT;
        out.rows.push(
            Row::new(
                format!("Sign a contract with the {} guild", guild.label()),
                act(Act::Sign),
            )
            .unless(low.then(|| format!("{} rank needed", craft::rank_name(gp::CONTRACT)))),
        );
    }
    let why = |need: u8, cost: u32| {
        if rank < need {
            Some(format!("{} rank needed", craft::rank_name(need)))
        } else {
            (held < cost).then(|| "Not enough guild points".into())
        }
    };
    for (i, r) in gp::table().rewards.iter().enumerate() {
        if r.guild.is_none_or(|g| usize::from(g) == guild.index())
            && crate::helm::known_item(r.item)
        {
            out.rows.push(
                Row::new(
                    format!("{} | {} points", amount(r.item, 1), r.points),
                    act(Act::Reward(i as u16)),
                )
                .unless(why(r.rank, r.points)),
            );
        }
    }
    for k in craft::guild_key_items()
        .iter()
        .filter(|k| k.guild == guild && k.sold() && !state.crafts.extra.has_key(k.id))
    {
        out.rows.push(
            Row::new(
                format!("{} | {} points", k.name, k.points),
                act(Act::Key(k.id)),
            )
            .unless(why(k.rank, k.points)),
        );
    }
    out
}

pub(super) fn take(state: &mut State, guild: Craft, act: Act) -> bool {
    let day = crate::side_systems::day(state.clock.ticks());
    match act {
        Act::Sign => {
            state.side.guild.sign(guild, day);
            log(
                state,
                Event::new("Your contract with the guild is signed.", [0; 4]),
            );
        }
        Act::HandIn => {
            let Some(w) = gp::wanted(guild, state.crafts.rank(guild), day) else {
                return false;
            };
            let n = state.fish_held(w.item).min(state.side.guild.room(w, day));
            if n == 0 || !state.fish_take(w.item, n) {
                return false;
            }
            let paid = state.side.guild.hand_in(w, n, day);
            log(
                state,
                Event::new(
                    "You obtain {0} guild points. (Total: {1})",
                    [
                        i32::from(paid),
                        state.side.guild.held[guild.index()] as i32,
                        0,
                        0,
                    ],
                ),
            );
        }
        Act::Reward(i) => {
            let r = gp::table().rewards[usize::from(i)];
            if !give(state, r.item, 1) {
                return false;
            }
            state.side.guild.held[guild.index()] -= r.points;
        }
        Act::Key(id) => {
            let Some(k) = craft::guild_key_items()
                .iter()
                .find(|k| k.id == id && k.guild == guild)
            else {
                return false;
            };
            if !state.crafts.extra.grant_key(id) {
                return false;
            }
            state.side.guild.held[guild.index()] -= k.points;
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::CraftKeyItem { id, gil: 0 },
            );
        }
    }
    true
}
