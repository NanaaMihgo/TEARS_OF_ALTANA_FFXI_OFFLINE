//! The people who hand out the key items that open a battlefield
//! (`crate::enm`): Venessa, Morangeart, Ghebi Damomohe, Zebada, Jakaka,
//! Twinkbrix and Shajaf.
use super::*;
use crate::enm::{self, Giver};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Act {
    /// Row of `enm::GIVERS`.
    Key(u8),
    /// The empty pouch row of `enm::GIVERS` asks for.
    Pouch(u8),
    /// Row of `enm::VISIONS`.
    Vision(u8),
}

fn act(a: Act) -> super::Act {
    super::Act::Giver(a)
}

/// Whether the character is far enough on for `g`'s key item.
fn ready(state: &State, g: &Giver) -> bool {
    match g.after {
        enm::After::Nothing => true,
        enm::After::Promathia(steps) => state.cop.completed() >= steps,
        enm::After::AhtUrhgan(steps) => state.aht.completed() >= steps,
    }
}

/// "2 days 5 hours" of Vana'diel, for `ticks` still to wait.
fn left(ticks: u64) -> String {
    let hours = ticks.div_ceil(crate::clock::TICKS_PER_MINUTE * 60);
    format!("{} days {} hours", hours / 24, hours % 24)
}

pub(super) fn page(state: &State, zone: u16, id: u32) -> Option<Page> {
    let now = state.clock.ticks();
    let mut out = Page::default();
    for (i, g) in enm::GIVERS.iter().enumerate() {
        if (g.zone, g.id) != (zone, id) || !ready(state, g) {
            continue;
        }
        let pass = enm::PASSES[usize::from(g.pass)];
        let wait = state.side.enm.wait(g.pass, now);
        let blocker = if state.side.enm.holds(g.pass) {
            Some("Held already".to_string())
        } else if wait > 0 {
            Some(format!("Again in {}", left(wait)))
        } else if g.takes != 0 {
            lacking(state, &[(g.takes, 1)])
        } else {
            None
        };
        out.rows.push(
            Row::new(
                format!("{} | {}", pass.name, enm::opens(g.pass)),
                act(Act::Key(i as u8)),
            )
            .unless(blocker),
        );
        if g.pouch != 0 {
            let held = state.fish_held(g.pouch) > 0 || state.fish_held(g.takes) > 0;
            out.rows.push(
                Row::new(amount(g.pouch, 1), act(Act::Pouch(i as u8)))
                    .unless(held.then(|| "You hold what you need".into())),
            );
        }
    }
    if (zone, id) == enm::VENESSA {
        for (i, (vision, reward)) in enm::VISIONS.iter().enumerate() {
            if state.fish_held(*vision) > 0 {
                out.rows.push(Row::new(
                    format!("{}: {}", amount(*vision, 1), amount(*reward, 1)),
                    act(Act::Vision(i as u8)),
                ));
            }
        }
    }
    (!out.rows.is_empty()).then_some(out)
}

/// ENGINE-AUTHORED: what they say over their rows.
pub(super) fn words(zone: u16, id: u32) -> Option<&'static str> {
    enm::GIVERS
        .iter()
        .find(|g| (g.zone, g.id) == (zone, id))
        .map(|g| g.words)
}

pub(super) fn take(state: &mut State, act: Act) -> bool {
    match act {
        Act::Key(i) => {
            let g = &enm::GIVERS[usize::from(i)];
            let now = state.clock.ticks();
            if state.side.enm.holds(g.pass) || state.side.enm.wait(g.pass, now) > 0 {
                return false;
            }
            if g.takes != 0 && !state.fish_take(g.takes, 1) {
                return false;
            }
            state.side.enm.give(g.pass);
            state.side.enm.rest(
                g.pass,
                now + u64::from(g.days) * crate::clock::TICKS_PER_MINUTE * 1440,
            );
            state.battle.push(
                now,
                crate::battle::Kind::OrbBattlefield(crate::bcnm::Event::KeyItem(g.pass)),
            );
            true
        }
        Act::Pouch(i) => give(state, enm::GIVERS[usize::from(i)].pouch, 1),
        Act::Vision(i) => {
            let (vision, reward) = enm::VISIONS[usize::from(i)];
            exchange(state, &[(vision, 1)], reward)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::hunt_actions::testing::{beside, pick, send};
    use super::*;

    #[test]
    fn venessa_hands_out_a_censer_every_five_days_and_trades_visions() {
        let mut h = beside(enm::VENESSA.1);
        // Before The Rites of Life she has nothing to offer.
        assert!(page(&h.state, 243, enm::VENESSA.1).is_none());
        let mut record = [0; crate::mission_line::RECORD_SIZE];
        record[..8]
            .copy_from_slice(&<crate::mission_line::Promathia as crate::mission_line::Line>::MAGIC);
        record[8] = 7;
        h.state.cop = crate::mission_line::Track::decode(&record).unwrap();
        assert!(send(&mut h, Command::Interact));
        let shown = h.state.warp_menu().unwrap().entries.len();
        assert_eq!(shown, 2, "Holla's and Mea's");
        assert!(pick(&mut h, "Censer of Animus"));
        let animus = enm::pass("censer-of-animus").unwrap();
        assert!(h.state.side.enm.holds(animus));
        assert!(!pick(&mut h, "Censer of Animus"), "held");
        assert!(h.state.side.enm.spend(animus));
        assert!(!pick(&mut h, "Censer of Animus"), "she waits five days");
        h.state.clock = crate::clock::WorldClock::decode(
            h.state.clock.ticks() + 5 * crate::clock::TICKS_PER_MINUTE * 1440,
        )
        .unwrap();
        assert!(pick(&mut h, "Censer of Animus"));
        assert!(h.state.fish_give(1808, 1));
        assert!(pick(&mut h, &crate::side_systems::item_name(14777)));
        assert_eq!((h.state.fish_held(1808), h.state.fish_held(14777)), (0, 1));
        let record = h.state.side.encode();
        assert_eq!(
            crate::side_systems::Record::decode(&record).unwrap(),
            h.state.side
        );
    }

    #[test]
    fn a_pouch_filled_at_the_spring_buys_the_fan() {
        let g = enm::GIVERS
            .iter()
            .find(|g| g.pass == enm::pass("zephyr-fan").unwrap())
            .unwrap();
        let mut h = beside(g.id);
        assert!(send(&mut h, Command::Interact));
        assert!(!pick(&mut h, "Zephyr Fan"), "he wants the ice");
        assert!(pick(&mut h, &crate::side_systems::item_name(g.pouch)));
        assert_eq!(h.state.fish_held(g.pouch), 1);
        // The spring fills it.
        let spring = crate::field_pops::finds()
            .iter()
            .find(|f| f.takes == g.pouch)
            .unwrap();
        assert_eq!((spring.zone, spring.item), (g.zone, g.takes));
        assert!(super::super::super::field_pop_actions::talk(
            &mut h.state,
            spring.id
        ));
        assert_eq!(h.state.fish_held(g.pouch), 0);
        assert!(pick(&mut h, "Zephyr Fan"));
        assert_eq!(h.state.fish_held(g.takes), 0);
        assert!(h.state.side.enm.holds(g.pass));
    }
}
