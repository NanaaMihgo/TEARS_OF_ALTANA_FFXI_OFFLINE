//! The armour trades in play (`crate::side_systems::armor_trades`).
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Abjuration(u16),
    Upgrade(u16),
    Collect,
    Store,
    Chip(u8),
    Buy(u8),
    /// Take so many stored coins back.
    Return(u8),
}

/// ENGINE-AUTHORED: his page with a cursed piece in hand.
const ABJURER: &str = "That is cursed armour you carry. With its abjuration I can lift the curse.";
const SELLER: &str = "Your deeds in Escha are known to me. I can part with an abjuration.";
/// The most coins handed back at once (a stack).
const STACK: u32 = 99;

pub(super) fn abjurer(state: &State) -> &'static str {
    if abjurations(state).rows.is_empty() {
        SELLER
    } else {
        ABJURER
    }
}

/// Alphollon's rows: each cursed piece held.
pub(super) fn abjurations(state: &State) -> Page {
    let mut out = Page::default();
    for (i, t) in at::table().abjurations.iter().enumerate() {
        if state.fish_held(t.takes[0].0) == 0 || !t.carried() {
            continue;
        }
        let label = format!(
            "{} with {}: {}",
            amount(t.takes[0].0, 1),
            amount(t.takes[1].0, 1),
            amount(t.gives, 1)
        );
        out.rows.push(
            Row::new(label, super::Act::Armor(Act::Abjuration(i as u16)))
                .unless(lacking(state, &t.takes)),
        );
    }
    out
}

/// Sagheera's rows beside the Cosmo-Cleanse; none before the storyline lets
/// her deal.
pub(super) fn sagheera(state: &State) -> Option<Page> {
    if state.cop.completed() < crate::mission_line::GARDEN_OF_ANTIQUITY {
        return None;
    }
    let act = |a| super::Act::Armor(a);
    let coins = state.side.coins;
    let mut out = Page::default();
    out.lines
        .push(format!("Ancient Beastcoins kept: {}", coins.stored));
    if let Some((item, ready)) = coins.pending {
        let today = crate::side_systems::day(state.clock.ticks());
        out.rows.push(
            Row::new(
                format!("Collect the {}", amount(item, 1)),
                act(Act::Collect),
            )
            .unless((today < ready).then(|| "It is ready after the next midnight".into())),
        );
    }
    let held = state.fish_held(at::COIN);
    if held > 0 {
        out.rows.push(Row::new(
            format!("Leave {held} Ancient Beastcoins"),
            act(Act::Store),
        ));
    }
    if coins.stored > 0 {
        let n = coins.stored.min(STACK) as u8;
        out.rows.push(Row::new(
            format!("Take back {n} Ancient Beastcoins"),
            act(Act::Return(n)),
        ));
    }
    for (i, (chip, worth)) in at::table().chips.iter().enumerate() {
        if state.fish_held(*chip) > 0 {
            out.rows.push(Row::new(
                format!("{}: {worth} Ancient Beastcoins", amount(*chip, 1)),
                act(Act::Chip(i as u8)),
            ));
        }
    }
    let short = |need: u32| {
        (coins.stored < need).then(|| format!("Needs {need} Ancient Beastcoins left with her"))
    };
    if coins.pending.is_none() {
        for (i, t) in at::table().upgrades.iter().enumerate() {
            if state.fish_held(t.takes[0].0) == 0 || !t.carried() {
                continue;
            }
            let mut wants: Vec<String> = t.takes[1..].iter().map(|(i, n)| amount(*i, *n)).collect();
            if t.coins > 0 {
                wants.push(format!("{} coins", t.coins));
            }
            out.rows.push(
                Row::new(
                    format!("{}: {}", amount(t.gives, 1), wants.join(", ")),
                    act(Act::Upgrade(i as u16)),
                )
                .unless(lacking(state, &t.takes).or_else(|| short(t.coins))),
            );
        }
    }
    for (i, (item, cost)) in at::table().shop.iter().enumerate() {
        if crate::helm::known_item(*item) {
            out.rows.push(
                Row::new(
                    format!("{} | {cost} coins", amount(*item, 1)),
                    act(Act::Buy(i as u8)),
                )
                .unless(short(*cost)),
            );
        }
    }
    Some(out)
}

pub(super) fn take(state: &mut State, act: Act) -> bool {
    let table = at::table();
    match act {
        Act::Abjuration(i) => {
            let t = &table.abjurations[usize::from(i)];
            exchange(state, &t.takes, t.gives)
        }
        Act::Upgrade(i) => {
            let t = &table.upgrades[usize::from(i)];
            if state.side.coins.pending.is_some()
                || state.side.coins.stored < t.coins
                || lacking(state, &t.takes).is_some()
            {
                return false;
            }
            for (item, n) in &t.takes {
                if !state.fish_take(*item, *n) {
                    return false;
                }
            }
            state.side.coins.stored -= t.coins;
            let today = crate::side_systems::day(state.clock.ticks());
            state.side.coins.pending = Some((t.gives, today + 1));
            log(
                state,
                Event::new(
                    "Sagheera takes them. The {item0} will be ready after the next midnight.",
                    [i32::from(t.gives), 0, 0, 0],
                ),
            );
            true
        }
        Act::Collect => {
            let Some((item, _)) = state.side.coins.pending else {
                return false;
            };
            if !give(state, item, 1) {
                return false;
            }
            state.side.coins.pending = None;
            true
        }
        Act::Store => {
            let room = at::MOST_COINS.saturating_sub(state.side.coins.stored);
            let n = u32::from(state.fish_held(at::COIN)).min(room) as u16;
            if n == 0 || !state.fish_take(at::COIN, n) {
                return false;
            }
            state.side.coins.stored += u32::from(n);
            true
        }
        Act::Return(n) => {
            let n = u32::from(n).min(state.side.coins.stored);
            if n == 0 || !give(state, at::COIN, n as u16) {
                return false;
            }
            state.side.coins.stored -= n;
            true
        }
        Act::Chip(i) => {
            let (chip, worth) = table.chips[usize::from(i)];
            // Straight to those she keeps.
            if state.side.coins.stored + u32::from(worth) > at::MOST_COINS
                || !state.fish_take(chip, 1)
            {
                return false;
            }
            state.side.coins.stored += u32::from(worth);
            log(
                state,
                Event::new(
                    "Sagheera keeps {0} more coins for you.",
                    [i32::from(worth), 0, 0, 0],
                ),
            );
            true
        }
        Act::Buy(i) => {
            let (item, cost) = table.shop[usize::from(i)];
            if state.side.coins.stored < cost || !give(state, item, 1) {
                return false;
            }
            state.side.coins.stored -= cost;
            true
        }
    }
}
