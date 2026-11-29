//! re886: the character select (and its delete confirmation) in both
//! interface styles. Classic keeps the owned lobby records (`bgnamese`,
//! `dbnamese`, `acnamese`, `lobyhelp`, `ptc9dele`) and adds what the
//! original draws in code: the highlighted character's details in a framed
//! panel, names fitted to their slots, the help text in the help bar.
//! Modern is the engine's own Modern style (`ui::modern::draw`: translucent
//! panels with gold trim, a gold selection bar, chevrons); no other game's
//! art. Layout maths here is pure so tests can check it at every size.
use super::{
    hit_rect, window_rect, RosterRow, TitleHit, TitleHud, DETAIL, SELECTED, TEXT, WARNING,
};
use crate::game::Rect;
use crate::layout::{LayoutArt, Look, Transform};
use crate::modern::draw::{self, R};

/// The roster's most characters (`world_host::roster::MAX_CHARACTERS`).
pub const SLOTS: usize = 8;

/// The longest prefix of `text` that fits `max` px followed by `ellipsis`,
/// or `text` itself when it fits. `width` measures a string.
pub fn elide(text: &str, max: f32, ellipsis: &str, width: impl Fn(&str) -> f32) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        let mut next = out.clone();
        next.push(c);
        next.push_str(ellipsis);
        if width(&next) > max {
            break;
        }
        out.push(c);
    }
    out.push_str(ellipsis);
    out
}

/// The hint's "Key action" segments ("Up/Down choose | Enter play").
pub fn hint_segments(hint: &str) -> Vec<(String, String)> {
    hint.split(" | ")
        .filter(|s| !s.trim().is_empty())
        .map(|s| match s.trim().split_once(' ') {
            Some((key, action)) => (key.to_string(), action.to_string()),
            None => (s.trim().to_string(), String::new()),
        })
        .collect()
}

/// Where the Modern character select puts everything (physical pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectLayout {
    /// UI scale (1.0 at 1280x720).
    pub s: f32,
    /// The heading's baseline origin.
    pub heading: (f32, f32),
    /// The character list panel and its [`SLOTS`] rows.
    pub list: R,
    pub rows: Vec<R>,
    /// The highlighted character's card.
    pub card: R,
    /// The key-hint bar along the bottom.
    pub hints: R,
    /// The status message's baseline (between the panels and the hints).
    pub message_y: f32,
    /// re902: the character stage right of the card (ENGINE staging),
    /// when the layout leaves room for the selected character's model.
    pub stage: Option<R>,
}

/// Authored Modern layout: a list panel and a detail card side by side,
/// centred as one block, with the heading above and the hints below.
pub fn select_layout(screen: (u32, u32)) -> SelectLayout {
    select_layout_staged(screen, false)
}

/// re902: the character stage's width at UI scale 1.
pub const STAGE_W: f32 = 300.;

/// [`select_layout`]; `staged` also leaves a character stage
/// ([`STAGE_W`] wide, the panels' height plus the heading's) right of the
/// card, the three centred as one group.
pub fn select_layout_staged(screen: (u32, u32), staged: bool) -> SelectLayout {
    let (w, h) = (screen.0.max(1) as f32, screen.1.max(1) as f32);
    let s = (w / 1280.).min(h / 720.).clamp(0.4, 4.);
    let (list_w, card_w, gap) = (440. * s, 400. * s, 24. * s);
    let row_h = 52. * s;
    let pad = 10. * s;
    let panel_h = SLOTS as f32 * row_h + 2. * pad;
    let block_w = list_w + gap + card_w;
    let stage_w = if staged { STAGE_W * s } else { 0. };
    let group_w = block_w + if staged { gap + stage_w } else { 0. };
    let x0 = ((w - group_w) / 2.).max(0.);
    // Heading 46 px above the panels, hints 56 px below; centred vertically.
    let block_h = 46. * s + panel_h + 92. * s;
    let top = ((h - block_h) / 2.).max(0.) + 46. * s;
    let list = R::new(x0, top, list_w, panel_h);
    let rows = (0..SLOTS)
        .map(|i| {
            R::new(
                list.x + pad,
                list.y + pad + i as f32 * row_h,
                list.w - 2. * pad,
                row_h - 4. * s,
            )
        })
        .collect();
    let card = R::new(x0 + list_w + gap, top, card_w, panel_h);
    let hints_h = 34. * s;
    let hints = R::new(
        x0,
        (top + panel_h + 52. * s).min(h - hints_h - 4. * s),
        block_w,
        hints_h,
    );
    let stage = staged.then(|| {
        R::new(
            card.x + card.w + gap,
            top - 46. * s,
            stage_w,
            panel_h + 46. * s,
        )
    });
    SelectLayout {
        s,
        heading: (x0 + 4. * s, top - 16. * s),
        list,
        rows,
        card,
        hints,
        message_y: top + panel_h + 32. * s,
        stage,
    }
}

/// re902: the Classic character stage: over the slot list, from its left
/// edge to the screen's right margin and from the top margin to just above
/// its first slot (`list` is the first slot's x, y; `unit` the owned
/// layout's scale, x and y).
pub fn classic_stage(list: (f32, f32), screen_w: f32, unit: (f32, f32)) -> Option<R> {
    let (sx, sy) = unit;
    let x = list.0;
    let y = 10. * sy;
    let w = screen_w - 12. * sx - x;
    let h = list.1 - 10. * sy - y;
    (w > 40. * sx && h > 80. * sy).then(|| R::new(x, y, w, h))
}

/// re902: where the model's feet stand in a stage (fraction of its height).
pub const STAGE_FLOOR: f32 = 0.94;

/// re902 (ENGINE): a soft elliptical floor shadow under the stage's model.
pub fn stage_floor(c: &mut crate::hud::Canvas, stage: R) {
    let (cx, cy) = (stage.x + stage.w / 2., stage.y + stage.h * STAGE_FLOOR);
    let (rx, ry) = (stage.h * 0.2, stage.h * 0.035);
    let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
    let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 1. {
                let a = (1. - d).powf(1.5);
                draw::put(c, x, y, [0, 0, 0, 255], a * 0.55);
            }
        }
    }
}

fn rect(r: R) -> Rect {
    r.rect()
}

/// Classic: how far (window px) the owned slot list must rise so its last
/// slot's bottom clears the help bar's top by `margin` (0 when it does).
/// The owned `dbnamese` puts the eighth slot 4 design px into `lobyhelp`.
pub fn list_lift(last_slot_bottom: f32, help_top: f32, margin: f32) -> f32 {
    (last_slot_bottom + margin - help_top).max(0.)
}

impl TitleHud {
    /// Classic character select from the owned lobby records, with the
    /// heading and hint in the help bar. `live` false is the screen behind
    /// the delete confirmation (no cursor, hits or details panel).
    pub(super) fn classic_select(
        &mut self,
        layout: &LayoutArt,
        rows: &[RosterRow],
        cursor: usize,
        help: (&str, &str),
        live: bool,
        size: (u32, u32),
    ) {
        let (Some(bg), Some(m)) = (layout.menu("bgnamese"), layout.menu("dbnamese")) else {
            return;
        };
        let bt = Transform::fit(bg.space, size);
        // re886: over the title's live scenery (as the title itself), under
        // a veil so the text reads; else the owned backdrop as before.
        let bare = self.scenery;
        if bare {
            self.canvas.pixels.fill(0);
            self.scenery_shown = true;
            let full = R::new(0., 0., size.0 as f32, size.1 as f32);
            draw::fill_round(
                &mut self.canvas,
                full,
                0.,
                [10, 11, 18, 150],
                [10, 11, 18, 190],
            );
        }
        layout.paint_menu(&mut self.canvas, bg, bt, |_| Look {
            bare,
            ..Look::default()
        });
        self.menu_subtitle(layout, bg, bt);
        let helpbar = layout.menu("lobyhelp");
        let help_text = help;
        let mut t = Transform::fit(m.space, size);
        let order = m.tab_order();
        if let (Some(help), Some(&last)) = (helpbar, order.get(SLOTS - 1)) {
            let hr = window_rect(help, Transform::fit(help.space, size), 0);
            let slot = window_rect(m, t, last);
            t.oy -= list_lift(slot.1 + slot.3, hr.1, 2. * t.sy);
        }
        if let Some(help) = helpbar {
            layout.paint_menu(
                &mut self.canvas,
                help,
                Transform::fit(help.space, size),
                |_| Look::default(),
            );
        }
        let focus = order.get(cursor).copied().filter(|_| !rows.is_empty());
        layout.paint_menu(&mut self.canvas, m, t, |i| {
            Look {
                focused: Some(i) == focus,
                // re886: the roster holds eight; the owned second column
                // stays as the original's unused slots, dimmed.
                dim: i > 0 && !order.iter().take(SLOTS).any(|&o| o == i),
                ..Look::default()
            }
        });
        if let Some(f) = focus.filter(|_| live) {
            layout.paint_cursor(&mut self.canvas, m, t, f, 0);
        }
        for (k, row) in rows.iter().enumerate().take(SLOTS) {
            let Some(&e) = order.get(k) else {
                break;
            };
            let r = window_rect(m, t, e);
            if live {
                self.hits.push((hit_rect(r), TitleHit::Row(k)));
            }
            let color = if k == cursor { SELECTED } else { TEXT };
            // re886: a long name shrinks a little, then elides, inside the
            // slot's plate (between its end caps).
            let (name, size) = self.fit_shrink(&row.name, r.3 * 0.78, 0.8, r.2 * 0.8);
            self.text(&name, r.0 + r.2 * 0.1, r.1 + r.3 * 0.8, size, color);
        }
        if let Some(ac) = layout.menu("acnamese") {
            layout.paint_menu(&mut self.canvas, ac, Transform::fit(ac.space, size), |_| {
                Look::default()
            });
        }
        // The details panel: left of the list, under the logo.
        let first = order.first().map(|&e| window_rect(m, t, e));
        let last = order.get(SLOTS - 1).map(|&e| window_rect(m, t, e));
        if let (Some(first), Some(last)) = (first, last) {
            let (x, y) = bt.point(20., 156.);
            let w = first.0 - 14. * bt.sx - x;
            let h = (last.1 + last.3 - y).max(120. * bt.sy);
            if live && w > 60. * bt.sx {
                self.classic_info(rows.get(cursor), (x, y, w, h), bt.sy);
            }
            // re902: the selected character's stage over the list.
            if live && self.character_stage && rows.get(cursor).is_some() {
                self.stage = classic_stage((first.0, first.1), size.0 as f32, (bt.sx, bt.sy));
                if let Some(stage) = self.stage {
                    stage_floor(&mut self.canvas, stage);
                }
            }
        }
        if let Some(help) = helpbar {
            let (heading, hint) = help_text;
            let hr = window_rect(help, Transform::fit(help.space, size), 0);
            let unit = hr.3;
            self.text(
                heading,
                hr.0 + 24. * bt.sx,
                hr.1 + hr.3 * 0.72,
                unit * 0.6,
                TEXT,
            );
            let after = hr.0 + 24. * bt.sx + self.measure(heading, unit * 0.6) + 24. * bt.sx;
            self.classic_hint(hint, hr, after);
        }
    }
    /// The ellipsis this font draws ("..." when it has no single glyph).
    pub(super) fn ellipsis(&self) -> String {
        if self.font.is_owned() && self.font.draws(crate::field::ELLIPSIS) {
            crate::field::ELLIPSIS.to_string()
        } else if self.font.draws('…') {
            "…".to_string()
        } else {
            "...".to_string()
        }
    }
    /// `text` fitted to `max` px at `size`.
    pub(super) fn fit(&self, text: &str, size: f32, max: f32) -> String {
        let dots = self.ellipsis();
        elide(text, max, &dots, |t| self.measure(t, size))
    }
    /// The largest size up to `size` (down to `min_frac` of it) at which
    /// `text` fits `max`; below that the text is elided at the smallest.
    pub(super) fn fit_shrink(
        &self,
        text: &str,
        size: f32,
        min_frac: f32,
        max: f32,
    ) -> (String, f32) {
        let width = self.measure(text, size);
        if width <= max {
            return (text.to_string(), size);
        }
        let small = (size * max / width.max(1.)).max(size * min_frac);
        (self.fit(text, small, max), small)
    }
    /// Text with a one-pixel dark shadow (Modern).
    fn shadowed(&mut self, text: &str, x: f32, y: f32, size: f32, color: [u8; 3], s: f32) {
        let o = (s).max(1.).round();
        self.text_quiet(text, x + o, y + o, size, [0, 0, 0]);
        self.text(text, x, y, size, color);
    }
    /// Classic: the highlighted character's details, framed (the original
    /// draws this panel in code; it has no owned record).
    pub(super) fn classic_info(
        &mut self,
        row: Option<&RosterRow>,
        frame: (f32, f32, f32, f32),
        unit: f32,
    ) {
        let (x, y, w, max_h) = frame;
        let lines = row.map_or(2, |r| info_rows(r).len());
        let h = (28. * unit + lines as f32 * 15. * unit + 14. * unit).min(max_h);
        let win = self.window(x, y, w, h, unit / 1.5);
        let pad = 10. * unit;
        let (x, w) = (win.x as f32 + pad, win.w as f32 - 2. * pad);
        let mut y = win.y as f32 + pad + 14. * unit;
        let Some(row) = row else {
            self.text("No characters yet.", x, y, 12. * unit, TEXT);
            self.text(
                "Choose Create Character on the title.",
                x,
                y + 18. * unit,
                10. * unit,
                DETAIL,
            );
            return;
        };
        let (name, size) = self.fit_shrink(&row.name, 16. * unit, 0.7, w);
        self.text(&name, x, y, size, SELECTED);
        y += 8. * unit;
        let label_w = 46. * unit;
        for (label, value) in info_rows(row) {
            y += 15. * unit;
            self.text(label, x, y, 10. * unit, DETAIL);
            let value = self.fit(&value, 11. * unit, w - label_w);
            self.text(&value, x + label_w, y, 11. * unit, TEXT);
        }
    }
    /// Classic: the hint right-aligned inside the help bar `bar`.
    pub(super) fn classic_hint(&mut self, hint: &str, bar: (f32, f32, f32, f32), left: f32) {
        let size = bar.3 * 0.42;
        let room = (bar.0 + bar.2 - left - 16. * size / 10.).max(0.);
        let text = self.fit(hint, size, room);
        let width = self.measure(&text, size);
        let x = bar.0 + bar.2 - width - bar.3 * 0.5;
        self.text(&text, x.max(left), bar.1 + bar.3 * 0.68, size, DETAIL);
        self.hint_drawn = true;
    }
    /// Modern: the character select over the scenery (or the backdrop).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn modern_roster(
        &mut self,
        heading: &str,
        rows: &[RosterRow],
        cursor: usize,
        hint: &str,
        message: Option<&str>,
        screen: (u32, u32),
        live: bool,
    ) -> SelectLayout {
        let l = select_layout_staged(screen, self.character_stage);
        let s = l.s;
        self.modern_backdrop(screen);
        let warn = heading.starts_with("Delete");
        self.shadowed(
            heading,
            l.heading.0,
            l.heading.1,
            24. * s,
            if warn { WARNING } else { draw::TEXT_GOLD },
            s,
        );
        let count = format!("{} / {SLOTS}", rows.len());
        let cw = self.measure(&count, 15. * s);
        self.shadowed(
            &count,
            l.list.x + l.list.w - cw - 6. * s,
            l.heading.1,
            15. * s,
            draw::TEXT_DIM,
            s,
        );
        draw::rule(
            &mut self.canvas,
            l.heading.0,
            l.heading.1 + 8. * s,
            l.list.w + l.card.w + 24. * s - 8. * s,
            s,
        );
        draw::panel(&mut self.canvas, l.list, s);
        draw::panel(&mut self.canvas, l.card, s);
        for (i, r) in l.rows.clone().into_iter().enumerate() {
            let Some(row) = rows.get(i) else {
                // An empty slot: a faint bar and a dim label.
                draw::stroke_round(&mut self.canvas, r, 3. * s, 1., [196, 160, 92, 60]);
                self.text(
                    "Empty slot",
                    r.x + 34. * s,
                    r.y + r.h * 0.62,
                    15. * s,
                    draw::TEXT_DIM,
                );
                continue;
            };
            let chosen = i == cursor && live;
            if chosen {
                draw::selection(&mut self.canvas, r, s);
                draw::pointer(&mut self.canvas, r.x + 8. * s, r.y + r.h / 2., s);
            } else if i == cursor {
                draw::stroke_round(&mut self.canvas, r, 3. * s, (1. * s).max(1.), draw::GOLD);
            }
            self.hits.push((rect(r), TitleHit::Row(i)));
            let x = r.x + 34. * s;
            let right = r.x + r.w - 12. * s;
            // Race at the right of the name line; the name takes the rest.
            let body_w = self.measure(&row.body, 13. * s);
            let name_max = (right - x - body_w - 16. * s).max(r.w * 0.4);
            let (name, size) = self.fit_shrink(&row.name, 19. * s, 0.75, name_max);
            let top = r.y + r.h * 0.45;
            self.text(
                &name,
                x,
                top,
                size,
                if chosen { [255, 246, 222] } else { draw::TEXT },
            );
            self.text(
                &row.body,
                right - body_w,
                top,
                13. * s,
                if chosen { draw::TEXT } else { draw::TEXT_DIM },
            );
            let job = self.fit(&row.job, 14. * s, right - x);
            self.text(
                &job,
                x,
                r.y + r.h * 0.85,
                14. * s,
                if chosen {
                    draw::TEXT_GOLD
                } else {
                    draw::TEXT_DIM
                },
            );
        }
        self.modern_card(rows.get(cursor), l.card, s);
        // re902: the selected character's stage (ENGINE): a panel in the
        // Modern style with a floor shadow; the model is drawn over it.
        if let Some(stage) = l.stage {
            draw::panel(&mut self.canvas, stage, s);
            if live && rows.get(cursor).is_some() {
                let inner = stage.inset(8. * s);
                stage_floor(&mut self.canvas, inner);
                self.stage = Some(inner);
            }
        }
        if let Some(message) = message {
            let width = self.measure(message, 15. * s);
            let x = (screen.0 as f32 - width) / 2.;
            self.shadowed(message, x.max(8. * s), l.message_y, 15. * s, WARNING, s);
            self.message_drawn = true;
        }
        self.modern_hints(hint, l.hints, s);
        l
    }
    /// Modern: the card of `row` (or the empty-roster note).
    fn modern_card(&mut self, row: Option<&RosterRow>, card: R, s: f32) {
        let x = card.x + 22. * s;
        let w = card.w - 44. * s;
        let Some(row) = row else {
            self.text(
                "No characters yet.",
                x,
                card.y + 48. * s,
                20. * s,
                draw::TEXT,
            );
            self.text(
                "Choose Create Character on the title.",
                x,
                card.y + 76. * s,
                15. * s,
                draw::TEXT_DIM,
            );
            return;
        };
        let (name, size) = self.fit_shrink(&row.name, 30. * s, 0.6, w);
        self.shadowed(&name, x, card.y + 50. * s, size, draw::TEXT_GOLD, s);
        draw::rule(
            &mut self.canvas,
            x - 6. * s,
            card.y + 66. * s,
            w + 12. * s,
            s,
        );
        let label_w = 112. * s;
        let mut y = card.y + 104. * s;
        for (label, value) in info_rows(row) {
            self.text(label, x, y, 14. * s, draw::TEXT_DIM);
            let value = self.fit(&value, 17. * s, w - label_w);
            self.text(&value, x + label_w, y, 17. * s, draw::TEXT);
            y += 38. * s;
        }
    }
    /// Modern: key caps and actions centred in a thin bar.
    pub(super) fn modern_hints(&mut self, hint: &str, bar: R, s: f32) {
        let segments = hint_segments(hint);
        if segments.is_empty() {
            return;
        }
        let (key_size, act_size) = (14. * s, 15. * s);
        let cap_pad = 7. * s;
        let gap = 22. * s;
        let widths: Vec<(f32, f32)> = segments
            .iter()
            .map(|(k, a)| {
                (
                    self.measure(k, key_size) + 2. * cap_pad,
                    self.measure(a, act_size),
                )
            })
            .collect();
        let total: f32 = widths.iter().map(|(k, a)| k + 6. * s + a).sum::<f32>()
            + gap * (segments.len() - 1) as f32;
        draw::fill_round(
            &mut self.canvas,
            bar,
            bar.h / 2.,
            [8, 7, 6, 150],
            [8, 7, 6, 150],
        );
        let mut x = bar.x + ((bar.w - total) / 2.).max(8. * s);
        let cap_h = bar.h - 10. * s;
        let cap_y = bar.y + 5. * s;
        for ((key, action), (kw, aw)) in segments.iter().zip(widths) {
            let cap = R::new(x, cap_y, kw, cap_h);
            draw::fill_round(
                &mut self.canvas,
                cap,
                4. * s,
                [60, 48, 26, 220],
                [34, 27, 15, 220],
            );
            draw::stroke_round(&mut self.canvas, cap, 4. * s, (1. * s).max(1.), draw::GOLD);
            let base = cap_y + cap_h * 0.72;
            self.text(key, x + cap_pad, base, key_size, draw::TEXT_GOLD);
            x += kw + 6. * s;
            self.text(action, x, base, act_size, draw::TEXT);
            x += aw + gap;
        }
        self.hint_drawn = true;
    }
    /// Modern: the delete confirmation over the dimmed list.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn modern_confirm(
        &mut self,
        question: &str,
        detail: &[String],
        yes: bool,
        rows: &[RosterRow],
        cursor: usize,
        hint: &str,
        screen: (u32, u32),
    ) {
        let l = self.modern_roster("Delete Character", rows, cursor, "", None, screen, false);
        // The list's own hits belong to the screen behind.
        self.hits.clear();
        let s = l.s;
        let (w, h) = (screen.0 as f32, screen.1 as f32);
        draw::fill_round(
            &mut self.canvas,
            R::new(0., 0., w, h),
            0.,
            [0, 0, 0, 120],
            [0, 0, 0, 120],
        );
        let pw = (540. * s).min(w - 16. * s);
        let ph = 136. * s + detail.len() as f32 * 22. * s;
        let p = R::new((w - pw) / 2., (h - ph) / 2., pw, ph);
        // Opaque enough that the card behind does not read through.
        draw::fill_round(
            &mut self.canvas,
            p,
            5. * s,
            [16, 14, 11, 240],
            [8, 7, 6, 240],
        );
        draw::panel(&mut self.canvas, p, s);
        let x = p.x + 26. * s;
        let q = self.fit(question, 24. * s, pw - 52. * s);
        self.shadowed(&q, x, p.y + 42. * s, 24. * s, WARNING, s);
        draw::rule(&mut self.canvas, x - 6. * s, p.y + 54. * s, pw - 40. * s, s);
        let mut y = p.y + 58. * s;
        for line in detail {
            y += 22. * s;
            let line = self.fit(line, 15. * s, pw - 48. * s);
            self.text(&line, x, y, 15. * s, draw::TEXT_DIM);
        }
        let bw = 150. * s;
        let bh = 36. * s;
        let by = p.y + ph - bh - 18. * s;
        for (i, (label, hit)) in [("Delete", TitleHit::Yes), ("Cancel", TitleHit::No)]
            .into_iter()
            .enumerate()
        {
            let bx = p.x + pw / 2. + if i == 0 { -bw - 10. * s } else { 10. * s };
            let b = R::new(bx, by, bw, bh);
            let chosen = (hit == TitleHit::Yes) == yes;
            if chosen {
                draw::selection(&mut self.canvas, b, s);
            } else {
                draw::fill_round(
                    &mut self.canvas,
                    b,
                    3. * s,
                    [30, 26, 20, 220],
                    [16, 14, 11, 220],
                );
                draw::stroke_round(
                    &mut self.canvas,
                    b,
                    3. * s,
                    (1. * s).max(1.),
                    draw::GOLD_DARK,
                );
            }
            let lw = self.measure(label, 17. * s);
            self.text(
                label,
                bx + (bw - lw) / 2.,
                by + bh * 0.68,
                17. * s,
                if chosen { [255, 246, 222] } else { draw::TEXT },
            );
            self.hits.push((rect(b), hit));
        }
        self.modern_hints(hint, l.hints, s);
    }
    /// Modern: the scenery shows through a soft veil; without it, a dark
    /// vertical gradient.
    fn modern_backdrop(&mut self, screen: (u32, u32)) {
        let full = R::new(0., 0., screen.0 as f32, screen.1 as f32);
        if self.scenery {
            self.canvas.pixels.fill(0);
            self.scenery_shown = true;
            draw::fill_round(&mut self.canvas, full, 0., [6, 6, 10, 120], [4, 4, 8, 190]);
        } else {
            draw::fill_round(
                &mut self.canvas,
                full,
                0.,
                [22, 20, 26, 255],
                [6, 6, 9, 255],
            );
        }
    }
}

/// The details shown for one character, label first.
fn info_rows(row: &RosterRow) -> Vec<(&'static str, String)> {
    let mut out = vec![("Race", row.body.clone())];
    if !row.look.is_empty() {
        out.push(("Look", row.look.clone()));
    }
    out.push(("Job", row.job.clone()));
    if !row.nation.is_empty() {
        out.push(("Nation", row.nation.clone()));
    }
    out.push(("Area", row.area.clone()));
    if let Some(time) = &row.time {
        out.push(("Saved", time.clone()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_layout_fits_every_size_without_overlap() {
        for screen in [
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (1024, 768),
            (800, 600),
            (3440, 1440),
        ] {
            let l = select_layout(screen);
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            let inside =
                |r: R| r.x >= 0. && r.y >= 0. && r.x + r.w <= w + 0.5 && r.y + r.h <= h + 0.5;
            assert!(
                inside(l.list) && inside(l.card) && inside(l.hints),
                "{screen:?}"
            );
            assert!(l.heading.1 > 0., "{screen:?}");
            assert!(
                l.list.x + l.list.w < l.card.x,
                "list and card overlap {screen:?}"
            );
            assert!(
                l.list.y + l.list.h < l.hints.y,
                "hints overlap the panels {screen:?}"
            );
            assert!(l.message_y < l.hints.y, "{screen:?}");
            assert_eq!(l.rows.len(), SLOTS);
            for pair in l.rows.windows(2) {
                assert!(
                    pair[0].y + pair[0].h <= pair[1].y,
                    "rows overlap {screen:?}"
                );
            }
            let last = l.rows[SLOTS - 1];
            assert!(last.y + last.h <= l.list.y + l.list.h, "{screen:?}");
            // Centred as one block.
            let left = l.list.x;
            let right = w - (l.card.x + l.card.w);
            assert!((left - right).abs() <= 1., "{screen:?} {left} {right}");
        }
        // The scale follows the smaller axis: same at 16:9 and ultrawide.
        assert_eq!(select_layout((1920, 1080)).s, 1.5);
        assert_eq!(select_layout((2560, 1440)).s, 2.);
        assert_eq!(select_layout((3440, 1440)).s, 2.);
    }

    #[test]
    fn the_staged_modern_layout_leaves_the_character_a_clear_stage() {
        let overlaps =
            |a: R, b: R| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        for screen in [
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (1024, 768),
            (800, 600),
            (3440, 1440),
        ] {
            let plain = select_layout(screen);
            assert_eq!(plain.stage, None);
            let l = select_layout_staged(screen, true);
            let stage = l.stage.unwrap();
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            assert!(
                stage.x >= 0. && stage.y >= 0. && stage.x + stage.w <= w + 0.5,
                "{screen:?} {stage:?}"
            );
            assert!(stage.y + stage.h <= h + 0.5, "{screen:?}");
            for other in [l.list, l.card, l.hints] {
                assert!(!overlaps(stage, other), "{screen:?} {stage:?} {other:?}");
            }
            // Tall enough for a standing figure; the same size as before.
            assert!(stage.h > 2. * stage.w * 0.75, "{screen:?}");
            assert_eq!(
                (l.list.w, l.card.w, l.s),
                (plain.list.w, plain.card.w, plain.s)
            );
            // The list, card and stage are centred as one group.
            let left = l.list.x;
            let right = w - (stage.x + stage.w);
            assert!((left - right).abs() <= 1., "{screen:?} {left} {right}");
        }
        // 1280x720: a 300 x 482 px stage.
        let stage = select_layout_staged((1280, 720), true).stage.unwrap();
        assert_eq!((stage.w, stage.h), (300., 482.));
    }

    #[test]
    fn the_classic_stage_stands_above_the_slot_list() {
        // The owned list's first slot at 1280x720 (unit 2 px per design px).
        let stage = classic_stage((604., 352.), 1280., (2., 1.5)).unwrap();
        assert_eq!(stage.x, 604.);
        assert!(stage.y + stage.h < 352.);
        assert!(stage.x + stage.w < 1280.);
        assert!(stage.h > 300.);
        // No room: no stage.
        assert!(classic_stage((1270., 352.), 1280., (2., 1.5)).is_none());
        assert!(classic_stage((604., 60.), 1280., (2., 1.5)).is_none());
    }

    #[test]
    fn long_names_elide_and_short_ones_do_not() {
        // A fixed-advance measure: 10 px per char.
        let width = |t: &str| t.chars().count() as f32 * 10.;
        assert_eq!(elide("Ayla", 100., "...", width), "Ayla");
        let long = "Mithrandelleswynthariona";
        let cut = elide(long, 120., "...", width);
        assert_eq!(cut, "Mithrande...");
        assert!(width(&cut) <= 120.);
        assert_eq!(elide(long, 240., "...", width), long);
        // Nothing fits but the ellipsis.
        assert_eq!(elide(long, 5., "...", width), "...");
    }

    #[test]
    fn hints_split_into_keys_and_actions() {
        assert_eq!(
            hint_segments("Up/Down choose | Enter play | Esc back"),
            vec![
                ("Up/Down".into(), "choose".into()),
                ("Enter".into(), "play".into()),
                ("Esc".into(), "back".into())
            ]
        );
        assert_eq!(hint_segments(""), vec![]);
        assert_eq!(
            hint_segments("Please wait"),
            vec![("Please".into(), "wait".into())]
        );
    }

    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }
    const LONG: &str = "Mithrandelleswynthariona";
    fn rows(n: usize) -> Vec<RosterRow> {
        (0..n)
            .map(|i| RosterRow {
                name: if i == 1 {
                    LONG.into()
                } else {
                    format!("Name{i}")
                },
                body: "Elvaan female".into(),
                look: "Face 5A, Large".into(),
                job: "Red Mage Lv 75".into(),
                area: "Southern San d'Oria".into(),
                nation: "San d'Oria".into(),
                time: Some("2026-11-26 11:36".into()),
            })
            .collect()
    }
    fn model(screen: super::super::Screen) -> super::super::TitleModel {
        super::super::TitleModel {
            screen,
            message: None,
            hint: "Up/Down choose | Enter play | Esc back".into(),
        }
    }
    fn found(hud: &TitleHud, screen: (u32, u32)) -> Vec<TitleHit> {
        let mut out = Vec::new();
        for y in (0..screen.1).step_by(3) {
            for x in (0..screen.0).step_by(8) {
                if let Some(h) = hud.hit((x as f32, y as f32)) {
                    if !out.contains(&h) {
                        out.push(h);
                    }
                }
            }
        }
        out
    }

    /// A minimal owned select: `bgnamese` (a full backdrop), `dbnamese`
    /// (two columns of eight 100 px slots, tab order down the first column then
    /// the second, the eighth slot 4 px into the help bar as owned),
    /// `acnamese` and `lobyhelp`, in a 640x480 design space.
    fn owned_select() -> LayoutArt {
        use crate::layout::{Element, Image, Menu, Quad, SpriteRef};
        let quad = |w: i16, h: i16| Quad {
            verts: [(0, 0), (w, 0), (0, h), (w, h)],
            src: (2, 2, 0, 0),
            colors: [[0x80; 4]; 4],
            blend: crate::layout::Blend::Alpha,
            image: 0,
        };
        let el = |x, y, w, h, sheet: &str, nav: [u8; 12]| Element {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav,
            refs: vec![SpriteRef {
                slot: 0,
                sheet: sheet.into(),
                sprite: 0,
            }],
        };
        let menu = |name: &str, elements| Menu {
            name: name.into(),
            space: (640, 480),
            elements,
        };
        let mut slots = vec![el(0, 0, 640, 480, "none", [0; 12])];
        for i in 1..=16u8 {
            let (col, row) = (i16::from((i - 1) / 8), i16::from((i - 1) % 8));
            let mut nav = [0; 12];
            nav[1] = if i == 1 { 1 } else { i - 1 };
            nav[2] = if i == 16 { 16 } else { i + 1 };
            slots.push(el(296 + col * 176, 242 + row * 18, 100, 16, "slot", nav));
        }
        LayoutArt {
            menus: vec![
                menu("bgnamese", vec![el(0, 0, 640, 480, "bg", [0; 12])]),
                menu("dbnamese", slots),
                menu("acnamese", vec![el(0, 0, 10, 10, "none", [0; 12])]),
                menu("lobyhelp", vec![el(0, 380, 640, 24, "help", [0; 12])]),
                menu(
                    "ptc9dele",
                    vec![
                        el(80, 140, 480, 150, "help", [0; 12]),
                        el(200, 120, 100, 24, "slot", [0; 12]),
                        el(320, 120, 100, 24, "slot", [0; 12]),
                        el(20, 20, 30, 30, "slot", [0; 12]),
                    ],
                ),
            ],
            sheets: std::collections::HashMap::from([
                ("bg".to_string(), vec![vec![quad(640, 480)]]),
                ("slot".to_string(), vec![vec![quad(140, 16)]]),
                ("help".to_string(), vec![vec![quad(640, 24)]]),
                ("none".to_string(), vec![vec![]]),
            ]),
            images: vec![Image {
                width: 2,
                height: 2,
                rgba: [90, 90, 120, 255].repeat(4),
            }],
        }
    }

    #[test]
    fn classic_list_clears_the_help_bar_and_fits_names_at_every_size() {
        assert_eq!(list_lift(386., 380., 3.), 9.);
        assert_eq!(list_lift(370., 380., 3.), 0.);
        let Some(font) = font() else {
            return;
        };
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_layout_art(Some(std::sync::Arc::new(owned_select())));
        let roster = model(super::super::Screen::Roster {
            heading: "Select Character".into(),
            rows: rows(SLOTS),
            cursor: 1,
        });
        for screen in [(1280, 720), (1920, 1080), (2560, 1440), (1024, 768)] {
            hud.update(&roster, screen, 1.).unwrap();
            let lines = hud.visible_lines().to_vec();
            // The long name is elided in its slot and whole in the panel.
            assert!(lines.iter().any(|l| l == LONG), "{screen:?}");
            let slot = lines
                .iter()
                .find(|l| l.starts_with("Mithr") && l.as_str() != LONG)
                .unwrap_or_else(|| panic!("{screen:?}: no elided slot name in {lines:?}"));
            assert!(slot.ends_with("...") || slot.ends_with('…'), "{slot}");
            for want in [
                "Elvaan female",
                "Red Mage Lv 75",
                "San d'Oria",
                "2026-11-26 11:36",
            ] {
                assert!(lines.iter().any(|l| l == want), "{screen:?} {want}");
            }
            assert!(
                lines.iter().any(|l| l.contains("Enter play")),
                "hint in the help bar"
            );
            let hits = found(&hud, screen);
            for i in 0..SLOTS {
                assert!(hits.contains(&TitleHit::Row(i)), "{screen:?} row {i}");
            }
            // The last slot's hit ends above the help bar's top.
            let help = Transform::fit((640, 480), screen).point(0., 380.).1;
            let last = hud
                .hits
                .iter()
                .find(|(_, h)| *h == TitleHit::Row(SLOTS - 1))
                .map(|(r, _)| r.y + r.h)
                .unwrap();
            assert!((last as f32) <= help, "{screen:?}: {last} > {help}");
        }
        // The confirmation keeps the names (no row hits), with Yes/No.
        let confirm = model(super::super::Screen::Confirm {
            question: format!("Delete {LONG}?"),
            detail: vec!["Moved to a dated folder.".into()],
            yes: false,
            rows: rows(3),
            cursor: 1,
        });
        hud.update(&confirm, (1280, 720), 1.).unwrap();
        let hits = found(&hud, (1280, 720));
        assert!(hits.contains(&TitleHit::Yes) && hits.contains(&TitleHit::No));
        assert!(!hits.iter().any(|h| matches!(h, TitleHit::Row(_))));
        assert!(hud.visible_lines().iter().any(|l| l == "Name0"));
    }

    #[test]
    fn modern_select_paints_rows_card_and_hints_at_every_size() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_modern(true);
        let roster = model(super::super::Screen::Roster {
            heading: "Select Character".into(),
            rows: rows(3),
            cursor: 1,
        });
        for screen in [(1280, 720), (1920, 1080), (2560, 1440)] {
            hud.update(&roster, screen, 1.).unwrap();
            let hits = found(&hud, screen);
            for i in 0..3 {
                assert!(hits.contains(&TitleHit::Row(i)), "{screen:?} row {i}");
            }
            assert!(
                !hits.contains(&TitleHit::Row(3)),
                "empty slots are not rows"
            );
            let lines = hud.visible_lines().to_vec();
            assert_eq!(
                lines.iter().filter(|l| *l == "Empty slot").count(),
                SLOTS - 3
            );
            // The card's name is fitted; the list row's too.
            assert!(lines.iter().any(|l| l.starts_with("Mithr")), "{lines:?}");
            for want in ["Up/Down", "choose", "Enter", "play", "Esc", "back", "3 / 8"] {
                assert!(lines.iter().any(|l| l == want), "{screen:?} {want}");
            }
            // Opaque without scenery.
            assert!(hud
                .canvas()
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 255));
        }
        // Scenery shows through around the panels.
        hud.set_scenery(true);
        hud.update(&roster, (1280, 720), 1.).unwrap();
        assert!(hud.scenery_shown());
        // The confirmation: Yes/No only; the default No is highlighted.
        let confirm = model(super::super::Screen::Confirm {
            question: "Delete Name0?".into(),
            detail: vec!["Moved to a dated folder.".into()],
            yes: false,
            rows: rows(3),
            cursor: 0,
        });
        hud.update(&confirm, (1920, 1080), 1.).unwrap();
        let hits = found(&hud, (1920, 1080));
        assert!(hits.contains(&TitleHit::Yes) && hits.contains(&TitleHit::No));
        assert!(!hits.iter().any(|h| matches!(h, TitleHit::Row(_))));
        // An empty roster reads as such.
        let empty = model(super::super::Screen::Roster {
            heading: "Select Character".into(),
            rows: vec![],
            cursor: 0,
        });
        hud.update(&empty, (1280, 720), 1.).unwrap();
        assert!(hud
            .visible_lines()
            .iter()
            .any(|l| l == "No characters yet."));
    }
}
