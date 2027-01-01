//! Retail windows on the client's own window records, shared by the
//! Classic windows that have a retail counterpart (shop, storage and the
//! rest; HUD cache version 6, `asset_cache::ui_hud::WINDOW_MENUS`).
//!
//! From the owned records: each window's place, size, frame, element
//! rects, label sprites, hand cursor and navigation. A list record (`shop`,
//! `bank`, `inventor`) is the root and ten 132x16 rows, each row's sprite
//! the 16 px icon box; the bottom-left slot (16,240) holds one small window
//! at a time (`money`, `itemctrl`, `iteminfo`) and the two-choice menus
//! (`shopmain`, `shopbuy`, `yesno`...) sit on its lower 40 px (16,256).
//!
//! Engine-authored (as in `owned_items`): the text placement in a row (the
//! name after the icon box, a right-aligned value at the bar's end), the
//! page marks (the owned `numctrl` arrows), a title strip over a list, a
//! Close mark at the right end of the help line (the engine's windows are
//! mouse targets; retail closes with the cancel key), and side-by-side places in the shared slot where the
//! engine shows two of its windows at once (each noted where it is used).
//! Every placement is in the owned 512x448 design units, so it follows the
//! retail UI scale with the rest of the field.

use super::*;
use crate::field::FieldArt;
use crate::layout::{Look, Transform};

pub(super) const WHITE: [f32; 4] = [1., 1., 1., 1.];
pub(super) const GREY: [f32; 4] = [0.6, 0.6, 0.6, 1.];
/// The engine's notices and values that are not item names (authored).
pub(super) const GOLD: [f32; 4] = [1.0, 0.95, 0.6, 1.];
/// Rows a list record shows.
pub(super) const LIST_ROWS: usize = 10;
/// Row text: the name's start inside a row; a value ends this far inside
/// the window's right edge (170 in the 182-wide `inventor`, 244 in the
/// 256-wide `shop`).
const ROW_NAME_X: i32 = 20;
const VALUE_INSET: i32 = 12;

/// One row of a retail list.
#[derive(Clone, Debug)]
pub(super) struct RetailRow {
    /// The engine item whose owned icon and name the row shows.
    pub item: Option<u32>,
    pub label: String,
    /// A right-aligned value (a count or a price).
    pub value: Option<String>,
    pub tint: [f32; 4],
    pub hit: Hit,
}

impl GameHud {
    /// A retail window is drawn for `m`'s modal (it covers the left
    /// column of the field).
    pub(super) fn retail_modal(&self, m: &Model) -> bool {
        !self.engine_windows && self.retail_any(m)
    }

    fn retail_any(&self, m: &Model) -> bool {
        self.retail_shop_ready(m)
            || self.retail_auction_ready(m)
            || self.retail_storage_ready(m)
            || self.retail_equipment_help_ready(m)
            || self.retail_journal_ready(m)
            || self.retail_quest_log_ready(m)
            || self.retail_prompt_ready(m)
            || self.retail_config_ready(m)
            || self.retail_pause_ready(m)
            || self.retail_service_ready(m)
            || self.retail_travel_ready(m)
            || self.retail_skills_ready(m)
            || self.retail_career_ready(m)
            || self.retail_party_ready(m)
            || self.retail_abilities_ready(m)
            || self.retail_settings_ready(m)
            || self.retail_inventory_ready(m)
    }

    /// Draws `m`'s retail window (after the field).
    pub(super) fn retail_window_for(&mut self, m: &Model, screen: (u32, u32)) {
        if self.retail_shop_ready(m) {
            self.retail_shop(m, screen);
        } else if self.retail_auction_ready(m) {
            self.retail_auction(m, screen);
        } else if self.retail_storage_ready(m) {
            self.retail_storage(m, screen);
        } else if self.retail_equipment_help_ready(m) {
            self.retail_equipment_help(m, screen);
        } else if self.retail_journal_ready(m) {
            self.retail_journal(m, screen);
        } else if self.retail_quest_log_ready(m) {
            self.retail_quest_log(m, screen);
        } else if self.retail_prompt_ready(m) {
            self.retail_prompt(m, screen);
        } else if self.retail_config_ready(m) {
            self.retail_config(m, screen);
        } else if self.retail_pause_ready(m) {
            self.retail_pause(m, screen);
        } else if self.retail_service_ready(m) {
            self.retail_service(m, screen);
        } else if self.retail_travel_ready(m) {
            self.retail_travel(m, screen);
        } else if self.retail_skills_ready(m) {
            self.retail_skills(m, screen);
        } else if self.retail_career_ready(m) {
            self.retail_career(m, screen);
        } else if self.retail_party_ready(m) {
            self.retail_party(m, screen);
        } else if self.retail_abilities_ready(m) {
            self.retail_abilities(m, screen);
        } else if self.retail_settings_ready(m) {
            self.retail_settings(m, screen);
        } else if self.retail_inventory_ready(m) {
            self.retail_inventory(m, screen);
        }
    }

    /// Whether the field art has every named record.
    pub(super) fn has_records(&self, names: &[&str]) -> bool {
        self.field_art
            .as_ref()
            .is_some_and(|a| names.iter().all(|n| a.menu(n).is_some()))
    }

    /// `name` at its record place plus `offset` (design units): the theme,
    /// the record's sprites with `look`, its bounds. Returns its transform.
    pub(super) fn retail_window(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        offset: (i32, i32),
        look: impl Fn(usize) -> Look,
    ) -> Option<Transform> {
        let menu = art.menu(name)?;
        let mut t = art.place(name, screen);
        t.ox += offset.0 as f32 * t.sx;
        t.oy += offset.1 as f32 * t.sy;
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, look);
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        Some(t)
    }

    /// A two- or three-choice record (`shopmain`, `shopbuy`, `yesno`,
    /// `iuse`...) with its cursor on `focus` (1-based) and `hits` on its
    /// choices in order; `disabled` choices are dimmed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn retail_choices(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        offset: (i32, i32),
        focus: usize,
        disabled: &[usize],
        hits: &[Hit],
        frame: usize,
    ) {
        let Some(menu) = art.menu(name) else {
            return;
        };
        let Some(t) = self.retail_window(art, name, screen, offset, |i| Look {
            focused: i == focus,
            dim: disabled.contains(&i),
            nudge: if i == focus { (-1, -1) } else { (0, 0) },
            ..Look::default()
        }) else {
            return;
        };
        if focus > 0 {
            art.layout
                .paint_cursor(&mut self.canvas, menu, t, focus, frame);
        }
        for (k, hit) in hits.iter().enumerate() {
            if k + 1 < menu.elements.len() && !disabled.contains(&(k + 1)) {
                let r = self.rect_px(t, menu.rect(k + 1));
                self.hits.push((r, *hit));
            }
        }
    }

    /// A choice record's frame, rows and cursor with the engine's `labels`
    /// in the owned font in place of the record's label sprites (where the
    /// client has no window with these choices; authored).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn retail_labelled_choices(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        offset: (i32, i32),
        focus: usize,
        labels: &[(&str, Hit)],
        frame: usize,
    ) {
        let Some(menu) = art.menu(name) else {
            return;
        };
        let Some(t) = self.retail_window(art, name, screen, offset, |i| Look {
            hidden: i > 0,
            ..Look::default()
        }) else {
            return;
        };
        if focus > 0 {
            art.layout
                .paint_cursor(&mut self.canvas, menu, t, focus, frame);
        }
        for (k, (label, hit)) in labels.iter().enumerate() {
            if k + 1 >= menu.elements.len() {
                break;
            }
            let (x, y, w, h) = menu.rect(k + 1);
            let tint = if k + 1 == focus { GOLD } else { WHITE };
            self.owned_text(art, t, label, (x + 4, y + 1), tint, w - 6);
            let r = self.rect_px(t, (x, y, w, h));
            self.hits.push((r, *hit));
        }
    }

    /// The rows of any list record (`evitem`, `quset`...): one label per
    /// row element from `top`, the row sprites of used rows only, the hand
    /// on `selected`, each row's hit. Returns the window's transform.
    pub(super) fn retail_rows(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        rows: &[RetailRow],
        selected: Option<usize>,
    ) -> Option<Transform> {
        let menu = art.menu(name)?;
        let n = menu.elements.len().saturating_sub(1);
        if n == 0 {
            return None;
        }
        let top = selected.map_or(0, |s| s / n * n);
        let visible = rows.len().saturating_sub(top).min(n);
        let t = self.retail_window(art, name, screen, (0, 0), |i| Look {
            hidden: i > visible,
            ..Look::default()
        })?;
        if let Some(f) = selected
            .and_then(|s| s.checked_sub(top))
            .filter(|f| *f < visible)
        {
            art.layout.paint_cursor(&mut self.canvas, menu, t, f + 1, 0);
        }
        for (k, row) in rows.iter().skip(top).take(visible).enumerate() {
            let (rx, ry, rw, rh) = menu.rect(k + 1);
            let label = art.fit_ellipsis(&row.label, rw - 12);
            let ty = ry + (rh - 16) / 2;
            self.owned_text(art, t, &label, (rx + 6, ty), row.tint, rw - 12);
            let r = self.rect_px(t, (rx, ry, rw, rh));
            self.hits.push((r, row.hit));
        }
        // The marks beside the row bars (the window's corner holds Close).
        let (fx, fy, fw, _) = menu.rect(1);
        let (_, ly, _, lh) = menu.rect(n);
        self.retail_page_marks(
            art,
            t,
            (fx, fy, fw + 24, ly + lh - fy + 2),
            (top > 0, top + n < rows.len()),
        );
        Some(t)
    }

    /// A spinner record (`itemctrl`, `moneyctr`): `value` right-aligned in
    /// its box and `down`/`up` on its arrows (as the item window's); `all`,
    /// when given, on the left arrow beside the record's "All" label.
    pub(super) fn retail_spinner(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        offset: (i32, i32),
        value: &str,
        (down, up, all): (Option<Hit>, Option<Hit>, Option<Hit>),
    ) {
        let Some(menu) = art.menu(name) else {
            return;
        };
        let Some(t) = self.retail_window(art, name, screen, offset, |_| Look::default()) else {
            return;
        };
        let (bx, by, bw, _) = menu.rect(1);
        let w = art.text_width(value);
        self.owned_text(art, t, value, (bx + bw - 3 - w, by + 1), WHITE, w);
        // The arrows: left/right then down/up (the record's order).
        for (el, hit) in [(2, all.or(down)), (3, up), (4, down), (5, up)] {
            if let Some(hit) = hit.filter(|_| el < menu.elements.len()) {
                let r = self.rect_px(t, menu.rect(el));
                self.hits.push((r, hit));
            }
        }
    }

    /// A list record (`shop`, `bank`, `inventor`): up to ten rows from
    /// `top`, the cursor on `selected`, page marks, and an optional title
    /// strip over the window.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn retail_list(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        rows: &[RetailRow],
        selected: Option<usize>,
        frame: usize,
        title: Option<&str>,
    ) {
        let Some(menu) = art.menu(name) else {
            return;
        };
        let top = selected.map_or(0, |s| s / LIST_ROWS * LIST_ROWS);
        let visible = rows.len().saturating_sub(top).min(LIST_ROWS);
        let Some(t) = self.retail_window(art, name, screen, (0, 0), |i| Look {
            hidden: i > visible,
            ..Look::default()
        }) else {
            return;
        };
        let (x, y, w, _) = menu.rect(0);
        if let Some(text) = title {
            // The title strip over the window, left of `helpwind` (which
            // starts at x 130); authored, as the item list's bag counter.
            self.owned_text(art, t, text, (x + 4, y - 15), WHITE, 108);
        }
        let value_right = w - VALUE_INSET;
        if let Some(f) = selected
            .and_then(|s| s.checked_sub(top))
            .filter(|f| *f < visible)
        {
            art.layout
                .paint_cursor(&mut self.canvas, menu, t, f + 1, frame);
        }
        for (k, row) in rows.iter().skip(top).take(visible).enumerate() {
            let (rx, ry, _, _) = menu.rect(k + 1);
            if let Some(icon) = row.item.and_then(|id| self.list_icon(id)) {
                let (px, py) = t.point(rx as f32, ry as f32);
                self.icon(&icon, (px, py), row.tint == GREY);
            }
            let value_w = row.value.as_ref().map_or(0, |v| art.text_width(v) + 4);
            let label = self.item_name(row.item, &row.label);
            let tags = self.rare_ex(art, t, row.item, (x + value_right - value_w, ry + 1));
            let label = art.fit_ellipsis(&label, value_right - ROW_NAME_X - value_w - tags);
            self.owned_text(art, t, &label, (rx + ROW_NAME_X, ry + 1), row.tint, 160);
            if let Some(v) = &row.value {
                let vw = art.text_width(v);
                self.owned_text(art, t, v, (x + value_right - vw, ry + 1), row.tint, vw);
            }
            let hit = self.rect_px(t, (rx - 1, ry - 1, x + w - rx - 4, 18));
            self.hits.push((hit, row.hit));
        }
        self.retail_page_marks(
            art,
            t,
            menu.rect(0),
            (top > 0, top + LIST_ROWS < rows.len()),
        );
    }

    /// Page marks: the owned spinner arrows at a window's right edge, up
    /// at its top, down at its bottom (authored placement).
    pub(super) fn retail_page_marks(
        &mut self,
        art: &FieldArt,
        t: Transform,
        (x, y, w, h): (i32, i32, i32, i32),
        (up, down): (bool, bool),
    ) {
        if !art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4)
        {
            return;
        }
        if up {
            art.layout
                .paint_turned_sprite(&mut self.canvas, t, "numctrl", 4, (x + w - 18, y + 3));
        }
        if down {
            art.layout.paint_turned_sprite(
                &mut self.canvas,
                t,
                "numctrl",
                3,
                (x + w - 18, y + h - 13),
            );
        }
    }

    /// `helpwind` with one line of `text` (wrapped into pages), the
    /// engine's `extra` notice after it in gold, and a Close mark with
    /// `close` at its right end (authored).
    pub(super) fn retail_help(
        &mut self,
        art: &FieldArt,
        screen: (u32, u32),
        text: &str,
        extra: Option<&str>,
        close: Option<Hit>,
    ) {
        let mut chars: Vec<(char, [f32; 4])> = text.chars().map(|c| (c, WHITE)).collect();
        if let Some(e) = extra.filter(|e| !e.is_empty()) {
            if !chars.is_empty() {
                chars.extend("   ".chars().map(|c| (c, WHITE)));
            }
            chars.extend(e.chars().map(|c| (c, GOLD)));
        }
        if chars.is_empty() && close.is_none() {
            return;
        }
        let Some(menu) = art.menu("helpwind") else {
            return;
        };
        let Some(t) = self.retail_window(art, "helpwind", screen, (0, 0), |_| Look::default())
        else {
            return;
        };
        let (x, y, w, h) = menu.rect(0);
        let close_w = close.map_or(0, |_| art.text_width("Close") + 10);
        if !chars.is_empty() {
            super::field::paint_help_line(
                &mut self.canvas,
                art,
                t,
                &chars,
                (x + 6, y + 9),
                w - 12 - close_w,
                0,
            );
            self.visible.push(chars.iter().map(|(c, _)| *c).collect());
        }
        if let Some(hit) = close {
            let cw = art.text_width("Close");
            self.owned_text(art, t, "Close", (x + w - 6 - cw, y + 9), GOLD, cw);
            let r = self.rect_px(t, (x + w - close_w, y, close_w, h));
            self.hits.push((r, hit));
        }
    }

    /// `money`: the player's gil under the record's own "Current Gil" label,
    /// right-aligned (authored placement).
    pub(super) fn retail_money(
        &mut self,
        art: &FieldArt,
        screen: (u32, u32),
        offset: (i32, i32),
        gil: u32,
    ) {
        let Some(menu) = art.menu("money") else {
            return;
        };
        let Some(t) = self.retail_window(art, "money", screen, offset, |_| Look::default()) else {
            return;
        };
        let (x, y, w, _) = menu.rect(0);
        let s = gil.to_string();
        let sw = art.text_width(&s);
        self.owned_text(art, t, &s, (x + w - 8 - sw, y + 28), WHITE, sw);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::layout::{Element, Menu};
    use std::sync::Arc;

    pub(crate) fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }
    fn el(x: i16, y: i16, w: i16, h: i16) -> Element {
        Element {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav: [0, 1, 1, 1, 1, 1, 1, 1, 0, 2, 2, 0],
            refs: vec![],
        }
    }

    /// The field test art plus the retail window records the Classic
    /// windows use, at their owned places and sizes (no sprites).
    pub(crate) fn hud_with_window_records(skip: &[&str]) -> Option<GameHud> {
        let mut a = super::super::field::tests::art();
        let mut add = |name: &str, corner: u8, root: Element, children: Vec<Element>| {
            if skip.contains(&name) {
                return;
            }
            a.corners.insert(name.into(), corner);
            a.layout.menus.push(Menu {
                name: name.into(),
                space: (512, 448),
                elements: std::iter::once(root).chain(children).collect(),
            });
        };
        let two = || vec![el(21, 5, 88, 16), el(21, 21, 88, 16)];
        add(
            "shop",
            0,
            el(16, 48, 256, 190),
            (0..10).map(|k| el(0, 5 + 18 * k, 132, 16)).collect(),
        );
        add("money", 0, el(16, 240, 112, 56), vec![]);
        add(
            "itemctrl",
            0,
            el(16, 240, 112, 56),
            vec![
                el(34, 22, 24, 16),
                el(20, 22, 10, 12),
                el(137, 22, 10, 12),
                el(60, 41, 12, 10),
                el(60, 6, 12, 10),
            ],
        );
        add("shopmain", 0, el(16, 256, 112, 40), two());
        add("shopbuy", 2, el(16, 256, 112, 40), two());
        add("shopsell", 2, el(16, 256, 112, 40), two());
        add("helpwind", 0, el(130, 16, 252, 30), vec![]);
        add(
            "bank",
            0,
            el(16, 48, 182, 190),
            (0..10).map(|k| el(4, 6 + 18 * k, 132, 16)).collect(),
        );
        add("mogpost", 2, el(16, 256, 112, 40), two());
        add(
            "evitem",
            0,
            el(16, 48, 366, 248),
            (0..8).map(|k| el(40, 13 + 29 * k, 256, 18)).collect(),
        );
        add(
            "auclist",
            0,
            el(16, 48, 366, 190),
            (0..10).map(|k| el(4, 6 + 18 * k, 356, 16)).collect(),
        );
        add(
            "auc1",
            1,
            el(384, 48, 112, 58),
            (0..3).map(|k| el(16, 6 + 16 * k, 88, 16)).collect(),
        );
        add("aucyn", 1, el(384, 48, 112, 42), two());
        add("statuswi", 0, el(16, 16, 112, 190), vec![]);
        add("btlskill", 0, el(130, 48, 252, 248), vec![]);
        add(
            "statcom",
            1,
            el(384, 48, 112, 106),
            (0..6).map(|k| el(16, 6 + 16 * k, 88, 16)).collect(),
        );
        add(
            "statcom2",
            1,
            el(384, 48, 112, 186),
            (0..11).map(|k| el(16, 6 + 16 * k, 88, 16)).collect(),
        );
        add(
            "comyn",
            2,
            el(130, 208, 252, 88),
            vec![el(58, 66, 88, 16), el(154, 66, 88, 16)],
        );
        add("iteminfo", 0, el(16, 240, 366, 56), vec![]);
        add("item12in", 0, el(16, 96, 366, 200), vec![]);
        add(
            "quset",
            0,
            el(16, 48, 366, 248),
            (0..15).map(|k| el(0, 4 + 16 * k, 356, 16)).collect(),
        );
        let mut hud = GameHud::new(font()?).ok()?;
        hud.set_field_art(Some(Arc::new(a)));
        Some(hud)
    }

    pub(crate) fn shop(choices: usize, confirm: Option<bool>, category: bool) -> Model {
        let choices: Vec<ShopChoice> = (0..choices as u32)
            .map(|i| ShopChoice {
                id: 100 + i,
                label: format!("Ware {i}"),
                unit: 10 * (i + 1),
                owned: 0,
            })
            .collect();
        Model {
            gil: Some(500),
            modal: Some(Modal::Shop {
                actor: 1,
                title: "Field Supplies".into(),
                sell: false,
                selected: choices.get(1).map(|c| c.id),
                choices,
                details: "A ware.".into(),
                quantity: 2,
                gil: 500,
                total: 40,
                blocker: None,
                confirmation: confirm.map(|yes| ShopConfirmation {
                    label: "Ware 1".into(),
                    count: 2,
                    total: 40,
                    yes,
                    all: false,
                    blocker: None,
                }),
                category: category.then(|| "All (12)".into()),
            }),
            name: "Tester".into(),
            job: "Warrior".into(),
            hp: (50, 100),
            mp: (10, 20),
            tp: 0,
            exp: None,
            status: String::new(),
            message: None,
            target: Some(Target {
                name: "Keeper".into(),
                distance: "4.4'".into(),
                detail: String::new(),
                hp: None,
                hostile: false,
                notorious: false,
                note: String::new(),
            }),
            objective: String::new(),
            objective_detail: String::new(),
            chat: vec![],
        }
    }

    fn hits(hud: &GameHud) -> Vec<Hit> {
        hud.hits.iter().map(|(_, h)| *h).collect()
    }

    /// Browsing: ten rows on the `shop` record (the chosen row buys), the
    /// quantity arrows, Buy/Sell, Close; no confirm until asked.
    #[test]
    fn the_retail_shop_browses_on_its_records() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        for screen in [(1280, 720), (1920, 1080)] {
            hud.update(shop(12, None, false), screen, 1.).unwrap();
            let h = hits(&hud);
            let rows = h.iter().filter(|h| matches!(h, Hit::ShopChoose(_))).count();
            assert_eq!(rows, 9, "ten rows, the chosen one buys");
            assert!(h.contains(&Hit::ShopTrade));
            for want in [
                Hit::ShopQuantity(false),
                Hit::ShopQuantity(true),
                Hit::ShopTab(false),
                Hit::ShopTab(true),
                Hit::ShopClose,
            ] {
                assert!(h.contains(&want), "{want:?}");
            }
            assert!(!h.contains(&Hit::ShopConfirm));
            // The shopkeeper's target window is not drawn under the list.
            assert!(!hud.visible.iter().any(|l| l.contains("Keeper")));
            assert!(hud.visible.iter().any(|l| l.contains("Field Supplies")));
            assert!(hud.visible.iter().any(|l| l.contains("500")));
            // The list is the record's: its bounds start at its place.
            let shop = hud.field_art.as_ref().unwrap().place("shop", screen);
            assert!(hud
                .bounds
                .iter()
                .any(|b| b.x == shop.ox as u32 + 16 && b.w == 256));
        }
    }

    /// Confirming: the record's two choices hold Confirm and Cancel, and
    /// nothing else in the shop answers.
    #[test]
    fn the_retail_shop_confirms_on_its_records() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        hud.update(shop(3, Some(true), false), (1280, 720), 1.)
            .unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::ShopConfirm) && h.contains(&Hit::ShopCancel));
        for gone in [Hit::ShopTrade, Hit::ShopTab(true), Hit::ShopClose] {
            assert!(!h.contains(&gone), "{gone:?}");
        }
        assert!(hud.visible.iter().any(|l| l.contains("for 40 gil?")));
    }

    /// The Auction House (drawn on its own records) and a menu set without
    /// a shop record do not use the shop's records.
    #[test]
    fn without_its_records_the_shop_keeps_the_engine_window() {
        for (skip, category) in [(&["shopmain"][..], false), (&[][..], true)] {
            let Some(mut hud) = hud_with_window_records(skip) else {
                return;
            };
            let m = shop(3, None, category);
            assert!(!hud.retail_shop_ready(&m));
            hud.update(m, (1280, 720), 1.).unwrap();
            assert!(hits(&hud).contains(&Hit::ShopClose));
        }
    }

    /// The Auction House on its records: the listing, the category arrows,
    /// Bid and Sell (Sales Status refused), Close; a bid's Yes/No; without
    /// `auc1` the engine window.
    #[test]
    fn the_auction_house_uses_its_records() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = shop(3, None, true);
        assert!(hud.retail_auction_ready(&m) && !hud.retail_shop_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [
            Hit::ShopChoose(100),
            Hit::ShopTrade,
            Hit::ShopCategory(false),
            Hit::ShopCategory(true),
            Hit::ShopTab(false),
            Hit::ShopTab(true),
            Hit::ShopQuantity(true),
            Hit::ShopClose,
        ] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        let a = hud.field_art.clone().unwrap();
        let list = hud.rect_px(
            a.place("auclist", (1280, 720)),
            a.menu("auclist").unwrap().rect(0),
        );
        assert!(hud.bounds.contains(&list));
        hud.update(shop(3, Some(true), true), (1280, 720), 1.)
            .unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::ShopConfirm) && h.contains(&Hit::ShopCancel));
        assert!(!h.contains(&Hit::ShopCategory(true)));
        assert!(hud.visible.iter().any(|l| l.starts_with("Bid on")));
        let Some(hud) = hud_with_window_records(&["auc1"]) else {
            return;
        };
        assert!(!hud.retail_auction_ready(&shop(3, None, true)));
    }

    pub(crate) fn storage(deposit: bool, items: usize, blocker: Option<&str>) -> Model {
        let choices: Vec<ItemChoice> = (0..items as u32)
            .map(|i| ItemChoice {
                id: 200 + i,
                label: format!("Thing {i}"),
                count: 3,
                equipped: false,
            })
            .collect();
        Model {
            modal: Some(Modal::Storage {
                title: "Home Storage".into(),
                deposit,
                selected: choices.first().map(|c| c.id),
                choices,
                quantity: 1,
                owned: 3,
                bag_used: 4,
                bag_capacity: 30,
                stored_used: 7,
                stored_capacity: 50,
                others: false,
                blocker: blocker.map(str::to_string),
            }),
            ..shop(0, None, false)
        }
    }

    /// Storage on `bank`: the chosen row moves it, the others choose;
    /// Deposit/Withdraw on `mogpost`, the count's arrows and All, Close.
    #[test]
    fn the_retail_storage_uses_its_records() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        for (screen, deposit) in [((1280, 720), true), ((1920, 1080), false)] {
            let m = storage(deposit, 12, None);
            assert!(hud.retail_storage_ready(&m));
            hud.update(m, screen, 1.).unwrap();
            let h = hits(&hud);
            let rows = h
                .iter()
                .filter(|h| matches!(h, Hit::StorageChoose(_)))
                .count();
            assert_eq!(rows, 9, "ten rows, the chosen one moves");
            for want in [
                Hit::StorageTransfer,
                Hit::StorageTab(true),
                Hit::StorageTab(false),
                Hit::StorageQuantity(true),
                Hit::StorageAll,
                Hit::StorageClose,
            ] {
                assert!(h.contains(&want), "{want:?}");
            }
            assert!(!h.contains(&Hit::StorageQuantity(false)), "at one");
            let count = if deposit { "Bag 4/30" } else { "Stored 7/50" };
            assert!(hud.visible.iter().any(|l| l.contains(count)));
            assert!(hud.visible.iter().any(|l| l.contains("Home Storage")));
            let bank = hud.field_art.as_ref().unwrap().place("bank", screen);
            assert!(hud
                .bounds
                .iter()
                .any(|b| b.x == bank.ox as u32 + 16 && b.w == 182));
        }
    }

    /// A blocked move keeps the row a choice and shows the notice; without
    /// its records storage keeps the engine window.
    #[test]
    fn retail_storage_blocks_and_falls_back() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        hud.update(storage(true, 2, Some("Unequip it first.")), (1280, 720), 1.)
            .unwrap();
        assert!(!hits(&hud).contains(&Hit::StorageTransfer));
        assert!(hud.visible.iter().any(|l| l.contains("Unequip it first.")));
        let Some(mut hud) = hud_with_window_records(&["mogpost"]) else {
            return;
        };
        let m = storage(true, 2, None);
        assert!(!hud.retail_storage_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        assert!(hits(&hud).contains(&Hit::StorageTransfer));
    }

    /// Equipment help pages on the item-info records: the first page turns
    /// forward only, the last back only, Close on the help line.
    #[test]
    fn retail_equipment_help_pages_on_item_info() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = Model {
            modal: Some(Modal::EquipmentHelp {
                title: "Bronze Sword".into(),
                details: (0..14).map(|i| format!("Line {i}")).collect(),
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_equipment_help_ready(&m));
        hud.update(m.clone(), (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::DialoguePage(true)) && !h.contains(&Hit::DialoguePage(false)));
        assert!(h.contains(&Hit::EquipmentHelpClose));
        assert!(hud.visible.iter().any(|l| l.contains("Page 1/2")));
        assert!(hud.visible.iter().any(|l| l.contains("Line 10")));
        assert!(!hud.visible.iter().any(|l| l.contains("Line 11")));
        hud.page(true);
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::DialoguePage(false)) && !h.contains(&Hit::DialoguePage(true)));
        assert!(hud.visible.iter().any(|l| l.contains("Line 13")));
    }

    fn journal(page: usize, body: String) -> Model {
        Model {
            modal: Some(Modal::Journal {
                kind: Default::default(),
                page,
                pages: 3,
                title: "Mission 2-1".into(),
                body,
            }),
            ..shop(0, None, false)
        }
    }

    /// The journal on `quset`: title and body on its rows, entries turned
    /// on the help line, a long body paged inside the window.
    #[test]
    fn retail_journal_uses_the_quest_page() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let body = (0..20)
            .map(|i| format!("Step {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let m = journal(1, body);
        assert!(hud.retail_journal_ready(&m));
        hud.update(m.clone(), (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for want in [
            Hit::JournalPage(false),
            Hit::JournalPage(true),
            Hit::JournalClose,
            Hit::DialoguePage(true),
        ] {
            assert!(h.contains(&want), "{want:?}");
        }
        assert!(!h.contains(&Hit::DialoguePage(false)));
        assert!(hud.visible.iter().any(|l| l.contains("Mission 2-1")));
        assert!(hud.visible.iter().any(|l| l.contains("2/3")));
        assert!(hud.visible.iter().any(|l| l.contains("Step 13")));
        assert!(!hud.visible.iter().any(|l| l.contains("Step 14")));
        hud.page(true);
        hud.update(m, (1280, 720), 1.).unwrap();
        assert!(hud.visible.iter().any(|l| l.contains("Step 19")));
        assert!(hits(&hud).contains(&Hit::DialoguePage(false)));
        // The first entry has no Previous; a short body no page marks.
        hud.update(journal(0, "Short.".into()), (1280, 720), 1.)
            .unwrap();
        let h = hits(&hud);
        assert!(!h.contains(&Hit::JournalPage(false)));
        assert!(!h.iter().any(|h| matches!(h, Hit::DialoguePage(_))));
        assert_eq!(hud.page, 0, "a new entry starts at its top");
    }

    /// An engine window (Passage without `evitem`) drawn with the retail
    /// parts keeps every target and line of the engine-drawn one; its parts
    /// are released.
    #[test]
    fn engine_windows_keep_their_targets_in_retail_parts() {
        let Some(mut parts) = hud_with_window_records(&["evitem"]) else {
            return;
        };
        let Some(mut plain) = GameHud::new(font().unwrap()).ok() else {
            return;
        };
        let m = Model {
            modal: Some(Modal::Passage {
                title: "Passage".into(),
                status: vec!["Choose a crossing.".into()],
                choices: (0..4)
                    .map(|id| ServiceChoice {
                        item: None,
                        id,
                        label: format!("Row {id} \u{2014} toggle"),
                        blocker: (id == 3).then(|| "Unavailable".into()),
                    })
                    .collect(),
                close: "Leave".into(),
            }),
            ..shop(0, None, false)
        };
        parts.update(m.clone(), (1280, 720), 1.).unwrap();
        plain.update(m, (1280, 720), 1.).unwrap();
        let mut a = hits(&parts);
        let mut b = hits(&plain);
        a.sort_by_key(|h| format!("{h:?}"));
        b.sort_by_key(|h| format!("{h:?}"));
        assert_eq!(a, b);
        assert!(!a.is_empty());
        assert!(parts.visible.iter().any(|l| l.contains("Row 2 - toggle")));
        assert!(parts.parts.is_none());
    }

    fn talk(body: &str, blocked_trade: bool) -> Model {
        let offer = |blocker: Option<&str>| EquipmentReward {
            item: 5,
            label: "Thing".into(),
            blocker: blocker.map(str::to_string),
        };
        Model {
            modal: Some(Modal::Dialogue {
                actor: 3,
                speaker: "Guard".into(),
                body: body.into(),
                reward: Some(offer(None)),
                supplies: Some(offer(None)),
                trade: Some(offer(blocked_trade.then_some("Bring it"))),
                battlefield: None,
                trial: None,
                transport: None,
            }),
            ..shop(0, None, false)
        }
    }

    /// NPC talk on the event window: the text pages, then continues; the
    /// offers answer (a claim on the last page only, a blocked one never);
    /// Close on the help line.
    #[test]
    fn retail_talk_pages_continues_and_offers() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let long = vec!["word"; 400].join(" ");
        let m = talk(&long, true);
        assert!(hud.retail_dialogue_ready(&m));
        hud.update(m.clone(), (1280, 720), 1.).unwrap();
        assert!(hud.pages > 1, "a long text pages");
        let h = hits(&hud);
        assert!(h.contains(&Hit::DialoguePage(true)));
        assert!(!h.contains(&Hit::DialogueContinue));
        assert!(h.contains(&Hit::OpenSupplies(5)), "supplies on any page");
        assert!(
            !h.contains(&Hit::ClaimAreaEquipment(5)),
            "claim on the last"
        );
        assert!(!h.contains(&Hit::DialogueTrade), "blocked");
        assert!(h.contains(&Hit::DialogueClose));
        for _ in 1..hud.pages {
            hud.page(true);
            hud.update(m.clone(), (1280, 720), 1.).unwrap();
        }
        let h = hits(&hud);
        assert!(h.contains(&Hit::DialogueContinue));
        assert!(h.contains(&Hit::ClaimAreaEquipment(5)));
        assert!(h.contains(&Hit::DialoguePage(false)));
        hud.update(talk("Halt!", false), (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert_eq!(hud.pages, 1);
        assert!(h.contains(&Hit::DialogueContinue) && h.contains(&Hit::DialogueTrade));
        assert!(hud.visible.iter().any(|l| l.contains("Guard : Halt!")));
    }

    /// Return to title and the Holla retreat on `comyn`: a refused Yes
    /// answers nothing and its notice shows; a ready one confirms.
    #[test]
    fn retail_prompts_use_comyn() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let title = |blocker: Option<&str>| Model {
            modal: Some(Modal::ReturnTitle {
                blocker: blocker.map(str::to_string),
                busy: false,
                message: None,
            }),
            ..shop(0, None, false)
        };
        let m = title(Some("Finish first."));
        assert!(hud.retail_prompt_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(!h.contains(&Hit::ReturnTitleConfirm));
        assert!(h.contains(&Hit::ReturnTitleCancel));
        assert!(hud.visible.iter().any(|l| l.contains("Finish first.")));
        hud.update(title(None), (1280, 720), 1.).unwrap();
        assert!(hits(&hud).contains(&Hit::ReturnTitleConfirm));
        let holla = Model {
            modal: Some(Modal::HollaRetreat {
                offer: HollaRetreatChoice {
                    epoch: 1,
                    blocker: None,
                },
                busy: false,
                yes: true,
            }),
            ..shop(0, None, false)
        };
        hud.update(holla, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::HollaRetreatConfirm) && h.contains(&Hit::HollaRetreatCancel));
        assert!(hud
            .visible
            .iter()
            .any(|l| l.contains("Withdraw from Holla?")));
    }

    /// Config on `evitem`: a row per choice (a blocked one answers
    /// nothing), Close in the window, the status on the help line.
    #[test]
    fn retail_config_uses_the_choice_window() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = Model {
            modal: Some(Modal::Config {
                selected: 1,
                status: "Audio 50%".into(),
                rows: (0..4)
                    .map(|id| ServiceChoice {
                        item: None,
                        id,
                        label: format!("Row {id}"),
                        blocker: (id == 3).then(|| "Unavailable".into()),
                    })
                    .collect(),
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_config_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for id in 0..3 {
            assert!(h.contains(&Hit::ConfigChoice(id)), "{id}");
        }
        assert!(!h.contains(&Hit::ConfigChoice(3)));
        assert!(h.contains(&Hit::ConfigClose));
        assert!(hud.visible.iter().any(|l| l.contains("Audio 50%")));
        let window = hud.field_art.as_ref().unwrap().place("evitem", (1280, 720));
        assert!(hud
            .bounds
            .iter()
            .any(|b| b.x == window.ox as u32 + 16 && b.w == 366));
    }

    fn pause(confirm_exit: bool, online: bool) -> Model {
        Model {
            modal: Some(Modal::Pause {
                selected: 0,
                confirm_exit,
                busy: false,
                online,
                message: None,
                error_detail: None,
                retreat: None,
            }),
            ..shop(0, None, false)
        }
    }

    /// The game menu on `evitem` (offline, only Resume, Exit and Settings
    /// answer),
    /// its exit question on `comyn`.
    #[test]
    fn retail_pause_menu_and_exit_question() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = pause(false, false);
        assert!(hud.retail_pause_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for (i, ready) in [true, false, false, true, false, true, false]
            .into_iter()
            .enumerate()
        {
            assert_eq!(h.contains(&Hit::PauseChoice(i as u8)), ready, "{i}");
        }
        assert!(hud.visible.iter().any(|l| l.contains("Settings")));
        assert!(hud.visible.iter().any(|l| l.contains("Return to Title")));
        let m = pause(true, true);
        assert!(hud.retail_prompt_ready(&m) && !hud.retail_pause_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::PauseConfirmExit) && h.contains(&Hit::PauseCancelExit));
        assert!(hud
            .visible
            .iter()
            .any(|l| l.contains("Exit without saving?")));
    }

    /// Warp lists and passages on `evitem`: each row's action, a blocked
    /// row without a target, the passage's own close label.
    #[test]
    fn retail_warp_and_passage_use_the_choice_window() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let choices: Vec<ServiceChoice> = (0..3)
            .map(|id| ServiceChoice {
                item: None,
                id,
                label: format!("Place {id}"),
                blocker: (id == 1).then(|| "Closed".into()),
            })
            .collect();
        let m = Model {
            modal: Some(Modal::Passage {
                title: "Ferry".into(),
                status: vec!["The ferry leaves soon.".into()],
                choices: choices.clone(),
                close: "Leave".into(),
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_service_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::PassageAction(0)) && h.contains(&Hit::PassageAction(2)));
        assert!(!h.contains(&Hit::PassageAction(1)));
        assert!(h.contains(&Hit::PassageClose));
        assert!(hud.visible.iter().any(|l| l == "Leave"));
        assert!(hud.visible.iter().any(|l| l.contains("Place 1 - Closed")));
        let m = Model {
            modal: Some(Modal::Warp {
                title: "Home Points".into(),
                lines: vec![],
                rows: (0..12)
                    .map(|id| ServiceChoice {
                        item: None,
                        id,
                        label: format!("Place {id}"),
                        blocker: None,
                    })
                    .collect(),
                selected: 9,
            }),
            ..shop(0, None, false)
        };
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        // The second page of eight rows.
        assert!(h.contains(&Hit::PassageAction(9)) && !h.contains(&Hit::PassageAction(0)));
        assert!(hud.visible.iter().any(|l| l.contains("10 of 12")));
    }

    /// Travel in a journey on `evitem`: other rows choose, the chosen one
    /// travels; under way the rows answer nothing and Back is Cancel.
    #[test]
    fn retail_travel_uses_the_choice_window() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let travel = |progress: Option<&str>, journey| Model {
            modal: Some(Modal::Travel {
                destinations: vec!["A".into(), "B".into(), "C".into()],
                current: 0,
                selected: 1,
                journey,
                progress: progress.map(String::from),
                cancellable: true,
                error: None,
            }),
            ..shop(0, None, false)
        };
        assert!(!hud.retail_travel_ready(&travel(None, false)));
        hud.update(travel(None, true), (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        assert!(h.contains(&Hit::TravelChoose(0)) && h.contains(&Hit::TravelChoose(2)));
        assert!(h.contains(&Hit::TravelOpen) && !h.contains(&Hit::TravelChoose(1)));
        assert!(h.contains(&Hit::TravelClose));
        assert!(hud.visible.iter().any(|l| l == "A - Current"));
        hud.update(travel(Some("Travelling"), true), (1280, 720), 1.)
            .unwrap();
        let h = hits(&hud);
        assert!(!h.contains(&Hit::TravelOpen) && !h.contains(&Hit::TravelChoose(0)));
        assert!(h.contains(&Hit::TravelClose));
        assert!(hud.visible.iter().any(|l| l == "Cancel"));
    }

    /// An engine window in retail parts (Party without the board's
    /// records): a one-row line too wide
    /// for the larger owned glyphs narrows instead of clipping.
    #[test]
    fn retail_parts_fit_long_single_rows() {
        let Some(mut hud) = hud_with_window_records(&["btlskill"]) else {
            return;
        };
        let m = Model {
            modal: Some(Modal::Party {
                selected: 0,
                rows: vec![PartyRow {
                    id: 0,
                    label: "Adventurer".into(),
                    status: "WAR 12".into(),
                    hp: 1,
                    hp_max: 2,
                    mp: 1,
                    mp_max: 2,
                }],
                order: 1,
                order_enabled: true,
                toggle_label: "Release".into(),
                toggle_blocker: None,
                recruit_blocker: None,
                medicine: None,
                cleanse: None,
                equipment: None,
            }),
            ..shop(0, None, false)
        };
        hud.update(m, (1280, 720), 1.).unwrap();
        assert!(hud.clipped_texts().is_empty(), "{:?}", hud.clipped_texts());
        assert!(hud.visible.iter().any(|l| l.ends_with("R Recruit")));
    }

    /// The engine layouts choice: no retail window and no retail parts;
    /// switching back repaints the retail one.
    #[test]
    fn engine_windows_choice_keeps_the_engine_layouts() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = pause(false, true);
        assert!(hud.retail_modal(&m));
        hud.set_engine_windows(true);
        assert!(!hud.retail_modal(&m));
        hud.update(m.clone(), (1280, 720), 1.).unwrap();
        // The engine's own window, not the client's choice window.
        let window = hud.field_art.as_ref().unwrap().place("evitem", (1280, 720));
        let on_evitem = |hud: &GameHud| {
            hud.bounds
                .iter()
                .any(|b| b.x == window.ox as u32 + 16 && b.w == 366)
        };
        assert!(!on_evitem(&hud));
        assert!(hud.visible.iter().any(|l| l == "Game Menu"));
        assert!(hud.parts.is_none());
        hud.set_engine_windows(false);
        assert!(hud.update(m, (1280, 720), 1.).is_some(), "repainted");
        assert!(hits(&hud).contains(&Hit::PauseChoice(0)));
        assert!(on_evitem(&hud));
    }

    fn skills(page: u8) -> Model {
        Model {
            modal: Some(Modal::Skills {
                page,
                fire_blocker: None,
                attributes: vec!["STR 9".into()],
                combat: "ATK 1 | DEF 2".into(),
                first: 0,
                rows: vec!["Sword 1 / 5".into()],
                summary: "Summary".into(),
            }),
            ..shop(0, None, false)
        }
    }

    /// Job Traits: every trait's effect is wrapped whole, never cut with an
    /// ellipsis, in both windows, and the rest are a page on.
    #[test]
    fn job_traits_wrap_and_page() {
        let effect = "Your physical damage may rise ten percent higher over the defense.";
        let mut m = skills(4);
        let Some(Modal::Skills { rows, first, .. }) = &mut m.modal else {
            unreachable!()
        };
        *rows = (0..40)
            .map(|i| format!("Trait {i}\tRDM 50\n{effect}"))
            .collect();
        *first = 3;
        for missing in [&[][..], &["btlskill"][..]] {
            let Some(mut hud) = hud_with_window_records(missing) else {
                return;
            };
            hud.update(m.clone(), (1280, 720), 1.).unwrap();
            let h = hits(&hud);
            assert!(h.iter().any(|h| matches!(h, Hit::TraitsFrom(n) if *n > 3)));
            assert!(h.iter().any(|h| matches!(h, Hit::TraitsFrom(n) if *n < 3)));
            let shown = hud.visible.join(" ");
            assert!(shown.contains("Trait 3") && !shown.contains("Trait 2 "));
            assert!(!shown.contains('\u{2026}'), "{shown}");
            for word in effect.split_whitespace() {
                assert!(shown.contains(word), "{word}: {shown}");
            }
        }
    }

    /// Skills on the board: the content window, the commands (a refused
    /// one without a target), Close; the six-row command window.
    #[test]
    fn retail_skills_use_the_board() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = skills(0);
        assert!(hud.retail_skills_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [Hit::WeaponSkillsOpen, Hit::SkillsPage(1), Hit::SkillsClose] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        assert!(hud.visible.iter().any(|l| l == "Combat Skills"));
        assert!(hud.visible.iter().any(|l| l == "Sword"));
        let art = hud.field_art.clone().unwrap();
        for name in ["statuswi", "btlskill", "statcom"] {
            let window = art.place(name, (1280, 720));
            let (x, _, w, _) = art.menu(name).unwrap().rect(0);
            let at = (window.ox + x as f32 * window.sx) as u32;
            assert!(
                hud.bounds.iter().any(|b| b.x == at && b.w == w as u32),
                "{name}"
            );
        }
        // Without the board's records: the engine window.
        let Some(mut hud) = hud_with_window_records(&["btlskill"]) else {
            return;
        };
        assert!(!hud.retail_skills_ready(&skills(0)));
        hud.update(skills(0), (1280, 720), 1.).unwrap();
        assert!(hits(&hud).contains(&Hit::SkillsPage(1)));
    }

    /// Career, Party and the ability pages on the board keep the engine
    /// window's targets (refused commands without one).
    #[test]
    fn retail_character_pages_keep_their_targets() {
        use crate::game::{AbilityChoice, MagicTargetChoice, SpellChoice};
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let career = Model {
            modal: Some(Modal::Career {
                targets: vec![MagicTargetChoice {
                    id: 0,
                    label: "Self".into(),
                }],
                selected_target: 0,
                selected: 2,
                spells: (1..=3)
                    .map(|id| SpellChoice {
                        cancel_blocker: None,
                        cast_blocker: (id == 2).then(|| "No MP".into()),
                        id,
                        label: format!("Spell {id}"),
                        learned: true,
                        scrolls: 0,
                        blocker: Some("Learned".into()),
                        details: vec!["MP 8".into()],
                    })
                    .collect(),
                progress: vec!["Level 1".into()],
                jobs: None,
                title: None,
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_career_ready(&career));
        hud.update(career, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [
            Hit::ChooseSpell(1),
            Hit::ChooseSpell(3),
            Hit::MagicTarget(true),
            Hit::CareerSkills,
            Hit::CareerClose,
        ] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        assert!(!h.contains(&Hit::CastSpell(2)) && !h.contains(&Hit::LearnSpell(2)));
        assert!(hud.visible.iter().any(|l| l.contains("No MP")));
        let party = Model {
            modal: Some(Modal::Party {
                selected: 0,
                rows: vec![PartyRow {
                    id: 0,
                    label: "A".into(),
                    status: "WAR 1".into(),
                    hp: 1,
                    hp_max: 2,
                    mp: 1,
                    mp_max: 2,
                }],
                order: 2,
                order_enabled: true,
                toggle_label: "Release".into(),
                toggle_blocker: None,
                recruit_blocker: Some("Full".into()),
                medicine: None,
                cleanse: None,
                equipment: None,
            }),
            ..shop(0, None, false)
        };
        hud.update(party, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [
            Hit::PartyChoose(0),
            Hit::PartyOrder(1),
            Hit::PartyOrder(4),
            Hit::PartyToggle,
            Hit::PartyClose,
        ] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        assert!(!h.contains(&Hit::PartyRecruit) && !h.contains(&Hit::PartyEquipment));
        let abilities = Model {
            modal: Some(Modal::Abilities {
                selected: 8,
                rows: (1..=9)
                    .map(|id| AbilityChoice {
                        id,
                        label: format!("Ability {id}"),
                        details: vec![],
                        blocker: None,
                        cancel_blocker: Some("Not active".into()),
                    })
                    .collect(),
            }),
            ..shop(0, None, false)
        };
        hud.update(abilities, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        // The engine's second page of six.
        assert!(h.contains(&Hit::ChooseAbility(7)) && !h.contains(&Hit::ChooseAbility(1)));
        assert!(h.contains(&Hit::UseAbility(8)) && h.contains(&Hit::AbilitiesPage(false)));
        assert!(!h.contains(&Hit::AbilitiesPage(true)) && !h.contains(&Hit::CancelAbility(8)));
        assert!(h.contains(&Hit::AbilitiesClose));
    }

    /// Settings in play on the board: the pages, the rows (a disabled one
    /// without a target), the chosen row's adjustments, Close.
    #[test]
    fn retail_settings_use_the_board() {
        use crate::game::SettingsRow;
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = Model {
            modal: Some(Modal::Settings {
                tabs: vec!["Graphics".into(), "Audio".into()],
                page: 0,
                selected: 1,
                rows: (0..3)
                    .map(|id| SettingsRow {
                        id,
                        label: format!("Row {id}"),
                        value: "On".into(),
                        enabled: id != 2,
                        adjustable: true,
                    })
                    .collect(),
                more_above: false,
                more_below: true,
                note: "Note".into(),
                status: String::new(),
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_settings_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [
            Hit::SettingsTab(0),
            Hit::SettingsTab(1),
            Hit::SettingsRow(0),
            Hit::SettingsRow(1),
            Hit::SettingsAdjust(1, false),
            Hit::SettingsAdjust(1, true),
            Hit::SettingsClose,
        ] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        assert!(!h.contains(&Hit::SettingsRow(2)));
        assert!(hud.visible.iter().any(|l| l == "Settings - Graphics"));
    }

    /// The weapons inventory on the board: each weapon, Equip refused
    /// without a target, Items, Close.
    #[test]
    fn retail_inventory_uses_the_board() {
        use crate::game::WeaponChoice;
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        let m = Model {
            modal: Some(Modal::Inventory {
                storage_available: false,
                choices: vec![
                    WeaponChoice {
                        id: None,
                        label: "Unarmed".into(),
                        equipped: true,
                    },
                    WeaponChoice {
                        id: Some(7),
                        label: "Sword".into(),
                        equipped: false,
                    },
                ],
                selected: Some(7),
                selected_name: "Sword".into(),
                status: "Too low".into(),
                details: vec![],
                contents: vec!["Potion".into()],
                equip_enabled: false,
                collect_enabled: true,
                pending: 2,
                pending_details: None,
            }),
            ..shop(0, None, false)
        };
        assert!(hud.retail_inventory_ready(&m));
        hud.update(m, (1280, 720), 1.).unwrap();
        let h = hits(&hud);
        for hit in [
            Hit::ChooseWeapon(None),
            Hit::ChooseWeapon(Some(7)),
            Hit::Collect,
            Hit::InventoryItems,
            Hit::InventoryClose,
        ] {
            assert!(h.contains(&hit), "{hit:?}");
        }
        assert!(!h.contains(&Hit::Equip(Some(7))) && !h.contains(&Hit::InventoryStorage));
        assert!(hud.visible.iter().any(|l| l == "Collect (2)"));
    }
}
