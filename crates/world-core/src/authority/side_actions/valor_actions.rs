//! The books' tabs, support and repeating in play
//! (`crate::side_systems::valor`); the pages are `regime_actions`'.
use super::*;
use crate::regimes as rg;
use crate::side_systems::valor::{self, Does};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Repeat,
    /// Row of `valor::SUPPORT`.
    Support(u8),
}

pub(super) fn page(state: &State, book: &rg::Book) -> Page {
    let tabs = state.side.tabs;
    let act = |a| super::Act::Valor(a);
    let mut out = Page::default();
    out.lines.push(format!("Tabs: {}", tabs.held));
    out.rows.push(Row::new(
        if tabs.repeat {
            "Repeat the regime when finished: on"
        } else {
            "Repeat the regime when finished: off"
        },
        act(Act::Repeat),
    ));
    for (i, s) in valor::SUPPORT.iter().enumerate() {
        let Some(price) = s.price(book.kind, crate::rhapsodies::white(&state.quest_log)) else {
            continue;
        };
        let short = (tabs.held < price).then(|| "Not enough tabs".into());
        out.rows.push(
            Row::new(
                format!("{} | {price} tabs", s.name),
                act(Act::Support(i as u8)),
            )
            .unless(short),
        );
    }
    out
}

pub(super) fn take(state: &mut State, id: u32, act: Act) -> Result<bool, String> {
    let Act::Support(i) = act else {
        state.side.tabs.repeat ^= true;
        return Ok(true);
    };
    let Some(book) = zone_of(state).and_then(|z| rg::book(z, id)) else {
        return Ok(false);
    };
    let support = &valor::SUPPORT[usize::from(i)];
    let Some(price) = support.price(book.kind, crate::rhapsodies::white(&state.quest_log)) else {
        return Ok(false);
    };
    if state.side.tabs.held < price {
        return Ok(false);
    }
    let level = crate::melee_skills::career_level(state.career);
    let done = match support.does {
        Does::Home => {
            state.real_magic.additional.travel = Some(crate::spellbook::Spell::Warp);
            state.conversation.close();
            true
        }
        Does::Nation => {
            let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
                return Ok(false);
            };
            let (nation, _) = super::super::field_drop_actions::nation_rank(state);
            state.warp_request = Some(crate::warp_network::Request {
                key: crate::warp_network::Key {
                    network: crate::warp_network::Network::HomePoint,
                    index: valor::nation_home(nation),
                },
                scene,
                site: 0,
                home: state.player.position,
                fee: 0,
            });
            state.conversation.close();
            true
        }
        Does::Hide => {
            use crate::spellbook::Spell;
            let mut any = false;
            for spell in [Spell::Sneak, Spell::Invisible] {
                any |= state.real_magic.additional.effects.apply(
                    0,
                    spell,
                    crate::complete_magic::strength(spell, level),
                );
            }
            any
        }
        Does::Ration(_) if state.meal.active() => false,
        Does::Ration(n) => {
            state.meal = crate::meals::Meal::eat(&crate::meals::rations()[usize::from(n)]);
            super::super::crafting_actions::settle_meal(state);
            true
        }
        Does::Cipher(item) if !give(state, item, 1) => return Ok(true),
        Does::Cipher(_) => true,
        Does::Reraise(s) => super::super::complete_spells::cm_apply(
            state,
            0,
            s,
            crate::complete_magic::strength(s, level),
        )?,
        Does::Spell(list) => {
            valor::tier(list, level).is_some_and(|s| state.real_magic.effects.apply(0, s))
        }
    };
    if !done {
        log(
            state,
            Event::new("The book's support has no effect now.", [0; 4]),
        );
        return Ok(true);
    }
    state.side.tabs.held -= price;
    log(
        state,
        Event::new(
            "The book gives you its support. Tabs left: {0}.",
            [state.side.tabs.held as i32, 0, 0, 0],
        ),
    );
    Ok(true)
}

/// A regime of `page` is finished: the reward to pay; its tabs are added and
/// a repeating page begins again.
pub(in crate::authority) fn finished(state: &mut State, page: &'static rg::Page) -> u32 {
    let mut reward = page.reward;
    if page.kind == rg::Kind::Grounds {
        let mut draw = draws(state, u32::from(page.regime));
        let (more, given) = state.side_run.valor.finish(reward, draw());
        reward = more;
        if let Some(p) = given {
            log(state, Event::new(p.said, [0; 4]));
        }
    }
    let tabs = state.side.tabs.earn(reward);
    log(
        state,
        Event::new(
            "You obtain {0} tabs. (Total: {1})",
            [tabs as i32, state.side.tabs.held as i32, 0, 0],
        ),
    );
    if state.side.tabs.repeat {
        state.regime = Some(rg::Active::new(page));
        log(
            state,
            Event::new("The training regime begins anew.", [0; 4]),
        );
    }
    reward
}
