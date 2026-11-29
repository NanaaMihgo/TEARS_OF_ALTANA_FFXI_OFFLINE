//! Item bag and explicit discard confirmation using the existing owned frame/font/hand.
use super::*;
impl GameHud {
    pub(super) fn item_confirm_button(
        &mut self,
        (label, selected): (&str, bool),
        r: Rect,
        hit: Hit,
        enabled: bool,
        d: f32,
    ) {
        self.button("", r, hit, enabled, d);
        self.text(
            label,
            self.label_box(r, 13. * d, 30. * d, 8. * d),
            13. * d,
            if enabled {
                [239, 230, 183]
            } else {
                [151, 158, 176]
            },
            1,
        );
        if selected {
            let pointer = Rect {
                x: r.x + (6. * d) as u32,
                y: r.y + (6. * d) as u32,
                w: (18. * d) as u32,
                h: (18. * d) as u32,
            };
            if let Some(art) = &self.art {
                art.paint_pointer(&mut self.canvas, pointer);
            } else {
                self.text(">", pointer, 13. * d, [239, 230, 183], 1);
            }
        }
    }
    pub(super) fn items(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Items {
            bag_capacity,
            choices,
            selected,
            label,
            details,
            quantity,
            owned,
            use_label,
            use_blocker,
            discard_blocker,
            confirmation,
            pending,
            pending_details,
            collect_enabled,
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
            "Items",
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        self.text(
            &format!(
                "{} | {} | {} / {bag_capacity} bag stacks",
                m.name,
                m.job,
                choices.len()
            ),
            rect(x + 16., y + 43., 584., 22., d, screen),
            13. * d,
            white,
            1,
        );
        for r in [
            rect(x + 12., y + 80., 276., 260., d, screen),
            rect(x + 300., y + 80., 304., 260., d, screen),
        ] {
            self.frame(r, d);
        }
        self.text(
            "Owned items",
            rect(x + 24., y + 88., 252., 22., d, screen),
            14. * d,
            gold,
            1,
        );
        let selected_index = choices
            .iter()
            .position(|c| Some(c.id) == *selected)
            .unwrap_or(0);
        let start = selected_index / 8 * 8;
        for (i, choice) in choices.iter().skip(start).take(8).enumerate() {
            let row = rect(x + 20., y + 114. + i as f32 * 25., 260., 24., d, screen);
            if *selected == Some(choice.id) {
                self.fill(row, [45, 58, 106, 240]);
                if let Some(art) = &self.art {
                    art.paint_pointer(
                        &mut self.canvas,
                        rect(x + 20., y + 117. + i as f32 * 25., 18., 18., d, screen),
                    );
                }
            }
            self.text(
                &format!(
                    "{} x{}{}",
                    choice.label,
                    choice.count,
                    if choice.equipped { " *" } else { "" }
                ),
                rect(x + 44., y + 115. + i as f32 * 25., 236., 22., d, screen),
                12. * d,
                if *selected == Some(choice.id) {
                    gold
                } else {
                    white
                },
                1,
            );
            if confirmation.is_none() {
                self.hits.push((row, Hit::ChooseItem(choice.id)));
            }
        }
        if choices.len() > 8 && confirmation.is_none() {
            self.button(
                "Prev",
                rect(x + 20., y + 316., 80., 22., d, screen),
                Hit::ChooseItem(choices[start.saturating_sub(8)].id),
                start > 0,
                d,
            );
            self.text(
                &format!("{}/{}", start / 8 + 1, choices.len().div_ceil(8)),
                rect(x + 108., y + 318., 60., 20., d, screen),
                12. * d,
                muted,
                1,
            );
            self.button(
                "Next",
                rect(x + 186., y + 316., 90., 22., d, screen),
                Hit::ChooseItem(choices[(start + 8).min(choices.len() - 1)].id),
                start + 8 < choices.len(),
                d,
            );
        }
        self.text(
            label,
            rect(x + 312., y + 88., 280., 24., d, screen),
            17. * d,
            gold,
            1,
        );
        for (i, line) in details.iter().take(3).enumerate() {
            self.text(
                line,
                rect(x + 312., y + 120. + i as f32 * 20., 280., 38., d, screen),
                12. * d,
                white,
                1,
            );
        }
        if let Some(c) = confirmation {
            self.text(
                &format!("Discard {} x{}?", c.label, c.count),
                rect(x + 312., y + 186., 280., 44., d, screen),
                14. * d,
                gold,
                2,
            );
            self.text(
                c.blocker
                    .as_deref()
                    .unwrap_or("This removes items permanently. Cancel keeps them."),
                rect(x + 312., y + 232., 280., 55., d, screen),
                12. * d,
                white,
                3,
            );
            let cancel = rect(x + 312., y + 300., 125., 30., d, screen);
            let yes = rect(x + 447., y + 300., 145., 30., d, screen);
            self.item_confirm_button(("Cancel", !c.yes), cancel, Hit::ItemCancelDiscard, true, d);
            self.item_confirm_button(
                ("Discard", c.yes),
                yes,
                Hit::ItemConfirmDiscard,
                c.blocker.is_none(),
                d,
            );
        } else {
            self.text(
                &format!("Quantity: {quantity} / {owned}"),
                rect(x + 312., y + 188., 280., 23., d, screen),
                13. * d,
                gold,
                1,
            );
            self.button(
                "-",
                rect(x + 312., y + 218., 42., 30., d, screen),
                Hit::ItemQuantity(false),
                *quantity > 1,
                d,
            );
            self.button(
                "+",
                rect(x + 362., y + 218., 42., 30., d, screen),
                Hit::ItemQuantity(true),
                quantity < owned,
                d,
            );
            self.text(
                use_blocker
                    .as_deref()
                    .unwrap_or("Enter: use, learn or equip one"),
                rect(x + 312., y + 259., 280., 34., d, screen),
                12. * d,
                white,
                2,
            );
            self.text(
                discard_blocker
                    .as_deref()
                    .unwrap_or("Delete: confirm selected quantity"),
                rect(x + 312., y + 296., 280., 34., d, screen),
                12. * d,
                muted,
                2,
            );
        }
        self.text(
            if confirmation.is_some() {
                "Arrows: Cancel/Discard | Enter applies | Esc Cancel | I Close"
            } else {
                pending_details
                    .as_deref()
                    .or(m.message.as_deref())
                    .unwrap_or("Up/Down select | Left/Right quantity | O Weapons | I Close")
            },
            rect(x + 16., y + 351., 584., 39., d, screen),
            13. * d,
            white,
            2,
        );
        if confirmation.is_none() {
            self.button(
                use_label,
                rect(x + 16., y + 394., 90., 30., d, screen),
                Hit::UseItem(selected.unwrap_or(0)),
                use_blocker.is_none(),
                d,
            );
            self.button(
                "Discard",
                rect(x + 114., y + 394., 100., 30., d, screen),
                Hit::DiscardItem(selected.unwrap_or(0)),
                discard_blocker.is_none(),
                d,
            );
            self.button(
                &format!("Collect ({pending})"),
                rect(x + 222., y + 394., 130., 30., d, screen),
                Hit::Collect,
                *collect_enabled,
                d,
            );
            self.button(
                "Weapons",
                rect(x + 360., y + 394., 130., 30., d, screen),
                Hit::ItemsWeapons,
                true,
                d,
            );
        }
        self.button(
            "Close",
            rect(x + 500., y + 394., 100., 30., d, screen),
            Hit::InventoryClose,
            confirmation.is_none(),
            d,
        );
        self.heights = (window.y + window.h, 0);
    }
}
