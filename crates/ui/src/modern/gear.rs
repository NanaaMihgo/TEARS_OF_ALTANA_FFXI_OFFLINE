//! re834: the Modern equipment item details and the item window's
//! quantity step.
//!
//! - **Stats card.** Beside the equipment window (and the inventory, for
//!   gear), a card shows the item under the pointer, else the selected one:
//!   its owned icon and name, slot, races, level and jobs, and every value
//!   its owned description states as a grid; while choosing a candidate it
//!   shows the change from what the slot holds. Presentation only (the
//!   numbers are the description's, `panels::stated_values`).
//! - **Details window** (`Modal::EquipmentHelp`, H): the engine's title and
//!   detail lines, paged, with the stated values above them.
//! - **Quantity step** (`ItemStage::Quantity`): a stepper beside the chosen
//!   row with Min / - / + / Max, a fill bar, OK and Cancel; each answers
//!   with a [`Hit`] that replays the item window's own keys.
use super::draw::*;
use super::panels::stated_values;
use super::*;
use crate::field::{ItemStage, ItemView};

/// Values shown unsigned (base values); the rest read as bonuses.
const BASE_VALUES: [&str; 3] = ["DEF", "DMG", "Delay"];

/// One value of the stats grid as drawn: "DEF 12", "HP +10", "STR -1".
pub fn stat_text(name: &str, value: i32) -> String {
    if BASE_VALUES.contains(&name) || value == 0 {
        format!("{value}")
    } else if value > 0 {
        format!("+{value}")
    } else {
        format!("{value}")
    }
}

/// Which item the stats card describes on the equipment screen: the hovered
/// slot or candidate, else the candidate being chosen, else the focused
/// slot's item. Returns the item and whether it is a candidate.
pub fn equipment_card_item(view: &ItemView, hover: Option<Hit>) -> Option<(u32, bool)> {
    if let Some(h) = hover {
        if let Some((item, _)) = view.slots.iter().find(|(_, hit)| *hit == h) {
            return item.map(|i| (i, false));
        }
        if let Some(row) = view.rows.iter().find(|r| r.choose == h) {
            return row.item.map(|i| (i, true));
        }
    }
    if view.stage == ItemStage::Choose {
        if let Some(i) = view.rows.get(view.selected).and_then(|r| r.item) {
            return Some((i, true));
        }
    }
    view.slots
        .get(view.slot.saturating_sub(1))
        .and_then(|s| s.0)
        .map(|i| (i, false))
}

impl Painter<'_> {
    /// The stats card at (x, y), `w` wide, for `id`; `current` the item the
    /// slot holds (a candidate shows its change from it). False when the
    /// owned records do not know the item.
    pub(super) fn stats_card(
        &mut self,
        id: u32,
        current: Option<u32>,
        x: f32,
        y: f32,
        w: f32,
    ) -> bool {
        let Some(e) = self.art.items.and_then(|a| a.get(id)).cloned() else {
            return false;
        };
        let gear = matches!(
            e.kind,
            crate::items::ItemKind::Armor | crate::items::ItemKind::Weapon
        );
        // Another item's numbers are part of its sentence.
        let values = if gear {
            stated_values(&e.description)
        } else {
            Vec::new()
        };
        let before = current
            .filter(|c| *c != id)
            .and_then(|c| self.art.items.and_then(|a| a.get(c)))
            .map(|c| stated_values(&c.description));
        let text_lines: Vec<String> = e
            .description
            .split('\n')
            .map(str::trim)
            .filter(|l| !l.is_empty() && (!gear || stated_values(l).is_empty()))
            .map(str::to_string)
            .collect();
        let wrapped: Vec<String> = text_lines
            .iter()
            .flat_map(|l| self.wrap(l, 12., w - 28.))
            .take(if gear { 4 } else { 9 })
            .collect();
        let cells = values.len().max(before.as_ref().map_or(0, |b| b.len()));
        let grid_rows = cells.div_ceil(2);
        let h = 98.
            + grid_rows as f32 * 40.
            + wrapped.len() as f32 * 16.
            + if cells == 0 && gear { 18. } else { 0. };
        let r = self.r(x, y, w, h);
        let s = self.s;
        panel(self.canvas(), r, s);
        self.bound(r);
        // Header: icon, name, Rare/Ex.
        let r_icon = self.r(x + 12., y + 12., 40., 40.);
        fill_round(
            self.canvas(),
            r_icon,
            5. * s,
            [52, 46, 36, 230],
            [26, 22, 17, 230],
        );
        stroke_round(self.canvas(), r_icon, 5. * s, s.max(1.), GOLD);
        self.item_icon(id, x + 16., y + 16., 32., 1.);
        let name = self.fit(&e.name, 16., false, w - 76.);
        self.text(&name, x + 62., y + 30., 16., TEXT_GEAR, false);
        let mut tx = x + 62.;
        for (on, tag, (top, bottom)) in [
            (e.rare, "Rare", super::panels::RARE_BADGE),
            (e.ex, "Ex", super::panels::EX_BADGE),
        ] {
            if on {
                let tw = self.width(tag, 10., true) + 10.;
                let tr = self.r(tx, y + 37., tw, 15.);
                fill_round(self.canvas(), tr, 5. * s, top, bottom);
                self.text(tag, tx + 5., y + 48., 10., [255, 255, 236], false);
                tx += tw + 4.;
            }
        }
        let head = crate::items::equipment_head(&e).unwrap_or_default();
        let head = self.fit(&head, 12., true, w - 24.);
        self.text(&head, x + 12., y + 70., 12., TEXT_DIM, true);
        if e.level > 0 {
            let lv = format!("Lv.{}  {}", e.level, crate::items::jobs(e.jobs));
            let lv = self.fit(&lv, 12., false, w - 24.);
            self.text(&lv, x + 12., y + 86., 12., TEXT_GOLD, false);
        }
        self.rule_at(x + 8., y + 94., w - 16.);
        // The grid of stated values (with the change for a candidate).
        let names: Vec<String> = {
            let mut n: Vec<String> = values.iter().map(|v| v.0.clone()).collect();
            for (k, _) in before.iter().flatten() {
                if !n.contains(k) {
                    n.push(k.clone());
                }
            }
            n
        };
        let get =
            |list: &[(String, i32)], n: &str| list.iter().find(|v| v.0 == n).map_or(0, |v| v.1);
        let cw = (w - 28.) / 2.;
        for (i, n) in names.iter().enumerate() {
            let (col, row) = ((i % 2) as f32, (i / 2) as f32);
            let cx = x + 12. + col * (cw + 4.);
            let cy = y + 102. + row * 40.;
            let cr = self.r(cx, cy, cw, 36.);
            fill_round(
                self.canvas(),
                cr,
                4. * s,
                [255, 240, 210, 16],
                [255, 240, 210, 8],
            );
            self.text(n, cx + 8., cy + 14., 10.5, TEXT_GOLD, true);
            let v = get(&values, n);
            self.text_right(&stat_text(n, v), cx + cw - 8., cy + 29., 17., TEXT, false);
            if let Some(b) = &before {
                let was = get(b, n);
                if v != was {
                    let mark = if v > was { '\u{25b2}' } else { '\u{25bc}' };
                    let t = format!("{mark}{}", (v - was).abs());
                    let rgb = match super::panels::improves(n, was, v) {
                        Some(true) => super::panels::BETTER,
                        Some(false) => super::panels::WORSE,
                        None => TEXT_DIM,
                    };
                    self.text(&t, cx + 8., cy + 29., 11., rgb, false);
                }
            }
        }
        let mut ty = y + 102. + grid_rows as f32 * 40. + 12.;
        if cells == 0 && gear {
            self.text("No stated values.", x + 12., ty + 4., 12., TEXT_DIM, true);
            ty += 18.;
        }
        for l in &wrapped {
            self.text(l, x + 14., ty, 12., [214, 208, 192], false);
            ty += 16.;
        }
        true
    }

    /// The stats card beside the inventory for a hovered (or selected) piece
    /// of gear.
    pub(super) fn inventory_card(&mut self, view: &ItemView, x: f32, y: f32) {
        let hovered = self
            .hover
            .and_then(|h| view.rows.iter().find(|r| r.choose == h))
            .and_then(|r| r.item);
        let Some(id) = hovered else {
            return;
        };
        let gear = self.art.items.and_then(|a| a.get(id)).is_some_and(|e| {
            matches!(
                e.kind,
                crate::items::ItemKind::Armor | crate::items::ItemKind::Weapon
            )
        });
        if gear {
            self.stats_card(id, None, x, y, 280.);
        }
    }

    /// `Modal::EquipmentHelp`: the details window, paged like Classic's.
    pub(super) fn equipment_details(
        &mut self,
        model: &Model,
        _field: &FieldState,
        _state: &ModernState,
    ) {
        let Some(Modal::EquipmentHelp { title, details }) = &model.modal else {
            return;
        };
        let identity = (u32::MAX, title.clone(), details.join("\n"));
        if self.hud.dialogue.as_ref() != Some(&identity) {
            self.hud.page = 0;
            self.hud.dialogue = Some(identity);
        }
        let h = 460.;
        let (x, y, w) = self.place(640., h);
        self.window(x, y, w, h, "Equipment Details");
        let t = self.fit(title, 19., false, w - 40.);
        self.text(&t, x + 20., y + 60., 19., TEXT_GEAR, false);
        // The values the details state, as chips.
        let values = stated_values(&details.join("\n"));
        let mut cx = x + 20.;
        let mut cy = y + 74.;
        for (n, v) in values.iter().take(12) {
            let label = format!("{n} {}", stat_text(n, *v));
            let cw = self.width(&label, 12., false) + 16.;
            if cx + cw > x + w - 20. {
                cx = x + 20.;
                cy += 24.;
            }
            let r = self.r(cx, cy, cw, 20.);
            let s = self.s;
            fill_round(
                self.canvas(),
                r,
                4. * s,
                [70, 58, 36, 220],
                [40, 32, 20, 220],
            );
            stroke_round(self.canvas(), r, 4. * s, s.max(1.), GOLD_DARK);
            self.text(&label, cx + 8., cy + 15., 12., TEXT, false);
            cx += cw + 6.;
        }
        let top = if values.is_empty() { y + 76. } else { cy + 32. };
        self.rule_at(x + 14., top - 6., w - 28.);
        let lines: Vec<String> = details
            .iter()
            .flat_map(|d| d.split('\n').map(str::to_string).collect::<Vec<_>>())
            .flat_map(|l| self.wrap(&l, 14., w - 40.))
            .collect();
        let rows = (((y + h - 56.) - (top + 12.)) / 20.).floor().max(1.) as usize;
        self.hud.pages = lines.len().div_ceil(rows).max(1);
        self.hud.page = self.hud.page.min(self.hud.pages - 1);
        for (i, l) in lines
            .iter()
            .skip(self.hud.page * rows)
            .take(rows)
            .enumerate()
        {
            self.text(l, x + 20., top + 14. + i as f32 * 20., 14., TEXT, false);
        }
        let by = y + h - 42.;
        let (page, pages) = (self.hud.page, self.hud.pages);
        self.button(
            "Previous",
            x + 18.,
            by,
            110.,
            28.,
            (page > 0).then_some(Hit::DialoguePage(false)),
            false,
        );
        self.button(
            "Next",
            x + 136.,
            by,
            110.,
            28.,
            (page + 1 < pages).then_some(Hit::DialoguePage(true)),
            false,
        );
        self.text(
            &format!("Page {}/{}   PgUp/PgDn   H/Esc Back", page + 1, pages),
            x + 260.,
            by + 18.,
            12.,
            TEXT_DIM,
            true,
        );
        self.button(
            "Back",
            x + w - 128.,
            by,
            110.,
            28.,
            Some(Hit::EquipmentHelpClose),
            false,
        );
    }

    /// The quantity step beside the chosen row at (px, py): Min, -, the
    /// count, +, Max, a fill bar, OK and Cancel.
    pub(super) fn quantity_step(&mut self, count: u16, max: u16, question: &str, px: f32, py: f32) {
        let (w, h) = (236., 132.);
        let py = py.min(self.h - 170. - h).max(40.);
        let r = self.r(px, py, w, h);
        let s = self.s;
        panel(self.canvas(), r, s);
        self.bound(r);
        let q = self.fit(question, 14., true, w - 24.);
        self.text(&q, px + 12., py + 22., 14., TEXT_GOLD, true);
        let by = py + 34.;
        self.button(
            "\u{00ab}",
            px + 12.,
            by,
            30.,
            28.,
            (count > 1).then_some(Hit::ItemQuantityLimit(false)),
            false,
        );
        self.button(
            "\u{2212}",
            px + 46.,
            by,
            30.,
            28.,
            (count > 1).then_some(Hit::ItemQuantity(false)),
            false,
        );
        let br = self.r(px + 80., by, 76., 28.);
        fill_round(self.canvas(), br, 4. * s, [8, 7, 6, 230], [20, 17, 13, 230]);
        stroke_round(self.canvas(), br, 4. * s, s.max(1.), GOLD);
        self.text_centre(&format!("{count}"), px + 106., by + 20., 17., TEXT, false);
        self.text_right(
            &format!("/ {max}"),
            px + 152.,
            by + 19.,
            12.,
            TEXT_DIM,
            false,
        );
        self.button(
            "+",
            px + 160.,
            by,
            30.,
            28.,
            (count < max).then_some(Hit::ItemQuantity(true)),
            false,
        );
        self.button(
            "\u{00bb}",
            px + 194.,
            by,
            30.,
            28.,
            (count < max).then_some(Hit::ItemQuantityLimit(true)),
            false,
        );
        let bar = self.r(px + 12., by + 36., w - 24., 6.);
        gauge(
            self.canvas(),
            bar,
            u32::from(count),
            u32::from(max.max(1)),
            [214, 178, 104],
            s,
        );
        let oy = by + 52.;
        self.button(
            "OK",
            px + 12.,
            oy,
            102.,
            28.,
            Some(Hit::ItemQuantityConfirm),
            true,
        );
        self.button(
            "Cancel",
            px + 122.,
            oy,
            102.,
            28.,
            Some(Hit::ItemQuantityCancel),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{ItemRow, ItemScreen};

    fn view() -> ItemView {
        ItemView {
            screen: ItemScreen::Equipment,
            bag: String::new(),
            used: 0,
            capacity: 30,
            rows: vec![
                ItemRow {
                    item: None,
                    label: String::new(),
                    count: 0,
                    equipped: false,
                    dim: false,
                    choose: Hit::ChooseWeapon(None),
                },
                ItemRow {
                    item: Some(12568),
                    label: "Leather Vest".into(),
                    count: 1,
                    equipped: false,
                    dim: false,
                    choose: Hit::ChooseWeapon(Some(12568)),
                },
            ],
            selected: 1,
            top: 0,
            stage: ItemStage::Browse,
            info: None,
            slots: vec![(Some(16465), Hit::GearSlot(0)), (None, Hit::GearSlot(4))],
            slot: 1,
            stats: (None, None),
            sheet: Vec::new(),
            combat: Vec::new(),
            resists: Vec::new(),
            help: None,
            notice: None,
            hotkeys: String::new(),
            frame: 0,
            focus_ticks: 0,
        }
    }

    #[test]
    fn the_card_follows_the_pointer_then_the_selection() {
        let mut v = view();
        assert_eq!(equipment_card_item(&v, None), Some((16465, false)));
        assert_eq!(equipment_card_item(&v, Some(Hit::GearSlot(4))), None);
        assert_eq!(
            equipment_card_item(&v, Some(Hit::ChooseWeapon(Some(12568)))),
            Some((12568, true))
        );
        v.stage = ItemStage::Choose;
        assert_eq!(equipment_card_item(&v, None), Some((12568, true)));
        assert_eq!(
            equipment_card_item(&v, Some(Hit::GearSlot(0))),
            Some((16465, false))
        );
        // A pointer over something else keeps the selection.
        assert_eq!(
            equipment_card_item(&v, Some(Hit::ItemsWeapons)),
            Some((12568, true))
        );
    }

    #[test]
    fn base_values_read_unsigned_and_bonuses_signed() {
        assert_eq!(stat_text("DEF", 12), "12");
        assert_eq!(stat_text("HP", 10), "+10");
        assert_eq!(stat_text("STR", -1), "-1");
        assert_eq!(stat_text("Delay", 240), "240");
    }
}
