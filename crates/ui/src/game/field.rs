//! Front end S4f: the field HUD painted from the owned HUD records
//! (`crate::field`). Window positions, rows, fonts, frames, icons and the
//! menus' own art and nav come from the cache; see `crate::field` for what is
//! decoded and what is authored.
use super::*;
use crate::field::{self, FieldArt, FieldState, MenuKind};
use crate::layout::{Look, Quad, Transform};
use crate::placement::Element;
use std::sync::Arc;

const WHITE: [f32; 4] = [1., 1., 1., 1.];
/// Dimmed text (0x60 of 0x80).
const GREY: [f32; 4] = [0.75, 0.75, 0.75, 1.];
/// TP at 1000 or more (0x20, 0x60, 0xD0 of 0x80).
const TP_READY: [f32; 4] = [0.25, 0.75, 1.625, 1.];
/// The notice line in the log (authored).
const NOTICE: [f32; 4] = [1.0, 0.95, 0.6, 1.];
/// Gauge tints (0x80 = 1.0): HP neutral, MP green, TP blue (gauge panel).
const HP_TINT: [u8; 4] = [0x80, 0x80, 0x80, 0x80];
const MP_TINT: [u8; 4] = [0x80, 0xe0, 0x80, 0x80];
const TP_TINT: [u8; 4] = [0x00, 0x60, 0xb0, 0x80];
const TP_TINT_2: [u8; 4] = [0x00, 0xb0, 0x60, 0x80];
const TP_TINT_3: [u8; 4] = [0x20, 0x60, 0xd0, 0x80];
/// Authored gauge lengths and height (pixels).
const ROW_HP_GAUGE: i32 = 56;
const ROW_MP_GAUGE: i32 = 44;
const ROW_GAUGE_H: i32 = 3;
const TARGET_GAUGE: i32 = 76;
const PANEL_GAUGE: i32 = 64;
/// How far right of the cast bar's end its percentage figure ends.
const CAST_FIGURE_GAP: i32 = 22;
/// The band the local map keeps clear at the bottom: from the target
/// window's top (448 - 252) plus a 12 px margin, less the one action-bar row
/// (84) the map always reserves on its own; the owned HUD has no action bar.
pub(super) const MAP_RESERVE: u32 = (448 - 252) + 12 - 84;
/// Party-row numbers are drawn at this scale (authored, see `crate::field`).
const ROW_NUMBER_SCALE: f32 = 0.8;
/// re910: the HUD text's baseline below its line top (the owned `fontshp`
/// glyphs' capitals hang 0..11 below it; the outline font keeps that line).
const HUD_BASELINE: f32 = 11.;
/// A party row's HP bar (row + 26, row + 7) and MP bar (row + 49, row +
/// 17), both [`ROW_GAUGE_H`] high.
const ROW_HP_BAR: (i32, i32) = (26, 7);
const ROW_MP_BAR: (i32, i32) = (49, 17);
/// ENGINE: a TP bar of its own beside the MP bar, under the TP figure.
const ROW_TP_BAR: (i32, i32) = (26, 17);
const ROW_TP_GAUGE: i32 = 21;
/// With the outline font a party row's name and HP figure stand on the HP
/// bar's top, its TP and MP figures on the MP bar's top: the text sits
/// over its bar, not through it (re910 stood them on the bars' feet, so the
/// bars ran through the name and the figures).
const ROW_NAME_BASELINE: i32 = ROW_HP_BAR.1;
const ROW_MP_BASELINE: i32 = ROW_MP_BAR.1;
/// The outline font's party name size (smaller still, to
/// [`NAME_FIT_MIN`], when long): at full size its capitals reached the row
/// above's MP bar.
const ROW_NAME_SCALE: f32 = 0.85;
/// The outline font's capital (and figure) height at size 1, measured on
/// the drawn party rows, for the row layout's text boxes.
const OUTLINE_CAP: f32 = 8.;
/// Where the HP figure, the MP figure and the TP figure end (x), from the
/// row's anchor.
const ROW_HP_RIGHT: i32 = 88;
const ROW_MP_RIGHT: i32 = 98;
const ROW_TP_RIGHT: i32 = 48;
/// re915: the game font's party name baseline: the HP bar's top.
const ROW_GAME_NAME_BASELINE: i32 = 7;
/// re915: how much smaller than its own size a long target or party name
/// may be drawn before it is cut with the ellipsis.
const NAME_FIT_MIN: f32 = 0.7;
/// The target window's distance figure against its name.
const DISTANCE_SCALE: f32 = 0.8;
const PARTY_FIT_MIN: f32 = 0.75;
/// re910: the job/level block ends this far left of the party frame.
const JOB_GAP: i32 = 4;
/// Gap kept between the log and the job/level blocks.
const LOG_GAP: i32 = 4;
/// The status strip's width: nine 26 px cells and its edges.
const STATUS_WIDTH: i32 = 240;
/// The engine-authored information panel (objective, status line, gil/EXP).
const INFO: (i32, i32, i32, i32) = (16, 160, 288, 112);

fn rgb(c: [u8; 3]) -> [f32; 4] {
    [
        f32::from(c[0]) / 254.,
        f32::from(c[1]) / 254.,
        f32::from(c[2]) / 254.,
        1.,
    ]
}

/// A box (x0, y0, x1, y1) in design pixels.
pub(super) type Span = (f32, f32, f32, f32);

/// Where the outline font's party row draws: the name's column width and
/// the boxes the name, the HP, MP and TP figures (their capitals' height)
/// and the two bars cover.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct RowLayout {
    pub column: i32,
    pub name: Span,
    pub hp: Span,
    pub mp: Option<Span>,
    pub tp: Span,
    pub hp_bar: Span,
    pub mp_bar: Span,
    pub tp_bar: Span,
}

/// The party row at `(ax, ay)` for a name `name_w` and figures
/// `[hp, mp, tp]` that many pixels wide at size 1 (an MP width of 0: no MP
/// figure).
pub(super) fn row_layout((ax, ay): (i32, i32), name_w: i32, figures: [i32; 3]) -> RowLayout {
    let s = ROW_NUMBER_SCALE;
    let (ax, ay) = (ax as f32, ay as f32);
    let figure = |right: i32, w: i32, foot: i32| -> Span {
        let right = ax + right as f32;
        (
            right - w as f32 * s,
            ay + foot as f32 - OUTLINE_CAP * s,
            right,
            ay + foot as f32,
        )
    };
    let hp_w = (figures[0] as f32 * s).ceil() as i32;
    let column = ROW_HP_RIGHT - hp_w - 3;
    let name_x1 = (name_w as f32 * ROW_NAME_SCALE).min(column as f32);
    let foot = ay + ROW_NAME_BASELINE as f32;
    let bar = |(x, y): (i32, i32), len: i32| -> Span {
        (
            ax + x as f32,
            ay + y as f32,
            ax + (x + len) as f32,
            ay + (y + ROW_GAUGE_H) as f32,
        )
    };
    RowLayout {
        column,
        name: (ax, foot - OUTLINE_CAP * ROW_NAME_SCALE, ax + name_x1, foot),
        hp: figure(ROW_HP_RIGHT, figures[0], ROW_NAME_BASELINE),
        mp: (figures[1] > 0).then(|| figure(ROW_MP_RIGHT, figures[1], ROW_MP_BASELINE)),
        tp: figure(ROW_TP_RIGHT, figures[2], ROW_MP_BASELINE),
        hp_bar: bar(ROW_HP_BAR, ROW_HP_GAUGE),
        mp_bar: bar(ROW_MP_BAR, ROW_MP_GAUGE),
        tp_bar: bar(ROW_TP_BAR, ROW_TP_GAUGE),
    }
}

/// The gauge texture: the image the cast bar's trough samples.
fn gauge_image(art: &FieldArt) -> Option<(usize, (i16, i16, i16, i16))> {
    let menu = art.menu("casttime")?;
    let r = menu.elements.get(1)?.refs.first()?;
    let q = art
        .layout
        .sheets
        .get(&r.sheet)?
        .get(r.sprite as usize)?
        .first()?;
    Some((q.image, q.src))
}

/// Everything the log window's theme and frame depend on besides the
/// canvas (`GameHud::log_frame`).
#[derive(PartialEq)]
pub(super) struct LogFrame {
    art: usize,
    skin: Option<(usize, (u32, u32, u32, u32))>,
    t: [u32; 4],
    anchor: (i32, i32),
    quads: Vec<Quad>,
}

impl GameHud {
    /// Owned HUD records (`FFXI_UI_HUD`); `None` keeps the authored HUD.
    pub fn set_field_art(&mut self, art: Option<Arc<FieldArt>>) {
        self.field_art = art;
        self.log_frame = Default::default();
        self.key = None;
    }
    pub fn field_art_active(&self) -> bool {
        self.field_art.is_some()
    }
    pub fn field_art(&self) -> Option<Arc<FieldArt>> {
        self.field_art.clone()
    }
    /// The engine state the owned HUD shows this frame.
    pub fn set_field(&mut self, state: FieldState) {
        self.field = state;
    }
    /// re837: the retail field presentation (`None` keeps the engine's
    /// development panels; see [`field::RetailField`]).
    pub fn set_retail_field(&mut self, retail: Option<field::RetailField>) {
        self.retail = retail;
    }
    /// The Classic windows in the engine's own layouts (`true`) or on the
    /// client's windows and parts where the owned art has them.
    pub fn set_engine_windows(&mut self, engine: bool) {
        if self.engine_windows != engine {
            self.engine_windows = engine;
            self.key = None;
        }
    }

    pub(super) fn rect_px(&mut self, t: Transform, r: (i32, i32, i32, i32)) -> Rect {
        let (x, y) = t.point(r.0 as f32, r.1 as f32);
        let (w, h) = (self.canvas.width, self.canvas.height);
        let x = (x.max(0.) as u32).min(w);
        let y = (y.max(0.) as u32).min(h);
        Rect {
            x,
            y,
            w: (r.2.max(0) as u32).min(w - x),
            h: (r.3.max(0) as u32).min(h - y),
        }
    }

    /// re821: the theme background and frame the client draws under every
    /// window's root rect before the window's own sprite (FUN_1022a290 from
    /// the window draw; the HUD records here all leave registry flag 0x20,
    /// "no frame", clear). Needs the owned window skin.
    pub(super) fn theme_under(&mut self, t: Transform, r: (i32, i32, i32, i32)) {
        let Some(skin) = self.skin.clone() else {
            return;
        };
        let px = self.rect_px(t, r);
        skin.paint_theme(&mut self.canvas, px, t.sx);
    }

    /// A gauge: the owned trough over `len`, then a fill of `fraction` in
    /// `tint`, both sampling the gauge texture.
    #[allow(clippy::too_many_arguments)]
    fn owned_gauge(
        &mut self,
        art: &FieldArt,
        t: Transform,
        at: (i32, i32),
        len: i32,
        height: i32,
        fraction: f32,
        tint: [u8; 4],
    ) {
        let Some((image, src)) = gauge_image(art) else {
            return;
        };
        let trough = field::quad(image, (0, 0, len, height), src, [0x7f, 0x7f, 0x7f, 0x20]);
        let fill_len = (len as f32 * fraction.clamp(0., 1.)).round() as i32;
        let mut quads = vec![trough];
        if fill_len > 0 {
            let src_w = ((src.0 as f32) * fill_len as f32 / len as f32).max(1.) as i16;
            quads.push(field::quad(
                image,
                (0, 0, fill_len, height),
                (src_w, src.1, src.2, src.3),
                tint,
            ));
        }
        art.layout
            .paint_quads(&mut self.canvas, t, &quads, at, WHITE);
    }

    /// re915: `text` with its line top at `at` drawn at `scale` (1 = the
    /// field's text size) in at most `max` design pixels: smaller still (to
    /// `min` of that) when it is too long, the baseline kept, and only then
    /// cut with the ellipsis. Long target and party names were cut by width
    /// ("Gnarled Gargou", "Interio...").
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fitted_text(
        &mut self,
        art: &FieldArt,
        t: Transform,
        text: &str,
        at: (i32, i32),
        tint: [f32; 4],
        max: i32,
        (scale, min): (f32, f32),
    ) {
        let width = art.text_width(text) as f32 * scale;
        let scale = scale * field::fit_scale(width, max as f32, min);
        if scale == 1. {
            self.owned_text(art, t, text, at, tint, max);
            return;
        }
        let room = (max as f32 / scale).floor() as i32;
        let label = art.fit_ellipsis(text, room);
        let (px, py) = t.point(at.0 as f32, at.1 as f32 + HUD_BASELINE * (1. - scale));
        let small = Transform {
            sx: t.sx * scale,
            sy: t.sy * scale,
            ox: px,
            oy: py,
        };
        self.owned_text(art, small, &label, (0, 0), tint, room);
    }

    pub(super) fn owned_text(
        &mut self,
        art: &FieldArt,
        t: Transform,
        text: &str,
        at: (i32, i32),
        tint: [f32; 4],
        max: i32,
    ) {
        if text.is_empty() {
            return;
        }
        self.visible.push(art.fit(text, max));
        let face = self.font.clone();
        if !text
            .chars()
            .any(|c| crate::font::is_gaiji(c) && face.draws(c))
        {
            art.paint_text(&mut self.canvas, t, text, at, tint, max);
            return;
        }
        // re841: the HUD sheet has no gaiji; the element icons and
        // auto-translate brackets come from the owned Text face, 1:1 with
        // the HUD's pixels, their cell top on the line top.
        let scaled = face.scaled(16. * t.sy.max(0.01));
        let mut x = 0;
        let mut run = String::new();
        let mut code = None;
        // A run of HUD glyphs, led by the colour code in force before it.
        let flush = |hud: &mut Self, run: &mut String, x: &mut i32, code: &mut Option<char>| {
            if run.is_empty() {
                return;
            }
            let mut s: String = code.iter().collect();
            s.push_str(run);
            *x += art.paint_text(&mut hud.canvas, t, &s, (at.0 + *x, at.1), tint, max - *x);
            if let Some(last) = run.chars().rev().find(|c| crate::font::is_colour_code(*c)) {
                *code = Some(last);
            }
            run.clear();
        };
        for c in text.chars() {
            if !(crate::font::is_gaiji(c) && face.draws(c)) {
                run.push(c);
                continue;
            }
            flush(self, &mut run, &mut x, &mut code);
            let w = (scaled.advance(c) / t.sx.max(0.01)).round() as i32;
            if x + w > max {
                break;
            }
            let (px, py) = t.point((at.0 + x) as f32, (at.1 - 1) as f32);
            let baseline = py + scaled.ascent();
            let (cw, ch) = (self.canvas.width as i32, self.canvas.height as i32);
            let size = 16. * t.sy.max(0.01);
            let whole = (0, 0, cw, ch);
            // re894: noted in a stretched viewport (drawn at screen size).
            if crate::field::defer_face_glyph(
                &self.canvas,
                &face,
                c,
                (px, baseline),
                size,
                [255; 3],
                whole,
            ) {
                x += w;
                continue;
            }
            let pixels = &mut self.canvas.pixels;
            scaled.draw(c, px, baseline, |qx, qy, cov, ink| {
                if qx >= 0 && qy >= 0 && qx < cw && qy < ch {
                    let i = (qy as usize * cw as usize + qx as usize) * 4;
                    crate::hud::blend(&mut pixels[i..i + 4], ink.on([255, 255, 255]), cov);
                }
            });
            x += w;
        }
        flush(self, &mut run, &mut x, &mut code);
    }

    fn owned_menu(&mut self, art: &FieldArt, name: &str, screen: (u32, u32)) -> Option<Transform> {
        self.owned_menu_at(art, name, art.place(name, screen))
    }
    pub(super) fn owned_menu_at(
        &mut self,
        art: &FieldArt,
        name: &str,
        t: Transform,
    ) -> Option<Transform> {
        let menu = art.menu(name)?;
        self.theme_under(t, menu.rect(0));
        // re900: its title letters sharp in a stretched viewport.
        crate::field::paint_window_record(&mut self.canvas, &art.layout, menu, t);
        let r = menu.rect(0);
        let px = self.rect_px(t, r);
        self.bounds.push(px);
        Some(t)
    }

    /// re843: `t` (an element's own place, its window `r` in design
    /// units) moved to where the player's layout puts it on `screen`, and
    /// the drawn rect noted for the layout editor.
    pub(super) fn placed_at(
        &mut self,
        element: Element,
        t: Transform,
        r: (i32, i32, i32, i32),
        screen: (u32, u32),
    ) -> Transform {
        let (x, y) = (t.ox + r.0 as f32, t.oy + r.1 as f32);
        let (dx, dy) = self.layout.offset(
            element,
            (x, y),
            (r.2 as f32, r.3 as f32),
            (screen.0 as f32, screen.1 as f32),
        );
        if !self.placed.iter().any(|p| p.0 == element) {
            self.placed
                .push((element, (x as i32 + dx, y as i32 + dy, r.2, r.3)));
        }
        Transform {
            ox: t.ox + dx as f32,
            oy: t.oy + dy as f32,
            ..t
        }
    }
    /// re843: a command menu, help line or action list moved by the
    /// player's Menus offset (measured by the main menu's window), each kept
    /// on screen.
    fn menus_at(&mut self, art: &FieldArt, name: &str, screen: (u32, u32)) -> Transform {
        let t = art.place(name, screen);
        if self.layout.get(Element::ClassicMenus).is_none() {
            return t;
        }
        let main = MenuKind::Main.record();
        let (Some(anchor), Some(menu)) = (art.menu(main), art.menu(name)) else {
            return t;
        };
        let at = art.place(main, screen);
        let r = anchor.rect(0);
        let (dx, dy) = self.layout.offset(
            Element::ClassicMenus,
            (at.ox + r.0 as f32, at.oy + r.1 as f32),
            (r.2 as f32, r.3 as f32),
            (screen.0 as f32, screen.1 as f32),
        );
        let own = menu.rect(0);
        let (x, y) = (t.ox + own.0 as f32, t.oy + own.1 as f32);
        let to = crate::placement::clamp(
            (x + dx as f32, y + dy as f32),
            (own.2 as f32, own.3 as f32),
            (screen.0 as f32, screen.1 as f32),
        );
        Transform {
            ox: t.ox + (to.0 - x).round(),
            oy: t.oy + (to.1 - y).round(),
            ..t
        }
    }
    /// re843: the party list's window with its job/level blocks and the
    /// companions' icons left of it (design units of `ptwN`).
    fn party_rect(
        &self,
        art: &FieldArt,
        party: &[field::Member],
        name: &str,
    ) -> Option<(i32, i32, i32, i32)> {
        let menu = art.menu(name)?;
        let r = menu.rect(0);
        let left = if art.job_sheet.is_some() && party.iter().any(|m| m.job.is_some()) {
            let icons = party
                .iter()
                .skip(1)
                .map(|m| m.statuses.len().min(field::ROW_ICONS))
                .max()
                .unwrap_or(0) as i32;
            let (ax, _) = menu.anchor(1);
            (ax - field::JOB_BLOCK - 1 - icons * field::ROW_ICON).min(r.0)
        } else {
            r.0
        };
        Some((left, r.1, r.2 + (r.0 - left), r.3))
    }
    /// re843: edit mode: every element outlined with its name, the
    /// selected one in gold (UI viewport pixels; the map's rect comes in
    /// screen pixels, `unit` screen pixels per UI pixel).
    fn edit_outlines(&mut self, art: &FieldArt, unit: f32) {
        let Some(edit) = self.edit.clone() else {
            return;
        };
        let unit = unit.max(0.01);
        for &(element, r) in &edit.extra {
            let r = (
                (r.0 as f32 / unit) as i32,
                (r.1 as f32 / unit) as i32,
                (r.2 as f32 / unit).ceil() as i32,
                (r.3 as f32 / unit).ceil() as i32,
            );
            if !self.placed.iter().any(|p| p.0 == element) {
                self.placed.push((element, r));
            }
        }
        let placed = self.placed.clone();
        for (element, r) in placed {
            let selected = edit.selected == Some(element);
            let colour = if selected {
                crate::placement::SELECTED
            } else {
                crate::placement::OUTLINE
            };
            crate::placement::outline(&mut self.canvas, r, colour, if selected { 2 } else { 1 });
            let label = element.label();
            let w = art.text_width(label) + 6;
            let ly = if r.1 >= 16 { r.1 - 15 } else { r.1 + 1 };
            let tag = (r.0.max(0), ly, w, 15);
            crate::placement::outline(&mut self.canvas, tag, [0, 0, 0, 200], 15);
            let tint = if selected { [1., 0.85, 0.4, 1.] } else { WHITE };
            let identity = Transform {
                sx: 1.,
                sy: 1.,
                ox: 0.,
                oy: 0.,
            };
            art.paint_text(&mut self.canvas, identity, label, (tag.0 + 3, ly), tint, w);
        }
    }

    /// Paint the field HUD from the owned records. Returns the window
    /// heights (top panels, bottom panels) for the other overlays.
    pub(super) fn owned_field(
        &mut self,
        m: &Model,
        screen: (u32, u32),
        shown: [i32; 4],
    ) -> (u32, u32) {
        let Some(art) = self.field_art.clone() else {
            return (0, 0);
        };
        let state = self.field.clone();
        if let Some(event) = &state.event {
            // Gate E1: during an event only the message window shows.
            let mut lines = event.lines.clone();
            for (i, option) in event.options.iter().enumerate() {
                let mark = if i == event.selected { "> " } else { "  " };
                lines.push(format!("{mark}{option}"));
            }
            let window = FieldState {
                log: lines,
                event: Some(event.clone()),
                ..FieldState::default()
            };
            let quiet = Model {
                message: None,
                ..m.clone()
            };
            if !window.log.is_empty() {
                self.log_window(&art, &quiet, &window, screen, None, None);
            }
            if let Some(item) = event.item(event.selected) {
                self.item_panel(&art, item, screen);
            }
            return (0, 0);
        }
        let dialogue = matches!(m.modal, Some(Modal::Dialogue { .. }));
        let retail = self.retail;
        // The retail windows (shop, storage...) cover the left column too.
        let windows = self.retail_modal(m);
        // re732: the item windows cover the gauge panel's corner. re837: the
        // retail field does not open the self panel.
        if state.items.is_none() && retail.is_none() && !windows {
            self.gauge_panel(&art, m, screen, shown);
        }
        self.status_strip(&art, &state, screen);
        let editing = self.edit.is_some();
        if let Some((_, permille)) = &state.cast {
            self.cast_bar(&art, *permille, screen);
        } else if editing {
            // re843: edit mode shows the empty bar to place it.
            self.cast_bar(&art, 0, screen);
        }
        // The battlefield countdown while a time limit runs.
        self.countdown_window(&art, screen);
        // The quest tracker makes room for a window, a list or a menu (the
        // layout editor shows it to place it).
        // Without the retail field the info panel has this place (and the
        // objective).
        if editing
            || (retail.is_some()
                && state.menu.is_none()
                && state.actions.is_none()
                && state.items.is_none()
                && m.modal.is_none()
                && !windows)
        {
            self.classic_tracker(&art, screen);
        }
        // The engine panel shares the left column with the command menus.
        if state.menu.is_none()
            && state.actions.is_none()
            && state.items.is_none()
            && retail.is_none()
            && !windows
        {
            self.info_panel(m);
        }
        let party = self.party_rows(m, &state);
        // re843: the party list where the player's layout puts it.
        let party_name = format!("ptw{}", party.len());
        let party_t = self.party_rect(&art, &party, &party_name).map(|r| {
            let t = art.place(&party_name, screen);
            self.placed_at(Element::ClassicParty, t, r, screen)
        });
        // re837: the retail log shows only its open rows (none: hidden);
        // re843: edit mode opens it to place it.
        let rows = retail.filter(|_| !state.full_log && !editing).map(|r| {
            // re844: a resized log opens up to its own lines.
            let lines = self.layout.extra(Element::ClassicLog).lines;
            r.log_rows.min(lines.map_or(field::LOG_LINES, usize::from))
        });
        if !dialogue && rows != Some(0) {
            // The log keeps clear of the job blocks only where neither
            // was moved.
            let limit = if self.layout.get(Element::ClassicParty).is_none()
                && self.layout.get(Element::ClassicLog).is_none()
                && self.layout.extra(Element::ClassicLog).width.is_none()
            {
                self.job_block_left(&art, &party, screen)
            } else {
                None
            };
            self.log_window(&art, m, &state, screen, limit, rows);
        }
        if let Some(t) = party_t {
            self.party_list(&art, &party, t, shown);
        }
        // The pet gauge over the party list while a pet is out.
        let pt = party_t.unwrap_or_else(|| art.place(&party_name, screen));
        self.classic_pet_gauge(&art, (&party_name, pt), screen);
        // The enemy being fought, over that.
        self.classic_enemy_gauge(&art, (&party_name, pt), screen);
        // A retail window (a shop...) covers the target window's corner; the
        // target is the NPC it belongs to (authored: no blend through).
        if let Some(target) = m.target.as_ref().filter(|_| !windows) {
            self.target_window(&art, target, screen, shown[3]);
        } else if editing {
            let sample = Target {
                name: "Target".into(),
                distance: String::new(),
                detail: String::new(),
                hp: None,
                hostile: false,
                notorious: false,
                note: String::new(),
            };
            self.target_window(&art, &sample, screen, -1);
        }
        if editing {
            // The menus' place, measured by the main menu's window.
            let main = MenuKind::Main.record();
            if let Some(r) = art.menu(main).map(|m| m.rect(0)) {
                let t = self.menus_at(&art, main, screen);
                if !self.placed.iter().any(|p| p.0 == Element::ClassicMenus) {
                    self.placed.push((
                        Element::ClassicMenus,
                        (t.ox as i32 + r.0, t.oy as i32 + r.1, r.2, r.3),
                    ));
                }
            }
        }
        // The Classic hotbar (not over a conversation or a shop's windows).
        if !dialogue && !windows {
            self.classic_hotbar(&art, screen);
        }
        // The macro palette while Ctrl or Alt is held (the viewer sets it
        // only while a macro can run).
        if !dialogue {
            self.macro_palette(&art, screen);
        }
        if let Some(view) = &state.menu {
            self.owned_open_menu(&art, view, screen);
            self.help_window(&art, view, screen);
        }
        if let Some(list) = &state.actions {
            self.owned_action_list(&art, list, screen);
        }
        if editing {
            let unit = self
                .retail
                .map_or(1., |r| (f32::from(r.ui_percent) / 100.).max(1.));
            self.edit_outlines(&art, unit);
        }
        let top = (INFO.1 + INFO.3 + 12) as u32;
        // The action bar and map stack above the target window.
        let bottom = (field::DESIGN.1 - 252 + 4) as u32;
        (top.min(screen.1), bottom.min(screen.1))
    }

    fn gauge_panel(&mut self, art: &FieldArt, m: &Model, screen: (u32, u32), shown: [i32; 4]) {
        let Some(t) = self.owned_menu(art, "gaugewin", screen) else {
            return;
        };
        let (x, y) = art.menu("gaugewin").unwrap().anchor(0);
        // re910: with the outline font the three figures (bars 10 px apart)
        // stand on their bars' feet at the party figures' scale; at full
        // size their outlines ran into each other.
        let outline = crate::font::text_mode() == crate::font::TextMode::Outline;
        let rows = [
            (u32::from(m.hp.0), shown[0] as f32 / 100., HP_TINT),
            (u32::from(m.mp.0), shown[1] as f32 / 100., MP_TINT),
        ];
        for (row, (value, fraction, tint)) in rows.into_iter().enumerate() {
            let ry = y + 8 + 10 * row as i32;
            self.gauge_label(art, t, ["HP", "MP"][row], (x, ry), outline);
            self.owned_gauge(art, t, (x + 25, ry), PANEL_GAUGE, 8, fraction, tint);
            let text = format!("{value:4}");
            let w = art.text_width(&text);
            let colour = if row == 0 {
                rgb(self.hp_colour(m.hp.0.into(), m.hp.1.into()))
            } else {
                WHITE
            };
            if outline {
                self.number_on(
                    art,
                    t,
                    &text,
                    (x + 123, (ry + 8) as f32),
                    ROW_NUMBER_SCALE,
                    colour,
                );
            } else {
                self.owned_text(art, t, &text, (x + 123 - w, ry - 1), colour, w);
            }
        }
        // TP: one bar per thousand, the higher tiers drawn over a full bar.
        let tp = u32::from(m.tp).min(3000);
        let ry = y + 28;
        self.gauge_label(art, t, "TP", (x, ry), outline);
        let (base, over, tint) = match tp {
            ..1000 => (tp as f32 / 1000., 0., TP_TINT),
            1000..2000 => (1., (tp % 1001) as f32 / 1000., TP_TINT_2),
            _ => (1., ((tp - 2000) as f32 / 1000.).min(1.), TP_TINT_3),
        };
        self.owned_gauge(art, t, (x + 25, ry), PANEL_GAUGE, 8, base, TP_TINT);
        if over > 0. {
            if let Some((image, src)) = gauge_image(art) {
                let len = (PANEL_GAUGE as f32 * over).round() as i32;
                let q = field::quad(image, (0, 0, len, 8), src, tint);
                art.layout
                    .paint_quads(&mut self.canvas, t, &[q], (x + 25, ry), WHITE);
            }
        }
        let text = format!("{tp:4}");
        let w = art.text_width(&text);
        if outline {
            self.number_on(
                art,
                t,
                &text,
                (x + 123, (ry + 8) as f32),
                ROW_NUMBER_SCALE,
                WHITE,
            );
        } else {
            self.owned_text(art, t, &text, (x + 123 - w, ry - 1), WHITE, w);
        }
        // The authored HUD's TP reading stays in the visible text.
        self.visible.push(format!("TP {}/3000", m.tp));
    }

    /// ENGINE: "HP", "MP" and "TP" left of the gauge window's bars, in the
    /// space the window leaves there (its bars alone read as unlabelled).
    fn gauge_label(
        &mut self,
        art: &FieldArt,
        t: Transform,
        label: &str,
        (x, ry): (i32, i32),
        outline: bool,
    ) {
        let tint = [0.78, 0.82, 0.92, 1.];
        if outline {
            self.number_on(
                art,
                t,
                label,
                (x + 21, (ry + 8) as f32),
                ROW_NUMBER_SCALE,
                tint,
            );
        } else {
            let w = art.text_width(label);
            self.owned_text(art, t, label, (x + 21 - w, ry - 1), tint, w);
        }
    }

    /// The status strip's rect in `buff` design units for `count` icons:
    /// its rows of cells (nine to a row, 26 apart, each with its time
    /// under it) from the first cell's top.
    pub(super) fn status_rect(menu: &crate::layout::Menu, count: usize) -> (i32, i32, i32, i32) {
        let (ax, _) = menu.anchor(0);
        let top = if menu.elements.len() > 1 {
            menu.rect(1).1 - 2
        } else {
            menu.anchor(0).1
        };
        let rows = count.div_ceil(9).max(1) as i32;
        (ax, top, STATUS_WIDTH, 26 * rows + 6)
    }
    /// ENGINE-AUTHORED: the status strip's own place: centred across the
    /// top of the screen at the record's height (the record's top-left
    /// place put it in the corner, beside the help line).
    pub(super) fn status_home(art: &FieldArt, screen: (u32, u32)) -> Transform {
        let t = art.place("buff", screen);
        let Some(menu) = art.menu("buff") else {
            return t;
        };
        let (ax, _) = menu.anchor(0);
        let x = ((screen.0 as i32 - STATUS_WIDTH) / 2).max(0);
        Transform {
            ox: (x - ax) as f32,
            ..t
        }
    }

    fn status_strip(&mut self, art: &FieldArt, state: &FieldState, screen: (u32, u32)) {
        let Some(menu) = art.menu("buff") else {
            return;
        };
        let count = state.statuses.len().min(field::STATUS_CELLS);
        let strip = Self::status_rect(menu, count);
        let t = self.placed_at(
            Element::ClassicStatus,
            Self::status_home(art, screen),
            strip,
            screen,
        );
        if state.statuses.is_empty() {
            return;
        }
        // The icons stand on their own: the strip's frame (element 0, a
        // thin bar 240 wide) and a theme under it read as a stray line
        // running past the last icon.
        art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
            hidden: i == 0 || i > count,
            ..Look::default()
        });
        let side = art.icon_side as i16;
        for (i, s) in state.statuses.iter().take(count).enumerate() {
            let (cx, cy, _, _) = menu.rect(i + 1);
            if let Some(&image) = art.icons.get(&s.id) {
                let alpha = if s.faded { 0x30 } else { 0x80 };
                let q = field::quad(
                    image,
                    (1, 1, 24, 24),
                    (side, side, 0, 0),
                    [0x80, 0x80, 0x80, alpha],
                );
                art.layout
                    .paint_quads(&mut self.canvas, t, &[q], (cx, cy), WHITE);
            } else if !s.mark.is_empty() {
                // A HUD baked before this icon: its letters on a tile.
                let cell = (cx, cy, 24, 24);
                self.theme_under(t, cell);
                let w = art.text_width(&s.mark);
                art.paint_text(
                    &mut self.canvas,
                    t,
                    &s.mark,
                    (cx + 12 - w / 2, cy + 5),
                    WHITE,
                    24,
                );
            }
            if let Some(label) = s.seconds.and_then(field::duration_label) {
                // Centred at cell + (14, 20), scale 0.85.
                let scale = 0.85;
                let w = art.text_width(&label) as f32 * scale;
                let (px, py) = t.point(cx as f32 + 14. - w / 2., cy as f32 + 20.);
                let small = Transform {
                    sx: scale,
                    sy: scale,
                    ox: px,
                    oy: py,
                };
                art.paint_text(&mut self.canvas, small, &label, (0, 0), WHITE, 64);
            }
        }
        let px = self.rect_px(t, strip);
        self.bounds.push(px);
    }

    fn cast_bar(&mut self, art: &FieldArt, permille: u16, screen: (u32, u32)) {
        let Some(menu) = art.menu("casttime") else {
            return;
        };
        let t = self.placed_at(
            Element::ClassicCast,
            art.place("casttime", screen),
            menu.rect(0),
            screen,
        );
        let Some(t) = self.owned_menu_at(art, "casttime", t) else {
            return;
        };
        let Some(r) = menu.elements.get(1).and_then(|e| e.refs.first()) else {
            return;
        };
        // The bar sprite's trough quad, filled to the progress at full alpha.
        let Some(q) = art
            .layout
            .sheets
            .get(&r.sheet)
            .and_then(|s| s.get(r.sprite as usize))
            .and_then(|s| s.first())
        else {
            return;
        };
        let p = f32::from(permille.min(1000)) / 1000.;
        let (x0, y0) = q.verts[0];
        let (x1, y1) = q.verts[3];
        let len = ((x1 - x0) as f32 * p).round() as i32;
        if len > 0 {
            let src_w = ((q.src.0 as f32) * p).max(1.) as i16;
            let fill = field::quad(
                q.image,
                (x0 as i32, y0 as i32, len, (y1 - y0) as i32),
                (src_w, q.src.1, q.src.2, q.src.3),
                [0x80, 0x80, 0x80, 0x80],
            );
            art.layout
                .paint_quads(&mut self.canvas, t, &[fill], menu.anchor(1), WHITE);
        }
        // ENGINE: the figure before the window's own "%" (it stood alone).
        let text = format!("{}", permille.min(1000) / 10);
        let w = art.text_width(&text);
        let (ax, ay) = menu.anchor(1);
        let right = ax + i32::from(x1) + CAST_FIGURE_GAP;
        self.owned_text(art, t, &text, (right - w, ay + i32::from(y0) - 3), WHITE, w);
    }

    fn info_panel(&mut self, m: &Model) {
        let r = Rect {
            x: INFO.0 as u32,
            y: INFO.1 as u32,
            w: (INFO.2 as u32).min(self.canvas.width.saturating_sub(INFO.0 as u32)),
            h: (INFO.3 as u32).min(self.canvas.height.saturating_sub(INFO.1 as u32)),
        };
        if r.w == 0 || r.h == 0 {
            return;
        }
        self.bounds.push(r);
        self.frame(r, 1.);
        let white = [235, 239, 251];
        let muted = [168, 185, 214];
        let gold = [236, 216, 149];
        let at = |dx: u32, dy: u32, w: u32, h: u32| Rect {
            x: r.x + dx,
            y: r.y + dy,
            w: w.min(r.w.saturating_sub(dx)),
            h: h.min(r.h.saturating_sub(dy)),
        };
        self.text(&m.objective, at(10, 8, 268, 46), 13., white, 3);
        self.text(&m.objective_detail, at(10, 56, 268, 16), 11., muted, 1);
        self.text(&m.status, at(10, 74, 268, 16), 11., muted, 1);
        let mut extra = Vec::new();
        if let Some(gil) = m.gil {
            extra.push(format!("{gil} gil"));
        }
        if let Some((xp, next)) = m.exp {
            extra.push(format!("EXP {xp}/{next}"));
        }
        self.text(&extra.join("  "), at(10, 92, 268, 16), 11., gold, 1);
    }

    /// The window x where the leftmost job/level block starts, if any.
    fn job_block_left(
        &self,
        art: &FieldArt,
        party: &[field::Member],
        screen: (u32, u32),
    ) -> Option<i32> {
        art.job_sheet.as_ref()?;
        if !party.iter().any(|m| m.job.is_some()) {
            return None;
        }
        let name = format!("ptw{}", party.len());
        let menu = art.menu(&name)?;
        let t = art.place(&name, screen);
        let (ax, _) = menu.anchor(1);
        // re778: and of the companions' status icons left of it.
        let icons = party
            .iter()
            .skip(1)
            .map(|m| m.statuses.len().min(field::ROW_ICONS))
            .max()
            .unwrap_or(0) as i32;
        Some(
            t.point(
                (ax - field::JOB_BLOCK - 1 - icons * field::ROW_ICON) as f32,
                0.,
            )
            .0 as i32,
        )
    }

    /// re778: a companion's status icons, right to left from just left of
    /// its job/level block (or of the row without one).
    fn row_statuses(
        &mut self,
        art: &FieldArt,
        t: Transform,
        member: &field::Member,
        row: (i32, i32),
        shift: i32,
    ) {
        let side = art.icon_side as i16;
        let right = row.0 - field::JOB_BLOCK + shift - 1;
        for (k, id) in member.statuses.iter().take(field::ROW_ICONS).enumerate() {
            let Some(&image) = art.icons.get(id) else {
                continue;
            };
            let x = right - field::ROW_ICON * (k as i32 + 1);
            let q = field::quad(
                image,
                (0, 0, field::ROW_ICON, field::ROW_ICON),
                (side, side, 0, 0),
                [0x80, 0x80, 0x80, 0x80],
            );
            art.layout
                .paint_quads(&mut self.canvas, t, &[q], (x, row.1 + 4), WHITE);
            self.visible.push(format!("{} status {id}", member.name));
        }
    }

    fn log_window(
        &mut self,
        art: &FieldArt,
        m: &Model,
        state: &FieldState,
        screen: (u32, u32),
        limit: Option<i32>,
        open: Option<usize>,
    ) {
        let full = state.full_log;
        let name = if full { "fulllog" } else { "logwindo" };
        let Some(menu) = art.menu(name) else {
            return;
        };
        let mut t = art.place(name, screen);
        let (x, y) = menu.anchor(0);
        let root = &menu.elements[0];
        // re844: the field log's size and opacity from the player's layout
        // (the full log and an event's window keep the client's).
        let field_log = !full && state.event.is_none();
        let extra = if field_log {
            self.layout.extra(Element::ClassicLog)
        } else {
            crate::placement::Extra::default()
        };
        // The player's log text size (an event's window keeps the client's):
        // the line's height grows with it, no taller than the screen holds.
        let text = if state.event.is_none() {
            self.layout.log_text()
        } else {
            1.
        };
        let line_h = (field::LINE as f32 * text).round() as i32;
        let lines = extra
            .lines
            .map_or(field::LOG_LINES, usize::from)
            // An event's long menu shows every row.
            .max(state.event.as_ref().map_or(0, |_| state.log.len()))
            .min(((screen.1 as i32 - 40) / line_h).max(1) as usize);
        // Rows past the client's 8 (and larger ones) grow the window upwards.
        let rows_h = field::LINE * field::LOG_LINES as i32;
        let grow = line_h * lines as i32 - rows_h;
        // The log's width is W - 160 (the record's 366 is overridden), here
        // also kept clear of the job/level blocks left of the party list.
        let width = if full {
            root.w as i32
        } else if let Some(w) = extra.width {
            w.min(screen.0 as i32).max(64)
        } else {
            let right = limit.map_or(i32::MAX, |l| l - LOG_GAP);
            let (lx, _) = t.point(x as f32, 0.);
            (screen.0 as i32 - 160).min(right - lx as i32).max(64)
        };
        // re843: the field log where the player's layout puts it; re844:
        // the full log too.
        if field_log {
            t = self.placed_at(
                Element::ClassicLog,
                t,
                (x, y - grow, width, root.h as i32 + grow),
                screen,
            );
        } else if full {
            t = self.placed_at(
                Element::ClassicWindow(crate::placement::Window::FullLog),
                t,
                (x, y, width, root.h as i32),
                screen,
            );
        }
        if let Some(event) = &state.event {
            let default = (x + t.ox as i32, y + t.oy as i32);
            let mut at =
                field::event_window_origin(event.position, screen, (width, root.h as i32), default);
            // re844: the player's place for event windows, on the axes the
            // event leaves to the default.
            let element = Element::ClassicWindow(crate::placement::Window::Event);
            if let Some(p) = self.layout.get(element) {
                let to = p.resolve(
                    (width as f32, root.h as f32),
                    (screen.0 as f32, screen.1 as f32),
                );
                if event.position.0.is_none() {
                    at.0 = to.0.round() as i32;
                }
                if event.position.1.is_none() {
                    at.1 = to.1.round() as i32;
                }
            }
            if !self.placed.iter().any(|p| p.0 == element) {
                self.placed
                    .push((element, (at.0, at.1, width, root.h as i32)));
            }
            t.ox = (at.0 - x) as f32;
            t.oy = (at.1 - y) as f32;
        }
        // re837: the retail log keeps its bottom and shows `open` lines
        // (the `log1`..`log8` heights, 22 + 16 (n - 1)); re844: a resized
        // log up to its own lines (past 8 the frame stretches upwards).
        let open = open.filter(|_| !full).map(|n| n.min(lines));
        let drop = open.map_or(-grow, |n| rows_h - line_h * n as i32);
        let (rx, ry, _, rh) = menu.rect(0);
        // re844: a faded log paints its window on a layer.
        let faded = extra.opacity.filter(|o| *o < 100);
        let under = faded.map(|_| {
            let blank = Canvas {
                width: self.canvas.width,
                height: self.canvas.height,
                pixels: vec![0; self.canvas.pixels.len()],
            };
            std::mem::replace(&mut self.canvas, blank)
        });
        // The theme under the window, then its frame stretched to the
        // log's width; kept between frames (`PaintCache`), since it only
        // changes with the log's place and size.
        let quads: Vec<Quad> = root
            .refs
            .iter()
            .find(|r| r.slot == crate::layout::SLOT_NORMAL)
            .and_then(|r| {
                art.layout
                    .sheets
                    .get(&r.sheet)
                    .and_then(|s| s.get(r.sprite as usize))
            })
            .map(|quads| {
                quads
                    .iter()
                    .cloned()
                    .map(|mut q| {
                        let grow = (width - root.w as i32) as i16;
                        for v in [1, 3] {
                            q.verts[v].0 += grow;
                        }
                        q.src.0 += grow;
                        for v in [2, 3] {
                            q.verts[v].1 -= drop as i16;
                        }
                        // A taller log than the client's stretches its
                        // frame (src kept).
                        if drop > 0 && q.src.1 > drop as i16 {
                            q.src.1 -= drop as i16;
                        }
                        q
                    })
                    .collect()
            })
            .unwrap_or_default();
        let anchor = (x, y + drop);
        let theme = self.skin.clone().map(|skin| {
            let px = self.rect_px(t, (rx, ry + drop, width, rh - drop));
            (skin, px)
        });
        let area = crate::layout::union_area(
            theme
                .as_ref()
                .map(|(_, r)| (r.x, r.y, r.x + r.w, r.y + r.h)),
            art.layout.quads_extent(&self.canvas, t, &quads, anchor),
        );
        let frame = quads.clone();
        let key = LogFrame {
            art: art as *const FieldArt as usize,
            skin: theme
                .as_ref()
                .map(|(skin, px)| (Arc::as_ptr(skin) as usize, (px.x, px.y, px.w, px.h))),
            t: [t.sx, t.sy, t.ox, t.oy].map(f32::to_bits),
            anchor,
            quads,
        };
        let mut cache = std::mem::take(&mut self.log_frame);
        cache.paint(&mut self.canvas, key, area, |canvas| {
            if let Some((skin, px)) = &theme {
                skin.paint_theme(canvas, *px, t.sx);
            }
            art.layout.paint_quads(canvas, t, &frame, anchor, WHITE);
        });
        self.log_frame = cache;
        if let (Some(opacity), Some(under)) = (faded, under) {
            let layer = std::mem::replace(&mut self.canvas, under);
            let px = self.rect_px(t, (x, y + drop, width, root.h as i32 - drop));
            let m = 4;
            crate::placement::composite_alpha(
                &mut self.canvas,
                &layer,
                (
                    px.x as i32 - m,
                    px.y as i32 - m,
                    px.w as i32 + 2 * m,
                    px.h as i32 + 2 * m,
                ),
                (0, 0),
                f32::from(opacity) / 100.,
            );
        }
        if full {
            // The full log keeps its own title element.
            art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
                hidden: i == 0,
                ..Look::default()
            });
        }
        let rows = if full {
            ((root.h as i32 - 24) / line_h) as usize
        } else {
            open.unwrap_or(lines)
        };
        let text_w = ((width - 8) as f32 / text) as i32;
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        // An event menu's rows that name an item: its small icon first, the
        // text after it.
        const ICON_W: i32 = 18;
        let mut icons: std::collections::BTreeMap<usize, Option<u32>> = Default::default();
        for (i, line) in state.log.iter().enumerate() {
            let item = state.event.as_ref().and_then(|e| {
                let id = e.item(i.checked_sub(e.lines.len())?)?;
                self.item_art.as_ref()?.get(id).map(|_| id)
            });
            let indent = if item.is_some() { ICON_W } else { 0 };
            for (part, l) in art.wrap(line, text_w - indent).into_iter().enumerate() {
                if item.is_some() {
                    icons.insert(lines.len(), item.filter(|_| part == 0));
                }
                lines.push((l, WHITE));
            }
        }
        if let Some(notice) = &m.message {
            for l in art.wrap(notice, text_w) {
                lines.push((l, NOTICE));
            }
        }
        let shown: Vec<_> = lines
            .iter()
            .skip(lines.len().saturating_sub(rows))
            .cloned()
            .collect();
        let first = lines.len() - shown.len();
        let bottom = y + root.h as i32;
        let n = shown.len() as i32;
        for (i, (line, tint)) in shown.iter().enumerate() {
            let k = n - 1 - i as i32;
            let ly = bottom - line_h * (k + 1);
            if text == 1. {
                let mut left = x + 4;
                if let Some(item) = icons.get(&(first + i)) {
                    if let Some(icon) = item.and_then(|id| self.list_icon(id)) {
                        self.icon(&icon, t.point(left as f32, ly as f32), false);
                    }
                    left += ICON_W;
                }
                self.owned_text(art, t, line, (left, ly), *tint, text_w);
            } else {
                let (px, py) = t.point((x + 4) as f32, ly as f32);
                let sized = Transform {
                    sx: t.sx * text,
                    sy: t.sy * text,
                    ox: px.round(),
                    oy: py.round(),
                };
                self.owned_text(art, sized, line, (0, 0), *tint, text_w);
            }
        }
        let px = self.rect_px(t, (x, y + drop, width, root.h as i32 - drop));
        self.bounds.push(px);
    }

    fn party_rows(&self, m: &Model, state: &FieldState) -> Vec<field::Member> {
        let mut party = state.party.clone();
        if party.is_empty() {
            party.push(field::Member {
                name: m.name.clone(),
                hp: (m.hp.0.into(), m.hp.1.into()),
                mp: (m.mp.0.into(), m.mp.1.into()),
                tp: m.tp.into(),
                ..field::Member::default()
            });
        }
        party.truncate(6);
        party
    }

    /// `text` at `scale` with its right edge at design point `right` (x)
    /// and its top at `right.1`.
    #[allow(clippy::too_many_arguments)]
    fn number(
        &mut self,
        art: &FieldArt,
        t: Transform,
        text: &str,
        right: (i32, i32),
        scale: f32,
        tint: [f32; 4],
    ) {
        let w = art.text_width(text) as f32 * scale;
        let (px, py) = t.point(right.0 as f32 - w, right.1 as f32);
        let small = Transform {
            sx: scale,
            sy: scale,
            ox: px.round(),
            oy: py.round(),
        };
        art.paint_text(&mut self.canvas, small, text, (0, 0), tint, i32::MAX);
        self.visible.push(text.to_string());
    }

    /// re910: `text` right-aligned at `right.0` with its baseline on
    /// `right.1` (design pixels) at `scale`.
    fn number_on(
        &mut self,
        art: &FieldArt,
        t: Transform,
        text: &str,
        right: (i32, f32),
        scale: f32,
        tint: [f32; 4],
    ) {
        let w = art.text_width(text) as f32 * scale;
        let (px, py) = t.point(right.0 as f32 - w, right.1 - HUD_BASELINE * scale);
        let small = Transform {
            sx: scale,
            sy: scale,
            ox: px.round(),
            oy: py.round(),
        };
        art.paint_text(&mut self.canvas, small, text, (0, 0), tint, i32::MAX);
        self.visible.push(text.to_string());
    }

    /// The `pname` job/level block left of a row: bracket, main job label
    /// and two digits, then the support job and its digits.
    /// Returns how far right of [`field::JOB_BLOCK`] the block starts
    /// (a block without a support job is closed up toward the window).
    fn job_block(
        &mut self,
        art: &FieldArt,
        t: Transform,
        member: &field::Member,
        row: (i32, i32),
        frame_left: i32,
    ) -> i32 {
        let Some(sheet) = art.job_sheet.clone() else {
            return 0;
        };
        let Some(main) = member.job else {
            return 0;
        };
        let at = (row.0 - field::JOB_BLOCK, row.1);
        let p = field::JOB_PARTS;
        // re892: with the engine font chosen the block is the same pieces
        // in that font (sharp at any size), not the `pname` sprites.
        if crate::font::engine_text_face().is_some() {
            self.job_block_text(art, t, member, main, at, &sheet, (row, frame_left));
            return 0;
        }
        // The frame: '[', '/', ']'; the '/' only with a support job.
        // Without one the '[' and the main job close up to the ']' (where
        // the '/' would be), so a short "[PLD20]" sits against the party
        // window instead of leaving a gap where the support job goes.
        let frame: Vec<Quad> = art
            .layout
            .sheets
            .get(&sheet)
            .and_then(|s| s.get(field::JOB_FRAME))
            .cloned()
            .unwrap_or_default();
        let x0 = |q: &Quad| q.verts.iter().map(|v| v.0).min().unwrap_or(0);
        let slash = |q: &Quad| (30..60).contains(&q.verts[0].0);
        let close = |q: &Quad| q.verts[0].0 >= 60;
        let shift = match (
            member.sub,
            frame.iter().filter(|q| slash(q)).map(x0).min(),
            frame.iter().filter(|q| close(q)).map(x0).min(),
        ) {
            (None, Some(s), Some(c)) if c > s => i32::from(c - s),
            _ => 0,
        };
        let open: Vec<Quad> = frame
            .iter()
            .filter(|q| !slash(q) && !close(q))
            .cloned()
            .collect();
        let closing: Vec<Quad> = frame
            .iter()
            .filter(|q| close(q) || (member.sub.is_some() && slash(q)))
            .cloned()
            .collect();
        // re894: in a stretched viewport the labels are noted and
        // drawn sharp at the screen's size (their own pixel look).
        let main_at = (at.0 + shift, at.1);
        crate::field::paint_or_defer_quads(&mut self.canvas, &art.layout, t, &open, main_at, WHITE);
        crate::field::paint_or_defer_quads(&mut self.canvas, &art.layout, t, &closing, at, WHITE);
        let sprite = |hud: &mut Self, i: usize, at: (i32, i32)| {
            if let Some(quads) = art.layout.sheets.get(&sheet).and_then(|s| s.get(i)) {
                crate::field::paint_or_defer_quads(
                    &mut hud.canvas,
                    &art.layout,
                    t,
                    quads,
                    at,
                    [1.; 4],
                );
            }
        };
        let piece =
            |hud: &mut Self, jl: field::JobLevel, from: i32, label: i32, digits: [i32; 2]| {
                if (1..=22).contains(&jl.job) {
                    sprite(hud, jl.job as usize, (from + label, at.1));
                }
                let level = jl.level.min(99);
                for (k, d) in [level / 10, level % 10].into_iter().enumerate() {
                    if k == 0 && d == 0 {
                        continue;
                    }
                    sprite(
                        hud,
                        field::JOB_DIGIT0 + d as usize,
                        (from + digits[k], at.1),
                    );
                }
            };
        piece(self, main, main_at.0, p[0], [p[1], p[2]]);
        if let Some(sub) = member.sub {
            piece(self, sub, at.0, p[3], [p[4], p[5]]);
        }
        self.visible
            .push(format!("Job {} Lv{}", main.job, main.level));
        shift
    }

    /// re892: the job/level block in the engine font, vertically centred on
    /// the frame, at the party numbers' scale. re900: laid out by the
    /// measured text ("[RDM 4/WAR 16]") from the frame's '[' onwards, not
    /// at the `pname` sprites' columns, which left a gap after a short
    /// label or a one-digit level. re910: with the outline font the block
    /// ends [`JOB_GAP`] left of the party window's frame (the sprites'
    /// fixed start left a short "[PLD 6]" floating far from its row) and
    /// stands on the row's name baseline ([`ROW_NAME_BASELINE`]).
    #[allow(clippy::too_many_arguments)]
    fn job_block_text(
        &mut self,
        art: &FieldArt,
        t: Transform,
        member: &field::Member,
        main: field::JobLevel,
        at: (i32, i32),
        sheet: &str,
        (row, frame_left): ((i32, i32), i32),
    ) {
        let frame: Vec<Quad> = art
            .layout
            .sheets
            .get(sheet)
            .and_then(|s| s.get(field::JOB_FRAME))
            .cloned()
            .unwrap_or_default();
        let (top, bottom) = frame
            .iter()
            .flat_map(|q| q.verts.iter().map(|v| i32::from(v.1)))
            .fold((i32::MAX, i32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        let (top, bottom) = if top > bottom { (0, 10) } else { (top, bottom) };
        // The '[' where the frame's sprite draws it.
        let left = frame
            .iter()
            .flat_map(|q| q.verts.iter().map(|v| i32::from(v.0)))
            .min()
            .unwrap_or(0);
        let scale = ROW_NUMBER_SCALE;
        // A label and its level stand 3/4 of a digit apart (the font's
        // space is narrower than the sprites' gap and read as one word).
        let space = art.text_width("0") as f32 * scale * 0.75;
        let parts = job_line_parts(main, member.sub);
        let outline = crate::font::text_mode() == crate::font::TextMode::Outline;
        let (mut x, y) = if outline {
            let width: f32 = parts
                .iter()
                .map(|(text, spaced)| {
                    art.text_width(text) as f32 * scale + if *spaced { space } else { 0. }
                })
                .sum();
            (
                (frame_left - JOB_GAP) as f32 - width,
                (row.1 + ROW_NAME_BASELINE) as f32 - HUD_BASELINE * scale,
            )
        } else {
            // The owned HUD glyphs' capitals hang 0..11 below the line top.
            (
                (at.0 + left) as f32,
                at.1 as f32 + (top + bottom) as f32 / 2. - 5.5 * scale,
            )
        };
        for (text, spaced) in parts {
            if spaced {
                x += space;
            }
            let (px, py) = t.point(x, y);
            let small = Transform {
                sx: scale,
                sy: scale,
                ox: px.round(),
                oy: py.round(),
            };
            art.paint_text(&mut self.canvas, small, &text, (0, 0), GREY, i32::MAX);
            x += art.text_width(&text) as f32 * scale;
        }
        self.visible
            .push(format!("Job {} Lv{}", main.job, main.level));
    }

    fn party_list(
        &mut self,
        art: &FieldArt,
        party: &[field::Member],
        t: Transform,
        shown: [i32; 4],
    ) {
        let name = format!("ptw{}", party.len());
        let Some(t) = self.owned_menu_at(art, &name, t) else {
            return;
        };
        let menu = art.menu(&name).unwrap().clone();
        let s = ROW_NUMBER_SCALE;
        let frame_left = menu.rect(0).0;
        // re910: with the outline font the name stands on the HP bar's
        // foot with the HP figure, and TP and MP on the MP bar's foot.
        let outline = crate::font::text_mode() == crate::font::TextMode::Outline;
        for (i, member) in party.iter().enumerate() {
            let (ax, ay) = menu.anchor(i + 1);
            let shift = self.job_block(art, t, member, (ax, ay), frame_left);
            if i > 0 {
                self.row_statuses(art, t, member, (ax, ay), shift);
            }
            let percent = |v: u32, max: u32| percent(v, max) as f32 / 100.;
            let (hp_f, mp_f) = if i == 0 {
                (shown[0] as f32 / 100., shown[1] as f32 / 100.)
            } else {
                (
                    percent(member.hp.0, member.hp.1),
                    percent(member.mp.0, member.mp.1),
                )
            };
            if member.hp.1 > 0 {
                self.owned_gauge(
                    art,
                    t,
                    (ax + ROW_HP_BAR.0, ay + ROW_HP_BAR.1),
                    ROW_HP_GAUGE,
                    ROW_GAUGE_H,
                    hp_f,
                    HP_TINT,
                );
                self.owned_gauge(
                    art,
                    t,
                    (ax + ROW_TP_BAR.0, ay + ROW_TP_BAR.1),
                    ROW_TP_GAUGE,
                    ROW_GAUGE_H,
                    member.tp as f32 / 3000.,
                    TP_TINT_2,
                );
            }
            if member.mp.1 > 0 {
                self.owned_gauge(
                    art,
                    t,
                    (ax + ROW_MP_BAR.0, ay + ROW_MP_BAR.1),
                    ROW_MP_GAUGE,
                    ROW_GAUGE_H,
                    mp_f,
                    MP_TINT,
                );
            }
            // Numbers end at the given x: HP (+88, +1), MP (+98, +10),
            // TP (+48, +10).
            let hp = if member.hp.1 == 0 {
                "--".to_owned()
            } else {
                member.hp.0.to_string()
            };
            let hp_w = (art.text_width(&hp) as f32 * s).ceil() as i32;
            let colour = if member.hp.1 == 0 {
                GREY
            } else {
                rgb(self.hp_colour(member.hp.0, member.hp.1))
            };
            let tp = if member.hp.1 == 0 {
                "--".to_owned()
            } else {
                member.tp.to_string()
            };
            let tint = if member.tp >= 1000 { TP_READY } else { GREY };
            if outline {
                // re910: the whole name when it fits its column (up to the
                // HP figure), else smaller, else cut by width with the
                // ellipsis; never the sprites' fixed seven letters.
                let mp = (member.mp.1 > 0).then(|| member.mp.0.to_string());
                let row = row_layout(
                    (ax, ay),
                    art.text_width(&member.name),
                    [
                        art.text_width(&hp),
                        mp.as_deref().map_or(0, |m| art.text_width(m)),
                        art.text_width(&tp),
                    ],
                );
                self.fitted_text(
                    art,
                    t,
                    &member.name,
                    (ax, ay + ROW_NAME_BASELINE - HUD_BASELINE as i32),
                    WHITE,
                    row.column,
                    (ROW_NAME_SCALE, NAME_FIT_MIN),
                );
                let foot = (ay + ROW_NAME_BASELINE) as f32;
                self.number_on(art, t, &hp, (ax + ROW_HP_RIGHT, foot), s, colour);
                let foot = (ay + ROW_MP_BASELINE) as f32;
                if let Some(mp) = &mp {
                    self.number_on(art, t, mp, (ax + ROW_MP_RIGHT, foot), s, WHITE);
                }
                self.number_on(art, t, &tp, (ax + ROW_TP_RIGHT, foot), s, tint);
                continue;
            }
            // re915: the game font's name stands on the HP bar's top at the
            // figures' size (its 14 px line crossed the bar and was cut to
            // seven letters: "Interio..."), the whole name when it fits
            // before the HP figure, else smaller, else cut.
            let top = ay + ROW_GAME_NAME_BASELINE - HUD_BASELINE as i32;
            self.fitted_text(
                art,
                t,
                &member.name,
                (ax, top),
                WHITE,
                88 - hp_w - 2,
                (ROW_NUMBER_SCALE, PARTY_FIT_MIN),
            );
            self.number(art, t, &hp, (ax + 88, ay + 1), s, colour);
            if member.mp.1 > 0 {
                let mp = member.mp.0.to_string();
                self.number(art, t, &mp, (ax + 98, ay + 10), s, WHITE);
            }
            self.number(art, t, &tp, (ax + 48, ay + 10), s, tint);
        }
    }

    /// The enemy gauge's line (`crate::enemy`) at row anchor `(ax, ay)`: the
    /// name, the HP bar where a party row's stands and the percent left.
    pub(super) fn enemy_row(
        &mut self,
        art: &FieldArt,
        t: Transform,
        (ax, ay): (i32, i32),
        enemy: &crate::enemy::EnemyGauge,
    ) {
        self.owned_gauge(
            art,
            t,
            (ax + ROW_HP_BAR.0, ay + ROW_HP_BAR.1),
            ROW_HP_GAUGE,
            ROW_GAUGE_H,
            enemy.fraction(),
            HP_TINT,
        );
        let outline = crate::font::text_mode() == crate::font::TextMode::Outline;
        let (top, scale) = if outline {
            (
                ay + ROW_NAME_BASELINE - HUD_BASELINE as i32,
                (ROW_NAME_SCALE, NAME_FIT_MIN),
            )
        } else {
            (
                ay + ROW_GAME_NAME_BASELINE - HUD_BASELINE as i32,
                (ROW_NUMBER_SCALE, PARTY_FIT_MIN),
            )
        };
        let colour = rgb([244, 172, 154]);
        self.fitted_text(art, t, &enemy.name, (ax, top), colour, ROW_MP_RIGHT, scale);
        let label = format!("{}%", enemy.percent());
        let colour = rgb(self.hp_colour(enemy.hp.0, enemy.hp.1));
        if outline {
            let foot = (ay + ROW_MP_BASELINE) as f32;
            self.number_on(
                art,
                t,
                &label,
                (ax + ROW_TP_RIGHT, foot),
                ROW_NUMBER_SCALE,
                colour,
            );
        } else {
            let w = art.text_width(&label);
            self.owned_text(art, t, &label, (ax + ROW_TP_RIGHT - w, ay + 10), colour, w);
        }
    }

    /// The pet gauge's line (`crate::pet`) at row anchor `(ax, ay)`, as the
    /// client draws it: the name, the HP bar where a party row's stands
    /// and the TP figure where a party row's ends (none for a luopan); no
    /// HP or MP figure.
    pub(super) fn pet_row(
        &mut self,
        art: &FieldArt,
        t: Transform,
        (ax, ay): (i32, i32),
        pet: &crate::pet::PetGauge,
    ) {
        let s = ROW_NUMBER_SCALE;
        if pet.hp.1 > 0 {
            self.owned_gauge(
                art,
                t,
                (ax + ROW_HP_BAR.0, ay + ROW_HP_BAR.1),
                ROW_HP_GAUGE,
                ROW_GAUGE_H,
                pet.hp_fraction(),
                HP_TINT,
            );
        }
        let tp = pet.tp.map(|tp| {
            let tint = if tp >= 1000 { TP_READY } else { GREY };
            (tp.to_string(), tint)
        });
        // The name runs up to the row's end (no HP figure beside it).
        let room = ROW_MP_RIGHT;
        if crate::font::text_mode() == crate::font::TextMode::Outline {
            self.fitted_text(
                art,
                t,
                &pet.name,
                (ax, ay + ROW_NAME_BASELINE - HUD_BASELINE as i32),
                WHITE,
                room,
                (ROW_NAME_SCALE, NAME_FIT_MIN),
            );
            if let Some((tp, tint)) = tp {
                let foot = (ay + ROW_MP_BASELINE) as f32;
                self.number_on(art, t, &tp, (ax + ROW_TP_RIGHT, foot), s, tint);
            }
            return;
        }
        let top = ay + ROW_GAME_NAME_BASELINE - HUD_BASELINE as i32;
        self.fitted_text(
            art,
            t,
            &pet.name,
            (ax, top),
            WHITE,
            room,
            (ROW_NUMBER_SCALE, PARTY_FIT_MIN),
        );
        if let Some((tp, tint)) = tp {
            self.number(art, t, &tp, (ax + ROW_TP_RIGHT, ay + 10), s, tint);
        }
    }

    fn target_window(&mut self, art: &FieldArt, target: &Target, screen: (u32, u32), shown: i32) {
        let Some(menu) = art.menu("targetwi") else {
            return;
        };
        let t = self.placed_at(
            Element::ClassicTarget,
            art.place("targetwi", screen),
            menu.rect(0),
            screen,
        );
        let Some(t) = self.owned_menu_at(art, "targetwi", t) else {
            return;
        };
        let (x, y) = menu.anchor(0);
        let w = menu.elements[0].w as i32;
        let colour = if target.hostile {
            rgb([244, 172, 154])
        } else {
            WHITE
        };
        // Room for the widest distance, so the name keeps its size.
        let far = if target.distance.is_empty() {
            0
        } else {
            (art.text_width("00.0'") as f32 * DISTANCE_SCALE).ceil() as i32 + 3
        };
        // re915: a long name is drawn smaller to fit the window.
        self.fitted_text(
            art,
            t,
            &target.name,
            (x + 5, y + 6),
            colour,
            w - 13 - far,
            (1., NAME_FIT_MIN),
        );
        if far > 0 {
            // The distance ends the name's line, drawn a little smaller.
            let width = (art.text_width(&target.distance) as f32 * DISTANCE_SCALE).ceil() as i32;
            self.fitted_text(
                art,
                t,
                &target.distance,
                (x + w - 8 - width, y + 6),
                WHITE,
                width + 1,
                (DISTANCE_SCALE, DISTANCE_SCALE),
            );
        }
        if let Some((hp, max)) = target.hp {
            let p = if shown >= 0 {
                shown
            } else {
                percent(hp.into(), max.into())
            };
            self.owned_gauge(
                art,
                t,
                (x + 28, y + 29),
                TARGET_GAUGE,
                4,
                p as f32 / 100.,
                HP_TINT,
            );
            let label = format!("{p}%");
            let colour = rgb(self.hp_colour(hp.into(), max.into()));
            if crate::font::text_mode() == crate::font::TextMode::Outline {
                // re910: the outline font's "62%" was cut to "62" by the
                // 24-pixel column; the figure now ends 3 px before the bar,
                // on the bar's foot, at the party figures' scale (smaller
                // only if "100%" would not fit from the frame's inner edge).
                let room = 28 - 3 - 2;
                let widest = art.text_width("100%").max(1) as f32;
                let scale = (room as f32 / widest).min(ROW_NUMBER_SCALE);
                self.number_on(art, t, &label, (x + 25, (y + 29 + 4) as f32), scale, colour);
            } else {
                self.owned_text(art, t, &label, (x + 5, y + 25), colour, 24);
            }
        }
    }

    fn owned_open_menu(&mut self, art: &FieldArt, view: &field::MenuView, screen: (u32, u32)) {
        let name = view.kind.record();
        let Some(menu) = art.menu(name) else {
            return;
        };
        let t = self.menus_at(art, name, screen);
        let focus = view.focus;
        // Focus pop: up-left by one; pressed: down-right by one.
        let nudge = if view.pressed { (1, 1) } else { (-1, -1) };
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
            focused: i == focus,
            dim: view.disabled.contains(&i),
            nudge: if i == focus { nudge } else { (0, 0) },
            ..Look::default()
        });
        art.layout
            .paint_cursor(&mut self.canvas, menu, t, focus, view.frame);
        let px = self.rect_px(t, menu.rect(0));
        self.bounds.push(px);
        self.visible.push(
            match view.kind {
                MenuKind::Main => "Main menu",
                MenuKind::Social => "Social menu",
                MenuKind::Magic => "Magic menu",
                MenuKind::Abilities => "Abilities menu",
                MenuKind::Normal | MenuKind::Battle | MenuKind::Attack => "Command menu",
            }
            .into(),
        );
    }

    /// The owned action list (magic, abilities, emotes...): the record's
    /// frame, twelve rows and hand. Engine-authored (retail parts): the
    /// list's name over it with a Back mark at its right; clicking the
    /// chosen row again uses it (Enter on the keyboard); the owned
    /// `numctrl` page marks on its edge; the chosen row's details, notice
    /// and target in the client's item-info window (the one whose height
    /// fits them) at its place, as the item window's.
    fn owned_action_list(&mut self, art: &FieldArt, list: &field::ActionList, screen: (u32, u32)) {
        let Some(menu) = art.menu(list.record) else {
            return;
        };
        let t = self.menus_at(art, list.record, screen);
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, |i| Look {
            hidden: i != 0,
            ..Look::default()
        });
        let (x, y) = menu.anchor(0);
        let (_, _, w, h) = menu.rect(0);
        let page = list.selected / 12 * 12;
        let back_w = art.text_width("Back");
        self.owned_text(art, t, &list.title, (x + 4, y - 18), WHITE, w - back_w - 16);
        self.owned_text(art, t, "Back", (x + w - 4 - back_w, y - 18), NOTICE, back_w);
        let back = self.rect_px(t, (x + w - back_w - 8, y - 19, back_w + 8, 17));
        self.hits.push((back, Hit::FieldMenuBack));
        for (i, row) in list.rows.iter().skip(page).take(12).enumerate() {
            let selected = page + i == list.selected;
            let at = (x + 20, y + 4 + i as i32 * 16);
            self.owned_text(
                art,
                t,
                &row.label,
                at,
                if row.blocker.is_some() { GREY } else { WHITE },
                156,
            );
            if selected {
                // re821: the list's own hand cursor (`magic`/`ability` root
                // slot 6, `anc_s`) beside the row element, as every owned
                // list points, instead of a text mark.
                art.layout.paint_cursor(&mut self.canvas, menu, t, i + 1, 0);
            }
            let hit = self.rect_px(t, (x + 4, at.1, 174, 16));
            let target = if selected {
                Hit::FieldMenuConfirm(row.id)
            } else {
                row.choose
            };
            self.hits.push((hit, target));
        }
        if list.rows.is_empty() {
            self.owned_text(art, t, "No learned actions", (x + 8, y + 8), GREY, 170);
        }
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        let marks = art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4);
        for (more, sprite, at, hit) in [
            (page > 0, 4, (x + w - 18, y + 3), Hit::FieldMenuPage(false)),
            (
                page + 12 < list.rows.len(),
                3,
                (x + w - 18, y + h - 13),
                Hit::FieldMenuPage(true),
            ),
        ] {
            if !more {
                continue;
            }
            if marks {
                art.layout
                    .paint_turned_sprite(&mut self.canvas, t, "numctrl", sprite, at);
            }
            let r = self.rect_px(t, (at.0 - 4, at.1 - 4, 18, 18));
            self.hits.push((r, hit));
        }
        if let Some(row) = list.rows.get(list.selected) {
            self.action_info(art, list, row, screen);
        }
        self.visible.push(format!(
            "{} | {}/{} | Enter confirm | Esc back",
            list.title,
            list.selected
                .saturating_add(usize::from(!list.rows.is_empty())),
            list.rows.len()
        ));
    }

    /// The chosen action's name, details, notice and target in the client's
    /// item-info window (`iteminfo`..`item12in`) at `iteminfo`'s place.
    fn action_info(
        &mut self,
        art: &FieldArt,
        list: &field::ActionList,
        row: &field::ActionRow,
        screen: (u32, u32),
    ) {
        // Right of the record's icon box, as the item window's text.
        const TEXT_X: i32 = 44;
        const TEXT_W: i32 = 366 - TEXT_X - 8;
        let mut lines: Vec<(String, [f32; 4])> = row
            .details
            .iter()
            .flat_map(|d| art.wrap(d, TEXT_W))
            .map(|l| (l, WHITE))
            .collect();
        if let Some(blocker) = &row.blocker {
            lines.extend(art.wrap(blocker, TEXT_W).into_iter().map(|l| (l, NOTICE)));
        }
        if let Some(target) = &list.target {
            lines.push((format!("Target: {target}"), WHITE));
        }
        lines.truncate(crate::items::INFO_LINES - 1);
        let record = crate::items::info_record(1 + lines.len());
        let Some(menu) = art.menu(record).or_else(|| art.menu("iteminfo")) else {
            return;
        };
        let t = art.place("iteminfo", screen);
        self.theme_under(t, menu.rect(0));
        art.layout
            .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
        let (x, y, _, _) = menu.rect(0);
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        let name = art.fit_ellipsis(&row.label, TEXT_W);
        self.owned_text(art, t, &name, (x + TEXT_X, y + 4), WHITE, TEXT_W);
        for (k, (line, tint)) in lines.iter().enumerate() {
            self.owned_text(
                art,
                t,
                line,
                (x + TEXT_X, y + 20 + 16 * k as i32),
                *tint,
                TEXT_W,
            );
        }
    }

    /// `helpwind`: the focused element's help string, then the engine
    /// hotkeys for that entry, on the window's one line. re924: text wider
    /// than the line is word-wrapped into pages shown in turn
    /// ([`help_page`]); the glyph-at-a-time scroll it replaced was cut
    /// mid-word at both ends ("Press right directio", "chat mod").
    fn help_window(&mut self, art: &FieldArt, view: &field::MenuView, screen: (u32, u32)) {
        let help = art.help(view.kind.record(), view.focus).unwrap_or("");
        if help.is_empty() && view.hotkeys.is_empty() {
            return;
        }
        let at = self.menus_at(art, "helpwind", screen);
        let Some(t) = self.owned_menu_at(art, "helpwind", at) else {
            return;
        };
        let menu = art.menu("helpwind").unwrap();
        let (x, y, w, _) = menu.rect(0);
        let inner = w - 12;
        let mut chars: Vec<(char, [f32; 4])> = help.chars().map(|c| (c, WHITE)).collect();
        if !view.hotkeys.is_empty() {
            if !chars.is_empty() {
                chars.extend("   ".chars().map(|c| (c, WHITE)));
            }
            chars.extend(view.hotkeys.chars().map(|c| (c, NOTICE)));
        }
        paint_help_line(
            &mut self.canvas,
            art,
            t,
            &chars,
            (x + 6, y + 9),
            inner,
            view.focus_ticks,
        );
        self.visible.push(help.to_string());
        if !view.hotkeys.is_empty() {
            self.visible.push(view.hotkeys.clone());
        }
    }
}

/// re924: how long each page of a wrapped help line shows (60 ticks a
/// second).
pub(super) const HELP_PAGE_TICKS: u32 = 180;

/// re924: a help line's characters word-wrapped into lines of at most
/// `inner` pixels: broken only at spaces (and at a newline), the spaces at
/// a break dropped; only a single word wider than the line itself is cut,
/// where it stops fitting.
pub(super) fn help_lines(
    art: &FieldArt,
    chars: &[(char, [f32; 4])],
    inner: i32,
) -> Vec<std::ops::Range<usize>> {
    let width = |c: char| art.text_width(&c.to_string());
    let n = chars.len();
    let mut lines = Vec::new();
    let mut i = 0;
    while i < n {
        while i < n && matches!(chars[i].0, ' ' | '\n') {
            i += 1;
        }
        if i >= n {
            break;
        }
        let start = i;
        let mut used = 0;
        // The end of the last whole word that fits, and of the last one
        // before a gap of two or more spaces (between the help string and
        // the hotkeys, or two hotkeys), with the width used there.
        let mut word_end = None;
        let mut gap_end = None;
        let mut end = start;
        while end < n && chars[end].0 != '\n' {
            let a = width(chars[end].0);
            if used + a > inner {
                break;
            }
            used += a;
            end += 1;
            if end < n && matches!(chars[end].0, ' ' | '\n') && chars[end - 1].0 != ' ' {
                word_end = Some(end);
                if chars.get(end + 1).is_some_and(|c| c.0 == ' ') {
                    gap_end = Some((end, used));
                }
            }
        }
        let cut = if end >= n || chars[end].0 == '\n' {
            end
        } else if let Some((gap, _)) = gap_end.filter(|g| g.1 * 3 >= inner) {
            // re924: a line that must break breaks at such a gap when it
            // holds a third of the line, so a hotkey stays whole.
            gap
        } else if chars[end].0 == ' ' {
            end
        } else {
            word_end.unwrap_or(end.max(start + 1))
        };
        lines.push(start..cut);
        i = cut;
    }
    lines
}

/// re924: the help line's page `ticks` after focus: one of
/// [`help_lines`]' lines, each shown [`HELP_PAGE_TICKS`] in turn.
pub(super) fn help_page(
    art: &FieldArt,
    chars: &[(char, [f32; 4])],
    inner: i32,
    ticks: u32,
) -> std::ops::Range<usize> {
    let lines = help_lines(art, chars, inner);
    if lines.is_empty() {
        return 0..0;
    }
    lines[(ticks / HELP_PAGE_TICKS) as usize % lines.len()].clone()
}

/// re924: paint the help line's current page with its top-left at `at`.
pub(super) fn paint_help_line(
    canvas: &mut crate::hud::Canvas,
    art: &FieldArt,
    t: Transform,
    chars: &[(char, [f32; 4])],
    at: (i32, i32),
    inner: i32,
    ticks: u32,
) {
    let mut dx = 0;
    for &(c, tint) in &chars[help_page(art, chars, inner, ticks)] {
        let one = c.to_string();
        let adv = art.text_width(&one);
        if dx + adv > inner {
            break;
        }
        art.paint_text(canvas, t, &one, (at.0 + dx, at.1), tint, adv);
        dx += adv;
    }
}

/// re900: the engine-font job line's pieces in order, each with whether a
/// space comes before it: "[", the main label and its level (after a
/// space), with a support job "/", its label and level, then "]". A job
/// the client has no label for shows its level alone (its sprite was left
/// out too).
fn job_line_parts(main: field::JobLevel, sub: Option<field::JobLevel>) -> Vec<(String, bool)> {
    let mut out = vec![("[".to_string(), false)];
    for (i, jl) in std::iter::once(main).chain(sub).enumerate() {
        if i > 0 {
            out.push(("/".to_string(), false));
        }
        let label = crate::modern::job_abbreviation(jl.job);
        if let Some(name) = label {
            out.push((name.to_string(), false));
        }
        out.push((jl.level.min(99).to_string(), label.is_some()));
    }
    out.push(("]".to_string(), false));
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::layout::{Element, Image, LayoutArt, Menu, SpriteRef};
    use std::collections::HashMap;

    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }
    fn el(x: i16, y: i16, w: i16, h: i16, nav: [u8; 12], sprite: Option<u16>) -> Element {
        Element {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav,
            refs: sprite
                .map(|s| SpriteRef {
                    slot: 0,
                    sheet: "win".into(),
                    sprite: s,
                })
                .into_iter()
                .collect(),
        }
    }
    /// One solid sprite per window size, a 2-glyph text sheet and one icon.
    pub(crate) fn art() -> FieldArt {
        let solid = |w: i16, h: i16| {
            vec![crate::field::quad(
                0,
                (0, 0, w.into(), h.into()),
                (1, 1, 0, 0),
                [0x80; 4],
            )]
        };
        let row = [0, 1, 1, 1, 1, 1, 1, 1, 0, 2, 2, 0];
        let menus = vec![
            (
                "ptw1",
                3,
                el(384, 398, 112, 34, [0; 12], Some(0)),
                vec![el(3, 7, 106, 14, row, None)],
            ),
            (
                "ptw2",
                3,
                el(384, 384, 112, 48, [0; 12], Some(0)),
                vec![el(3, 7, 106, 14, row, None), el(3, 21, 106, 14, row, None)],
            ),
            (
                "targetwi",
                3,
                el(384, 252, 112, 44, [0; 12], Some(1)),
                vec![],
            ),
            (
                "logwindo",
                2,
                el(16, 298, 366, 134, [0; 12], Some(2)),
                vec![],
            ),
            ("fulllog", 0, el(16, 48, 366, 384, [0; 12], Some(3)), vec![]),
            ("gaugewin", 0, el(16, 48, 128, 44, [0; 12], Some(4)), vec![]),
            (
                "casttime",
                0,
                el(16, 94, 128, 24, [0; 12], Some(5)),
                vec![el(0, 0, 102, 11, row, Some(6))],
            ),
            (
                "buff",
                0,
                el(142, 48, 240, 4, [0; 12], None),
                vec![el(2, 2, 24, 24, row, None)],
            ),
            (
                "menuwind",
                1,
                el(384, 48, 112, 202, [0; 12], Some(1)),
                vec![
                    el(16, 6, 88, 16, [0, 2, 2, 2, 2, 1, 1, 1, 0, 2, 2, 0], Some(7)),
                    el(
                        16,
                        22,
                        88,
                        16,
                        [0, 1, 1, 1, 1, 2, 2, 1, 0, 2, 2, 0],
                        Some(7),
                    ),
                ],
            ),
        ];
        let mut corners = HashMap::new();
        let menus = menus
            .into_iter()
            .map(|(name, corner, root, children)| {
                corners.insert(name.to_string(), corner);
                Menu {
                    name: name.into(),
                    space: (512, 448),
                    elements: std::iter::once(root).chain(children).collect(),
                }
            })
            .collect();
        let mut sheets = HashMap::new();
        sheets.insert(
            "win".to_string(),
            vec![
                solid(112, 34),
                solid(112, 44),
                solid(366, 134),
                solid(366, 384),
                solid(128, 44),
                solid(128, 24),
                vec![crate::field::quad(
                    0,
                    (26, 8, 64, 8),
                    (1, 1, 0, 0),
                    [0x80, 0x80, 0x80, 0x20],
                )],
                solid(88, 16),
            ],
        );
        sheets.insert("glyphs".to_string(), vec![solid(4, 8), solid(7, 11)]);
        sheets.insert("jobs".to_string(), vec![solid(5, 10); 40]);
        let layout = LayoutArt {
            menus,
            sheets,
            images: vec![Image {
                width: 1,
                height: 1,
                rgba: vec![200, 100, 50, 255],
            }],
        };
        let icon = Image {
            width: 32,
            height: 32,
            rgba: [0, 255, 0, 255].repeat(32 * 32),
        };
        FieldArt::new(layout, corners, "glyphs", HashMap::from([(40, icon)]), 32)
            .unwrap()
            .with_job_sheet("jobs")
            .unwrap()
    }
    /// re732: the test art plus `inventor` (ten 132x16 rows), `equip`
    /// (sixteen 32 px slots), `iteminfo`, `item4inf` and `helpwind`.
    pub(crate) fn hud_with_item_records() -> Option<GameHud> {
        let mut a = art();
        let row = [0, 1, 1, 1, 1, 1, 1, 1, 0, 2, 2, 0];
        let mut add = |name: &str, corner: u8, root: Element, children: Vec<Element>| {
            a.corners.insert(name.into(), corner);
            a.layout.menus.push(Menu {
                name: name.into(),
                space: (512, 448),
                elements: std::iter::once(root).chain(children).collect(),
            });
        };
        add(
            "inventor",
            0,
            el(16, 48, 182, 190, [0; 12], None),
            (0..10)
                .map(|k| el(3, 6 + 18 * k, 132, 16, row, None))
                .collect(),
        );
        add(
            "equip",
            0,
            el(130, 48, 182, 190, [0; 12], None),
            (0..16)
                .map(|k| el(24 + 34 * (k / 4), 11 + 34 * (k % 4), 32, 32, row, None))
                .collect(),
        );
        add("iteminfo", 0, el(16, 240, 366, 56, [0; 12], None), vec![]);
        add("item4inf", 2, el(16, 240, 366, 72, [0; 12], None), vec![]);
        add("helpwind", 0, el(130, 16, 252, 30, [0; 12], None), vec![]);
        let mut hud = GameHud::new(font()?).ok()?;
        hud.set_field_art(Some(Arc::new(a)));
        Some(hud)
    }
    /// re732: a model whose modal is the item list.
    pub(crate) fn item_model() -> Model {
        Model {
            modal: Some(Modal::Items {
                bag_capacity: 30,
                choices: vec![],
                selected: None,
                label: String::new(),
                details: vec![],
                quantity: 1,
                owned: 0,
                use_label: "Use".into(),
                use_blocker: None,
                discard_blocker: None,
                confirmation: None,
                pending: 0,
                pending_details: None,
                collect_enabled: false,
            }),
            target: None,
            ..model()
        }
    }
    /// The test art on a HUD (`None` without a system font).
    pub(crate) fn hud_with_art() -> Option<GameHud> {
        let mut hud = GameHud::new(font()?).ok()?;
        hud.set_field_art(Some(Arc::new(art())));
        Some(hud)
    }
    pub(crate) fn model() -> Model {
        Model {
            gil: None,
            modal: None,
            name: "Tester".into(),
            job: "Warrior".into(),
            hp: (50, 100),
            mp: (10, 20),
            tp: 1200,
            exp: None,
            status: "Resting".into(),
            message: Some("Notice".into()),
            target: Some(Target {
                name: "Bat".into(),
                distance: "4.4'".into(),
                detail: String::new(),
                hp: Some((40, 100)),
                hostile: true,
                notorious: false,
                note: String::new(),
            }),
            objective: "Find the bat".into(),
            objective_detail: String::new(),
            chat: vec![],
        }
    }
    fn px(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * c.width + x) * 4) as usize;
        c.pixels[o..o + 4].try_into().unwrap()
    }

    /// re778: a companion's statuses draw as small owned icons left of its
    /// row (ids without an icon are skipped); the player's row draws none
    /// (its statuses are the strip's), and the log stops short of them.
    #[test]
    fn owned_party_rows_show_companion_status_icons() {
        let Some(font) = font() else { return };
        let mut hud = GameHud::new(font).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        let state = |statuses: Vec<u16>| FieldState {
            party: vec![
                field::Member {
                    name: "Tester".into(),
                    hp: (50, 100),
                    statuses: vec![40],
                    ..field::Member::default()
                },
                field::Member {
                    name: "Healer".into(),
                    hp: (40, 80),
                    statuses,
                    ..field::Member::default()
                },
            ],
            ..FieldState::default()
        };
        hud.set_field(state(vec![40, 999]));
        hud.update(model(), (1280, 720), 1.).unwrap();
        let shown = hud.visible_lines();
        assert!(shown.iter().any(|s| s == "Healer status 40"), "{shown:?}");
        assert!(!shown.iter().any(|s| s.contains("status 999")));
        assert!(!shown.iter().any(|s| s == "Tester status 40"));
        let art = art();
        let with_job = |mut p: Vec<field::Member>| {
            p[0].job = Some(field::JobLevel { job: 1, level: 10 });
            p
        };
        let left = |p: &[field::Member]| hud.job_block_left(&art, p, (1280, 720));
        // No job blocks: no limit.
        assert_eq!(left(&state(vec![40]).party), None);
        let a = left(&with_job(state(vec![40, 40, 40]).party)).unwrap();
        let b = left(&with_job(state(Vec::new()).party)).unwrap();
        assert!(a < b, "{a} {b}");
    }

    /// re837: the retail field drops the engine's objective panel and the
    /// self panel, and the log shows only its open rows, bottom fixed.
    #[test]
    fn retail_field_hides_development_panels_and_collapses_the_log() {
        let Some(font) = font() else { return };
        let mut hud = GameHud::new(font).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        hud.set_field(FieldState {
            log: vec!["Hello".into()],
            ..FieldState::default()
        });
        let size = (1280, 720);
        hud.update(model(), size, 1.).unwrap();
        let legacy = hud.visible_lines().to_vec();
        assert!(legacy.iter().any(|s| s == "TP 1200/3000"), "{legacy:?}");
        assert!(legacy.iter().any(|s| s == "Find the bat"), "{legacy:?}");
        assert!(legacy.iter().any(|s| s == "Hello"), "{legacy:?}");
        let log_top = |hud: &GameHud| {
            hud.bounds
                .iter()
                .filter(|r| r.x == 16 && r.y + r.h == 720 - 16)
                .map(|r| r.y)
                .min()
        };
        assert_eq!(log_top(&hud), Some(720 - 448 + 298));
        hud.set_retail_field(Some(field::RetailField {
            log_rows: 0,
            ui_percent: 100,
        }));
        hud.update(model(), size, 1.).unwrap();
        let shown = hud.visible_lines();
        assert!(!shown.iter().any(|s| s.starts_with("TP ")), "{shown:?}");
        assert!(!shown.iter().any(|s| s == "Find the bat"), "{shown:?}");
        assert!(!shown.iter().any(|s| s == "Hello" || s == "Notice"));
        assert!(shown.iter().any(|s| s == "Bat"), "the target stays");
        assert_eq!(log_top(&hud), None);
        hud.set_retail_field(Some(field::RetailField {
            log_rows: 1,
            ui_percent: 100,
        }));
        hud.update(model(), size, 1.).unwrap();
        let shown = hud.visible_lines();
        assert!(shown.iter().any(|s| s == "Notice"), "{shown:?}");
        assert!(!shown.iter().any(|s| s == "Hello"), "{shown:?}");
        assert_eq!(log_top(&hud), Some(720 - 16 - 22));
    }

    /// re843: an untouched layout paints the same pixels; a moved party
    /// list keeps its distance from the screen edges at another size and
    /// is clamped on screen; edit mode outlines every element.
    #[test]
    fn layout_moves_owned_elements_by_their_edges_and_untouched_is_identical() {
        use crate::placement::{Edge, Element, LayoutRect, Placement};
        let Some(font) = font() else { return };
        let retail = Some(field::RetailField {
            log_rows: 8,
            ui_percent: 100,
        });
        let paint = |layout: Option<crate::placement::Layout>,
                     edit: Option<crate::placement::EditOverlay>,
                     size: (u32, u32)| {
            let mut hud = GameHud::new(font.clone()).unwrap();
            hud.set_field_art(Some(Arc::new(art())));
            hud.set_field(FieldState {
                log: vec!["Hello".into()],
                ..FieldState::default()
            });
            hud.set_retail_field(retail);
            if let Some(layout) = layout {
                hud.set_layout(layout, edit);
            }
            hud.update(model(), size, 1.).unwrap();
            let rects: Vec<LayoutRect> = hud.layout_rects().to_vec();
            (hud.canvas().pixels.clone(), rects)
        };
        let size = (1280, 720);
        let (before, rects) = paint(None, None, size);
        let (same, _) = paint(Some(Default::default()), None, size);
        assert!(before == same, "an untouched layout paints the same pixels");
        let party = |rects: &[LayoutRect]| {
            rects
                .iter()
                .find(|r| r.element == Element::ClassicParty)
                .map(|r| r.rect)
                .unwrap()
        };
        let home = party(&rects);
        assert!(rects.iter().any(|r| r.element == Element::ClassicLog));
        assert!(rects.iter().any(|r| r.element == Element::ClassicTarget));
        // The party list 20 px off the left edge and 30 off the bottom.
        let mut layout = crate::placement::Layout::default();
        layout.set(
            Element::ClassicParty,
            Placement {
                h: Edge::Start,
                v: Edge::End,
                x: 20,
                y: 30,
                scale: 100,
            },
        );
        for size in [(1280, 720), (1920, 1080), (1024, 768)] {
            let (moved, rects) = paint(Some(layout.clone()), None, size);
            let r = party(&rects);
            assert_eq!((r.0, r.1 + r.3), (20., size.1 as f32 - 30.), "{size:?}");
            assert_eq!((r.2, r.3), (home.2, home.3));
            if size == (1280, 720) {
                assert!(moved != before, "the moved list paints elsewhere");
            }
        }
        // Far off screen: clamped to the top-left corner.
        layout.set(
            Element::ClassicParty,
            Placement {
                h: Edge::End,
                v: Edge::End,
                x: 9000,
                y: 9000,
                scale: 100,
            },
        );
        let (_, rects) = paint(Some(layout), None, size);
        assert_eq!((party(&rects).0, party(&rects).1), (0., 0.));
        // Edit mode: the log opens, every element (the menus too) is
        // outlined and the help window shows.
        let edit = crate::placement::EditOverlay {
            selected: Some(Element::ClassicLog),
            help: "Drag to move".into(),
            status: None,
            extra: vec![(Element::ClassicMap, (1000, 20, 200, 200))],
        };
        let mut hud = GameHud::new(font.clone()).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        hud.set_retail_field(retail);
        hud.set_layout(Default::default(), Some(edit));
        let mut quiet = model();
        quiet.target = None;
        hud.update(quiet, size, 1.).unwrap();
        let shown: Vec<_> = hud.layout_rects().iter().map(|r| r.element).collect();
        for e in [
            Element::ClassicParty,
            Element::ClassicLog,
            Element::ClassicTarget,
            Element::ClassicStatus,
            Element::ClassicCast,
            Element::ClassicMap,
        ] {
            assert!(shown.contains(&e), "{e:?} in {shown:?}");
        }
        assert!(hud.visible_lines().iter().any(|l| l == "HUD layout: Log"));
        assert!(hud.visible_lines().iter().any(|l| l == "Target"));
    }

    /// re844: the Classic log resizes (width, lines) and fades, an engine
    /// window and the event window move by their edges at two sizes, and a
    /// layout naming only other (or unopened) windows paints the same
    /// pixels as none.
    #[test]
    fn layout_resizes_the_log_and_moves_windows_and_untouched_is_identical() {
        use crate::placement::{Edge, Element, Extra, Layout, LayoutRect, Placement, Window};
        let Some(font) = font() else { return };
        let retail = |ui_percent| {
            Some(field::RetailField {
                log_rows: 8,
                ui_percent,
            })
        };
        let pause = Modal::Pause {
            selected: 0,
            confirm_exit: false,
            busy: false,
            online: false,
            message: None,
            error_detail: None,
            retreat: None,
        };
        let paint = |layout: Option<Layout>,
                     modal: Option<Modal>,
                     field: FieldState,
                     size: (u32, u32),
                     ui_percent: u16| {
            let mut hud = GameHud::new(font.clone()).unwrap();
            hud.set_field_art(Some(Arc::new(art())));
            hud.set_field(field);
            hud.set_retail_field(retail(ui_percent));
            if let Some(layout) = layout {
                hud.set_layout(layout, None);
            }
            let m = Model {
                modal: modal.clone(),
                ..model()
            };
            hud.update(m, size, 1.).unwrap();
            let rects: Vec<LayoutRect> = hud.layout_rects().to_vec();
            let hits: Vec<Rect> = hud.hits.iter().map(|h| h.0).collect();
            (hud.canvas().pixels.clone(), rects, hits)
        };
        let find = |rects: &[LayoutRect], e: Element| {
            rects
                .iter()
                .find(|r| r.element == e)
                .map(|r| r.rect)
                .unwrap_or_else(|| panic!("{e:?} in {rects:?}"))
        };
        let log_field = || FieldState {
            log: vec!["Hello".into()],
            ..FieldState::default()
        };
        // Untouched: a layout of other styles' and unopened windows is the
        // same picture as none, in the field and over the game menu.
        let mut others = Layout::default();
        let corner = Placement {
            h: Edge::Start,
            v: Edge::Start,
            x: 10,
            y: 20,
            scale: 100,
        };
        others.set(Element::ModernWindow(Window::Equipment), corner);
        others.set(Element::ClassicWindow(Window::Shop), corner);
        others.set_extra(
            Element::ModernLog,
            Extra {
                opacity: Some(50),
                ..Extra::default()
            },
        );
        for (modal, size, k) in [
            (None, (1280, 720), 100),
            (Some(pause.clone()), (1280, 720), 100),
            (Some(pause.clone()), (2560, 1440), 200),
        ] {
            let (base, rects, _) = paint(None, modal.clone(), log_field(), size, k);
            let (same, _, _) = paint(Some(others.clone()), modal.clone(), log_field(), size, k);
            assert!(base == same, "untouched {modal:?} {size:?}");
            if modal.is_some() {
                find(&rects, Element::ClassicWindow(Window::GameMenu));
            }
        }
        // The log: 400 units wide and 12 lines, its bottom kept (8 lines
        // are 134 units; each more is 16).
        let (base, rects, _) = paint(None, None, log_field(), (1280, 720), 100);
        let home = find(&rects, Element::ClassicLog);
        assert_eq!((home.1 + home.3, home.3), (704., 134.));
        let mut log = Layout::default();
        log.set_extra(
            Element::ClassicLog,
            Extra {
                width: Some(400),
                lines: Some(12),
                opacity: None,
            },
        );
        for (size, k) in [((1280, 720), 100), ((2560, 1440), 200)] {
            let (_, rects, _) = paint(Some(log.clone()), None, log_field(), size, k);
            let u = f32::from(k) / 100.;
            let r = find(&rects, Element::ClassicLog);
            assert_eq!((r.2, r.3), (400. * u, (134. + 64.) * u), "{size:?}");
            assert_eq!(r.1 + r.3, size.1 as f32 - 16. * u, "bottom kept {size:?}");
        }
        // Fewer lines: 4 (the window 134 - 64 tall), and bounds that small.
        log.set_extra(
            Element::ClassicLog,
            Extra {
                width: Some(400),
                lines: Some(4),
                opacity: None,
            },
        );
        let mut hud = GameHud::new(font.clone()).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        hud.set_field(log_field());
        hud.set_retail_field(retail(100));
        hud.set_layout(log.clone(), None);
        hud.update(model(), (1280, 720), 1.).unwrap();
        assert!(
            hud.bounds
                .iter()
                .any(|r| (r.x, r.y, r.w, r.h) == (16, 704 - 70, 400, 70)),
            "{:?}",
            hud.bounds
        );
        // Moved to the bottom-right corner with 12 lines.
        log.set_extra(
            Element::ClassicLog,
            Extra {
                width: Some(400),
                lines: Some(12),
                opacity: None,
            },
        );
        log.set(
            Element::ClassicLog,
            Placement {
                h: Edge::End,
                v: Edge::End,
                x: 0,
                y: 0,
                scale: 100,
            },
        );
        let (_, rects, _) = paint(Some(log.clone()), None, log_field(), (1280, 720), 100);
        assert_eq!(
            find(&rects, Element::ClassicLog),
            (880., 720. - 198., 400., 198.)
        );
        // Out of bounds values are kept in bounds.
        log.set_extra(
            Element::ClassicLog,
            Extra {
                width: Some(5),
                lines: Some(90),
                opacity: Some(1),
            },
        );
        assert_eq!(
            log.extra(Element::ClassicLog),
            Extra {
                width: Some(160),
                lines: Some(16),
                opacity: Some(20),
            }
        );
        // A faded log paints its window lighter, in the same place.
        let mut faded = Layout::default();
        faded.set_extra(
            Element::ClassicLog,
            Extra {
                opacity: Some(40),
                ..Extra::default()
            },
        );
        let (light, rects, _) = paint(Some(faded), None, log_field(), (1280, 720), 100);
        assert!(light != base);
        assert_eq!(find(&rects, Element::ClassicLog), home);
        // The game menu 10 x 20 units off the top-left at two sizes, its
        // pointer targets with it.
        let (_, rects, hits) = paint(None, Some(pause.clone()), log_field(), (1280, 720), 100);
        let own = find(&rects, Element::ClassicWindow(Window::GameMenu));
        assert!(!hits.is_empty());
        let mut menu = Layout::default();
        menu.set(Element::ClassicWindow(Window::GameMenu), corner);
        for (size, k) in [((1280, 720), 100), ((2560, 1440), 200)] {
            let (moved, rects, moved_hits) = paint(
                Some(menu.clone()),
                Some(pause.clone()),
                log_field(),
                size,
                k,
            );
            let (base, _, base_hits) = paint(None, Some(pause.clone()), log_field(), size, k);
            assert!(moved != base);
            let u = f32::from(k) / 100.;
            let r = find(&rects, Element::ClassicWindow(Window::GameMenu));
            assert_eq!((r.0, r.1), (10. * u, 20. * u), "{size:?}");
            assert_eq!((r.2, r.3), (own.2 * u, own.3 * u), "{size:?}");
            assert_eq!(moved_hits.len(), base_hits.len());
            for h in &moved_hits {
                let inside = h.x as f32 >= r.0 - 1.
                    && h.y as f32 >= r.1 - 1.
                    && (h.x + h.w) as f32 <= r.0 + r.2 + 1.
                    && (h.y + h.h) as f32 <= r.1 + r.3 + 1.;
                assert!(inside, "{h:?} in {r:?}");
            }
        }
        // Far off screen: clamped into the bottom-right.
        menu.set(
            Element::ClassicWindow(Window::GameMenu),
            Placement {
                h: Edge::Start,
                v: Edge::Start,
                x: 9000,
                y: 9000,
                scale: 100,
            },
        );
        let (_, rects, _) = paint(
            Some(menu),
            Some(pause.clone()),
            log_field(),
            (1280, 720),
            100,
        );
        let r = find(&rects, Element::ClassicWindow(Window::GameMenu));
        assert_eq!((r.0 + r.2, r.1 + r.3), (1280., 720.));
        // The event window: the player's place on the axes the event
        // leaves to the default.
        let event = |position| FieldState {
            event: Some(field::EventWindow {
                position,
                lines: vec!["Welcome.".into()],
                options: vec![],
                items: vec![],
                selected: 0,
            }),
            ..FieldState::default()
        };
        let (_, rects, _) = paint(None, None, event((None, None)), (1280, 720), 100);
        let home = find(&rects, Element::ClassicWindow(Window::Event));
        let mut ev = Layout::default();
        ev.set(
            Element::ClassicWindow(Window::Event),
            Placement {
                h: Edge::Start,
                v: Edge::Start,
                x: 30,
                y: 40,
                scale: 100,
            },
        );
        for (size, k) in [((1280, 720), 100), ((2560, 1440), 200)] {
            let (_, rects, _) = paint(Some(ev.clone()), None, event((None, None)), size, k);
            let u = f32::from(k) / 100.;
            let r = find(&rects, Element::ClassicWindow(Window::Event));
            assert_eq!((r.0, r.1, r.3), (30. * u, 40. * u, home.3 * u), "{size:?}");
        }
        let (_, rects, _) = paint(Some(ev), None, event((Some(5), None)), (1280, 720), 100);
        let r = find(&rects, Element::ClassicWindow(Window::Event));
        assert_eq!((r.0, r.1), (5., 40.), "the event's own x wins");
    }

    #[test]
    fn owned_party_row_marks_untracked_vitals_unknown() {
        let Some(font) = font() else { return };
        let mut hud = GameHud::new(font).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        hud.set_field(FieldState {
            party: vec![
                field::Member {
                    name: "Tester".into(),
                    hp: (50, 100),
                    ..field::Member::default()
                },
                field::Member {
                    name: "Healer".into(),
                    hp: (0, 0),
                    mp: (37, 80),
                    ..field::Member::default()
                },
            ],
            ..FieldState::default()
        });
        for size in [(640, 480), (1280, 720)] {
            hud.update(model(), size, 1.).unwrap();
            let shown = hud.visible_lines();
            assert!(shown.iter().any(|s| s == "Healer"));
            assert!(shown.iter().any(|s| s == "37"));
            assert!(shown.iter().filter(|s| *s == "--").count() >= 2);
        }
    }

    #[test]
    fn owned_windows_take_corner_anchors_without_scaling() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = GameHud::new(font).unwrap();
        hud.set_field_art(Some(Arc::new(art())));
        hud.set_field(FieldState {
            statuses: vec![field::Status {
                id: 40,
                seconds: Some(90),
                faded: false,
                mark: String::new(),
            }],
            cast: Some(("Cure".into(), 500)),
            log: vec!["Hello".into()],
            menu: Some(field::MenuView {
                kind: MenuKind::Main,
                focus: 1,
                disabled: vec![2],
                frame: 0,
                pressed: false,
                hotkeys: "K Status".into(),
                focus_ticks: 0,
            }),
            ..FieldState::default()
        });
        for (w, h) in [(1280u32, 720u32), (640, 480)] {
            let c = hud.update(model(), (w, h), 1.).unwrap();
            let (dx, dy) = (w - 512, h - 448);
            // Party list (corner 3) at (384, 398) + both offsets.
            assert_eq!(px(c, 384 + dx + 1, 398 + dy + 1)[..3], [200, 100, 50]);
            // Target window (corner 3) above it.
            assert_eq!(px(c, 384 + dx + 1, 252 + dy + 1)[..3], [200, 100, 50]);
            // The log (corner 2) at (16, 298 + dy), W - 160 wide.
            assert_eq!(px(c, 17, 298 + dy + 1)[..3], [200, 100, 50]);
            assert_eq!(px(c, w - 160 + 16 - 2, 298 + dy + 1)[..3], [200, 100, 50]);
            // Main menu (corner 1) at (384 + dx, 48).
            assert_eq!(px(c, 384 + dx + 1, 49)[..3], [200, 100, 50]);
            // Gauge panel (corner 0) as authored.
            assert_eq!(px(c, 17, 49)[..3], [200, 100, 50]);
            // The status strip (ENGINE-AUTHORED) centred across the top:
            // the icon at cell (144, 50) + (1, 1), 24 px, moved from the
            // record's 142 to the strip's centred left edge.
            let sx = (w - STATUS_WIDTH as u32) / 2 - 142;
            assert_eq!(px(c, sx + 145 + 12, 51 + 12)[..3], [0, 255, 0]);
            assert_eq!(px(c, sx + 145 + 30, 51 + 12)[3], 0, "one cell only");
            assert_eq!(px(c, 145 + 12, 51 + 12)[3], 0, "not in the corner");
            assert!(hud.covers((1152. + 5., 670. + 5.)) || w != 1280);
            let shown = hud.visible_lines().join(" ");
            for text in [
                "Tester",
                "Bat",
                "Hello",
                "Notice",
                "TP 1200/3000",
                "Main menu",
            ] {
                assert!(shown.contains(text), "{text} in {shown:?}");
            }
            // The other overlays stack above the target window.
            assert_eq!(hud.panel_heights().1, 448 - 252 + 4);
        }
        // Without a menu the engine panel returns; with a job the log stops
        // short of the job/level block left of the party list.
        hud.set_field(FieldState {
            party: vec![field::Member {
                name: "Tester".into(),
                job: Some(field::JobLevel { job: 1, level: 12 }),
                hp: (50, 100),
                ..field::Member::default()
            }],
            log: vec!["Hello".into()],
            ..FieldState::default()
        });
        let c = hud.update(model(), (640, 480), 1.).unwrap();
        let block = 384 + 128 + 3 - field::JOB_BLOCK - 1;
        assert_eq!(
            px(c, (block - LOG_GAP - 2) as u32, 330 + 1)[..3],
            [200, 100, 50]
        );
        assert_eq!(
            px(c, (block - 1) as u32, 330 + 1)[3],
            0,
            "log clear of the block"
        );
        let shown = hud.visible_lines().join(" ");
        assert!(shown.contains("Find the bat") && shown.contains("Job 1 Lv12"));
        // Without the art the authored HUD returns.
        hud.set_field_art(None);
        let c = hud.update(model(), (1280, 720), 1.).unwrap();
        assert_eq!(px(c, 1152 + 1, 670 + 1)[3], 0, "no owned party list");
    }
    #[test]
    fn owned_action_list_uses_native_frame_and_modal_pointer_bindings() {
        let Some(font) = font() else {
            return;
        };
        let mut art = art();
        let mut menu = art.menu("menuwind").unwrap().clone();
        menu.name = "ability".into();
        menu.elements[0].x = 16;
        menu.elements[0].y = 96;
        menu.elements[0].w = 182;
        menu.elements[0].h = 200;
        art.layout.menus.push(menu);
        art.corners.insert("ability".into(), 0);
        let rows = [(31, "Berserk"), (32, "Warcry")]
            .map(|(id, label)| field::ActionRow {
                id,
                label: label.into(),
                details: vec!["Recast 300s".into()],
                blocker: None,
                choose: Hit::ChooseAbility(id),
                confirm: Hit::UseAbility(id),
            })
            .to_vec();
        let mut hud = GameHud::new(font).unwrap();
        hud.set_field_art(Some(Arc::new(art)));
        hud.set_field(FieldState {
            actions: Some(field::ActionList {
                title: "Job Abilities".into(),
                record: "ability",
                selected: 0,
                rows,
                target: None,
            }),
            ..FieldState::default()
        });
        let mut model = model();
        model.modal = Some(Modal::Abilities {
            selected: 31,
            rows: vec![AbilityChoice {
                id: 31,
                label: "Berserk".into(),
                details: vec![],
                blocker: None,
                cancel_blocker: None,
            }],
        });
        hud.update(model, (640, 480), 1.).unwrap();
        assert!(hud
            .visible_lines()
            .iter()
            .any(|line| line.contains("Job Abilities | 1/2")));
        // The chosen row uses it; another row chooses.
        assert!(hud.hit_center(Hit::ChooseAbility(32)).is_some());
        assert!(hud.hit_center(Hit::ChooseAbility(31)).is_none());
        assert!(hud.hit_center(Hit::FieldMenuConfirm(31)).is_some());
        assert!(hud.hit_center(Hit::FieldMenuBack).is_some());
        assert!(
            hud.hit_center(Hit::UseAbility(31)).is_none(),
            "confirm goes through target-aware field input"
        );
    }
    #[test]
    fn config_and_title_controls_fit_small_viewports_and_gate_paid_busy_actions() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = GameHud::new(font).unwrap();
        for (screen, dpi) in [((1280, 720), 1.), ((640, 480), 1.), ((320, 240), 2.)] {
            let mut m = model();
            m.modal = Some(Modal::Config {
                selected: 0,
                status: "Audio 50%".into(),
                rows: (0..7)
                    .map(|id| ServiceChoice {
                        item: None,
                        id,
                        label: format!("Control {id}"),
                        blocker: (id == 1).then(|| "Audio unavailable".into()),
                    })
                    .collect(),
            });
            hud.update(m, screen, dpi).unwrap();
            assert!(hud.hit_center(Hit::ConfigChoice(0)).is_some());
            assert!(hud.hit_center(Hit::ConfigChoice(1)).is_none());
            assert!(hud.hit_center(Hit::ConfigChoice(6)).is_some());
            assert!(hud.hit_center(Hit::ConfigClose).is_some());
            for (busy, blocker) in [
                (false, None),
                (true, None),
                (false, Some("Finish the paid action".into())),
            ] {
                let ready = !busy && blocker.is_none();
                let mut m = model();
                m.modal = Some(Modal::ReturnTitle {
                    blocker,
                    busy,
                    message: None,
                });
                hud.update(m, screen, dpi).unwrap();
                assert_eq!(hud.hit_center(Hit::ReturnTitleConfirm).is_some(), ready);
                assert_eq!(hud.hit_center(Hit::ReturnTitleCancel).is_some(), !busy);
            }
        }
    }

    /// re900: the engine-font job line runs on by its text: no sprite
    /// re924: a help line wider than its window is word-wrapped into pages
    /// shown in turn: every page fits, breaks only at spaces (never
    /// mid-word), keeps every word, and prefers the gap before the hotkeys.
    #[test]
    fn help_lines_wrap_at_words_into_pages_that_fit() {
        let art = art();
        let text =
            "Press the right arrow key to switch the chat channel shown.   C Disengage: Ready";
        let chars: Vec<(char, [f32; 4])> = text.chars().map(|c| (c, WHITE)).collect();
        let w = |r: &std::ops::Range<usize>| -> i32 {
            chars[r.clone()]
                .iter()
                .map(|(c, _)| art.text_width(&c.to_string()))
                .sum()
        };
        let inner = art.text_width("Press the right directional");
        let lines = help_lines(&art, &chars, inner);
        assert!(lines.len() >= 3, "{lines:?}");
        let words: Vec<String> = lines
            .iter()
            .map(|r| chars[r.clone()].iter().map(|(c, _)| *c).collect::<String>())
            .collect();
        for (r, line) in lines.iter().zip(&words) {
            assert!(w(r) <= inner, "{line:?} is wider than the line");
            assert!(!line.starts_with(' ') && !line.ends_with(' '), "{line:?}");
            assert!(
                r.end == chars.len() || chars[r.end].0 == ' ',
                "{line:?} cut mid-word"
            );
        }
        assert_eq!(
            words.join(" ").split_whitespace().collect::<Vec<_>>(),
            text.split_whitespace().collect::<Vec<_>>()
        );
        // A break falls in the gap before the hotkeys, keeping one whole.
        let keyed: Vec<(char, [f32; 4])> = "Use an item.   C Disengage: Ready"
            .chars()
            .map(|c| (c, WHITE))
            .collect();
        let pages = help_lines(&art, &keyed, art.text_width("Use an item.   C Disengage:"));
        assert_eq!(pages, vec![0..12, 15..keyed.len()]);
        // Pages turn every HELP_PAGE_TICKS and wrap round.
        assert_eq!(help_page(&art, &chars, inner, 0), lines[0]);
        assert_eq!(help_page(&art, &chars, inner, HELP_PAGE_TICKS), lines[1]);
        assert_eq!(
            help_page(&art, &chars, inner, HELP_PAGE_TICKS * lines.len() as u32),
            lines[0]
        );
        // A line that fits is one page, whole.
        let short: Vec<(char, [f32; 4])> = "Use an item.".chars().map(|c| (c, WHITE)).collect();
        assert_eq!(help_lines(&art, &short, inner), vec![0..short.len()]);
        assert!(help_lines(&art, &[], inner).is_empty());
        // Only a single word wider than the line is cut.
        let long: Vec<(char, [f32; 4])> =
            "Supercalifragilistic".chars().map(|c| (c, WHITE)).collect();
        let cut = help_lines(&art, &long, art.text_width("Super"));
        assert!(
            cut.len() > 1
                && cut
                    .iter()
                    .all(|r| w2(&art, &long, r) <= art.text_width("Super"))
        );
    }

    /// The outline font's party rows: the name, the figures and the bars
    /// stay inside the window's frame, the bars run under the text, not
    /// through it, and no row's text reaches another row's.
    #[test]
    fn party_row_text_stays_in_its_frame_and_off_the_bars() {
        let inside = |a: Span, f: Span| a.0 >= f.0 && a.1 >= f.1 && a.2 <= f.2 && a.3 <= f.3;
        let apart = |a: Span, b: Span| a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1;
        // The client's party windows: 112 wide, rows 20 apart from 7
        // below the top, 7 under the last row's 20.
        let digit = 7;
        for rows in 1..=6 {
            let top = 432 - (14 + 20 * rows);
            let frame = (384., top as f32, 496., 432.);
            let mut boxes: Vec<Vec<Span>> = Vec::new();
            for k in 0..rows {
                let anchor = (387, top + 7 + 20 * k);
                for (name_w, figures) in [
                    (70, [3 * digit, 4 * digit, 4 * digit]),
                    (400, [4 * digit, 4 * digit, 4 * digit]),
                    (10, [2 * digit, 0, digit]),
                ] {
                    let r = row_layout(anchor, name_w, figures);
                    let all: Vec<Span> = [r.name, r.hp, r.tp, r.hp_bar, r.mp_bar, r.tp_bar]
                        .into_iter()
                        .chain(r.mp)
                        .collect();
                    for (i, a) in all.iter().enumerate() {
                        assert!(inside(*a, frame), "{a:?} outside {frame:?} ({rows} rows)");
                        for b in &all[i + 1..] {
                            assert!(apart(*a, *b), "{a:?} on {b:?} ({rows} rows, row {k})");
                        }
                    }
                    if name_w == 70 {
                        boxes.push(all);
                    }
                }
            }
            for (i, a) in boxes.iter().enumerate() {
                for b in boxes.iter().skip(i + 1) {
                    for x in a {
                        for y in b {
                            assert!(apart(*x, *y), "{x:?} on {y:?} ({rows} rows)");
                        }
                    }
                }
            }
        }
    }

    fn w2(art: &FieldArt, chars: &[(char, [f32; 4])], r: &std::ops::Range<usize>) -> i32 {
        chars[r.clone()]
            .iter()
            .map(|(c, _)| art.text_width(&c.to_string()))
            .sum()
    }

    /// columns, a space between a label and its level only.
    #[test]
    fn job_line_parts_follow_the_text() {
        let jl = |job, level| field::JobLevel { job, level };
        let text = |parts: Vec<(String, bool)>| {
            parts
                .into_iter()
                .map(|(t, spaced)| if spaced { format!(" {t}") } else { t })
                .collect::<String>()
        };
        assert_eq!(
            text(job_line_parts(jl(5, 4), Some(jl(1, 16)))),
            "[RDM 4/WAR 16]"
        );
        assert_eq!(text(job_line_parts(jl(7, 6), None)), "[PLD 6]");
        assert_eq!(text(job_line_parts(jl(1, 120), None)), "[WAR 99]");
        assert_eq!(text(job_line_parts(jl(0, 5), None)), "[5]");
    }
}
