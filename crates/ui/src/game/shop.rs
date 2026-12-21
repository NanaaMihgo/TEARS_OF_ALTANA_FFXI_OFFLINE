//! The shop. With the owned field art and the retail shop records it is
//! drawn as retail draws it (`retail_shop`); otherwise as an engine window
//! in the owned frame, font and hand (`shop`).
//!
//! Retail records: `shop` (the ten-row list with its `anc_shop` cursor),
//! `money` (gil) in the bottom-left slot, `itemctrl` (the quantity),
//! `shopmain` (Buy/Sell), `shopbuy`/`shopsell` (confirm), `helpwind`.
//! Engine-authored: the shop name over the list; the Close mark on the
//! help line; the
//! quantity spinner and the Buy/Sell menu beside the gil window (the engine
//! keeps all three open while browsing; retail shows one at a time in the
//! slot); a row's price at its
//! end; the help line holding the selected item's details and the
//! engine's notice; clicking the selected row again starts the
//! purchase (Enter on the keyboard).
use super::retail::{RetailRow, GREY, WHITE};
use super::*;
use crate::field::FieldArt;

/// The spinner's and the Buy/Sell menu's offsets from their own record
/// places (16,240 and 16,256): right of the gil window (authored).
const SPINNER_DX: i32 = 114;
const MODE_DX: i32 = 228;
/// The Auction House category's room in the title strip, left of
/// `helpwind` (authored).
const CATEGORY_W: i32 = 84;

impl GameHud {
    /// The retail shop is drawn: owned field art with the shop records,
    /// and an ordinary shop (not the Auction House).
    pub(super) fn retail_shop_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Shop { category: None, .. }))
            && self.has_records(&[
                "shop", "money", "itemctrl", "shopmain", "shopbuy", "shopsell", "helpwind",
            ])
    }

    pub(super) fn retail_shop(&mut self, m: &Model, screen: (u32, u32)) {
        let (
            Some(Modal::Shop {
                title,
                sell,
                choices,
                details,
                selected,
                quantity,
                gil,
                blocker,
                confirmation,
                ..
            }),
            Some(art),
        ) = (&m.modal, self.field_art.clone())
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let active = confirmation.is_none();
        let current = choices.iter().position(|o| Some(o.id) == *selected);
        let rows: Vec<RetailRow> = choices
            .iter()
            .map(|o| {
                let chosen = Some(o.id) == *selected;
                RetailRow {
                    item: Some(o.id),
                    label: o.label.clone(),
                    value: Some(o.unit.to_string()),
                    tint: if active { WHITE } else { GREY },
                    hit: if chosen && active && blocker.is_none() {
                        Hit::ShopTrade
                    } else {
                        Hit::ShopChoose(o.id)
                    },
                }
            })
            .collect();
        self.retail_list(
            &art,
            "shop",
            screen,
            &rows,
            current.or((!choices.is_empty()).then_some(0)),
            0,
            Some(title),
        );
        if choices.is_empty() {
            if let Some(menu) = art.menu("shop") {
                let t = art.place("shop", screen);
                let (x, y) = menu.anchor(0);
                self.owned_text(&art, t, "No items available.", (x + 8, y + 8), GREY, 200);
            }
        }
        self.retail_money(&art, screen, (0, 0), *gil);
        match confirmation {
            Some(c) => {
                let record = if *sell { "shopsell" } else { "shopbuy" };
                let focus = if c.yes { 1 } else { 2 };
                let disabled: &[usize] = if c.blocker.is_some() { &[1] } else { &[] };
                self.retail_choices(
                    &art,
                    record,
                    screen,
                    (0, 0),
                    focus,
                    disabled,
                    &[Hit::ShopConfirm, Hit::ShopCancel],
                    0,
                );
                let question = c.question(*sell, "Buy");
                self.retail_help(&art, screen, &question, c.blocker.as_deref(), None);
            }
            None => {
                self.retail_spinner(
                    &art,
                    "itemctrl",
                    screen,
                    (SPINNER_DX, 0),
                    &quantity.to_string(),
                    (
                        (*quantity > 1).then_some(Hit::ShopQuantity(false)),
                        (*quantity < 99).then_some(Hit::ShopQuantity(true)),
                        None,
                    ),
                );
                self.retail_choices(
                    &art,
                    "shopmain",
                    screen,
                    (MODE_DX, 0),
                    if *sell { 2 } else { 1 },
                    &[],
                    &[Hit::ShopTab(false), Hit::ShopTab(true)],
                    0,
                );
                let line = if details.is_empty() {
                    title.clone()
                } else {
                    details.clone()
                };
                if *sell && !choices.is_empty() {
                    self.retail_sell_all(&art, "shopmain", (MODE_DX, 0), screen);
                }
                self.retail_help(
                    &art,
                    screen,
                    &line,
                    blocker.as_deref(),
                    Some(Hit::ShopClose),
                );
            }
        }
    }

    /// ENGINE-AUTHORED: "Sell all", under the Buy and Sell window `under`.
    fn retail_sell_all(
        &mut self,
        art: &std::sync::Arc<FieldArt>,
        under: &str,
        offset: (i32, i32),
        screen: (u32, u32),
    ) {
        let Some(menu) = art.menu(under) else {
            return;
        };
        let t = art.place(under, screen);
        let (x, y, w, h) = menu.rect(0);
        let r = self.rect_px(t, (x + offset.0, y + offset.1 + h + 4, w.max(96), 24));
        self.bounds.push(r);
        self.button("Sell all...", r, Hit::ShopSellAll, true, 1.);
    }

    /// The Auction House on its own records (owned field art).
    pub(super) fn retail_auction_ready(&self, m: &Model) -> bool {
        matches!(
            &m.modal,
            Some(Modal::Shop {
                category: Some(_),
                ..
            })
        ) && self.has_records(&["auclist", "auc1", "aucyn", "money", "itemctrl", "helpwind"])
    }

    /// Retail records: `auclist` (the listing, its `anc_auct` cursor),
    /// `auc1` (Bid, Sell and Sales Status, the last refused: the engine has none),
    /// `aucyn` (a bid's or a sale's Yes/No), all three at their own places;
    /// `money`, `itemctrl` (the quantity), `helpwind` and the `numctrl`
    /// arrows. Engine-authored: the category, with the arrows that step it,
    /// in the listing's title strip; the quantity beside the gil, as the
    /// shop's.
    pub(super) fn retail_auction(&mut self, m: &Model, screen: (u32, u32)) {
        let (
            Some(Modal::Shop {
                sell,
                choices,
                details,
                selected,
                quantity,
                gil,
                blocker,
                confirmation,
                category: Some(category),
                ..
            }),
            Some(art),
        ) = (&m.modal, self.field_art.clone())
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let active = confirmation.is_none();
        let current = choices.iter().position(|o| Some(o.id) == *selected);
        let rows: Vec<RetailRow> = choices
            .iter()
            .map(|o| {
                let chosen = Some(o.id) == *selected;
                RetailRow {
                    item: Some(o.id),
                    label: o.label.clone(),
                    value: Some(o.unit.to_string()),
                    tint: if active { WHITE } else { GREY },
                    hit: if chosen && active && blocker.is_none() {
                        Hit::ShopTrade
                    } else {
                        Hit::ShopChoose(o.id)
                    },
                }
            })
            .collect();
        self.retail_list(
            &art,
            "auclist",
            screen,
            &rows,
            current.or((!choices.is_empty()).then_some(0)),
            0,
            None,
        );
        if let Some(menu) = art.menu("auclist") {
            let t = art.place("auclist", screen);
            let (x, y) = menu.anchor(0);
            if choices.is_empty() {
                self.owned_text(&art, t, "No items available.", (x + 8, y + 8), GREY, 200);
            }
            // The category between the client's left and right arrows.
            let category = art.fit_ellipsis(category, CATEGORY_W);
            let w = art.text_width(&category);
            let ty = y - 15;
            art.layout
                .paint_sprite(&mut self.canvas, t, "numctrl", 2, (x + 2, ty + 2));
            self.owned_text(&art, t, &category, (x + 16, ty), WHITE, CATEGORY_W);
            art.layout
                .paint_sprite(&mut self.canvas, t, "numctrl", 1, (x + 20 + w, ty + 2));
            if active {
                let left = self.rect_px(t, (x, ty, 14, 16));
                let right = self.rect_px(t, (x + 18 + w, ty, 14, 16));
                self.hits.push((left, Hit::ShopCategory(false)));
                self.hits.push((right, Hit::ShopCategory(true)));
            }
        }
        self.retail_money(&art, screen, (0, 0), *gil);
        match confirmation {
            Some(c) => {
                let focus = if c.yes { 1 } else { 2 };
                let disabled: &[usize] = if c.blocker.is_some() { &[1] } else { &[] };
                self.retail_choices(
                    &art,
                    "aucyn",
                    screen,
                    (0, 0),
                    focus,
                    disabled,
                    &[Hit::ShopConfirm, Hit::ShopCancel],
                    0,
                );
                let question = c.question(*sell, "Bid on");
                self.retail_help(&art, screen, &question, c.blocker.as_deref(), None);
            }
            None => {
                self.retail_spinner(
                    &art,
                    "itemctrl",
                    screen,
                    (SPINNER_DX, 0),
                    &quantity.to_string(),
                    (
                        (*quantity > 1).then_some(Hit::ShopQuantity(false)),
                        (*quantity < 99).then_some(Hit::ShopQuantity(true)),
                        None,
                    ),
                );
                self.retail_choices(
                    &art,
                    "auc1",
                    screen,
                    (0, 0),
                    if *sell { 2 } else { 1 },
                    &[3],
                    &[Hit::ShopTab(false), Hit::ShopTab(true)],
                    0,
                );
                let line = if details.is_empty() {
                    category.clone()
                } else {
                    details.clone()
                };
                if *sell && !choices.is_empty() {
                    self.retail_sell_all(&art, "auc1", (0, 0), screen);
                }
                self.retail_help(
                    &art,
                    screen,
                    &line,
                    blocker.as_deref(),
                    Some(Hit::ShopClose),
                );
            }
        }
    }

    pub(super) fn shop(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Shop {
            title,
            sell,
            choices,
            details,
            selected,
            quantity,
            gil,
            total,
            blocker,
            confirmation,
            category,
            ..
        }) = &m.modal
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let x = (screen.0 as f32 / d - 616.) / 2.;
        let y = (screen.1 as f32 / d - 436.) / 2.;
        let window = rect(x, y, 616., 436., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        let gold = [236, 216, 149];
        let white = [235, 239, 251];
        let muted = [168, 185, 214];
        self.text(
            title,
            rect(x + 16., y + 12., 390., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        self.text(
            &format!("{gil} gil"),
            rect(x + 444., y + 15., 156., 22., d, screen),
            15. * d,
            gold,
            1,
        );
        self.text(
            details,
            // re841: two rows (a ranged weapon's line is wider than one in the
            // client's font).
            rect(x + 16., y + 40., 584., 36., d, screen),
            13. * d,
            muted,
            2,
        );
        let active = confirmation.is_none();
        for (label, mode, left) in [("Buy", false, 16.), ("Sell", true, 136.)] {
            self.item_confirm_button(
                (label, *sell == mode),
                rect(x + left, y + 76., 110., 30., d, screen),
                Hit::ShopTab(mode),
                active,
                d,
            );
        }
        // re811: the Auction House's category bar beside the tabs.
        if let Some(category) = category {
            self.button(
                "<",
                rect(x + 262., y + 76., 40., 30., d, screen),
                Hit::ShopCategory(false),
                active,
                d,
            );
            self.text(
                category,
                rect(x + 310., y + 80., 238., 24., d, screen),
                15. * d,
                gold,
                1,
            );
            self.button(
                ">",
                rect(x + 560., y + 76., 40., 30., d, screen),
                Hit::ShopCategory(true),
                active,
                d,
            );
        }
        self.frame(rect(x + 12., y + 118., 326., 220., d, screen), d);
        self.frame(rect(x + 350., y + 118., 254., 220., d, screen), d);
        let current = choices
            .iter()
            .position(|o| Some(o.id) == *selected)
            .unwrap_or(0);
        let start = current / 7 * 7;
        if choices.is_empty() {
            self.text(
                "No items available",
                rect(x + 24., y + 130., 300., 25., d, screen),
                14. * d,
                muted,
                1,
            );
        }
        for (i, o) in choices.iter().skip(start).take(7).enumerate() {
            let r = rect(x + 22., y + 126. + i as f32 * 26., 306., 25., d, screen);
            // re841: the name on the left and the price right-aligned, as
            // the client's shop list; a name wider than its share is cut
            // with the client's ellipsis.
            let price = format!("{} gil", o.unit);
            let size = 13. * d;
            let price_w = self.font.scaled(size).width(&price).ceil() as u32;
            let inner = r.w.saturating_sub((38. * d) as u32);
            let name_w = inner.saturating_sub(price_w + (8. * d) as u32);
            let name = self.fit_ellipsis(&o.label, name_w as f32, size);
            self.item_confirm_button(
                (&name, Some(o.id) == *selected),
                r,
                Hit::ShopChoose(o.id),
                active,
                d,
            );
            self.text(
                &price,
                Rect {
                    x: r.x + (30. * d) as u32 + inner - price_w,
                    y: r.y + (5. * d) as u32,
                    w: price_w + 1,
                    h: r.h.saturating_sub((6. * d) as u32),
                },
                size,
                if active {
                    [239, 230, 183]
                } else {
                    [151, 158, 176]
                },
                1,
            );
        }
        if choices.len() > 7 {
            self.button(
                "Prev",
                rect(x + 22., y + 311., 84., 23., d, screen),
                Hit::ShopChoose(choices[start.saturating_sub(7)].id),
                active && start > 0,
                d,
            );
            self.text(
                &format!("{}/{}", start / 7 + 1, choices.len().div_ceil(7)),
                rect(x + 132., y + 314., 72., 20., d, screen),
                12. * d,
                muted,
                1,
            );
            self.button(
                "Next",
                rect(x + 238., y + 311., 90., 23., d, screen),
                Hit::ShopChoose(choices[(start + 7).min(choices.len() - 1)].id),
                active && start + 7 < choices.len(),
                d,
            );
        }
        let choice = choices.iter().find(|o| Some(o.id) == *selected);
        for (i, line) in [
            choice.map_or("Select an item".into(), |o| o.label.clone()),
            choice.map_or(String::new(), |o| format!("Owned: {}", o.owned)),
            format!("Quantity: {quantity}"),
            format!("Total: {total} gil"),
            blocker.clone().unwrap_or("Ready".into()),
        ]
        .iter()
        .enumerate()
        {
            self.text(
                line,
                rect(x + 364., y + 130. + i as f32 * 29., 226., 26., d, screen),
                14. * d,
                if i == 3 { gold } else { white },
                1,
            );
        }
        self.button(
            "-",
            rect(x + 366., y + 282., 60., 30., d, screen),
            Hit::ShopQuantity(false),
            active && *quantity > 1,
            d,
        );
        self.button(
            "+",
            rect(x + 438., y + 282., 60., 30., d, screen),
            Hit::ShopQuantity(true),
            active && *quantity < 99,
            d,
        );
        if let Some(c) = confirmation {
            self.text(
                &c.question(*sell, "Buy"),
                rect(x + 16., y + 349., 584., 23., d, screen),
                14. * d,
                gold,
                1,
            );
            self.item_confirm_button(
                ("Cancel", !c.yes),
                rect(x + 280., y + 379., 140., 30., d, screen),
                Hit::ShopCancel,
                true,
                d,
            );
            self.item_confirm_button(
                (if *sell { "Sell" } else { "Buy" }, c.yes),
                rect(x + 430., y + 379., 170., 30., d, screen),
                Hit::ShopConfirm,
                c.blocker.is_none(),
                d,
            );
        } else {
            self.text(
                if category.is_some() {
                    "Arrows Select/Quantity | Tab Buy/Sell | A Sell all | PgUp/PgDn Category"
                } else {
                    "Arrows Select/Quantity | Tab Buy/Sell | A Sell all"
                },
                rect(x + 16., y + 349., 584., 22., d, screen),
                12. * d,
                muted,
                1,
            );
            self.button(
                if *sell { "Sell..." } else { "Buy..." },
                rect(x + 16., y + 379., 120., 30., d, screen),
                Hit::ShopTrade,
                blocker.is_none(),
                d,
            );
            if *sell {
                self.button(
                    "Sell all...",
                    rect(x + 148., y + 379., 130., 30., d, screen),
                    Hit::ShopSellAll,
                    !choices.is_empty(),
                    d,
                );
            }
            self.button(
                "Close",
                rect(x + 480., y + 379., 120., 30., d, screen),
                Hit::ShopClose,
                true,
                d,
            );
        }
        self.text(
            if confirmation.is_some() {
                "Arrows Choose | Enter Confirm | Esc Cancel"
            } else {
                "Enter Review | Esc Close"
            },
            rect(x + 16., y + 413., 584., 19., d, screen),
            11. * d,
            muted,
            1,
        );
        self.heights = (window.y + window.h, 0);
    }
}
