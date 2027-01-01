//! re732: the item and equipment windows drawn from the owned records
//! (`crate::field::ItemView`), over the owned field HUD.
//!
//! From the owned records (HUD study §4.6, the menu set's own 0x30
//! records): `inventor` (16,48) 182x190, ten 132x16 rows at (3, 6 + 18k)
//! whose sprite is the 16 px icon box, cursor `anc_item` (hand plus the
//! 174 px row bar); `equip` (130,48), the 4x4 slot grid with the owned
//! slot pictures and Attack/Defense labels, cursor `anc_equi`; the help
//! panel `iteminfo` (3 lines, 366x56) growing by 16 px per line through
//! `item4inf`..`item12in`; `iuse` (Use/Drop), `itmsortw` (Sort: Auto,
//! Manual), `itemctrl` (the count spinner) and `yesno`, each with its own
//! frame, labels, cursor and nav; `helpwind` shows the focused window's
//! owned help string. Owned item names, descriptions and 32 px icons come
//! from `crate::items::ItemArt`.
//!
//! Engine-authored: the list's text placement (icon in the row's box, name
//! after it, count right-aligned at the bar's end), the 16 px list icons
//! (2x2 averages of the owned 32 px icons), equipped rows tinted, the bag
//! name and used/capacity counter over the list, the scroll marks (the
//! owned `numctrl` arrows), the help panel's lines (`crate::items`), every
//! help panel kept at `iteminfo`'s corner (the 4+-line records carry the
//! bottom corner and would jump on tall windows), and the equipment
//! candidate list as an `inventor` placed right of `equip`.
use super::field::paint_help_line;
use super::*;
use crate::field::{FieldArt, ItemScreen, ItemStage, ItemView, ITEM_ROWS};
use crate::items::{self, ItemArt};
use crate::layout::{Image, Look};
use std::sync::Arc;

const WHITE: [f32; 4] = [1., 1., 1., 1.];
const GREY: [f32; 4] = [0.6, 0.6, 0.6, 1.];
/// Equipped rows (authored).
const EQUIPPED: [f32; 4] = [1.0, 0.86, 0.55, 1.];
/// Rare/Ex tags and the engine's notices (authored).
const TAG: [f32; 4] = [1.0, 0.95, 0.6, 1.];
/// The equipment candidate list's offset right of its own record position
/// (16 + 300 = 316, past `equip`'s right edge at 312).
pub(super) const CHOICE_OFFSET: i32 = 300;
/// Text column of the help panel (after the 32 px icon).
const INFO_TEXT_X: i32 = 44;
/// Help panel text width.
pub(super) const INFO_TEXT_W: i32 = 366 - INFO_TEXT_X - 8;
/// Row text: name start and the count's right edge inside a row.
const ROW_NAME_X: i32 = 20;
const ROW_COUNT_RIGHT: i32 = 170;

impl GameHud {
    /// re732: the owned item records (`FFXI_UI_ITEMS`); without them the
    /// owned item windows use the engine's labels and no icons.
    pub fn set_item_art(&mut self, art: Option<Arc<ItemArt>>) {
        self.item_art = art;
        self.half_icons.clear();
        self.key = None;
    }
    pub fn item_art(&self) -> Option<Arc<ItemArt>> {
        self.item_art.clone()
    }
    /// The owned item windows are drawn this frame.
    pub(super) fn owned_items_ready(&self) -> bool {
        self.field.items.is_some()
            && self
                .field_art
                .as_ref()
                .is_some_and(|a| a.menu("inventor").is_some() && a.menu("equip").is_some())
    }

    pub(super) fn owned_items(&mut self, screen: (u32, u32)) {
        let (Some(art), Some(view)) = (self.field_art.clone(), self.field.items.clone()) else {
            return;
        };
        match view.screen {
            ItemScreen::Items => {
                self.item_list(&art, &view, screen, 0, view.stage == ItemStage::Browse);
                if !matches!(view.stage, ItemStage::Quantity { .. }) {
                    self.item_info(&art, &view, screen);
                }
            }
            ItemScreen::Equipment => {
                self.equip_grid(&art, &view, screen);
                self.combat_box(&art, &view, screen);
                if view.stage == ItemStage::Choose {
                    self.item_list(&art, &view, screen, CHOICE_OFFSET, true);
                }
                self.item_info(&art, &view, screen);
            }
        }
        match &view.stage {
            ItemStage::Command { focus, disabled } => {
                let hits = [Hit::ItemCommand(1), Hit::ItemCommand(2)];
                self.small_menu(&art, "iuse", *focus, disabled, &hits, view.frame, screen);
            }
            ItemStage::Sort { focus } => {
                let hits = [Hit::ItemSort(1), Hit::ItemSort(2)];
                self.small_menu(&art, "itmsortw", *focus, &[2], &hits, view.frame, screen);
            }
            ItemStage::Quantity { count, .. } => self.quantity(&art, *count, screen),
            ItemStage::Confirm { yes, .. } => {
                let hits = [Hit::ItemConfirmDiscard, Hit::ItemCancelDiscard];
                let focus = if *yes { 1 } else { 2 };
                self.small_menu(&art, "yesno", focus, &[], &hits, view.frame, screen);
            }
            ItemStage::Browse | ItemStage::Choose => {}
        }
    }
    /// The help line over the item windows (re844: it keeps its place
    /// when the windows are moved).
    pub(super) fn owned_items_help(&mut self, screen: (u32, u32)) {
        let (Some(art), Some(view)) = (self.field_art.clone(), self.field.items.clone()) else {
            return;
        };
        self.item_help(&art, &view, screen);
    }

    /// Paint an owned icon with its top-left at pixel `at`, 1:1.
    pub(super) fn icon(&mut self, img: &Image, at: (f32, f32), dim: bool) {
        let (ox, oy) = (at.0.round() as i64, at.1.round() as i64);
        for y in 0..img.height as i64 {
            for x in 0..img.width as i64 {
                let (px, py) = (ox + x, oy + y);
                if px < 0
                    || py < 0
                    || px >= i64::from(self.canvas.width)
                    || py >= i64::from(self.canvas.height)
                {
                    continue;
                }
                let i = ((y * i64::from(img.width) + x) * 4) as usize;
                let mut over: [u8; 4] = img.rgba[i..i + 4].try_into().unwrap();
                if dim {
                    for c in &mut over[..3] {
                        *c = (u16::from(*c) * 3 / 5) as u8;
                    }
                }
                let at = ((py as usize) * self.canvas.width as usize + px as usize) * 4;
                let under = self.canvas.pixels[at..at + 4].try_into().unwrap();
                self.canvas.pixels[at..at + 4]
                    .copy_from_slice(&crate::skin::over_pixel(under, over));
            }
        }
    }

    pub(super) fn list_icon(&mut self, item: u32) -> Option<Image> {
        let art = self.item_art.clone()?;
        let entry = art.get(item)?;
        Some(
            self.half_icons
                .entry(item)
                .or_insert_with(|| items::half_icon(&entry.icon))
                .clone(),
        )
    }

    /// The Rare and Ex badges of `item` in a list row, ending at `right` on
    /// the text line `y`; how wide they are. ENGINE: a row is narrow, so Rare
    /// is the letter R in the original icon's colour.
    pub(super) fn rare_ex(
        &mut self,
        art: &FieldArt,
        t: crate::layout::Transform,
        item: Option<u32>,
        (right, y): (i32, i32),
    ) -> i32 {
        use crate::modern::{draw, panels};
        let Some((rare, ex)) = item.and_then(|id| {
            let art = self.item_art.as_ref()?;
            art.get(id).map(|e| (e.rare, e.ex))
        }) else {
            return 0;
        };
        let mut left = right;
        for (on, tag, (top, bottom)) in [
            (ex, "Ex", panels::EX_BADGE),
            (rare, "R", panels::RARE_BADGE),
        ] {
            if !on {
                continue;
            }
            let w = art.text_width(tag) + 6;
            left -= w;
            let (px, py) = t.point(left as f32, y as f32);
            let r = draw::R::new(px, py, w as f32 * t.sx, 13. * t.sy);
            draw::fill_round(&mut self.canvas, r, 4. * t.sy, top, bottom);
            art.paint_text(&mut self.canvas, t, tag, (left + 3, y), WHITE, w);
            left -= 2;
        }
        right - left
    }

    pub(super) fn item_name(&self, item: Option<u32>, label: &str) -> String {
        match (item, &self.item_art) {
            (Some(id), Some(art)) => art.name(id, label).to_string(),
            _ => label.to_string(),
        }
    }

    /// `inventor` at its record position plus `dx`: the rows, the cursor,
    /// the bag counter and the scroll marks.
    fn item_list(
        &mut self,
        art: &FieldArt,
        view: &ItemView,
        screen: (u32, u32),
        dx: i32,
        active: bool,
    ) {
        let Some(menu) = art.menu("inventor") else {
            return;
        };
        let mut t = art.place("inventor", screen);
        t.ox += dx as f32;
        let top = view.top.min(view.rows.len());
        let visible = (view.rows.len() - top).min(ITEM_ROWS);
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
            hidden: i > visible,
            ..Look::default()
        });
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        let (x, y) = menu.anchor(0);
        // The bag and its used/capacity counter over the item list, left of
        // `helpwind` (which starts at x 130); authored placement. The
        // equipment candidate list has none (it sits under `helpwind`).
        let title = if view.screen == ItemScreen::Items {
            format!("{} {}/{}", view.bag, view.used, view.capacity)
        } else {
            view.bag.clone()
        };
        if view.screen == ItemScreen::Items {
            self.owned_text(art, t, &title, (x + 4, y - 15), WHITE, 108);
            let hit = self.rect_px(t, (x, y - 16, 112, 16));
            self.hits.push((hit, Hit::ItemSort(0)));
        }
        let focus = view.selected.checked_sub(top).filter(|f| *f < visible);
        if let Some(f) = focus {
            art.layout.paint_cursor(
                &mut self.canvas,
                menu,
                t,
                f + 1,
                if active { view.frame } else { 0 },
            );
        }
        for k in 0..visible {
            let row = &view.rows[top + k];
            let (rx, ry, _, _) = menu.rect(k + 1);
            if let Some(icon) = row.item.and_then(|id| self.list_icon(id)) {
                let (px, py) = t.point(rx as f32, ry as f32);
                self.icon(&icon, (px, py), row.dim);
            }
            let tint = if row.dim {
                GREY
            } else if row.equipped {
                EQUIPPED
            } else {
                WHITE
            };
            let mut name = self.item_name(row.item, &row.label);
            if row.item.is_none() && row.label.is_empty() {
                name = "(Remove)".into();
            }
            let count = (row.count > 1).then(|| row.count.to_string());
            let count_w = count.as_ref().map_or(0, |c| art.text_width(c) + 4);
            let tags = self.rare_ex(art, t, row.item, (rx + ROW_COUNT_RIGHT - count_w, ry + 1));
            let name = art.fit_ellipsis(&name, ROW_COUNT_RIGHT - ROW_NAME_X - count_w - tags);
            self.owned_text(art, t, &name, (rx + ROW_NAME_X, ry + 1), tint, 160);
            if let Some(c) = count {
                let w = art.text_width(&c);
                self.owned_text(art, t, &c, (rx + ROW_COUNT_RIGHT - w, ry + 1), tint, w);
            }
            let hit = self.rect_px(t, (rx - 1, ry - 1, 174, 18));
            self.hits.push((hit, row.choose));
        }
        if view.rows.is_empty() && view.screen == ItemScreen::Items {
            self.owned_text(art, t, "No items.", (x + 8, y + 8), GREY, 160);
        }
        // Scroll marks: the owned spinner arrows (authored placement).
        if art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4)
        {
            if top > 0 {
                art.layout
                    .paint_turned_sprite(&mut self.canvas, t, "numctrl", 4, (x + 164, y + 3));
            }
            if top + ITEM_ROWS < view.rows.len() {
                art.layout.paint_turned_sprite(
                    &mut self.canvas,
                    t,
                    "numctrl",
                    3,
                    (x + 164, y + 177),
                );
            }
        }
        self.visible.push(format!(
            "{} | row {}/{}",
            title,
            view.selected
                .saturating_add(usize::from(!view.rows.is_empty())),
            view.rows.len()
        ));
    }

    /// The help panel: the record by line count, the owned icon, the name
    /// with Rare/Ex, then the help lines.
    fn item_info(&mut self, art: &FieldArt, view: &ItemView, screen: (u32, u32)) {
        if let Some(info) = &view.info {
            self.info_record_panel(art, info, screen);
        }
    }

    /// The help panel of `item` alone (an event menu's selected row), when
    /// its owned record is held.
    pub(super) fn item_panel(&mut self, art: &FieldArt, item: u32, screen: (u32, u32)) {
        if self
            .item_art
            .as_ref()
            .is_some_and(|a| a.get(item).is_some())
        {
            let info = crate::field::ItemInfo {
                item: Some(item),
                label: String::new(),
                lines: Vec::new(),
                note: None,
            };
            self.info_record_panel(art, &info, screen);
        }
    }

    fn info_record_panel(
        &mut self,
        art: &FieldArt,
        info: &crate::field::ItemInfo,
        screen: (u32, u32),
    ) {
        let entry = info
            .item
            .and_then(|id| self.item_art.as_ref().and_then(|a| a.get(id).cloned()));
        let (name, rare, ex, lines) = match &entry {
            Some(e) => (e.name.clone(), e.rare, e.ex, info.help(Some(e))),
            None => (info.label.clone(), false, false, info.help(None)),
        };
        let wrapped = items::wrap_lines(&lines, INFO_TEXT_W, |c| art.text_width(&c.to_string()));
        let n = (1 + wrapped.len()).min(items::INFO_LINES);
        let record = items::info_record(n);
        let Some(menu) = art.menu(record).or_else(|| art.menu("iteminfo")) else {
            return;
        };
        // Every help panel keeps `iteminfo`'s corner (authored, see above).
        let t = art.place("iteminfo", screen);
        self.theme_under(t, menu.rect(0));
        art.layout
            .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
        let (x, y, w, h) = menu.rect(0);
        let bounds = self.rect_px(t, (x, y, w, h));
        self.bounds.push(bounds);
        if let Some(e) = &entry {
            let (px, py) = t.point((x + 6) as f32, (y + 12) as f32);
            let icon = e.icon.clone();
            self.icon(&icon, (px, py), false);
        }
        let tx = x + INFO_TEXT_X;
        let mut tags = Vec::new();
        if rare {
            tags.push("Rare");
        }
        if ex {
            tags.push("Ex");
        }
        let tags = tags.join(" ");
        let tag_w = if tags.is_empty() {
            0
        } else {
            art.text_width(&tags) + 8
        };
        let name = art.fit_ellipsis(&name, INFO_TEXT_W - tag_w);
        self.owned_text(art, t, &name, (tx, y + 4), WHITE, INFO_TEXT_W);
        if !tags.is_empty() {
            let tw = art.text_width(&tags);
            self.owned_text(art, t, &tags, (x + w - 8 - tw, y + 4), TAG, tw);
        }
        for (k, line) in wrapped.iter().take(n - 1).enumerate() {
            self.owned_text(
                art,
                t,
                line,
                (tx, y + 20 + 16 * k as i32),
                WHITE,
                INFO_TEXT_W,
            );
        }
    }

    /// `equip`: the slot pictures, the equipped icons over them, the cursor
    /// and the defense value.
    fn equip_grid(&mut self, art: &FieldArt, view: &ItemView, screen: (u32, u32)) {
        let Some(menu) = art.menu("equip") else {
            return;
        };
        let t = art.place("equip", screen);
        self.theme_under(t, menu.rect(0));
        art.layout
            .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        for (i, (item, hit)) in view.slots.iter().enumerate().take(menu.elements.len() - 1) {
            let (sx, sy, sw, sh) = menu.rect(i + 1);
            if let Some(entry) =
                item.and_then(|id| self.item_art.as_ref().and_then(|a| a.get(id).cloned()))
            {
                let (px, py) = t.point(sx as f32, sy as f32);
                self.icon(&entry.icon, (px, py), false);
            }
            let r = self.rect_px(t, (sx, sy, sw, sh));
            self.hits.push((r, *hit));
        }
        let active = view.stage == ItemStage::Browse;
        art.layout.paint_cursor(
            &mut self.canvas,
            menu,
            t,
            view.slot,
            if active { view.frame } else { 0 },
        );
        let (x, y) = menu.anchor(0);
        for (value, right) in [(view.stats.0, 84), (view.stats.1, 176)] {
            if let Some(v) = value {
                let s = v.to_string();
                let w = art.text_width(&s);
                self.owned_text(art, t, &s, (x + right - w, y + 148), WHITE, w);
            }
        }
    }

    /// ENGINE: a box right of the equipment window (of the list while
    /// choosing) with the numbers the client's window has no place for:
    /// ranged attack, accuracy, evasion and the elemental resistances.
    fn combat_box(&mut self, art: &FieldArt, view: &ItemView, screen: (u32, u32)) {
        const W: i32 = 118;
        const STEP: i32 = 14;
        const INSET: i32 = 7;
        const UP: [f32; 4] = [0.6, 1., 0.6, 1.];
        const DOWN: [f32; 4] = [1., 0.55, 0.5, 1.];
        let tint = |change: i32| match change {
            0 => WHITE,
            1.. => UP,
            _ => DOWN,
        };
        let (Some(menu), false) = (art.menu("equip"), view.combat.is_empty()) else {
            return;
        };
        let mut t = art.place("equip", screen);
        let (x, y, w, _) = menu.rect(0);
        let mut left = x + w + 4;
        if view.stage == ItemStage::Choose {
            if let Some((x, _, w, _)) = art.menu("inventor").map(|m| m.rect(0)) {
                left = x + w + CHOICE_OFFSET + 4;
            }
        }
        // Kept on the screen, over the list if there is no other place.
        t.ox += left as f32 * t.sx;
        t.ox = t.ox.min(screen.0 as f32 - W as f32 * t.sx).max(0.);
        t.oy += y as f32 * t.sy;
        let rows = view.combat.len() + view.resists.len().div_ceil(2);
        let frame = (0, 0, W, 2 * INSET + rows as i32 * STEP);
        self.engine_box(t, frame);
        let mut at = INSET;
        for (label, value, change) in &view.combat {
            let value = value.to_string();
            let vw = art.text_width(&value);
            self.owned_text(art, t, label, (INSET, at), GREY, W);
            self.owned_text(art, t, &value, (W - INSET - vw, at), tint(*change), W);
            at += STEP;
        }
        for (i, (value, change)) in view.resists.iter().enumerate() {
            let cx = INSET + (i as i32 % 2) * (W / 2);
            let cy = at + (i as i32 / 2) * STEP;
            let glyph = crate::field::element_glyph(i);
            let name = if self.font.draws(glyph) {
                glyph.to_string()
            } else {
                crate::field::ELEMENTS[i].0.to_string()
            };
            self.owned_text(art, t, &name, (cx, cy), WHITE, W / 2);
            self.owned_text(
                art,
                t,
                &value.to_string(),
                (cx + 20, cy),
                tint(*change),
                W / 2,
            );
        }
    }

    /// A two-entry owned menu (`iuse`, `itmsortw`, `yesno`) with its cursor.
    #[allow(clippy::too_many_arguments)]
    fn small_menu(
        &mut self,
        art: &FieldArt,
        name: &str,
        focus: usize,
        disabled: &[usize],
        hits: &[Hit],
        frame: usize,
        screen: (u32, u32),
    ) {
        let Some(menu) = art.menu(name) else {
            return;
        };
        let t = art.place(name, screen);
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
            focused: i == focus,
            dim: disabled.contains(&i),
            nudge: if i == focus { (-1, -1) } else { (0, 0) },
            ..Look::default()
        });
        art.layout
            .paint_cursor(&mut self.canvas, menu, t, focus, frame);
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        for (k, hit) in hits.iter().enumerate() {
            if k + 1 < menu.elements.len() {
                let r = self.rect_px(t, menu.rect(k + 1));
                self.hits.push((r, *hit));
            }
        }
    }

    /// `itemctrl`: the spinner with the count in its box.
    fn quantity(&mut self, art: &FieldArt, count: u16, screen: (u32, u32)) {
        let Some(menu) = art.menu("itemctrl") else {
            return;
        };
        let t = art.place("itemctrl", screen);
        self.theme_under(t, menu.rect(0));
        art.layout
            .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        let (bx, by, bw, _) = menu.rect(1);
        let s = count.to_string();
        let w = art.text_width(&s);
        self.owned_text(art, t, &s, (bx + bw - 3 - w, by + 1), WHITE, w);
        for (el, hit) in [
            (2, Hit::ItemQuantity(false)),
            (3, Hit::ItemQuantity(true)),
            (4, Hit::ItemQuantity(false)),
            (5, Hit::ItemQuantity(true)),
        ] {
            if el < menu.elements.len() {
                let r = self.rect_px(t, menu.rect(el));
                self.hits.push((r, hit));
            }
        }
    }

    /// `helpwind`: the focused window's owned help string, then the
    /// engine's notice and hotkeys; re924: word-wrapped into pages like the
    /// field menus' line.
    fn item_help(&mut self, art: &FieldArt, view: &ItemView, screen: (u32, u32)) {
        let help = view.help.clone().unwrap_or_default();
        let mut chars: Vec<(char, [f32; 4])> = help.chars().map(|c| (c, WHITE)).collect();
        for (extra, tint) in [
            (view.notice.as_deref(), TAG),
            (Some(view.hotkeys.as_str()), TAG),
        ] {
            if let Some(e) = extra.filter(|e| !e.is_empty()) {
                if !chars.is_empty() {
                    chars.extend("   ".chars().map(|c| (c, WHITE)));
                }
                chars.extend(e.chars().map(|c| (c, tint)));
            }
        }
        if chars.is_empty() {
            return;
        }
        let Some(menu) = art.menu("helpwind") else {
            return;
        };
        let t = art.place("helpwind", screen);
        self.theme_under(t, menu.rect(0));
        art.layout
            .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
        let (x, y, w, _) = menu.rect(0);
        let inner = w - 12;
        paint_help_line(
            &mut self.canvas,
            art,
            t,
            &chars,
            (x + 6, y + 9),
            inner,
            view.focus_ticks,
        );
        self.visible.push(chars.iter().map(|(c, _)| *c).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{ItemInfo, ItemRow, ItemScreen, ItemStage, ItemView};

    fn view(rows: usize, selected: usize, top: usize) -> ItemView {
        ItemView {
            screen: ItemScreen::Items,
            bag: "Inventory".into(),
            used: rows,
            capacity: 30,
            rows: (0..rows)
                .map(|i| ItemRow {
                    item: Some(i as u32 + 1),
                    label: format!("Item {i}"),
                    count: if i == 0 { 12 } else { 1 },
                    equipped: i == 1,
                    dim: false,
                    choose: Hit::ChooseItem(i as u32 + 1),
                })
                .collect(),
            selected,
            top,
            stage: ItemStage::Browse,
            info: Some(ItemInfo {
                note: None,
                item: Some(1),
                label: "Item 0".into(),
                lines: vec!["An engine line.".into()],
            }),
            slots: Vec::new(),
            slot: 1,
            stats: (None, None),
            sheet: Vec::new(),
            combat: Vec::new(),
            resists: Vec::new(),
            help: Some("Pick a made-up thing.".into()),
            notice: None,
            hotkeys: String::new(),
            frame: 0,
            focus_ticks: 0,
        }
    }

    #[test]
    fn owned_item_list_shows_ten_rows_from_top_with_row_hits() {
        let Some(mut hud) = super::super::field::tests::hud_with_item_records() else {
            return;
        };
        let v = view(14, 11, 4);
        hud.set_field(crate::field::FieldState {
            items: Some(v),
            ..Default::default()
        });
        let m = super::super::field::tests::item_model();
        hud.update(m, (1280, 720), 1.);
        let rows: Vec<_> = hud
            .hit_regions()
            .into_iter()
            .filter_map(|(_, h)| match h {
                Hit::ChooseItem(id) => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(rows, (5..=14).collect::<Vec<u32>>(), "rows top..top+10");
        assert!(hud
            .hit_regions()
            .iter()
            .any(|(_, h)| *h == Hit::ItemSort(0)));
        assert!(hud
            .visible_lines()
            .iter()
            .any(|l| l.contains("Inventory 14/30 | row 12/14")));
        assert!(hud
            .visible_lines()
            .iter()
            .any(|l| l == "Pick a made-up thing."));
    }

    fn entry(description: &str) -> crate::items::ItemEntry {
        crate::items::ItemEntry {
            owned: 12448,
            kind: crate::items::ItemKind::Armor,
            name: "Bronze Cap".into(),
            description: description.into(),
            rare: true,
            ex: true,
            stack: 1,
            level: 1,
            slots: 0x10,
            races: 0x1fe,
            jobs: 0x7f_fffe,
            skill: 0,
            icon: Image {
                width: 32,
                height: 32,
                rgba: [255, 0, 0, 255].repeat(1024),
            },
        }
    }

    #[test]
    fn help_panel_takes_the_record_for_its_line_count_with_owned_name_and_tags() {
        let Some(mut hud) = super::super::field::tests::hud_with_item_records() else {
            return;
        };
        let m = super::super::field::tests::item_model();
        // Without owned records: the engine label and one engine line fit
        // `iteminfo` (56 px).
        hud.set_field(crate::field::FieldState {
            items: Some(view(3, 0, 0)),
            ..Default::default()
        });
        hud.update(m.clone(), (1280, 720), 1.);
        assert!(hud.visible_lines().iter().any(|l| l == "Item 0"));
        assert!(hud.visible_lines().iter().any(|l| l == "An engine line."));
        assert!(hud.covers((20., 290.)) && !hud.covers((20., 300.)));
        // Owned: name, "[Head] All Races", "DEF:2", "Lv.1 All Jobs" = 4 lines:
        // `item4inf` (72 px), kept at `iteminfo`'s corner.
        hud.set_item_art(Some(Arc::new(
            ItemArt::new(std::collections::HashMap::from([(1, entry("DEF:2"))])).unwrap(),
        )));
        hud.update(m, (1280, 720), 1.);
        let lines = hud.visible_lines();
        for want in [
            "Bronze Cap",
            "Rare Ex",
            "[Head] All Races",
            "DEF:2",
            "Lv.1 All Jobs",
        ] {
            assert!(lines.iter().any(|l| l == want), "{want}: {lines:?}");
        }
        assert!(hud.covers((20., 300.)) && !hud.covers((20., 315.)));
        // The owned name replaces the engine label in the list too.
        assert!(!lines.iter().any(|l| l == "Item 0"));
        // The owned icon is drawn at the panel's left (6, 12).
        let c = hud.canvas();
        let o = ((240 + 12 + 4) * c.width as usize + 16 + 6 + 4) * 4;
        assert_eq!(&c.pixels[o..o + 4], &[255, 0, 0, 255]);
    }

    /// An event menu whose rows name items (a conquest guard's stock): every
    /// row shows, however many, and the selected one's owned record opens.
    #[test]
    fn an_event_menu_shows_the_selected_items_record() {
        let Some(mut hud) = super::super::field::tests::hud_with_item_records() else {
            return;
        };
        hud.set_item_art(Some(Arc::new(
            ItemArt::new(std::collections::HashMap::from([(1, entry("DEF:2"))])).unwrap(),
        )));
        let mut m = super::super::field::tests::item_model();
        m.modal = None;
        let event = |selected| crate::field::EventWindow {
            lines: vec!["Which one?".into()],
            options: (0..10).map(|i| format!("Row {i}")).collect(),
            items: vec![Some(1), Some(2)],
            selected,
            ..Default::default()
        };
        let mut shown = |selected| {
            hud.set_field(crate::field::FieldState {
                event: Some(event(selected)),
                ..Default::default()
            });
            hud.update(m.clone(), (1280, 720), 1.);
            hud.visible_lines().to_vec()
        };
        let first = shown(0);
        for want in ["Which one?", "Bronze Cap", "DEF:2"] {
            assert!(first.iter().any(|l| l == want), "{want}: {first:?}");
        }
        for i in 0..10 {
            assert!(first.iter().any(|l| l.contains(&format!("Row {i}"))));
        }
        // Row 1's item has no record, row 2 names none: no panel.
        for row in [1, 2] {
            assert!(!shown(row).iter().any(|l| l == "Bronze Cap"));
        }
    }

    #[test]
    fn equipment_grid_hits_every_slot_and_hides_the_bag_title() {
        let Some(mut hud) = super::super::field::tests::hud_with_item_records() else {
            return;
        };
        let mut v = view(0, 0, 0);
        v.screen = ItemScreen::Equipment;
        v.bag = "Equipment".into();
        v.slots = (0..16u8).map(|i| (None, Hit::GearSlot(i))).collect();
        v.stats = (None, Some(12));
        v.info = None;
        hud.set_field(crate::field::FieldState {
            items: Some(v.clone()),
            ..Default::default()
        });
        hud.update(super::super::field::tests::item_model(), (1280, 720), 1.);
        let slots: Vec<_> = hud
            .hit_regions()
            .into_iter()
            .filter_map(|(_, h)| match h {
                Hit::GearSlot(i) => Some(i),
                _ => None,
            })
            .collect();
        assert_eq!(slots, (0..16).collect::<Vec<u8>>());
        assert!(hud.visible_lines().iter().any(|l| l == "12"));
        assert!(!hud
            .visible_lines()
            .iter()
            .any(|l| l.starts_with("Equipment ")));
        // The candidate list opens beside the grid with its rows.
        v.stage = ItemStage::Choose;
        v.rows = view(2, 0, 0).rows;
        hud.set_field(crate::field::FieldState {
            items: Some(v),
            ..Default::default()
        });
        hud.update(super::super::field::tests::item_model(), (1280, 720), 1.);
        let rows: Vec<_> = hud
            .hit_regions()
            .into_iter()
            .filter(|(_, h)| matches!(h, Hit::ChooseItem(_)))
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|(r, _)| r.x >= (16 + CHOICE_OFFSET) as u32));
    }
}
