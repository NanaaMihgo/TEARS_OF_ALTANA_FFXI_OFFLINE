//! Home storage. With the owned field art and the retail records it is
//! drawn on the client's own windows (`retail_storage`); otherwise as an
//! engine window in the owned frame, font and hand (`storage`).
//!
//! Retail records: `bank` (the ten-row storage list with its `anc_item`
//! cursor), `itemctrl` (the count), `mogpost` (its frame and cursor for the
//! mode), `helpwind`. Engine-authored: one window for both directions
//! (retail opens the storage from `mogcont` and lists one side at a time),
//! so the `mogpost` frame holds the engine's Deposit/Withdraw labels in the
//! owned font in place of its Receive/Send sprites; the bag or storage
//! count over the list; a row's count at its end; the help line with the storage name, the engine's notice and
//! a Close mark; clicking the selected row again moves it (Enter on the
//! keyboard).
use super::retail::{RetailRow, GREY, WHITE};
use super::*;

impl GameHud {
    pub(super) fn retail_storage_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Storage { .. }))
            && self.has_records(&["bank", "itemctrl", "mogpost", "helpwind"])
    }

    pub(super) fn retail_storage(&mut self, m: &Model, screen: (u32, u32)) {
        let (
            Some(Modal::Storage {
                title,
                deposit,
                choices,
                selected,
                quantity,
                owned,
                bag_used,
                bag_capacity,
                stored_used,
                stored_capacity,
                others,
                blocker,
            }),
            Some(art),
        ) = (&m.modal, self.field_art.clone())
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let current = choices.iter().position(|o| Some(o.id) == *selected);
        let rows: Vec<RetailRow> = choices
            .iter()
            .map(|o| RetailRow {
                // A row of the crafting satchel is marked above its item id.
                item: Some(o.id & 0xffff),
                label: o.label.clone(),
                value: (o.count > 1).then(|| o.count.to_string()),
                tint: if o.equipped { GREY } else { WHITE },
                hit: if Some(o.id) == *selected && blocker.is_none() {
                    Hit::StorageTransfer
                } else {
                    Hit::StorageChoose(o.id)
                },
            })
            .collect();
        let count = if *deposit {
            format!("Bag {bag_used}/{bag_capacity}")
        } else {
            format!("Stored {stored_used}/{stored_capacity}")
        };
        self.retail_list(
            &art,
            "bank",
            screen,
            &rows,
            current.or((!choices.is_empty()).then_some(0)),
            0,
            Some(&count),
        );
        if choices.is_empty() {
            if let Some(menu) = art.menu("bank") {
                let t = art.place("bank", screen);
                let (x, y) = menu.anchor(0);
                self.owned_text(&art, t, "No items.", (x + 8, y + 8), GREY, 160);
            }
        }
        self.retail_labelled_choices(
            &art,
            "mogpost",
            screen,
            (0, 0),
            if *deposit { 1 } else { 2 },
            &[
                ("Deposit", Hit::StorageTab(true)),
                ("Withdraw", Hit::StorageTab(false)),
            ],
            0,
        );
        self.retail_spinner(
            &art,
            "itemctrl",
            screen,
            (0, 0),
            &quantity.to_string(),
            (
                (*quantity > 1).then_some(Hit::StorageQuantity(false)),
                (*quantity < *owned).then_some(Hit::StorageQuantity(true)),
                (*owned > 0).then_some(Hit::StorageAll),
            ),
        );
        let line = match choices.iter().find(|o| Some(o.id) == *selected) {
            Some(o) => format!("{}: {} x{}", title, o.label, o.count),
            None => title.clone(),
        };
        let line = if *others {
            format!("{line}  (Tab: next bag)")
        } else {
            line
        };
        self.retail_help(
            &art,
            screen,
            &line,
            blocker.as_deref(),
            Some(Hit::StorageClose),
        );
    }

    pub(super) fn storage(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Storage {
            title,
            deposit,
            choices,
            selected,
            quantity,
            owned,
            bag_used,
            bag_capacity,
            stored_used,
            stored_capacity,
            others,
            blocker,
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
        let white = [235, 239, 251];
        let gold = [236, 216, 149];
        let muted = [168, 185, 214];
        self.text(
            title,
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        self.text(
            &format!(
                "{} | Bag {bag_used}/{bag_capacity} | Storage {stored_used}/{stored_capacity} stacks",
                m.name
            ),
            rect(x + 16., y + 44., 584., 22., d, screen),
            13. * d,
            white,
            1,
        );
        self.button(
            if *deposit { "> Deposit" } else { "Deposit" },
            rect(x + 16., y + 76., 278., 30., d, screen),
            Hit::StorageTab(true),
            true,
            d,
        );
        self.button(
            if !deposit { "> Withdraw" } else { "Withdraw" },
            rect(x + 310., y + 76., 290., 30., d, screen),
            Hit::StorageTab(false),
            true,
            d,
        );
        self.frame(rect(x + 16., y + 116., 278., 211., d, screen), d);
        self.frame(rect(x + 310., y + 116., 290., 211., d, screen), d);
        let index = choices
            .iter()
            .position(|i| Some(i.id) == *selected)
            .unwrap_or(0);
        let start = index.saturating_sub(7);
        for (i, item) in choices.iter().skip(start).take(8).enumerate() {
            let row = rect(x + 22., y + 122. + i as f32 * 24., 266., 24., d, screen);
            if Some(item.id) == *selected {
                self.selection_fill(row);
            }
            self.text(
                &format!(
                    "{} x{}{}",
                    item.label,
                    item.count,
                    if item.equipped { " *" } else { "" }
                ),
                rect(x + 30., y + 123. + i as f32 * 24., 252., 22., d, screen),
                12. * d,
                white,
                1,
            );
            self.hits.push((row, Hit::StorageChoose(item.id)));
        }
        let name = choices
            .iter()
            .find(|i| Some(i.id) == *selected)
            .map_or("No items", |i| i.label.as_str());
        self.text(
            name,
            rect(x + 324., y + 130., 260., 25., d, screen),
            17. * d,
            gold,
            1,
        );
        self.text(
            &format!("Available: {owned} | Quantity: {quantity}"),
            rect(x + 324., y + 164., 260., 23., d, screen),
            13. * d,
            white,
            1,
        );
        if *others {
            for (label, at, hit) in [
                ("< Bag", 396., Hit::StorageNext(false)),
                ("Bag >", 448., Hit::StorageNext(true)),
            ] {
                self.button(
                    label,
                    rect(x + at - 66., y + 394., 50., 30., d, screen),
                    hit,
                    true,
                    d,
                );
            }
        }
        let help = if title.starts_with("Mog ") && !title.starts_with("Mog Safe") {
            "Carried everywhere. Wardrobes hold equipment only, worn straight from them. Tab: next bag."
        } else if title.starts_with("Mog Safe") {
            "Any Mog House. Rare items stay out of the safe. Unequip weapons before storing."
        } else {
            "Initial San d'Oria home only. Unequip weapons before storing. Items retain their normal stack limits."
        };
        self.text(
            help,
            rect(x + 324., y + 204., 260., 80., d, screen),
            13. * d,
            muted,
            4,
        );
        let status = blocker.as_deref().unwrap_or("Ready to transfer");
        self.text(
            status,
            rect(x + 16., y + 335., 584., 24., d, screen),
            13. * d,
            gold,
            1,
        );
        self.text(
            m.message
                .as_deref()
                .unwrap_or("Up/Down item | Left/Right mode | PgUp/PgDn quantity | End All"),
            rect(x + 16., y + 365., 584., 24., d, screen),
            12. * d,
            white,
            1,
        );
        self.button(
            if *deposit { "Deposit" } else { "Withdraw" },
            rect(x + 16., y + 394., 130., 30., d, screen),
            Hit::StorageTransfer,
            blocker.is_none(),
            d,
        );
        for (label, at, hit, enabled) in [
            ("-", 162., Hit::StorageQuantity(false), *quantity > 1),
            ("+", 218., Hit::StorageQuantity(true), *quantity < *owned),
            ("All", 274., Hit::StorageAll, *owned > 0),
        ] {
            self.button(
                label,
                rect(x + at, y + 394., 50., 30., d, screen),
                hit,
                enabled,
                d,
            );
        }
        self.button(
            "Back",
            rect(x + 500., y + 394., 100., 30., d, screen),
            Hit::StorageClose,
            true,
            d,
        );
        self.visible.extend([
            title.clone(),
            format!("Bag {bag_used}/{bag_capacity} | Storage {stored_used}/{stored_capacity}"),
            status.into(),
        ]);
        self.visible
            .extend(choices.iter().map(|i| format!("{} x{}", i.label, i.count)));
        self.heights = (window.y + window.h, 0);
    }
}
