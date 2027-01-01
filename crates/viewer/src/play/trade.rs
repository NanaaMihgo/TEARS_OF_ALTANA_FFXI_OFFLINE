//! The trade window (the main menu's Trade): choose held items, then offer
//! them to whoever an Interact would reach.
//!
//! ENGINE-AUTHORED window: a list, not the original's eight-slot grid.
//! Enter on an item offers one more of it (past what is held: none); the
//! first row makes the offer. The host decides everything
//! (`Command::Trade`): a carried quest's hand-over counts only what was
//! offered, and an offer nobody takes changes nothing. A trade holds up to
//! `TRADE_KINDS` kinds of item, the room of one intent.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::authority::{TradeOffer, TRADE_KINDS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TradeMenu {
    pub selected: u16,
    pub offer: TradeOffer,
}

const OFFER_ROW: usize = 0;
const CLEAR_ROW: usize = 1;
/// The item rows follow the two action rows.
const FIRST_ITEM: usize = 2;
/// The most item rows the list shows (row ids are bytes).
const LIST_MAX: usize = 200;

/// The offer with one more of `item`, of which `held` are held: a new
/// kind takes the first free row, the count wraps to none past `held`
/// (the rows stay packed), and a fifth kind is refused (`None`).
pub(super) fn offered_more(mut offer: TradeOffer, item: u16, held: u16) -> Option<TradeOffer> {
    let most = held.min(u16::from(u8::MAX)) as u8;
    if let Some(at) = offer.iter().position(|(i, _)| *i == item) {
        if offer[at].1 < most {
            offer[at].1 += 1;
        } else {
            // Past what is held: taken out, the later rows moved up.
            offer.copy_within(at + 1.., at);
            offer[TRADE_KINDS - 1] = (0, 0);
        }
        return Some(offer);
    }
    if most == 0 {
        return Some(offer);
    }
    let free = offer.iter().position(|(i, _)| *i == 0)?;
    offer[free] = (item, 1);
    Some(offer)
}

impl PlayState {
    pub(super) fn open_trade(&mut self) {
        self.notice = None;
        self.trade_menu = Some(TradeMenu {
            selected: FIRST_ITEM as u16,
            offer: [(0, 0); TRADE_KINDS],
        });
    }
    /// What can be offered: the bag's items (not what is worn) and the
    /// crafting satchel's, as (item, held, name).
    fn trade_items(&self) -> Vec<(u16, u16, String)> {
        let mut out: Vec<(u16, u16, String)> = Vec::new();
        for item in self.inventory.stacks.iter().filter_map(|s| s.item) {
            let Ok(id) = u16::try_from(item as u32) else {
                continue;
            };
            if !out.iter().any(|r| r.0 == id) {
                out.push((id, self.fish_held(id), item.label().to_string()));
            }
        }
        for (id, held) in self.crafts.satchel_held() {
            if !out.iter().any(|r| r.0 == id) {
                out.push((id, held, world_core::crafting::item_name(id)));
            }
        }
        out.retain(|r| r.1 > 0);
        out.truncate(LIST_MAX);
        out
    }
    fn trade_rows(&self, menu: &TradeMenu) -> Vec<ServiceChoice> {
        let kinds = menu.offer.iter().filter(|(i, _)| *i != 0).count();
        let mut rows = vec![
            ServiceChoice {
                item: None,
                id: OFFER_ROW as u8,
                label: format!("Offer ({kinds} of {TRADE_KINDS} kinds chosen)"),
                blocker: (kinds == 0).then(|| "Choose what to offer first".to_string()),
            },
            ServiceChoice {
                item: None,
                id: CLEAR_ROW as u8,
                label: "Clear the offer".into(),
                blocker: None,
            },
        ];
        rows.extend(
            self.trade_items()
                .into_iter()
                .enumerate()
                .map(|(i, (id, held, name))| {
                    let offered = menu
                        .offer
                        .iter()
                        .find(|(o, _)| *o == id)
                        .map_or(0, |(_, c)| *c);
                    ServiceChoice {
                        item: None,
                        id: (FIRST_ITEM + i) as u8,
                        label: if offered > 0 {
                            format!("{name} x{held}  [offering {offered}]")
                        } else {
                            format!("{name} x{held}")
                        },
                        blocker: None,
                    }
                }),
        );
        rows
    }
    pub(super) fn trade_modal(&self) -> Option<Modal> {
        let menu = self.trade_menu?;
        let rows = self.trade_rows(&menu);
        let selected = menu.selected.min(rows.len().saturating_sub(1) as u16);
        let mut lines = vec![
            "Stand by who you mean to trade with.".to_string(),
            "Enter: offer one more of an item | Esc: close".to_string(),
        ];
        if let Some(notice) = &self.notice {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Warp {
            title: "Trade".into(),
            lines,
            selected,
            rows,
        })
    }
    fn trade_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.trade_menu else {
            return false;
        };
        match index {
            OFFER_ROW => {
                if menu.offer[0].0 == 0 {
                    self.set_notice(Some("Choose what to offer first.".into()));
                    return false;
                }
                // The host's answer (a scene, a reward, or why not) shows
                // in the field once the window is away.
                self.trade_menu = None;
                self.notice = None;
                self.command(Command::Trade { offer: menu.offer })
            }
            CLEAR_ROW => {
                if let Some(m) = &mut self.trade_menu {
                    m.offer = [(0, 0); TRADE_KINDS];
                }
                self.notice = None;
                true
            }
            _ => {
                let Some((id, held, _)) = self.trade_items().get(index - FIRST_ITEM).cloned()
                else {
                    return false;
                };
                match offered_more(menu.offer, id, held) {
                    Some(offer) => {
                        if let Some(m) = &mut self.trade_menu {
                            m.offer = offer;
                        }
                        self.notice = None;
                        true
                    }
                    None => {
                        self.set_notice(Some(format!(
                            "A trade holds {TRADE_KINDS} kinds of item."
                        )));
                        false
                    }
                }
            }
        }
    }
    pub(super) fn trade_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(menu) = self.trade_menu else {
            return KeyAction::Handled;
        };
        let rows = self.trade_rows(&menu);
        let last = rows.len().saturating_sub(1) as u16;
        let at = menu.selected.min(last);
        let go = |s: &mut Self, to: u16| {
            if let Some(m) = &mut s.trade_menu {
                m.selected = to;
            }
        };
        match key {
            KeyCode::Escape => {
                self.notice = None;
                self.trade_menu = None;
            }
            KeyCode::ArrowUp | KeyCode::KeyW => go(self, at.saturating_sub(1)),
            KeyCode::ArrowDown | KeyCode::KeyS => go(self, (at + 1).min(last)),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                if let Some(r) = rows.get(usize::from(at)) {
                    self.trade_action(usize::from(r.id));
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn trade_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                if let Some(m) = &mut self.trade_menu {
                    m.selected = u16::from(id);
                }
                self.trade_action(usize::from(id))
            }
            Hit::PassageClose => self.trade_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_grows_wraps_and_holds_four_kinds() {
        let none: TradeOffer = [(0, 0); TRADE_KINDS];
        let one = offered_more(none, 880, 2).unwrap();
        assert_eq!(one, [(880, 1), (0, 0), (0, 0), (0, 0)]);
        let two = offered_more(one, 880, 2).unwrap();
        assert_eq!(two[0], (880, 2));
        // Past what is held the item leaves the offer, the rows packed.
        let mixed = offered_more(two, 881, 1).unwrap();
        assert_eq!(mixed, [(880, 2), (881, 1), (0, 0), (0, 0)]);
        assert_eq!(
            offered_more(mixed, 880, 2).unwrap(),
            [(881, 1), (0, 0), (0, 0), (0, 0)]
        );
        // Nothing held: nothing offered.
        assert_eq!(offered_more(none, 880, 0).unwrap(), none);
        // A fifth kind is refused; a count stops at a byte.
        let full: TradeOffer = [(1, 1), (2, 1), (3, 1), (4, 1)];
        assert_eq!(offered_more(full, 5, 1), None);
        assert_eq!(offered_more(full, 2, 9).unwrap()[1], (2, 2));
        let many = offered_more([(7, 255), (0, 0), (0, 0), (0, 0)], 7, 999).unwrap();
        assert_eq!(many, none);
    }

    /// The window lists what is held, builds an offer and hands it to the
    /// host; an offer nobody is near to take leaves the bag as it was.
    #[test]
    fn the_trade_window_offers_held_items_to_the_host() {
        use world_core::inventory::Item;
        let mut play = super::super::tests::campaign_play(world_core::jobs::Job::Warrior, |cp| {
            assert!(cp.inventory.add(Item::OrdelleChestKey, 1));
        });
        play.open_trade();
        let Some(Modal::Warp { title, rows, .. }) = play.trade_modal() else {
            panic!("no trade window");
        };
        assert_eq!(title, "Trade");
        assert!(rows[OFFER_ROW].blocker.is_some());
        let at = rows
            .iter()
            .position(|r| r.label.starts_with("Ordelle Chest Key x1"))
            .expect("the held key is listed");
        assert!(play.trade_action(at));
        let Some(Modal::Warp { rows, .. }) = play.trade_modal() else {
            panic!("no trade window");
        };
        assert!(
            rows[at].label.ends_with("[offering 1]"),
            "{}",
            rows[at].label
        );
        assert!(rows[OFFER_ROW].blocker.is_none());
        play.trade_action(OFFER_ROW);
        assert!(play.trade_menu.is_none(), "the offer closes the window");
        assert_eq!(play.inventory.count(Item::OrdelleChestKey), 1);
        // Escape closes it without a trade.
        play.open_trade();
        play.trade_key(KeyCode::Escape);
        assert!(play.trade_menu.is_none());
    }
}
