//! Presentation-only supplies selection. The host resolves prices and mutates ownership.
use super::*;
use world_core::inventory::Item;
#[derive(Clone, Copy, Default)]
pub(super) struct Menu {
    sell: bool,
    selected: Option<Item>,
    quantity: u16,
    confirmation: Option<Confirmation>,
    /// The confirmation is for everything listed.
    all: Option<SellAll>,
    yes: bool,
    /// re811: the Auction House category browsed (0: all).
    category: usize,
}
#[derive(Clone, Copy)]
struct Confirmation {
    item: Item,
    count: u16,
    owned: u16,
    gil: u32,
}
/// What "Sell all" was asked about: the items, their gil and the purse then.
#[derive(Clone, Copy, PartialEq, Eq)]
struct SellAll {
    count: u16,
    total: u32,
    gil: u32,
}
fn label(item: Item) -> &'static str {
    if item == Item::TrainingSalve {
        "Salve"
    } else {
        item.label()
    }
}
impl PlayState {
    /// The open shop's rows on the current tab, every category. To sell, all
    /// the shopkeeper takes of what is carried (`State::shop_buys`).
    fn shop_rows(&self) -> Vec<world_core::area_shop::Offer> {
        let Some((actor, def)) = self.shop.and_then(|a| Some((a, self.shop_def(a)?))) else {
            return Vec::new();
        };
        if !self.shop_menu.sell {
            return def.offers().iter().copied().filter(|o| o.buy > 0).collect();
        }
        let mut carried: Vec<Item> = self
            .inventory
            .stacks
            .iter()
            .filter_map(|s| s.item)
            .filter(|i| self.inventory.count(*i) > 0)
            .collect();
        carried.sort_unstable_by_key(|i| *i as u32);
        carried.dedup();
        carried
            .into_iter()
            .filter_map(|item| {
                Some(world_core::area_shop::Offer {
                    item,
                    buy: def.offer(item).map_or(0, |o| o.buy),
                    sell: self.shop_buys(actor, item)?,
                })
            })
            .collect()
    }
    /// re811: whether the open shop is the Auction House.
    pub fn shop_is_auction(&self) -> bool {
        self.shop
            .is_some_and(|a| self.resident_shop_label(a) == Some("Auction House"))
    }
    /// re811: the Auction House's categories on the current tab: all, then
    /// each retail group that has rows, in menu order.
    fn auction_groups(
        &self,
        rows: &[world_core::area_shop::Offer],
    ) -> Vec<Option<world_core::lsb_shops::Group>> {
        std::iter::once(None)
            .chain(
                world_core::lsb_shops::Group::ALL
                    .into_iter()
                    .filter(|g| {
                        rows.iter().any(|o| {
                            world_core::lsb_shops::item_category(o.item).map(|c| c.0) == Some(*g)
                        })
                    })
                    .map(Some),
            )
            .collect()
    }
    fn auction_group(
        &self,
        rows: &[world_core::area_shop::Offer],
    ) -> Option<world_core::lsb_shops::Group> {
        let groups = self.auction_groups(rows);
        groups[self.shop_menu.category.min(groups.len() - 1)]
    }
    fn shop_choices(&self) -> Vec<world_core::area_shop::Offer> {
        let mut rows = self.shop_rows();
        if !self.shop_is_auction() {
            return rows;
        }
        // re811: the browsed category, in retail category order, the
        // highest level first within one.
        if let Some(group) = self.auction_group(&rows) {
            rows.retain(|o| {
                world_core::lsb_shops::item_category(o.item).map(|c| c.0) == Some(group)
            });
        }
        let main = self.career.main();
        rows.sort_by_key(|o| {
            (
                world_core::lsb_shops::item_category(o.item).map(|c| c.0),
                world_core::lsb_shops::auction_row(o.item).map(|r| r.category),
                std::cmp::Reverse(world_core::lsb_shops::auction_level(o.item, main)),
                label(o.item),
            )
        });
        rows
    }
    /// re811: the category bar's text ("Weapons (37)").
    fn auction_category_label(&self) -> Option<String> {
        if !self.shop_is_auction() {
            return None;
        }
        let group = self.auction_group(&self.shop_rows());
        Some(format!(
            "{} ({})",
            group.map_or("All", |g| g.label()),
            self.shop_choices().len()
        ))
    }
    fn shop_category_step(&mut self, next: bool) {
        let count = self.auction_groups(&self.shop_rows()).len();
        let current = self.shop_menu.category.min(count - 1);
        self.shop_menu.category = if next {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.shop_menu.selected = None;
        self.shop_menu.quantity = 1;
    }
    fn shop_selected(&self) -> Option<Item> {
        let rows: Vec<Item> = self.shop_choices().iter().map(|o| o.item).collect();
        self.list_row(&rows, self.shop_menu.selected)
    }
    /// "Field Supplies" for the area's published supplier; a re705 town
    /// shopkeeper's own shop otherwise.
    pub(super) fn shop_title(&self, actor: u32) -> String {
        match world_core::town_vendors::vendor_for(actor) {
            Some(v)
                if self
                    .area_shop_def
                    .as_ref()
                    .is_none_or(|d| d.actor() != actor) =>
            {
                format!("{}'s {}", v.name, v.stock.label())
            }
            // re775: a resident's LandSandBoat shop or the Auction House.
            _ => match self.resident_shop_label(actor) {
                Some("Auction House") => "Auction House".into(),
                Some(label) => {
                    let name = self
                        .npcs
                        .iter()
                        .find(|n| n.id == actor)
                        .map_or("Shop", |n| n.name.as_str());
                    format!("{name}'s {label}")
                }
                None => "Field Supplies".into(),
            },
        }
    }
    pub(super) fn open_supplies(&mut self) {
        // The supplier spoken to: the area's published supplier or a re705
        // town shopkeeper.
        let Some(actor) = self
            .conversation
            .npc_id()
            .filter(|a| self.shop_def(*a).is_some())
        else {
            return;
        };
        if self.shop_open_blocker(actor).is_none() && self.command(Command::OpenShop(actor)) {
            self.shop_menu = Menu {
                quantity: 1,
                ..Default::default()
            };
            self.inventory_open = false;
            self.items = None;
            self.career_choice = None;
            self.notice = None;
        }
    }
    fn shop_confirmation_blocker(&self, c: Confirmation) -> Option<&'static str> {
        if self.wallet.gil() != c.gil || self.inventory.count(c.item) != c.owned {
            return Some("Selection changed; cancel and select again");
        }
        if !self.online() {
            return Some("Connection unavailable");
        }
        self.shop_trade_blocker(self.shop.unwrap_or(0), c.item, c.count, self.shop_menu.sell)
    }
    /// What "Sell all" would sell of the list shown: each item the shop
    /// takes now, but the pieces worn and the Rare and Ex ones, with its
    /// count and price.
    fn sell_all_rows(&self) -> Vec<(Item, u16, u32)> {
        let (Some(actor), true) = (self.shop, self.shop_menu.sell) else {
            return Vec::new();
        };
        self.shop_choices()
            .iter()
            .filter(|o| !world_core::lsb_shops::sold_singly(o.item))
            .filter_map(|o| {
                let worn = self.inventory.equipped_count(o.item);
                let count = self.inventory.count(o.item).saturating_sub(worn).min(99);
                (count > 0
                    && self
                        .shop_trade_blocker(actor, o.item, count, true)
                        .is_none())
                .then_some((o.item, count, o.sell))
            })
            .collect()
    }
    fn sell_all(&self) -> Option<SellAll> {
        let rows = self.sell_all_rows();
        (!rows.is_empty()).then(|| SellAll {
            count: rows.iter().fold(0, |n, r| n + r.1),
            total: rows
                .iter()
                .fold(0, |n, r| n + r.2.saturating_mul(u32::from(r.1))),
            gil: self.wallet.gil(),
        })
    }
    fn sell_all_blocker(&self, asked: SellAll) -> Option<&'static str> {
        if !self.online() {
            Some("Connection unavailable")
        } else if self.sell_all() != Some(asked) {
            Some("Your bag changed; cancel and choose again")
        } else {
            None
        }
    }
    /// Everything the question named is sold, one trade per item.
    fn sell_everything(&mut self, asked: SellAll) {
        let Some(actor) = self.shop else {
            return;
        };
        let mut sold = 0u32;
        for (item, count, _) in self.sell_all_rows() {
            if self.command(Command::SellShop { actor, item, count }) {
                sold += u32::from(count);
            }
        }
        let gained = self.wallet.gil().saturating_sub(asked.gil);
        self.shop_menu.all = None;
        self.shop_menu.yes = false;
        self.shop_menu.selected = None;
        self.shop_menu.quantity = 1;
        self.set_notice(Some(format!("Sold {sold} items for {gained} gil")));
    }
    /// Asks before selling everything listed.
    fn ask_sell_all(&mut self) {
        if self.online() {
            self.shop_menu.all = self.sell_all();
            self.shop_menu.yes = false;
            if self.shop_menu.sell && self.shop_menu.all.is_none() {
                self.set_notice(Some("Nothing here can be sold now".into()));
            }
        }
    }
    /// A shop item's detail line (re811: split out of `shop_modal`).
    fn shop_item_details(&self, item: Item) -> String {
        if let Some(scroll) = item.real_scroll() {
            let d = self.real_magic.definition(scroll.spell());
            let levels = world_core::jobs::Job::ALL
                .into_iter()
                .filter_map(|job| {
                    d.required_level(job).map(|level| {
                        format!(
                            "{} {}",
                            ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][job as usize - 1],
                            level
                        )
                    })
                })
                .collect::<Vec<_>>()
                .join(" / ");
            return format!(
                "Learns {} | {} | MP {} | Cast {:.2}s",
                d.label,
                levels,
                d.mp,
                f32::from(d.casting_ticks) / 60.
            );
        }

        if let Some(g) = world_core::ranged_gear::definition(item) {
            use world_core::ranged_gear::Kind;
            let jobs = world_core::jobs::Job::ALL
                .into_iter()
                .filter(|j| g.jobs & (1 << *j as u8) != 0)
                .map(|j| ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][j as usize - 1])
                .collect::<Vec<_>>()
                .join("/");
            let pairing = match g.kind {
                Kind::Bow => "needs arrows",
                Kind::Crossbow => "needs bolts",
                Kind::Gun => "needs bullets",
                Kind::Cannon => "needs shells",
                Kind::Shell => "cannons",
                Kind::Returning => "empty Ammo; reusable",
                Kind::Arrow => "bows",
                Kind::Bolt => "crossbows",
                Kind::Bullet => "guns",
                Kind::Thrown => "empty Range; 1 per shot",
            };
            return format!(
                "DMG {} | Delay {} | Lv{} | {jobs} | {:?}: {pairing} | Stack {}",
                g.damage,
                g.delay,
                g.level,
                g.kind,
                world_core::inventory::stack_limit(item)
            );
        }

        world_core::equipment::definition(item).map_or_else(
            || {
                if item == Item::TrainingSalve {
                    "Restores up to 30 HP".into()
                } else {
                    "Material | Select a quantity to trade".into()
                }
            },
            |weapon| {
                let can_equip = world_core::equipment::allowed(self.career, item)
                    || (item == Item::AshStaff
                        && self.career.campaign().is_some()
                        && self
                            .career
                            .main()
                            .is_some_and(|job| weapon.jobs & (1 << job as u8) != 0)
                        && self
                            .career
                            .main()
                            .and_then(|job| {
                                self.career
                                    .progress(
                                        job,
                                        world_core::job_content::rules_for(self.career).ok()?,
                                    )
                                    .ok()
                            })
                            .is_some_and(|p| p.level >= weapon.level));
                format!(
                    "DMG {} | Delay {} | Lv {} | {}",
                    weapon.damage,
                    weapon.client_delay,
                    weapon.level,
                    if can_equip {
                        "Can equip with current job"
                    } else {
                        "Cannot equip with current job/level"
                    }
                )
            },
        )
    }
    pub(super) fn shop_modal(&self) -> ui::game::Modal {
        let menu = self.shop_menu;
        let actor = self.shop.unwrap_or(0);
        let selected = self.shop_selected();
        let quantity = menu.quantity.clamp(1, 99);
        let def = self.shop_def(actor);
        let unit = |item| {
            if menu.sell {
                self.shop_buys(actor, item).unwrap_or(0)
            } else {
                def.and_then(|d| d.offer(item)).map_or(0, |o| o.buy)
            }
        };
        let blocker = if !self.online() {
            Some("Connection unavailable")
        } else {
            selected.map_or(Some("No available items"), |i| {
                self.shop_trade_blocker(actor, i, quantity, menu.sell)
            })
        };
        // re811: the Auction House names an item's retail category.
        let category = |item: Item| {
            self.shop_is_auction()
                .then(|| world_core::lsb_shops::item_category(item))
                .flatten()
                .map_or(String::new(), |(_, name)| format!("{name} | "))
        };
        ui::game::Modal::Shop {
            actor,
            title: self.shop_title(actor),
            category: self.auction_category_label(),
            details: selected.map_or_else(
                || "Buy supplies or sell materials".into(),
                |item| {
                    let details = self.shop_item_details(item);
                    // re811: Auction House gear without an engine detail
                    // line names its equip level.
                    let equip = world_core::lsb_shops::auction_row(item)
                        .and_then(|r| r.equip)
                        .filter(|_| self.shop_is_auction() && details.starts_with("Material"));
                    match equip {
                        Some((level, _)) => format!("{}Lv {level} | Equipment", category(item)),
                        None => format!("{}{details}", category(item)),
                    }
                },
            ),
            sell: menu.sell,
            selected: selected.map(|i| i as u32),
            quantity,
            gil: self.wallet.gil(),
            total: selected.map_or(0, |i| unit(i).saturating_mul(u32::from(quantity))),
            blocker: blocker.map(str::to_owned),
            choices: self
                .shop_choices()
                .iter()
                .map(|o| ui::game::ShopChoice {
                    id: o.item as u32,
                    label: label(o.item).into(),
                    unit: unit(o.item),
                    owned: self.inventory.count(o.item),
                })
                .collect(),
            confirmation: menu
                .all
                .map(|a| ui::game::ShopConfirmation {
                    label: String::new(),
                    count: a.count,
                    total: a.total,
                    yes: menu.yes,
                    all: true,
                    blocker: self.sell_all_blocker(a).map(str::to_owned),
                })
                .or(menu.confirmation.map(|c| ui::game::ShopConfirmation {
                    all: false,
                    label: label(c.item).into(),
                    count: c.count,
                    total: unit(c.item).saturating_mul(u32::from(c.count)),
                    yes: menu.yes,
                    blocker: self.shop_confirmation_blocker(c).map(str::to_owned),
                })),
        }
    }
    pub(super) fn shop_key(&mut self, key: KeyCode) -> KeyAction {
        if let Some(asked) = self.shop_menu.all {
            match key {
                KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown => self.shop_menu.yes = !self.shop_menu.yes,
                KeyCode::Enter if self.shop_menu.yes => {
                    if self.sell_all_blocker(asked).is_none() {
                        self.sell_everything(asked);
                    }
                }
                KeyCode::Enter | KeyCode::Escape => {
                    self.shop_menu.all = None;
                    self.shop_menu.yes = false;
                }
                _ => {}
            }
            return KeyAction::Handled;
        }
        if let Some(c) = self.shop_menu.confirmation {
            match key {
                KeyCode::Escape => {
                    self.shop_menu.confirmation = None;
                    self.shop_menu.yes = false;
                }
                KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown => self.shop_menu.yes = !self.shop_menu.yes,
                KeyCode::Enter => {
                    if !self.shop_menu.yes {
                        self.shop_menu.confirmation = None;
                    } else if self.shop_confirmation_blocker(c).is_none() {
                        let actor = self.shop.unwrap();
                        let cmd = if self.shop_menu.sell {
                            Command::SellShop {
                                actor,
                                item: c.item,
                                count: c.count,
                            }
                        } else {
                            Command::BuyShop {
                                actor,
                                item: c.item,
                                count: c.count,
                            }
                        };
                        if self.command(cmd) {
                            self.shop_menu.confirmation = None;
                            self.shop_menu.quantity = 1;
                            self.set_notice(Some("Trade complete".into()));
                        }
                    }
                }
                _ => {}
            }
            return KeyAction::Handled;
        }
        match key {
            KeyCode::Escape => {
                if !self.online() {
                    self.open_pause_menu();
                } else {
                    self.command(Command::CloseShop);
                    self.shop_menu = Menu::default();
                }
            }
            KeyCode::Tab => {
                self.shop_menu.sell = !self.shop_menu.sell;
                self.shop_menu.selected = None;
                self.shop_menu.quantity = 1;
                self.shop_menu.category = 0;
            }
            KeyCode::KeyA if self.shop_menu.sell => self.ask_sell_all(),
            KeyCode::PageUp | KeyCode::PageDown if self.shop_is_auction() => {
                self.shop_category_step(key == KeyCode::PageDown)
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let choices = self.shop_choices();
                if !choices.is_empty() {
                    let current = choices
                        .iter()
                        .position(|o| Some(o.item) == self.shop_selected())
                        .unwrap_or(0);
                    let next = if key == KeyCode::ArrowUp {
                        current.saturating_sub(1)
                    } else {
                        (current + 1).min(choices.len() - 1)
                    };
                    self.shop_menu.selected = Some(choices[next].item);
                    self.shop_menu.quantity = 1;
                }
            }
            KeyCode::ArrowLeft => {
                self.shop_menu.quantity = self
                    .shop_menu
                    .quantity
                    .clamp(1, 99)
                    .saturating_sub(1)
                    .max(1)
            }
            KeyCode::ArrowRight => {
                self.shop_menu.quantity = (self.shop_menu.quantity.clamp(1, 99) + 1).min(99)
            }
            KeyCode::Home => self.shop_menu.quantity = 1,
            KeyCode::End => {
                self.shop_menu.quantity = if self.shop_menu.sell {
                    self.shop_selected()
                        .map_or(1, |i| self.inventory.count(i))
                        .clamp(1, 99)
                } else {
                    99
                }
            }
            KeyCode::Enter => {
                if let Some(item) = self.shop_selected() {
                    let count = self.shop_menu.quantity.clamp(1, 99);
                    if self.online()
                        && self
                            .shop_trade_blocker(
                                self.shop.unwrap(),
                                item,
                                count,
                                self.shop_menu.sell,
                            )
                            .is_none()
                    {
                        self.shop_menu.confirmation = Some(Confirmation {
                            item,
                            count,
                            owned: self.inventory.count(item),
                            gil: self.wallet.gil(),
                        });
                        self.shop_menu.yes = false;
                    }
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn shop_hit(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        use ui::game::{Hit, Modal};
        let Modal::Shop {
            choices,
            confirmation,
            blocker,
            ..
        } = shown
        else {
            return false;
        };
        if let Some(c) = confirmation {
            match hit {
                Hit::ShopCancel => return self.shop_key(KeyCode::Escape) == KeyAction::Handled,
                Hit::ShopConfirm if c.blocker.is_none() => {
                    self.shop_menu.yes = true;
                    return self.shop_key(KeyCode::Enter) == KeyAction::Handled;
                }
                _ => return false,
            }
        }
        match hit {
            Hit::ShopTab(sell) => {
                self.shop_menu.sell = sell;
                self.shop_menu.selected = None;
                self.shop_menu.quantity = 1;
                self.shop_menu.category = 0;
                true
            }
            Hit::ShopCategory(next) if self.shop_is_auction() => {
                self.shop_category_step(next);
                true
            }
            Hit::ShopChoose(id) if choices.iter().any(|o| o.id == id) => {
                let Ok(item) = Item::decode(id) else {
                    return false;
                };
                self.shop_menu.selected = Some(item);
                self.shop_menu.quantity = 1;
                true
            }
            Hit::ShopQuantity(more) => {
                self.shop_key(if more {
                    KeyCode::ArrowRight
                } else {
                    KeyCode::ArrowLeft
                }) == KeyAction::Handled
            }
            Hit::ShopTrade if blocker.is_none() => {
                self.shop_key(KeyCode::Enter) == KeyAction::Handled
            }
            Hit::ShopSellAll if self.shop_menu.sell => {
                self.ask_sell_all();
                true
            }
            Hit::ShopClose => self.shop_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}
