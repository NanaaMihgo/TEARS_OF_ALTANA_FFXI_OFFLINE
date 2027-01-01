//! re826: the Modern versions of the everyday windows that re820 left to
//! Classic. Each paints the same modal (or item view, or event window) the
//! Classic window paints and registers the same [`Hit`]s under its rows and
//! buttons, so the pointer and the keys drive exactly the existing handlers.
//! No window here decides anything: every enabled/disabled state, label,
//! count and reason is the engine's own.
use super::draw::*;
use super::*;
use crate::field::{EventWindow, ItemStage, ItemView};
use crate::game::{ItemChoice, ShopChoice};

/// The `equip` elements' slot words (the record's order: column by column).
pub const EQUIP_WORDS: [&str; 16] = [
    "Main", "Head", "Body", "Back", "Sub", "Neck", "Hands", "Waist", "Range", "Ear", "Ring",
    "Legs", "Ammo", "Ear", "Ring", "Feet",
];

/// The numeric values an owned item description states ("DEF:12",
/// "HP+10", "STR-1", "DMG:5", "Delay:240"), in order, for the equipment
/// comparison. Presentation only: the engine's own values decide play.
pub fn stated_values(description: &str) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    // re841: an element icon counts as its element's name ("Fire+5").
    let chars: Vec<char> = crate::font::spell_gaiji(description)
        .chars()
        .filter(|c| !crate::font::is_colour_code(*c))
        .collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_alphabetic() || (i > 0 && chars[i - 1].is_ascii_alphanumeric()) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '.') {
            i += 1;
        }
        let name: String = chars[start..i].iter().collect();
        let name = name.trim_end_matches('.').to_string();
        if i >= chars.len() || !matches!(chars[i], ':' | '+' | '-') {
            continue;
        }
        let negative = chars[i] == '-';
        i += 1;
        let digits = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits || (i < chars.len() && chars[i] == '%') || name.len() > 8 {
            continue;
        }
        let value: i32 = chars[digits..i]
            .iter()
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        let value = if negative { -value } else { value };
        if let Some(v) = out.iter_mut().find(|(n, _)| *n == name) {
            v.1 += value;
        } else {
            out.push((name, value));
        }
    }
    out
}

/// The comparison rows: every value either item states, the current and
/// the candidate value (0 when absent).
pub fn compare(current: &str, candidate: &str) -> Vec<(String, i32, i32)> {
    let (a, b) = (stated_values(current), stated_values(candidate));
    let mut names: Vec<String> = a.iter().map(|v| v.0.clone()).collect();
    for (n, _) in &b {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let get = |list: &[(String, i32)], n: &str| list.iter().find(|v| v.0 == n).map_or(0, |v| v.1);
    names
        .into_iter()
        .map(|n| {
            let (x, y) = (get(&a, &n), get(&b, &n));
            (n, x, y)
        })
        .collect()
}

/// The colour of an improvement and of a loss in a comparison.
pub(super) const BETTER: [u8; 3] = [140, 226, 132];
pub(super) const WORSE: [u8; 3] = [236, 120, 110];

/// Whether the value `name` going from `before` to `after` makes the piece
/// better: more is, but for a weapon's delay, where less is (and where one of
/// the two has none there is nothing to compare).
pub fn improves(name: &str, before: i32, after: i32) -> Option<bool> {
    if name.eq_ignore_ascii_case("delay") {
        return (before > 0 && after > 0 && before != after).then_some(after < before);
    }
    (before != after).then_some(after > before)
}

/// A shop's or storage's rows: how high one is and how many show at once.
/// A choice's own item id: a row of the crafting satchel is marked above it.
const ITEM_ID: u32 = 0xffff;
const LIST_PITCH: f32 = 18.;
/// The badges of [`Painter::rare_ex`], top and bottom colour.
pub(crate) const RARE_BADGE: (Rgba, Rgba) = ([168, 176, 38, 245], [112, 118, 16, 245]);
pub(crate) const EX_BADGE: (Rgba, Rgba) = ([40, 150, 84, 245], [18, 98, 52, 245]);
const SHOP_ROWS: usize = 15;
const STORAGE_ROWS: usize = 16;

impl Painter<'_> {
    /// A centred window `w` x `h` units: horizontally centred, between the
    /// target bar and the hotbar where it fits. Returns (x, y, w).
    pub(super) fn place(&self, w: f32, h: f32) -> (f32, f32, f32) {
        let w = w.min(self.w - 24.);
        let x = (self.w - w) / 2.;
        let (top, bottom) = (62., self.h - 158.);
        let y = if h <= bottom - top {
            top + (bottom - top - h) / 2.
        } else {
            ((self.h - h) / 2.).max(8.)
        };
        (x, y, w)
    }

    /// A button: `hit` `None` draws it disabled (no pointer target);
    /// `focused` draws the selection bar behind it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn button(
        &mut self,
        label: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        hit: Option<Hit>,
        focused: bool,
    ) {
        self.button_face(label, (x, y, w, h), hit.is_some(), focused);
        if let Some(hit) = hit {
            self.hit(x, y, w, h, hit);
        }
    }

    /// A button answering with a [`Pick`] (field targets without a modal).
    pub(super) fn pick_button(
        &mut self,
        label: &str,
        (x, y, w, h): (f32, f32, f32, f32),
        pick: Pick,
    ) {
        self.button_face(label, (x, y, w, h), true, false);
        self.pick(x, y, w, h, pick);
    }

    fn button_face(
        &mut self,
        label: &str,
        (x, y, w, h): (f32, f32, f32, f32),
        enabled: bool,
        focused: bool,
    ) {
        let r = self.r(x, y, w, h);
        let s = self.s;
        // A focused button (the current tab or mode) shows as selected even
        // when choosing it again would do nothing.
        if focused {
            selection(self.canvas(), r, s);
        } else {
            fill_round(
                self.canvas(),
                r,
                4. * s,
                [48, 42, 33, 225],
                [22, 19, 15, 225],
            );
            let edge = if enabled {
                [196, 160, 92, 210]
            } else {
                [110, 96, 70, 140]
            };
            stroke_round(self.canvas(), r, 4. * s, s.max(1.), edge);
        }
        let rgb = if enabled || focused { TEXT } else { TEXT_DIM };
        let t = self.fit(label, 14., false, w - 10.);
        self.text_centre(&t, x + w / 2., y + h / 2. + 5., 14., rgb, false);
    }

    /// An owned item icon `side` units square at (x, y); false without one.
    pub(super) fn item_icon(&mut self, id: u32, x: f32, y: f32, side: f32, alpha: f32) -> bool {
        let Some(e) = self.art.items.and_then(|a| a.get(id)) else {
            return false;
        };
        let r = self.r(x, y, side, side);
        image(
            self.canvas(),
            &e.icon.rgba,
            (e.icon.width, e.icon.height),
            r,
            alpha,
        );
        true
    }

    /// The Rare and Ex badges of item `id`, ending at `right` on the text line
    /// `y`; how wide they are. ENGINE: drawn in the original icons' colours.
    pub(super) fn rare_ex(&mut self, id: u32, right: f32, y: f32) -> f32 {
        let Some((rare, ex)) = self
            .art
            .items
            .and_then(|a| a.get(id))
            .map(|e| (e.rare, e.ex))
        else {
            return 0.;
        };
        let s = self.s;
        let mut left = right;
        for (on, tag, (top, bottom)) in [(ex, "Ex", EX_BADGE), (rare, "Rare", RARE_BADGE)] {
            if !on {
                continue;
            }
            let w = self.width(tag, 9.5, false) + 8.;
            left -= w;
            let r = self.r(left, y - 11., w, 13.);
            fill_round(self.canvas(), r, 5. * s, top, bottom);
            self.text(tag, left + 4., y - 1.5, 9.5, [255, 255, 236], false);
            left -= 3.;
        }
        right - left
    }

    /// An owned status icon (the HUD cache's, as Classic draws them).
    pub(super) fn status_icon(&mut self, id: u16, x: f32, y: f32, side: f32, alpha: f32) {
        let Some(art) = self.art.field else {
            return;
        };
        let Some(img) = art.icons.get(&id).and_then(|i| art.layout.images.get(*i)) else {
            return;
        };
        let r = self.r(x, y, side, side);
        image(self.canvas(), &img.rgba, (img.width, img.height), r, alpha);
    }

    /// The owned item name, else the engine label.
    pub(super) fn item_name(&self, id: u32, label: &str) -> String {
        self.art
            .items
            .map_or(label, |a| a.name(id, label))
            .to_string()
    }

    /// Wrapped lines at `size` in `width`, at most `max`; returns the y after.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paragraph(
        &mut self,
        lines: &[String],
        x: f32,
        y: f32,
        width: f32,
        size: f32,
        rgb: [u8; 3],
        max: usize,
    ) -> f32 {
        let wrapped: Vec<String> = lines
            .iter()
            .flat_map(|l| self.wrap(l, size, width))
            .collect();
        let pitch = size * 1.35;
        for (i, l) in wrapped.iter().take(max).enumerate() {
            self.text(l, x, y + i as f32 * pitch, size, rgb, false);
        }
        y + wrapped.len().min(max) as f32 * pitch
    }

    /// The player's status icons with their timers, a row at the top left
    /// that wraps ([`Painter::buffs_grid`]; owned icons; the
    /// last-16-seconds blink is the engine's).
    pub(super) fn statuses(&mut self, field: &FieldState) {
        if field.statuses.is_empty() {
            return;
        }
        let side = 22.;
        let (x0, y0, per, shown) = self.buffs_grid(field.statuses.len());
        for (i, st) in field.statuses.iter().take(shown).enumerate() {
            let (row, col) = (i / per, i % per);
            let x = x0 + col as f32 * super::windows::BUFF_PITCH;
            let y = y0 + row as f32 * super::windows::BUFF_ROW_PITCH;
            let held = self.art.field.is_some_and(|a| a.icons.contains_key(&st.id));
            if held || st.mark.is_empty() {
                self.status_icon(st.id, x, y, side, if st.faded { 0.35 } else { 1. });
            } else {
                // A HUD baked before this icon: its letters on a tile.
                let r = self.r(x, y, side, side);
                let s = self.s;
                panel(self.canvas(), r, s);
                self.text_centre(&st.mark, x + side / 2., y + 15., 11., TEXT, false);
            }
            if let Some(t) = st.seconds.and_then(crate::field::duration_label) {
                self.text_centre(&t, x + side / 2., y + side + 11., 11., TEXT, false);
            }
        }
    }

    /// re826: the event (cutscene) message box: the page's lines and its
    /// choices, the selected one highlighted. Keys answer it (events lock
    /// the pointer, as in Classic).
    pub(super) fn event_box(&mut self, event: &EventWindow) {
        let w = (self.w - 80.).min(760.);
        let lines: Vec<String> = event
            .lines
            .iter()
            .flat_map(|l| self.wrap(l, 16., w - 44.))
            .collect();
        // The selected row's item: its owned description under the rows. The
        // pane keeps its height while any row names an item, so the box does
        // not jump as the selection moves.
        const HELP_LINES: usize = 6;
        const HELP_PITCH: f32 = 18.;
        let art = self.art.items;
        let owned = |row: usize| {
            event
                .item(row)
                .filter(|id| art.is_some_and(|a| a.get(*id).is_some()))
        };
        let named = (0..event.options.len()).any(|row| owned(row).is_some());
        let help = if named {
            HELP_LINES as f32 * HELP_PITCH + 14.
        } else {
            0.
        };
        let h =
            30. + lines.len().max(1) as f32 * 22. + event.options.len() as f32 * 26. + help + 18.;
        let x = self.w / 2. - w / 2.;
        let y = self.h - 40. - h;
        let r = self.r(x, y, w, h);
        let s = self.s;
        panel(self.canvas(), r, s);
        self.bound(r);
        self.emblem(x + 16., y + 16.);
        for (i, l) in lines.iter().enumerate() {
            self.text(l, x + 32., y + 26. + i as f32 * 22., 16., TEXT, false);
        }
        let oy = y + 30. + lines.len().max(1) as f32 * 22.;
        for (i, o) in event.options.iter().enumerate() {
            let ry = oy + i as f32 * 26.;
            if i == event.selected {
                self.selected_row(x + 40., ry - 4., w - 80., 24.);
            }
            let mut left = x + 52.;
            if named {
                if let Some(id) = owned(i) {
                    self.item_icon(id, left - 4., ry - 3., 22., 1.);
                }
                left += 24.;
            }
            self.text(o, left, ry + 13., 15., TEXT, false);
        }
        if named {
            let top = oy + event.options.len() as f32 * 26. + 2.;
            self.rule_at(x + 16., top, w - 32.);
            let entry = owned(event.selected).and_then(|id| art.and_then(|a| a.get(id)));
            if let Some(e) = entry {
                let icon = event.item(event.selected).unwrap_or_default();
                self.item_icon(icon, x + 32., top + 12., 40., 1.);
                let help = crate::items::help_lines(e);
                self.paragraph(
                    &help,
                    x + 84.,
                    top + 22.,
                    w - 116.,
                    HELP_PITCH / 1.35,
                    TEXT,
                    HELP_LINES,
                );
            }
        }
    }

    /// The wearer's HP, MP and attributes in a box under the equipment
    /// screen: the own value, then what gear, food and effects add in green
    /// ("DEX 13+3"), or take in red.
    fn character_sheet(&mut self, sheet: &[(&'static str, u16, i32)], x: f32, y: f32, w: f32) {
        const COLUMNS: usize = 5;
        const LOSS: [u8; 3] = [232, 112, 96];
        if sheet.is_empty() {
            return;
        }
        let rows = sheet.len().div_ceil(COLUMNS);
        self.window(x, y, w, 40. + rows as f32 * 24. + 10., "Stats");
        let cell = (w - 28.) / COLUMNS as f32;
        for (i, (label, own, bonus)) in sheet.iter().enumerate() {
            let cx = x + 16. + (i % COLUMNS) as f32 * cell;
            let cy = y + 58. + (i / COLUMNS) as f32 * 24.;
            self.text(label, cx, cy, 12., TEXT_GOLD, true);
            let own = own.to_string();
            let at = cx + 32.;
            self.text(&own, at, cy, 14., TEXT, false);
            if *bonus != 0 {
                let rgb = if *bonus > 0 { TEXT_GEAR } else { LOSS };
                let at = at + self.width(&own, 14., false) + 1.;
                self.text(&format!("{bonus:+}"), at, cy, 14., rgb, false);
            }
        }
    }

    /// Attack, Defense and the others, then the elemental resistances with
    /// the client's element icons. A piece being tried on colours what it
    /// raises or lowers and says by how much.
    fn combat_numbers(&mut self, view: &ItemView, x: f32, y: f32, w: f32) {
        const LOSS: [u8; 3] = [232, 112, 96];
        let ink = |change: i32| match change {
            0 => TEXT,
            1.. => TEXT_GEAR,
            _ => LOSS,
        };
        for (i, (label, value, change)) in view.combat.iter().enumerate() {
            let ry = y + i as f32 * 19.;
            self.text(label, x, ry, 13., TEXT_GOLD, true);
            let right = x + w - 34.;
            self.text_right(&value.to_string(), right, ry, 15., ink(*change), false);
            if *change != 0 {
                let by = format!("{change:+}");
                self.text(&by, right + 5., ry, 11., ink(*change), false);
            }
        }
        let top = y + view.combat.len() as f32 * 19. + 4.;
        let cell = w / 4.;
        for (i, (value, change)) in view.resists.iter().enumerate().take(8) {
            let (cx, cy) = (x + (i % 4) as f32 * cell, top + (i / 4) as f32 * 20.);
            let glyph = crate::field::element_glyph(i);
            if self.hud.fonts.face(false).draws(glyph) {
                self.text(&glyph.to_string(), cx, cy, 14., TEXT, false);
            } else {
                let (name, rgb) = crate::field::ELEMENTS[i];
                self.text(name, cx, cy, 11., rgb, false);
            }
            self.text(&value.to_string(), cx + 17., cy, 12., ink(*change), false);
        }
    }

    /// re826: the equipment screen from the owned equipment view: the 4x4
    /// slot grid (owned icons), the focused item's help, the candidate list
    /// and the stated-value comparison while choosing.
    pub(super) fn equipment(&mut self, field: &FieldState) {
        let Some(view) = field.items.clone() else {
            return;
        };
        let (x, y, w) = (24., 34., 470.);
        let cell = 62.;
        let grid_y = y + 42.;
        let h = 42. + 4. * cell + 14. + 150. + 30.;
        // re875: a character companion's screen names its owner.
        self.window(x, y, w, h, &view.bag);
        let choosing = view.stage == ItemStage::Choose;
        let words = EQUIP_WORDS;
        for (i, (item, hit)) in view.slots.iter().enumerate().take(16) {
            let (col, row) = (i / 4, i % 4);
            let cx = x + 18. + col as f32 * cell;
            let cy = grid_y + row as f32 * cell;
            let r = self.r(cx, cy, cell - 6., cell - 6.);
            let s = self.s;
            let focused = i + 1 == view.slot;
            if focused {
                selection(self.canvas(), r, s);
            } else {
                fill_round(
                    self.canvas(),
                    r,
                    4. * s,
                    [40, 36, 30, 220],
                    [16, 14, 11, 220],
                );
                stroke_round(self.canvas(), r, 4. * s, s.max(1.), [150, 122, 70, 190]);
            }
            let drew = item.is_some_and(|id| self.item_icon(id, cx + 11., cy + 6., 34., 1.));
            if !drew && item.is_some() {
                self.text_centre("?", cx + 28., cy + 30., 16., TEXT, false);
            }
            let rgb = if item.is_some() { TEXT_GOLD } else { TEXT_DIM };
            self.text_centre(
                words[i],
                cx + (cell - 6.) / 2.,
                cy + cell - 9.,
                10.,
                rgb,
                true,
            );
            self.hit(cx, cy, cell - 6., cell - 6., *hit);
        }
        // Beside the grid: the focused slot's item and the totals.
        let px = x + 18. + 4. * cell + 6.;
        let pw = x + w - 16. - px;
        let focused_item = view
            .slots
            .get(view.slot.saturating_sub(1))
            .and_then(|s| s.0);
        let slot_word = words
            .get(view.slot.saturating_sub(1))
            .copied()
            .unwrap_or("");
        self.text(slot_word, px, grid_y + 14., 13., TEXT_DIM, true);
        let name = match focused_item {
            Some(id) => self.item_name(id, view.info.as_ref().map_or("", |i| i.label.as_str())),
            None => "(empty)".into(),
        };
        let name = self.fit(&name, 16., false, pw);
        self.text(&name, px, grid_y + 36., 16., TEXT_GEAR, false);
        if view.combat.is_empty() {
            let mut sy = grid_y + 72.;
            for (label, value) in [("Attack", view.stats.0), ("Defense", view.stats.1)] {
                if let Some(v) = value {
                    self.text(label, px, sy, 14., TEXT_GOLD, true);
                    self.text_right(&v.to_string(), px + pw, sy, 20., TEXT, false);
                    sy += 28.;
                }
            }
        } else {
            self.combat_numbers(&view, px, grid_y + 62., pw);
        }
        self.text(
            &format!("Bag {} / {}", view.used, view.capacity),
            px,
            grid_y + 4. * cell - 10.,
            12.,
            TEXT_DIM,
            false,
        );
        // The help pane: the focused (or highlighted candidate) item.
        let dy = grid_y + 4. * cell + 6.;
        self.rule_at(x + 10., dy, w - 20.);
        let lines: Vec<String> = match &view.info {
            Some(info) => {
                let owned = info
                    .item
                    .and_then(|id| self.art.items.and_then(|a| a.get(id)));
                info.help(owned)
            }
            None => vec!["Nothing equipped here.".into()],
        };
        self.paragraph(&lines, x + 16., dy + 22., w - 32., 13., TEXT, 7);
        let footer = view
            .notice
            .clone()
            .or_else(|| view.help.clone().filter(|_| choosing))
            .unwrap_or_else(|| {
                if choosing {
                    "Enter Equip   Esc Back".into()
                } else {
                    format!("Enter Change   {}   Esc Close", view.hotkeys)
                }
            });
        let footer = self.fit(&footer, 12., true, w - 32.);
        self.text(&footer, x + 16., y + h - 12., 12., TEXT_DIM, true);
        if choosing {
            self.equipment_choices(&view, x + w + 10., y, focused_item);
        }
        self.character_sheet(&view.sheet, x, y + h + 8., w);
        // re834: the stats card of the hovered (else selected) item, right
        // of the windows.
        if let Some((id, candidate)) = super::gear::equipment_card_item(&view, self.hover) {
            // Below the candidate list while choosing (clear of the
            // minimap), else beside the grid.
            let rows_n = view.rows.len().clamp(4, crate::field::MODERN_ITEM_ROWS);
            let cy = if choosing {
                y + 42. + rows_n as f32 * crate::field::MODERN_ITEM_PITCH + 10. + 120. + 8.
            } else {
                y
            };
            let cx = x + w + 10.;
            let cw = 300f32.min(self.w - cx - 12.);
            if cw >= 200. {
                self.stats_card(id, focused_item.filter(|_| candidate), cx, cy, cw);
            }
        }
    }

    fn equipment_choices(&mut self, view: &ItemView, x: f32, y: f32, current: Option<u32>) {
        let rows_n = view.rows.len().clamp(4, crate::field::MODERN_ITEM_ROWS);
        let row_h = crate::field::MODERN_ITEM_PITCH;
        let w = 360.;
        let cmp_h = 120.;
        let h = 42. + rows_n as f32 * row_h + 10. + cmp_h;
        self.window(x, y, w, h, "Choose");
        let top = view.top.min(view.rows.len().saturating_sub(rows_n));
        for (i, row) in view.rows.iter().enumerate().skip(top).take(rows_n) {
            let ry = y + 38. + (i - top) as f32 * row_h;
            if i == view.selected {
                self.selected_row(x + 24., ry, w - 36., row_h - 1.);
            }
            self.hit(x + 24., ry, w - 36., row_h - 1., row.choose);
            let label = match row.item {
                Some(id) => {
                    self.item_icon(id, x + 30., ry + 1., 17., if row.dim { 0.5 } else { 1. });
                    self.item_name(id, &row.label)
                }
                None => "(remove)".into(),
            };
            let rgb = if row.dim { TEXT_DIM } else { TEXT_GEAR };
            let worn = if row.equipped { 60. } else { 0. };
            let tags = row
                .item
                .map_or(0., |id| self.rare_ex(id, x + w - 18. - worn, ry + 14.));
            let label = self.fit(&label, 13., false, w - 120. - tags);
            self.text(&label, x + 53., ry + 14., 13., rgb, false);
            if row.equipped {
                self.text_right("Equipped", x + w - 18., ry + 14., 10., TEXT_GOLD, true);
            }
        }
        // The comparison: what each item's owned description states.
        let cy = y + 42. + rows_n as f32 * row_h + 4.;
        self.rule_at(x + 10., cy, w - 20.);
        let desc = |id: Option<u32>| {
            id.and_then(|id| self.art.items.and_then(|a| a.get(id)))
                .map_or(String::new(), |e| e.description.clone())
        };
        let candidate = view.rows.get(view.selected).and_then(|r| r.item);
        let rows = compare(&desc(current), &desc(candidate));
        if rows.is_empty() {
            self.text(
                "No stated values to compare.",
                x + 16.,
                cy + 24.,
                12.,
                TEXT_DIM,
                true,
            );
        }
        for (i, (name, a, b)) in rows.iter().take(8).enumerate() {
            let col = (i % 2) as f32;
            let line = (i / 2) as f32;
            let lx = x + 16. + col * (w - 32.) / 2.;
            let ly = cy + 22. + line * 22.;
            self.text(name, lx, ly, 13., TEXT_GOLD, true);
            let delta = b - a;
            let t = if delta == 0 {
                format!("{a} \u{2192} {b}")
            } else {
                format!("{a} \u{2192} {b} ({delta:+})")
            };
            let rgb = match improves(name, *a, *b) {
                Some(true) => BETTER,
                Some(false) => WORSE,
                None => TEXT,
            };
            self.text_right(&t, lx + (w - 32.) / 2. - 12., ly, 13., rgb, false);
        }
    }

    /// re826: the status window from the Character & Magic modal (the "K"
    /// panel): the character, its summary lines, the job list with the
    /// job/support service and the magic scrolls.
    pub(super) fn status_window(&mut self, model: &Model, field: &FieldState, state: &ModernState) {
        let Some(Modal::Career {
            targets,
            selected_target,
            selected,
            spells,
            progress,
            jobs: service,
            title: _,
        }) = &model.modal
        else {
            return;
        };
        let (x, y, w) = self.place(780., 484.);
        let h = 484.;
        self.window(x, y, w, h, "Status");
        // The character column.
        let cx = x + 18.;
        let cw = 250.;
        self.text(&model.name, cx, y + 56., 20., TEXT_GOLD, true);
        let (job, level, sub) = split_job(&model.job);
        let mut line = match level {
            Some(l) => format!("{job} Lv {l}"),
            None => job,
        };
        if let Some(sub) = field
            .party
            .first()
            .and_then(|m| m.sub)
            .and_then(|j| job_abbreviation(j.job).map(|a| format!("{a} {}", j.level)))
            .or(sub)
        {
            line.push_str(&format!("  /  {sub}"));
        }
        let line = self.fit(&line, 14., false, cw);
        self.text(&line, cx, y + 78., 14., TEXT, false);
        let s = self.s;
        for (i, (label, v, max, rgb)) in [
            ("HP", u32::from(model.hp.0), u32::from(model.hp.1), HP),
            ("MP", u32::from(model.mp.0), u32::from(model.mp.1), MP),
            ("TP", u32::from(model.tp), 3000, TP),
        ]
        .into_iter()
        .enumerate()
        {
            let gy = y + 100. + i as f32 * 26.;
            self.text(label, cx, gy + 4., 13., TEXT, true);
            let r = self.r(cx + 30., gy - 2., cw - 110., 6.);
            gauge(self.canvas(), r, v, max, rgb, s);
            let t = if label == "TP" {
                v.to_string()
            } else {
                format!("{v}/{max}")
            };
            let ink = if i == 0 { hp_ink(v, max, TEXT) } else { TEXT };
            self.text_right(&t, cx + cw, gy + 4., 14., ink, false);
        }
        if let Some((xp, need)) = model.exp {
            self.text("EXP", cx, y + 182., 13., TEXT_GOLD, true);
            self.text_right(
                &format!("{xp} / {need}"),
                cx + cw,
                y + 182.,
                13.,
                TEXT,
                false,
            );
        }
        if let Some(gil) = model.gil {
            self.text("Gil", cx, y + 200., 13., TEXT_GOLD, true);
            self.numeral_right(&gil.to_string(), cx + cw, y + 200., 13., TEXT);
        }
        self.rule_at(cx - 4., y + 210., cw + 8.);
        let summary = if state.status_lines.is_empty() {
            vec![
                "Attributes, merits and job points appear here once the viewer reports them."
                    .into(),
            ]
        } else {
            state.status_lines.clone()
        };
        self.paragraph(&summary, cx, y + 230., cw, 12., [214, 208, 192], 14);
        // The jobs column.
        let jx = x + 290.;
        let jw = 230.;
        let jobs_title = if service.as_ref().is_some_and(|s| s.support_mode) {
            "Support jobs"
        } else if service.is_some() {
            "Main jobs"
        } else {
            "Jobs"
        };
        self.text(jobs_title, jx, y + 56., 15., TEXT_GOLD, true);
        let rows_shown = 11usize;
        let at = service
            .as_ref()
            .and_then(|s| s.selected)
            .map_or(0, usize::from);
        let first = at
            .saturating_sub(rows_shown - 1)
            .min(progress.len().saturating_sub(rows_shown));
        for (slot, (i, p)) in progress
            .iter()
            .enumerate()
            .skip(first)
            .take(rows_shown)
            .enumerate()
        {
            let ry = y + 64. + slot as f32 * 24.;
            let chosen = service
                .as_ref()
                .is_some_and(|s| s.selected == Some(i as u8));
            if chosen {
                self.selected_row(jx + 14., ry, jw - 14., 22.);
            }
            let locked = service
                .as_ref()
                .is_some_and(|s| s.locked.contains(&(i as u8)));
            if service.is_some() && !locked {
                self.hit(jx + 14., ry, jw - 14., 22., Hit::ChooseJob(i as u8));
            }
            let t = self.fit(p, 12.5, false, jw - 24.);
            let ink = if locked { TEXT_DIM } else { TEXT };
            self.text(&t, jx + 20., ry + 16., 12.5, ink, false);
        }
        if let Some(service) = service {
            let by = y + 64. + rows_shown as f32 * 24. + 6.;
            self.button(
                "Main",
                jx,
                by,
                70.,
                26.,
                service.support_mode.then_some(Hit::SupportMode(false)),
                !service.support_mode,
            );
            self.button(
                "Support",
                jx + 76.,
                by,
                80.,
                26.,
                (!service.support_mode).then_some(Hit::SupportMode(true)),
                service.support_mode,
            );
            if service.support_mode {
                self.button(
                    "Remove",
                    jx + 162.,
                    by,
                    68.,
                    26.,
                    service
                        .clear_support_blocker
                        .is_none()
                        .then_some(Hit::ClearSupport),
                    false,
                );
            }
            let note = match service.selected {
                Some(_) => service
                    .blocker
                    .clone()
                    .unwrap_or_else(|| "Ready. HP/MP are not refilled.".into()),
                None => service.support_status.clone(),
            };
            let ny = self.paragraph(&[note], jx, by + 46., jw, 11.5, TEXT_GOLD, 3);
            if let Some(index) = service.selected {
                self.button(
                    if service.support_mode {
                        "Set support"
                    } else {
                        "Change job"
                    },
                    jx,
                    ny,
                    jw,
                    26.,
                    service.blocker.is_none().then_some(Hit::ChangeJob(index)),
                    false,
                );
            }
        }
        // The scrolls column.
        let mx = x + 540.;
        let mw = w - 540. - 16.;
        self.text("Scrolls", mx, y + 56., 15., TEXT_GOLD, true);
        if let Some(target) = targets
            .iter()
            .find(|t| t.id == *selected_target)
            .or_else(|| targets.first())
        {
            let t = format!("Target: {} \u{203a}", target.label);
            let tw = self.width(&t, 12., true).min(mw - 70.);
            let t = self.fit(&t, 12., true, mw - 70.);
            self.text_right(&t, mx + mw, y + 55., 12., TEXT_GOLD, true);
            self.hit(mx + mw - tw, y + 42., tw, 18., Hit::MagicTarget(true));
        }
        let at = spells.iter().position(|sp| sp.id == *selected).unwrap_or(0);
        let page = 6usize;
        let first = at / page * page;
        for (slot, sp) in spells.iter().skip(first).take(page).enumerate() {
            let ry = y + 64. + slot as f32 * 26.;
            if sp.id == *selected {
                self.selected_row(mx + 14., ry, mw - 14., 24.);
            }
            self.hit(mx + 14., ry, mw - 14., 24., Hit::ChooseSpell(sp.id));
            let t = self.fit(&sp.label, 13.5, false, mw - 70.);
            let rgb = if sp.learned { TEXT } else { TEXT_DIM };
            self.text(&t, mx + 20., ry + 17., 13.5, rgb, false);
            let tag = if sp.learned {
                "Known".to_string()
            } else {
                format!("x{}", sp.scrolls)
            };
            self.text_right(&tag, mx + mw - 4., ry + 17., 11., TEXT_GOLD, true);
        }
        if spells.is_empty() {
            self.text(
                "No scrolls carried.",
                mx + 14.,
                y + 84.,
                13.,
                TEXT_DIM,
                true,
            );
        }
        let py = y + 64. + page as f32 * 26. + 4.;
        if spells.len() > page {
            self.button(
                "\u{2039}",
                mx,
                py,
                30.,
                22.,
                (first > 0).then(|| Hit::ChooseSpell(spells[first.saturating_sub(page)].id)),
                false,
            );
            self.text_centre(
                &format!("{}/{}", first / page + 1, spells.len().div_ceil(page)),
                mx + mw / 2.,
                py + 16.,
                12.,
                TEXT_DIM,
                false,
            );
            self.button(
                "\u{203a}",
                mx + mw - 30.,
                py,
                30.,
                22.,
                (first + page < spells.len())
                    .then(|| Hit::ChooseSpell(spells[(first + page).min(spells.len() - 1)].id)),
                false,
            );
        }
        if let Some(sp) = spells.iter().find(|sp| sp.id == *selected) {
            let dy = self.paragraph(&sp.details, mx, py + 44., mw, 11.5, TEXT, 4);
            let note = if sp.learned {
                sp.cast_blocker
                    .clone()
                    .unwrap_or_else(|| "Ready to cast".into())
            } else {
                sp.blocker
                    .clone()
                    .unwrap_or_else(|| "Ready to learn; uses one scroll.".into())
            };
            let dy = self.paragraph(&[note], mx, dy + 4., mw, 11.5, TEXT_GOLD, 2);
            let bw = (mw - 6.) / 2.;
            self.button(
                "Learn",
                mx,
                dy,
                bw,
                26.,
                sp.blocker.is_none().then_some(Hit::LearnSpell(sp.id)),
                false,
            );
            self.button(
                "Cast",
                mx + bw + 6.,
                dy,
                bw,
                26.,
                sp.cast_blocker.is_none().then_some(Hit::CastSpell(sp.id)),
                false,
            );
            if sp.id == 54 {
                self.button(
                    "Cancel shield",
                    mx,
                    dy + 30.,
                    mw,
                    24.,
                    sp.cancel_blocker.is_none().then_some(Hit::CancelStoneskin),
                    false,
                );
            }
        }
        // The pages of this panel, then Close.
        let by = y + h - 40.;
        let pages: [(&str, Hit); 4] = [
            ("Weapon Skills", Hit::WeaponSkillsOpen),
            ("Skills", Hit::CareerSkills),
            ("Abilities", Hit::CareerAbilities),
            ("Party", Hit::PartyAbilitiesOpen),
        ];
        let bw = (w - 36. - 4. * 8.) / 5.;
        for (i, (label, hit)) in pages.into_iter().enumerate() {
            self.button(
                label,
                x + 18. + i as f32 * (bw + 8.),
                by,
                bw,
                28.,
                Some(hit),
                false,
            );
        }
        self.button(
            "Close",
            x + 18. + 4. * (bw + 8.),
            by,
            bw,
            28.,
            Some(Hit::CareerClose),
            false,
        );
        if let Some(m) = &model.message {
            let m = self.fit(m, 12., true, w - 40.);
            self.text(&m, x + 18., by - 8., 12., TEXT_GOLD, true);
        }
    }

    /// A row of an item list (shop, storage): icon, owned name, a right
    /// column, selection and the row's hit.
    #[allow(clippy::too_many_arguments)]
    fn item_row(
        &mut self,
        id: u32,
        label: &str,
        right: &str,
        x: f32,
        y: f32,
        w: f32,
        selected: bool,
        hit: Option<Hit>,
    ) {
        let h = LIST_PITCH;
        if selected {
            self.selected_row(x + 20., y, w - 20., h - 1.);
        }
        if let Some(hit) = hit {
            self.hit(x + 20., y, w - 20., h - 1., hit);
        }
        self.item_icon(id, x + 26., y + 0.5, 16., 1.);
        let gear = self.art.items.and_then(|a| a.get(id)).is_some_and(|e| {
            matches!(
                e.kind,
                crate::items::ItemKind::Armor | crate::items::ItemKind::Weapon
            )
        });
        let name = self.item_name(id, label);
        let rw = self.width(right, 12., false);
        let gap = if right.is_empty() { 0. } else { 8. };
        let tags = self.rare_ex(id, x + w - 8. - rw - gap, y + 13.);
        let name = self.fit(&name, 13., false, w - 62. - rw - tags);
        self.text(
            &name,
            x + 48.,
            y + 13.,
            13.,
            if gear { TEXT_GEAR } else { TEXT },
            false,
        );
        self.text_right(right, x + w - 8., y + 13., 12., TEXT, false);
    }

    /// The selected item's pane: icon, name, owned help lines.
    fn item_pane(
        &mut self,
        id: Option<u32>,
        label: &str,
        x: f32,
        y: f32,
        w: f32,
        rows: usize,
    ) -> f32 {
        let Some(id) = id else {
            self.text(label, x, y + 18., 15., TEXT_DIM, true);
            return y + 30.;
        };
        self.item_icon(id, x, y, 32., 1.);
        let name = self.item_name(id, label);
        let name = self.fit(&name, 16., false, w - 42.);
        self.text(&name, x + 40., y + 21., 16., TEXT_GOLD, false);
        let lines = self
            .art
            .items
            .and_then(|a| a.get(id))
            .map(crate::items::help_lines)
            .unwrap_or_default();
        self.paragraph(&lines, x, y + 52., w, 12., TEXT, rows)
    }

    /// re826: shops, Field Supplies and the Auction House (`Modal::Shop`).
    pub(super) fn shop(&mut self, model: &Model) {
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
        }) = &model.modal
        else {
            return;
        };
        let h = 470.;
        let (x, y, w) = self.place(680., h);
        self.window(x, y, w, h, title);
        self.text_right(
            &format!("{gil} gil"),
            x + w - 16.,
            y + 22.,
            15.,
            TEXT_GOLD,
            false,
        );
        let d = self.fit(details, 12., true, w - 32.);
        self.text(&d, x + 18., y + 48., 12., TEXT_DIM, true);
        let active = confirmation.is_none();
        for (i, (label, mode)) in [("Buy", false), ("Sell", true)].into_iter().enumerate() {
            self.button(
                label,
                x + 18. + i as f32 * 96.,
                y + 60.,
                88.,
                26.,
                active.then_some(Hit::ShopTab(mode)),
                *sell == mode,
            );
        }
        if let Some(category) = category {
            let cx = x + 220.;
            self.button(
                "\u{2039}",
                cx,
                y + 60.,
                30.,
                26.,
                active.then_some(Hit::ShopCategory(false)),
                false,
            );
            let c = self.fit(category, 14., true, w - 300.);
            self.text_centre(
                &c,
                cx + (x + w - 18. - cx) / 2.,
                y + 79.,
                14.,
                TEXT_GOLD,
                true,
            );
            self.button(
                "\u{203a}",
                x + w - 48.,
                y + 60.,
                30.,
                26.,
                active.then_some(Hit::ShopCategory(true)),
                false,
            );
        }
        // The list.
        let (lx, ly, lw) = (x + 12., y + 96., 380.);
        let per = SHOP_ROWS;
        let current = choices
            .iter()
            .position(|o| Some(o.id) == *selected)
            .unwrap_or(0);
        let start = current / per * per;
        for (i, o) in choices.iter().skip(start).take(per).enumerate() {
            let price = format!("{} gil", o.unit);
            self.item_row(
                o.id,
                &o.label,
                &price,
                lx,
                ly + i as f32 * LIST_PITCH,
                lw,
                Some(o.id) == *selected,
                active.then_some(Hit::ShopChoose(o.id)),
            );
        }
        if choices.is_empty() {
            self.text(
                "No items available.",
                lx + 26.,
                ly + 20.,
                14.,
                TEXT_DIM,
                true,
            );
        }
        if choices.len() > per {
            let py = ly + per as f32 * LIST_PITCH + 2.;
            let prev = choices[start.saturating_sub(per)].id;
            let next = choices[(start + per).min(choices.len() - 1)].id;
            self.button(
                "\u{2039}",
                lx + 20.,
                py,
                36.,
                22.,
                (active && start > 0).then_some(Hit::ShopChoose(prev)),
                false,
            );
            self.text_centre(
                &format!("{}/{}", start / per + 1, choices.len().div_ceil(per)),
                lx + lw / 2. + 10.,
                py + 16.,
                12.,
                TEXT_DIM,
                false,
            );
            self.button(
                "\u{203a}",
                lx + lw - 36.,
                py,
                36.,
                22.,
                (active && start + per < choices.len()).then_some(Hit::ShopChoose(next)),
                false,
            );
        }
        // The selected item.
        let (px, py, pw) = (x + 412., y + 98., w - 412. - 18.);
        let choice: Option<&ShopChoice> = choices.iter().find(|o| Some(o.id) == *selected);
        let after = self.item_pane(
            choice.map(|o| o.id),
            choice.map_or("Select an item", |o| o.label.as_str()),
            px,
            py,
            pw,
            6,
        );
        let qy = after.max(py + 150.) + 8.;
        if let Some(o) = choice {
            self.text(&format!("Owned: {}", o.owned), px, qy, 13., TEXT, false);
        }
        self.text("Quantity", px, qy + 30., 13., TEXT_GOLD, true);
        self.button(
            "\u{2212}",
            px + 80.,
            qy + 14.,
            30.,
            24.,
            (active && *quantity > 1).then_some(Hit::ShopQuantity(false)),
            false,
        );
        self.text_centre(&quantity.to_string(), px + 130., qy + 31., 15., TEXT, false);
        self.button(
            "+",
            px + 150.,
            qy + 14.,
            30.,
            24.,
            (active && *quantity < 99).then_some(Hit::ShopQuantity(true)),
            false,
        );
        self.text("Total", px, qy + 60., 13., TEXT_GOLD, true);
        self.text_right(&format!("{total} gil"), px + pw, qy + 60., 15., TEXT, false);
        let status = blocker.clone().unwrap_or_else(|| "Ready".into());
        self.paragraph(&[status], px, qy + 84., pw, 12., TEXT_DIM, 2);
        // The commands.
        let by = y + h - 44.;
        match confirmation {
            Some(c) => {
                let q = c.question(*sell, "Buy");
                let q = self.fit(&q, 14., false, w - 330.);
                self.text(&q, x + 18., by + 18., 14., TEXT_GOLD, false);
                self.button(
                    "Cancel",
                    x + w - 300.,
                    by,
                    130.,
                    28.,
                    Some(Hit::ShopCancel),
                    !c.yes,
                );
                self.button(
                    if *sell { "Sell" } else { "Buy" },
                    x + w - 160.,
                    by,
                    142.,
                    28.,
                    c.blocker.is_none().then_some(Hit::ShopConfirm),
                    c.yes,
                );
            }
            None => {
                self.button(
                    if *sell { "Sell\u{2026}" } else { "Buy\u{2026}" },
                    x + 18.,
                    by,
                    130.,
                    28.,
                    blocker.is_none().then_some(Hit::ShopTrade),
                    false,
                );
                let hint = match (category.is_some(), *sell) {
                    (true, true) => "Arrows Item  Tab Buy  PgUp/PgDn Category  A All",
                    (true, false) => "Arrows Select/Quantity  Tab Buy/Sell  PgUp/PgDn Category",
                    (false, true) => "Arrows Select/Quantity  Tab Buy  A Sell all",
                    (false, false) => "Arrows Select/Quantity  Tab Buy/Sell  Enter Review",
                };
                let mut hx = x + 160.;
                if *sell {
                    self.button(
                        "Sell all\u{2026}",
                        hx,
                        by,
                        110.,
                        28.,
                        (!choices.is_empty()).then_some(Hit::ShopSellAll),
                        false,
                    );
                    hx += 122.;
                }
                let hint = self.fit(hint, 11.5, true, x + w - 160. - hx);
                self.text(&hint, hx, by + 18., 11.5, TEXT_DIM, true);
                self.button(
                    "Close",
                    x + w - 148.,
                    by,
                    130.,
                    28.,
                    Some(Hit::ShopClose),
                    false,
                );
            }
        }
    }

    /// re826: home storage and the Mog Safe (`Modal::Storage`).
    pub(super) fn storage(&mut self, model: &Model) {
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
        }) = &model.modal
        else {
            return;
        };
        let h = 460.;
        let (x, y, w) = self.place(660., h);
        let title = title.split(" | ").next().unwrap_or(title).to_string();
        self.window(x, y, w, h, &title);
        self.text_right(
            &format!("Bag {bag_used}/{bag_capacity}   Stored {stored_used}/{stored_capacity}"),
            x + w - 16.,
            y + 22.,
            13.,
            TEXT,
            false,
        );
        self.button(
            "Deposit",
            x + 18.,
            y + 44.,
            110.,
            26.,
            Some(Hit::StorageTab(true)),
            *deposit,
        );
        self.button(
            "Withdraw",
            x + 134.,
            y + 44.,
            110.,
            26.,
            Some(Hit::StorageTab(false)),
            !*deposit,
        );
        if *others {
            for (label, at, next) in [("< Bag", w - 160., false), ("Bag >", w - 88., true)] {
                self.button(
                    label,
                    x + at,
                    y + 44.,
                    70.,
                    26.,
                    Some(Hit::StorageNext(next)),
                    false,
                );
            }
        }
        let (lx, ly, lw) = (x + 12., y + 80., 370.);
        let per = STORAGE_ROWS;
        let index = choices
            .iter()
            .position(|i| Some(i.id) == *selected)
            .unwrap_or(0);
        // The cursor's row near the middle, so that the rows after it show.
        let start = index
            .saturating_sub(per / 2)
            .min(choices.len().saturating_sub(per));
        for (i, item) in choices.iter().skip(start).take(per).enumerate() {
            let right = format!("{}{}", item.count, if item.equipped { " E" } else { "" });
            self.item_row(
                item.id & ITEM_ID,
                &item.label,
                &right,
                lx,
                ly + i as f32 * LIST_PITCH,
                lw,
                Some(item.id) == *selected,
                Some(Hit::StorageChoose(item.id)),
            );
        }
        if choices.is_empty() {
            let t = if *deposit {
                "Nothing to deposit."
            } else {
                "Nothing stored."
            };
            self.text(t, lx + 26., ly + 20., 14., TEXT_DIM, true);
        }
        let (px, py, pw) = (x + 400., y + 82., w - 400. - 18.);
        let choice: Option<&ItemChoice> = choices.iter().find(|i| Some(i.id) == *selected);
        let after = self.item_pane(
            choice.map(|i| i.id & ITEM_ID),
            choice.map_or("No items", |i| i.label.as_str()),
            px,
            py,
            pw,
            6,
        );
        let qy = after.max(py + 150.) + 8.;
        self.text(&format!("Available: {owned}"), px, qy, 13., TEXT, false);
        self.text("Quantity", px, qy + 30., 13., TEXT_GOLD, true);
        self.button(
            "\u{2212}",
            px + 80.,
            qy + 14.,
            30.,
            24.,
            (*quantity > 1).then_some(Hit::StorageQuantity(false)),
            false,
        );
        self.text_centre(&quantity.to_string(), px + 130., qy + 31., 15., TEXT, false);
        self.button(
            "+",
            px + 150.,
            qy + 14.,
            30.,
            24.,
            (*quantity < *owned).then_some(Hit::StorageQuantity(true)),
            false,
        );
        self.button(
            "All",
            px + 186.,
            qy + 14.,
            44.,
            24.,
            (*owned > 0).then_some(Hit::StorageAll),
            false,
        );
        let help = if title.starts_with("Mog Safe") {
            "Any Mog House. Rare items stay out of the safe. Unequip weapons before storing."
        } else if title.starts_with("Mog Wardrobe") {
            "Equipment only, carried everywhere. What you wear from here goes back when you take it off."
        } else if title == "Account Bank" {
            "Shared by all your characters. Takes anything, Rare and Ex too. 500 places."
        } else if title == "Crafting Satchel" {
            "Goods without a place in the bag. They come and go by themselves."
        } else if title.starts_with("Mog ") {
            "Carried everywhere, as large as your bag. Tab shows the next bag."
        } else {
            "Unequip weapons before storing. Items keep their normal stack limits."
        };
        self.paragraph(&[help.to_string()], px, qy + 60., pw, 11.5, TEXT_DIM, 3);
        let by = y + h - 44.;
        let status = model
            .message
            .clone()
            .or_else(|| blocker.clone())
            .unwrap_or_else(|| "Ready to transfer".into());
        let status = self.fit(&status, 13., false, w - 330.);
        self.button(
            if *deposit { "Deposit" } else { "Withdraw" },
            x + 18.,
            by,
            130.,
            28.,
            blocker.is_none().then_some(Hit::StorageTransfer),
            false,
        );
        self.text(&status, x + 160., by + 18., 13., TEXT_GOLD, false);
        self.button(
            "Back",
            x + w - 148.,
            by,
            130.,
            28.,
            Some(Hit::StorageClose),
            false,
        );
    }

    /// A list of full-width choice rows (pause, Config): row `i` selected.
    #[allow(clippy::too_many_arguments)]
    fn choice_rows(
        &mut self,
        rows: &[(String, Option<Hit>)],
        selected: usize,
        x: f32,
        y: f32,
        w: f32,
        pitch: f32,
    ) {
        for (i, (label, hit)) in rows.iter().enumerate() {
            let ry = y + i as f32 * pitch;
            if i == selected {
                self.selected_row(x + 20., ry, w - 20., pitch - 4.);
            }
            if let Some(hit) = hit {
                self.hit(x + 20., ry, w - 20., pitch - 4., *hit);
            }
            let rgb = if hit.is_some() { TEXT } else { TEXT_DIM };
            self.text(label, x + 32., ry + pitch / 2. + 4., 15., rgb, false);
        }
    }

    /// re826: the pause (game) menu.
    pub(super) fn pause(&mut self, model: &Model) {
        let Some(Modal::Pause {
            selected,
            confirm_exit,
            busy,
            online,
            message,
            error_detail,
            retreat,
        }) = &model.modal
        else {
            return;
        };
        // Tutorial, Settings and Return to Title are the last rows.
        let rows_n = crate::game::pause_labels(retreat.is_some()).len();
        let h = 100. + rows_n as f32 * 34. + 70.;
        let (x, y, w) = self.place(440., h);
        let title = if *confirm_exit {
            "Exit without saving?"
        } else {
            "Game Menu"
        };
        self.window(x, y, w, h, title);
        let sub = self.fit(
            &format!("{} | {} | Paused", model.name, model.job),
            13.,
            true,
            w - 36.,
        );
        self.text(&sub, x + 18., y + 52., 13., TEXT_DIM, true);
        if *confirm_exit {
            self.text(
                "Unsaved progress will be discarded.",
                x + 18.,
                y + 92.,
                15.,
                TEXT,
                false,
            );
            let bw = (w - 48.) / 2.;
            self.button(
                "Exit",
                x + 18.,
                y + 112.,
                bw,
                30.,
                (!busy).then_some(Hit::PauseConfirmExit),
                false,
            );
            self.button(
                "Cancel",
                x + 30. + bw,
                y + 112.,
                bw,
                30.,
                (!busy).then_some(Hit::PauseCancelExit),
                true,
            );
        } else {
            let rows: Vec<(String, Option<Hit>)> = crate::game::pause_labels(retreat.is_some())
                .into_iter()
                .enumerate()
                .map(|(i, label)| {
                    let enabled = crate::game::pause_row_ready(i, *busy, *online, retreat);
                    (
                        label.to_string(),
                        enabled.then_some(Hit::PauseChoice(i as u8)),
                    )
                })
                .collect();
            self.choice_rows(
                &rows,
                usize::from(*selected),
                x + 10.,
                y + 66.,
                w - 30.,
                34.,
            );
        }
        let status = if *busy {
            "Saving journey\u{2026} please wait.".to_string()
        } else if *confirm_exit {
            "Cancel returns to the game menu.".into()
        } else if *selected == 4 && retreat.as_ref().is_some_and(|o| o.blocker.is_some()) {
            retreat
                .as_ref()
                .and_then(|o| o.blocker.clone())
                .unwrap_or_default()
        } else {
            message
                .clone()
                .unwrap_or_else(|| "World time is paused until this menu closes.".into())
        };
        let mut lines = vec![status];
        if let Some(detail) = error_detail.as_ref().filter(|_| !confirm_exit) {
            lines.push(detail.clone());
        }
        self.paragraph(&lines, x + 18., y + h - 66., w - 36., 12.5, TEXT, 3);
        let hint = if *confirm_exit {
            "Enter Exit   Esc Cancel"
        } else {
            "Enter Choose   Esc Resume   F5 Save"
        };
        self.text(hint, x + 18., y + h - 12., 12., TEXT_DIM, true);
    }

    /// re826: the Holla withdrawal confirmation.
    pub(super) fn holla(&mut self, model: &Model) {
        let Some(Modal::HollaRetreat { offer, busy, yes }) = &model.modal else {
            return;
        };
        let h = 230.;
        let (x, y, w) = self.place(480., h);
        self.window(x, y, w, h, "Withdraw from Holla?");
        self.paragraph(
            &["End this attempt and return beside the Memory Flux. No victory, healing or refunds. You may enter again normally.".into()],
            x + 18.,
            y + 56.,
            w - 36.,
            14.,
            TEXT,
            4,
        );
        let bw = (w - 48.) / 2.;
        self.button(
            "Cancel",
            x + 18.,
            y + 136.,
            bw,
            30.,
            (!busy).then_some(Hit::HollaRetreatCancel),
            !yes,
        );
        self.button(
            "Withdraw",
            x + 30. + bw,
            y + 136.,
            bw,
            30.,
            (!busy && offer.blocker.is_none()).then_some(Hit::HollaRetreatConfirm),
            *yes,
        );
        let status = offer
            .blocker
            .clone()
            .unwrap_or_else(|| "Left/Right Select   Enter Choose   Esc Cancel".into());
        self.paragraph(&[status], x + 18., y + 190., w - 36., 12., TEXT_DIM, 2);
    }

    /// re826: the field menu's Config panel.
    pub(super) fn config(&mut self, model: &Model) {
        let Some(Modal::Config {
            selected,
            status,
            rows,
        }) = &model.modal
        else {
            return;
        };
        let h = 120. + rows.len() as f32 * 32. + 50.;
        let (x, y, w) = self.place(480., h);
        self.window(x, y, w, h, "Config");
        self.paragraph(
            std::slice::from_ref(status),
            x + 18.,
            y + 52.,
            w - 36.,
            12.5,
            TEXT_DIM,
            2,
        );
        for row in rows {
            let ry = y + 86. + f32::from(row.id) * 32.;
            if row.id == *selected {
                self.selected_row(x + 30., ry, w - 50., 28.);
            }
            let rgb = if row.blocker.is_none() {
                TEXT
            } else {
                TEXT_DIM
            };
            self.text(&row.label, x + 42., ry + 19., 15., rgb, false);
            if row.blocker.is_none() {
                self.hit(x + 30., ry, w - 50., 28., Hit::ConfigChoice(row.id));
            }
        }
        self.text(
            "Audio and movement apply to this session.",
            x + 18.,
            y + h - 46.,
            12.,
            TEXT_DIM,
            true,
        );
        self.button(
            "Close",
            x + 18.,
            y + h - 38.,
            w - 36.,
            26.,
            Some(Hit::ConfigClose),
            false,
        );
    }

    /// re826: the Settings window in the Modern frame (same rows, tabs and
    /// arrows as Classic's).
    pub(super) fn settings(&mut self, model: &Model) {
        let Some(Modal::Settings {
            tabs,
            page,
            selected,
            rows,
            more_above,
            more_below,
            note,
            status,
        }) = &model.modal
        else {
            return;
        };
        let h = 490.;
        let (x, y, w) = self.place(660., h);
        self.window(x, y, w, h, "Settings");
        let n = tabs.len().max(1) as f32;
        let gap = 6.;
        let tw = (w - 36. - gap * (n - 1.)) / n;
        for (i, tab) in tabs.iter().enumerate() {
            self.button(
                tab,
                x + 18. + i as f32 * (tw + gap),
                y + 40.,
                tw,
                28.,
                Some(Hit::SettingsTab(i as u8)),
                i == usize::from(*page),
            );
        }
        if *more_above {
            self.text_right("\u{25b2} more", x + w - 18., y + 84., 11., TEXT_GOLD, false);
        }
        for (slot, row) in rows.iter().enumerate() {
            let ry = y + 88. + slot as f32 * 30.;
            if row.id == *selected {
                self.selected_row(x + 30., ry, w - 48., 27.);
            }
            let rgb = if !row.enabled { TEXT_DIM } else { TEXT };
            let label = self.fit(&row.label, 14., false, 290.);
            self.text(&label, x + 40., ry + 19., 14., rgb, false);
            if row.enabled {
                self.hit(x + 30., ry, 320., 27., Hit::SettingsRow(row.id));
            }
            let vx = x + 360.;
            let vw = w - 360. - 22.;
            if row.adjustable {
                self.button(
                    "\u{2039}",
                    vx,
                    ry + 2.,
                    26.,
                    23.,
                    row.enabled.then_some(Hit::SettingsAdjust(row.id, false)),
                    false,
                );
                let v = self.fit(&row.value, 14., false, vw - 64.);
                self.text_centre(&v, vx + vw / 2., ry + 19., 14., TEXT_GOLD, false);
                self.button(
                    "\u{203a}",
                    vx + vw - 26.,
                    ry + 2.,
                    26.,
                    23.,
                    row.enabled.then_some(Hit::SettingsAdjust(row.id, true)),
                    false,
                );
            } else if !row.value.is_empty() {
                let v = self.fit(&row.value, 14., false, vw);
                self.text_centre(&v, vx + vw / 2., ry + 19., 14., TEXT_GOLD, false);
                if row.enabled {
                    self.hit(vx, ry, vw, 27., Hit::SettingsRow(row.id));
                }
            }
        }
        if *more_below {
            self.text_right(
                "\u{25bc} more",
                x + w - 18.,
                y + 88. + 10. * 30. + 4.,
                11.,
                TEXT_GOLD,
                false,
            );
        }
        self.paragraph(
            std::slice::from_ref(note),
            x + 18.,
            y + h - 82.,
            w - 36.,
            12.,
            TEXT_DIM,
            2,
        );
        let st = self.fit(status, 12., false, w - 36.);
        self.text(&st, x + 18., y + h - 46., 12., TEXT, false);
        self.button(
            "Close",
            x + 18.,
            y + h - 38.,
            w - 36.,
            26.,
            Some(Hit::SettingsClose),
            false,
        );
        self.hud.visible.push("Settings".into());
    }

    /// re826: "Save and return to title?".
    pub(super) fn return_title(&mut self, model: &Model) {
        let Some(Modal::ReturnTitle {
            blocker,
            busy,
            message,
        }) = &model.modal
        else {
            return;
        };
        let h = 250.;
        let (x, y, w) = self.place(500., h);
        self.window(x, y, w, h, "Return to title?");
        let detail = message
            .clone()
            .or_else(|| blocker.clone())
            .unwrap_or_else(|| "Character and exploration will be saved before returning.".into());
        self.paragraph(
            &[
                "Your journey stays open until saving succeeds.".into(),
                detail,
            ],
            x + 18.,
            y + 56.,
            w - 36.,
            14.,
            TEXT,
            5,
        );
        self.button(
            "Save & Return to Title",
            x + 18.,
            y + h - 76.,
            w - 36.,
            28.,
            (!busy && blocker.is_none()).then_some(Hit::ReturnTitleConfirm),
            false,
        );
        self.button(
            "Cancel",
            x + 18.,
            y + h - 40.,
            w - 36.,
            28.,
            (!busy).then_some(Hit::ReturnTitleCancel),
            false,
        );
    }

    /// re826: the journal (missions, quests, key items).
    pub(super) fn journal(&mut self, model: &Model) {
        let Some(Modal::Journal {
            kind,
            page,
            pages,
            title,
            body,
        }) = &model.modal
        else {
            return;
        };
        let h = 470.;
        let (x, y, w) = self.place(680., h);
        let heading = kind.heading().unwrap_or("Journal");
        self.window(x, y, w, h, heading);
        self.text_right(
            &format!("{} / {}", page + 1, pages),
            x + w - 16.,
            y + 22.,
            14.,
            TEXT,
            false,
        );
        let t = self.wrap(title, 17., w - 40.);
        for (i, l) in t.iter().take(2).enumerate() {
            self.text(l, x + 20., y + 58. + i as f32 * 22., 17., TEXT_GOLD, true);
        }
        let top = y + 58. + t.len().min(2) as f32 * 22. + 8.;
        self.rule_at(x + 14., top - 6., w - 28.);
        let mut ly = top + 14.;
        let bottom = y + h - 52.;
        for paragraph in body.split('\n') {
            if paragraph.is_empty() {
                ly += 8.;
                continue;
            }
            for l in self.wrap(paragraph, 14., w - 40.) {
                if ly > bottom {
                    break;
                }
                self.text(&l, x + 20., ly, 14., TEXT, false);
                ly += 19.;
            }
        }
        let by = y + h - 42.;
        self.button(
            "Previous",
            x + 18.,
            by,
            120.,
            28.,
            (*page > 0).then_some(Hit::JournalPage(false)),
            false,
        );
        self.button(
            "Next",
            x + 146.,
            by,
            120.,
            28.,
            (page + 1 < *pages).then_some(Hit::JournalPage(true)),
            false,
        );
        if let Some(label) = kind.track_label() {
            self.button(
                label,
                x + 274.,
                by,
                90.,
                28.,
                Some(Hit::JournalTrack),
                false,
            );
        }
        let keys = match kind.track_label() {
            Some("Open") => "Enter Open   F4/Esc Close",
            Some(_) => "Enter Track   F4/Esc Close",
            None => "Left/Right Pages   F4/Esc Close",
        };
        self.text(keys, x + 372., by + 18., 11., TEXT_DIM, true);
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            28.,
            Some(Hit::JournalClose),
            false,
        );
    }

    /// re826: the party window: every member (alter egos and companions
    /// included) with HP/MP, invite/dismiss (Release for alter egos),
    /// recruiting, orders and the medicine supply.
    pub(super) fn party_window(&mut self, model: &Model) {
        let Some(Modal::Party {
            selected,
            rows,
            order,
            order_enabled,
            toggle_label,
            toggle_blocker,
            recruit_blocker,
            medicine,
            cleanse,
            equipment,
        }) = &model.modal
        else {
            return;
        };
        let extra = if medicine.is_some() { 66. } else { 0. };
        let shown = rows.len().clamp(1, 6) as f32;
        let h = 60. + shown * 40. + 100. + extra + 30.;
        let (x, y, w) = self.place(640., h);
        self.window(x, y, w, h, "Party");
        let sub = cleanse
            .clone()
            .unwrap_or_else(|| "You and up to five companions".into());
        let sub = self.fit(&sub, 13., true, w - 140.);
        self.text_right(&sub, x + w - 16., y + 22., 13., TEXT_DIM, true);
        let s = self.s;
        for (i, row) in rows.iter().take(6).enumerate() {
            let ry = y + 42. + i as f32 * 40.;
            if row.id == *selected {
                self.selected_row(x + 30., ry, w - 48., 36.);
            } else {
                let r = self.r(x + 30., ry, w - 48., 36.);
                fill_round(
                    self.canvas(),
                    r,
                    3. * s,
                    [36, 32, 27, 150],
                    [20, 18, 15, 150],
                );
            }
            self.hit(x + 30., ry, w - 48., 36., Hit::PartyChoose(row.id));
            let name = self.fit(&row.label, 16., true, 200.);
            self.text(&name, x + 42., ry + 17., 16., [170, 210, 244], true);
            let st = self.fit(&row.status, 11.5, false, 210.);
            self.text(&st, x + 42., ry + 31., 11.5, TEXT_DIM, false);
            for (j, (v, max, rgb)) in [(row.hp, row.hp_max, HP), (row.mp, row.mp_max, MP)]
                .into_iter()
                .enumerate()
            {
                let gx = x + 270. + j as f32 * 170.;
                let label = if j == 0 { "HP" } else { "MP" };
                self.text(label, gx, ry + 15., 11., TEXT_GOLD, true);
                let ink = if j == 0 {
                    hp_ink(v.into(), max.into(), TEXT)
                } else {
                    TEXT
                };
                self.text_right(&format!("{v}/{max}"), gx + 150., ry + 15., 13., ink, false);
                let r = self.r(gx, ry + 21., 150., 5.);
                gauge(self.canvas(), r, v.into(), max.into(), rgb, s);
            }
        }
        let by = y + 42. + shown * 40. + 8.;
        let bw = (w - 36. - 24.) / 4.;
        self.button(
            toggle_label,
            x + 18.,
            by,
            bw,
            28.,
            toggle_blocker.is_none().then_some(Hit::PartyToggle),
            false,
        );
        // re875: the selected character companion's equipment screen.
        self.button(
            "Equipment",
            x + 26. + bw,
            by,
            bw,
            28.,
            equipment
                .as_ref()
                .is_some_and(|e| e.enabled)
                .then_some(Hit::PartyEquipment),
            false,
        );
        self.button(
            "Recruit roster",
            x + 34. + 2. * bw,
            by,
            bw,
            28.,
            recruit_blocker.is_none().then_some(Hit::PartyRecruit),
            false,
        );
        self.button(
            "Close",
            x + 42. + 3. * bw,
            by,
            bw,
            28.,
            Some(Hit::PartyClose),
            false,
        );
        let ow = (w - 36. - 24.) / 4.;
        for (i, label) in ["Follow", "Assist", "Hold", "Retreat"]
            .into_iter()
            .enumerate()
        {
            self.button(
                label,
                x + 18. + i as f32 * (ow + 8.),
                by + 36.,
                ow,
                26.,
                order_enabled.then_some(Hit::PartyOrder(i as u8 + 1)),
                *order == i as u8 + 1,
            );
        }
        let mut ny = by + 70.;
        if let Some(supply) = medicine {
            let line = format!(
                "{}: companion {}/12 | bag {}",
                supply.label, supply.held, supply.carried
            );
            self.text(&line, x + 18., ny + 16., 13., TEXT, false);
            if supply.cycle_enabled {
                self.button(
                    "\u{2039}",
                    x + w - 90.,
                    ny + 2.,
                    32.,
                    22.,
                    Some(Hit::PartyMedicineSelect(false)),
                    false,
                );
                self.button(
                    "\u{203a}",
                    x + w - 52.,
                    ny + 2.,
                    32.,
                    22.,
                    Some(Hit::PartyMedicineSelect(true)),
                    false,
                );
            }
            self.button(
                "Give 1",
                x + 18.,
                ny + 30.,
                110.,
                26.,
                supply
                    .give_blocker
                    .is_none()
                    .then_some(Hit::PartyMedicine(true)),
                false,
            );
            self.button(
                "Take 1",
                x + 134.,
                ny + 30.,
                110.,
                26.,
                supply
                    .take_blocker
                    .is_none()
                    .then_some(Hit::PartyMedicine(false)),
                false,
            );
            ny += extra;
        }
        let reason = toggle_blocker
            .clone()
            .or_else(|| equipment.as_ref().map(|e| e.note.clone()))
            .or_else(|| recruit_blocker.clone())
            .unwrap_or_else(|| {
                "Choose a member, then invite, dismiss or release. Orders are live commands.".into()
            });
        self.paragraph(&[reason], x + 18., ny + 12., w - 36., 12., TEXT_DIM, 2);
        self.text(
            "N/Esc Close   Up/Down Select   Enter Invite/Dismiss   E Equipment   R Recruit",
            x + 18.,
            y + h - 12.,
            11.5,
            TEXT_DIM,
            true,
        );
    }

    /// re826: Home Points, Survival Guides, Waypoints, outpost teleporters,
    /// the Moogle, merits and job points (`Modal::Warp`).
    pub(super) fn warp(&mut self, model: &Model) {
        let Some(Modal::Warp {
            title,
            lines,
            rows,
            selected,
        }) = &model.modal
        else {
            return;
        };
        let shown = rows.len().clamp(4, crate::game::WARP_ROWS + 2);
        let text: Vec<String> = lines.iter().take(3).cloned().collect();
        let wrapped = text
            .iter()
            .map(|l| self.wrap(l, 12.5, 584.).len())
            .sum::<usize>()
            .min(5);
        let head = 52. + wrapped as f32 * 12.5 * 1.35 + 4.;
        let h = head + shown as f32 * 32. + 52.;
        let (mut x, y, w) = self.place(620., h);
        // A list of goods keeps room at its right for the item's card.
        const CARD: f32 = 280.;
        let goods = rows.iter().any(|r| r.item.is_some());
        if goods {
            x = ((self.w - w - 8. - CARD) / 2.).clamp(4., x.max(4.));
        }
        self.window(x, y, w, h, title);
        self.paragraph(&text, x + 18., y + 52., w - 36., 12.5, TEXT, 5);
        let selected = usize::from(*selected).min(rows.len().saturating_sub(1));
        let first = selected
            .saturating_sub(shown - 1)
            .min(rows.len().saturating_sub(shown));
        let ly = y + head;
        for (slot, (i, row)) in rows.iter().enumerate().skip(first).take(shown).enumerate() {
            let ry = ly + slot as f32 * 32.;
            if i == selected {
                self.selected_row(x + 30., ry, w - 48., 29.);
            }
            let rgb = if row.blocker.is_none() {
                TEXT
            } else {
                TEXT_DIM
            };
            // The room at the right is a refusal's; without one the row has it.
            let room = if row.blocker.is_some() { 260. } else { 66. };
            let mut left = x + 42.;
            let mut tags = 0.;
            if let Some(id) = row.item {
                let alpha = if row.blocker.is_none() { 1. } else { 0.5 };
                self.item_icon(id, left - 4., ry + 3., 23., alpha);
                left += 24.;
                let right = if row.blocker.is_some() { 232. } else { 26. };
                tags = self.rare_ex(id, x + w - right, ry + 20.);
            }
            let label = self.fit(&row.label, 15., false, w - room - (left - x - 42.) - tags);
            self.text(&label, left, ry + 20., 15., rgb, false);
            if let Some(b) = &row.blocker {
                let b = self.fit(b, 11.5, true, 200.);
                self.text_right(&b, x + w - 22., ry + 19., 11.5, TEXT_DIM, true);
            }
            if row.blocker.is_none() {
                self.hit(x + 30., ry, w - 48., 29., Hit::PassageAction(row.id));
            }
        }
        if first > 0 {
            self.text_right("\u{25b2}", x + w - 8., ly + 12., 10., TEXT_GOLD, false);
        }
        if first + shown < rows.len() {
            self.text_right(
                "\u{25bc}",
                x + w - 8.,
                ly + shown as f32 * 32. - 6.,
                10.,
                TEXT_GOLD,
                false,
            );
        }
        let by = y + h - 40.;
        if !rows.is_empty() {
            self.text(
                &format!(
                    "{} of {}   Up/Down Select   Enter Choose",
                    selected + 1,
                    rows.len()
                ),
                x + 18.,
                by + 18.,
                12.,
                TEXT_DIM,
                true,
            );
        }
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            28.,
            Some(Hit::PassageClose),
            false,
        );
        // The card of the item under the pointer, else of the chosen row.
        let pointed = rows
            .iter()
            .find(|r| r.item.is_some() && self.hover == Some(Hit::PassageAction(r.id)));
        if let Some(id) = pointed.or(rows.get(selected)).and_then(|r| r.item) {
            let card = (x + w + 8.).min(self.w - CARD - 4.);
            self.stats_card(id, None, card, y, CARD);
        }
    }

    /// The Synthesis menu (`Modal::Synthesis`): [`Self::warp`] in small
    /// rows, so a recipe and its actions show at once.
    pub(super) fn synthesis(&mut self, model: &Model) {
        let Some(Modal::Synthesis {
            title,
            lines,
            rows,
            selected,
        }) = &model.modal
        else {
            return;
        };
        const PITCH: f32 = crate::game::SYNTHESIS_PITCH;
        const WIDTH: f32 = 560.;
        const SIZE: f32 = 12.;
        const FOOT: f32 = 38.;
        let text: Vec<String> = lines.iter().take(3).cloned().collect();
        let wrapped = text
            .iter()
            .map(|l| self.wrap(l, 11.5, WIDTH - 36.).len())
            .sum::<usize>()
            .min(5);
        let head = 48. + wrapped as f32 * 11.5 * 1.35;
        let room = ((self.h - 16. - head - FOOT) / PITCH) as usize;
        let shown = rows
            .len()
            .clamp(4, crate::game::SYNTHESIS_ROWS)
            .min(room.max(4));
        let h = head + shown as f32 * PITCH + FOOT;
        let (x, y, w) = self.place(WIDTH, h);
        self.window(x, y, w, h, title);
        self.paragraph(&text, x + 18., y + 46., w - 36., 11.5, TEXT, 5);
        let selected = usize::from(*selected).min(rows.len().saturating_sub(1));
        let first = selected
            .saturating_sub(shown - 1)
            .min(rows.len().saturating_sub(shown));
        let ly = y + head;
        for (slot, (i, row)) in rows.iter().enumerate().skip(first).take(shown).enumerate() {
            let ry = ly + slot as f32 * PITCH;
            if i == selected {
                self.selected_row(x + 26., ry, w - 44., PITCH - 1.);
            }
            // A refusal stands at the right, at most two fifths of the row.
            let reason = row
                .blocker
                .as_ref()
                .map(|b| self.fit(b, 10.5, true, (w - 62.) * 0.4));
            let taken = reason
                .as_ref()
                .map_or(0., |b| self.width(b, 10.5, true) + 12.);
            let label = self.fit(&row.label, SIZE, false, w - 62. - taken);
            let rgb = if reason.is_none() { TEXT } else { TEXT_DIM };
            self.text(&label, x + 36., ry + 14., SIZE, rgb, false);
            match reason {
                Some(b) => self.text_right(&b, x + w - 22., ry + 14., 10.5, TEXT_DIM, true),
                None => self.hit(x + 26., ry, w - 44., PITCH - 1., Hit::PassageAction(row.id)),
            }
        }
        for (more, at, mark) in [
            (first > 0, ly + 10., "\u{25b2}"),
            (
                first + shown < rows.len(),
                ly + shown as f32 * PITCH - 6.,
                "\u{25bc}",
            ),
        ] {
            if more {
                self.text_right(mark, x + w - 8., at, 9., TEXT_GOLD, false);
            }
        }
        let by = y + h - 32.;
        if !rows.is_empty() {
            self.text(
                &format!(
                    "{} of {}   Up/Down Select   Enter Choose",
                    selected + 1,
                    rows.len()
                ),
                x + 18.,
                by + 16.,
                11.,
                TEXT_DIM,
                true,
            );
        }
        self.button(
            "Close",
            x + w - 118.,
            by,
            100.,
            24.,
            Some(Hit::PassageClose),
            false,
        );
    }

    /// re826: paid passages (the Kazham airship service).
    pub(super) fn passage(&mut self, model: &Model) {
        let Some(Modal::Passage {
            title,
            status,
            choices,
            close,
        }) = &model.modal
        else {
            return;
        };
        let h = 420.;
        let (x, y, w) = self.place(620., h);
        self.window(x, y, w, h, title);
        let mut ly = y + 54.;
        for line in status.iter().take(3) {
            ly = self.paragraph(
                std::slice::from_ref(line),
                x + 18.,
                ly,
                w - 36.,
                13.,
                TEXT,
                3,
            ) + 6.;
        }
        let cy = (ly + 8.).max(y + 200.);
        for (i, c) in choices.iter().take(3).enumerate() {
            let ry = cy + i as f32 * 52.;
            self.button(
                &c.label,
                x + 18.,
                ry,
                w - 36.,
                28.,
                c.blocker.is_none().then_some(Hit::PassageAction(c.id)),
                false,
            );
            if let Some(b) = &c.blocker {
                let b = self.fit(b, 11.5, true, w - 44.);
                self.text(&b, x + 24., ry + 42., 11.5, TEXT_DIM, true);
            }
        }
        self.button(
            close,
            x + 18.,
            y + h - 40.,
            w - 36.,
            28.,
            Some(Hit::PassageClose),
            false,
        );
    }

    /// re826: the travel list.
    pub(super) fn travel(&mut self, model: &Model) {
        let Some(Modal::Travel {
            destinations,
            current,
            selected,
            journey,
            progress,
            cancellable,
            error,
        }) = &model.modal
        else {
            return;
        };
        let h = 440.;
        let (x, y, w) = self.place(620., h);
        self.window(x, y, w, h, "Travel");
        let intro = if *journey {
            "Travel carries your character and saves your journey."
        } else {
            "Choose an area, then create or continue your character."
        };
        self.text(intro, x + 18., y + 54., 13., TEXT_DIM, true);
        for (i, name) in destinations.iter().take(8).enumerate() {
            let ry = y + 70. + i as f32 * 30.;
            if i == *selected {
                self.selected_row(x + 30., ry, w - 48., 27.);
            }
            let name = self.fit(name, 15., false, w - 170.);
            self.text(&name, x + 42., ry + 19., 15., TEXT, false);
            if i == *current {
                self.text_right("Current", x + w - 24., ry + 18., 12., TEXT_GOLD, true);
            }
            if progress.is_none() {
                self.hit(x + 30., ry, w - 48., 27., Hit::TravelChoose(i));
            }
        }
        let message = progress
            .clone()
            .or_else(|| error.clone())
            .unwrap_or_else(|| {
                if *journey {
                    "Finish combat and close dialogue before travelling.".into()
                } else {
                    "Up/Down selects. Enter opens. Esc returns.".into()
                }
            });
        self.paragraph(&[message], x + 18., y + 330., w - 36., 12.5, TEXT_GOLD, 3);
        let open = if selected == current {
            "Return"
        } else if *journey {
            "Travel"
        } else {
            "Open area"
        };
        self.button(
            open,
            x + 18.,
            y + h - 40.,
            150.,
            28.,
            (progress.is_none() && *selected < destinations.len()).then_some(Hit::TravelOpen),
            false,
        );
        self.button(
            if progress.is_some() { "Cancel" } else { "Back" },
            x + w - 138.,
            y + h - 40.,
            120.,
            28.,
            (progress.is_none() || *cancellable).then_some(Hit::TravelClose),
            false,
        );
    }

    /// re826: the Trust list as its own window: the alter egos, then the
    /// character companions with their role preset, then "Release all".
    pub(super) fn trust_list(&mut self, list: &crate::field::ActionList) {
        let rows_shown = list.rows.len().clamp(6, 12);
        let row_h = 34.;
        let (x, y, w) = (24., 34., 500.);
        let h = 44. + rows_shown as f32 * row_h + 96.;
        self.window(x, y, w, h, "Trust");
        let called = list
            .rows
            .iter()
            .filter(|r| r.label.ends_with("(in party)"))
            .count();
        self.text_right(
            &format!("In party: {called}"),
            x + w - 16.,
            y + 22.,
            13.,
            TEXT_GOLD,
            true,
        );
        let selected = list.selected.min(list.rows.len().saturating_sub(1));
        let top = selected.saturating_sub(rows_shown - 1);
        let mut heading: Option<u8> = None;
        let s = self.s;
        for (i, row) in list.rows.iter().enumerate().skip(top).take(rows_shown) {
            let ry = y + 40. + (i - top) as f32 * row_h;
            let companion = row.label.starts_with("Companion: ");
            let release = !companion
                && row
                    .details
                    .first()
                    .is_some_and(|d| d.starts_with("Every alter ego"));
            let section = if companion {
                1
            } else if release {
                2
            } else {
                0
            };
            // A thin rule between the alter egos, the companions and the
            // release row.
            if heading.is_some_and(|h| h != section) {
                self.rule_at(x + 40., ry - 1., w - 80.);
            }
            heading = Some(section);
            if i == selected {
                self.selected_row(x + 22., ry, w - 34., row_h - 3.);
            }
            self.pick(x + 22., ry, w - 34., row_h - 3., Pick::ListRow(row.id));
            let name = row.label.trim_start_matches("Companion: ");
            let in_party = name.ends_with("(in party)");
            let name = name.trim_end_matches("(in party)").trim_end();
            // A badge: the job's initials disc, gold when in the party.
            let (cx, cy) = (self.u(x + 40.), self.u(ry + row_h / 2. - 1.));
            let hue: [u8; 3] = if release {
                [180, 70, 60]
            } else if companion {
                [92, 150, 210]
            } else {
                [120, 176, 96]
            };
            disc(
                self.canvas(),
                cx,
                cy,
                11. * s,
                with_alpha(hue, 235),
                with_alpha(hue.map(|c| c / 2), 235),
            );
            ring(
                self.canvas(),
                cx,
                cy,
                11. * s,
                if in_party { 2. * s } else { s },
                if in_party { [255, 220, 130, 255] } else { GOLD },
            );
            let rgb = if row.blocker.is_some() && !in_party {
                TEXT_DIM
            } else {
                TEXT
            };
            let n = self.fit(name, 15., false, 220.);
            self.text(&n, x + 60., ry + 15., 15., rgb, false);
            let detail = row
                .details
                .first()
                .map(|d| d.split(" | ").next().unwrap_or("").to_string())
                .unwrap_or_default();
            let detail = self.fit(&detail, 11., true, 220.);
            self.text(&detail, x + 60., ry + 28., 11., TEXT_DIM, true);
            let role_arrows = companion && i == selected && !in_party;
            if in_party {
                self.text_right(
                    "In party",
                    x + w - 20.,
                    ry + 21.,
                    12.,
                    [150, 226, 140],
                    true,
                );
            } else if let Some(b) = row.blocker.as_ref().filter(|_| !role_arrows) {
                let b = self.fit(b, 11., true, 170.);
                self.text_right(&b, x + w - 20., ry + 21., 11., TEXT_DIM, true);
            }
            // A companion's role preset arrows (the keys' Left/Right).
            if role_arrows {
                let role = row
                    .details
                    .first()
                    .and_then(|d| d.split(" | ").find(|p| p.starts_with("role ")))
                    .map(|p| {
                        p.trim_start_matches("role ")
                            .trim_end_matches(" (Left/Right)")
                            .to_string()
                    });
                if let Some(role) = role {
                    let rx = x + w - 150.;
                    self.pick_button(
                        "\u{2039}",
                        (rx, ry + 5., 22., 21.),
                        Pick::ListAdjust(row.id, false),
                    );
                    self.text_centre(&role, rx + 50., ry + 20., 12., TEXT_GOLD, false);
                    self.pick_button(
                        "\u{203a}",
                        (rx + 78., ry + 5., 22., 21.),
                        Pick::ListAdjust(row.id, true),
                    );
                }
            }
        }
        let dy = y + 44. + rows_shown as f32 * row_h + 2.;
        self.rule_at(x + 10., dy, w - 20.);
        if let Some(row) = list.rows.get(selected) {
            let mut lines = row.details.clone();
            if let Some(b) = &row.blocker {
                lines.push(b.clone());
            }
            self.paragraph(&lines, x + 16., dy + 20., w - 32., 12.5, TEXT, 3);
        }
        self.text(
            "Enter Call/Release   \u{2190}\u{2192} Role   1\u{2013}0 Hotbar",
            x + 16.,
            y + h - 12.,
            12.,
            TEXT_DIM,
            true,
        );
        self.pick_button("Back", (x + w - 76., y + h - 30., 60., 22.), Pick::Back);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stated_values_read_owned_description_numbers() {
        assert_eq!(
            stated_values("DEF:12 HP+10 STR-1\nMP+5%"),
            vec![("DEF".into(), 12), ("HP".into(), 10), ("STR".into(), -1)]
        );
        assert_eq!(
            stated_values("DMG:5 Delay:240 Accuracy+3"),
            vec![
                ("DMG".into(), 5),
                ("Delay".into(), 240),
                ("Accuracy".into(), 3)
            ]
        );
        assert!(stated_values("A plain wing.").is_empty());
        // Less delay is better; less of anything else is not.
        assert_eq!(improves("Delay", 240, 224), Some(true));
        assert_eq!(improves("Delay", 224, 240), Some(false));
        assert_eq!(improves("Delay", 0, 240), None);
        assert_eq!(improves("DMG", 10, 12), Some(true));
        assert_eq!(improves("HP", 5, 0), Some(false));
        assert_eq!(improves("DEF", 3, 3), None);
        let rows = compare("DEF:10 HP+5", "DEF:12 MP+3");
        assert_eq!(
            rows,
            vec![
                ("DEF".into(), 10, 12),
                ("HP".into(), 5, 0),
                ("MP".into(), 0, 3)
            ]
        );
    }
}
