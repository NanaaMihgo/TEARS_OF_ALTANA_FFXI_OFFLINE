//! Front end S4f: the in-game HUD drawn from the owned HUD records.
//!
//! The caller converts the private `asset_cache::ui_hud` cache into a
//! [`FieldArt`] and projects the engine's state into a [`FieldState`] each
//! frame; `game::GameHud` paints it. Without the art the engine-authored HUD
//! stays.
//!
//! Decoded client behaviour (HUD study):
//! - every record is authored in a 512x448 space and drawn 1:1 in pixels; the
//!   high byte of the root element's index picks a corner: 0 top-left as
//!   authored, 1 right (x += W - 512), 2 bottom (y += H - 448), 3 both;
//! - the party list record is picked by member count (`ptw1`..`ptw6`), rows
//!   at a 20 px pitch;
//! - the log is 8 lines of 16 px drawn bottom-up, text x = window x + 4, and
//!   its width is W - 160;
//! - status icons fill 24 px cells left to right, top to bottom; remaining
//!   time shows as seconds, "m" or "h" and the icon blinks in the last 16 s;
//! - text glyph sprite = character - 0x20, advance = glyph width - 1;
//! - (S4g) a name longer than 8 characters shows its first 7 and the
//!   ellipsis glyph; numbers are drawn with their right edge at the given x
//!   (the gauge panel's "%4d" at +123 of a 128 px window only fits that way);
//!   the job/level block is drawn from `pname` 98 px left of each row: main
//!   job label at +4, two digits at +27/+34, support job at +45, digits at
//!   +68/+75;
//! - (S4g) the focused menu element is drawn 1 px up-left, and for 9 ticks
//!   after a confirm 1 px down-right; the hand cursor steps through its 6
//!   frames every 4 ticks; the help window shows the focused element's help
//!   string (the element's first string is its ROM/165/75 row).
//!
//! Authored engine policy: gauge lengths and heights, the blink rhythm, the
//! cast bar fill, the colours of names other than HP, the 0.8 scale of the
//! party-row numbers (two number lines 9 px apart only clear each other
//! below full size), the hotkey line under the help string.
use crate::layout::{Image, LayoutArt, Menu, Quad, Transform};
use std::collections::HashMap;

/// The design space every HUD record is authored in.
pub const DESIGN: (i32, i32) = (512, 448);
/// Log lines and pitch.
pub const LOG_LINES: usize = 8;
pub const LINE: i32 = 16;
/// Status cells.
pub const STATUS_CELLS: usize = 36;
/// The text sheet's ellipsis glyph (sprite 108).
pub const ELLIPSIS: char = '\u{8c}';
/// The party-row job/level block: offset left of the row and the x of its
/// pieces (main label, two digits, support label, two digits).
pub const JOB_BLOCK: i32 = 98;
pub const JOB_PARTS: [i32; 6] = [4, 27, 34, 45, 68, 75];
/// `pname` sprites: the bracket frame and the first digit.
pub const JOB_FRAME: usize = 0;
pub const JOB_DIGIT0: usize = 30;
/// re778: party-row status icons: side and pitch in design pixels (half the
/// strip's 24 px cells) and the most shown per row.
pub const ROW_ICON: i32 = 12;
pub const ROW_ICONS: usize = 8;
/// ENGINE: the main menu's Key Items row, under the client's twelve. The
/// client has it only on the other page (`socialme`); [`FieldArt::new`]
/// appends it to `menuwind`, whose own elements end at 15.
pub const KEY_ITEMS_ROW: usize = 16;
/// The same row of `socialme`.
const SOCIAL_KEY_ITEMS: usize = 3;
/// Ticks a confirmed element stays pressed.
pub const PRESS_TICKS: u64 = 9;

/// Owned HUD records, sheets, images, the text sheet and status icons.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldArt {
    pub layout: LayoutArt,
    /// Corner anchor per record (root index high byte).
    pub corners: HashMap<String, u8>,
    /// The glyph sheet name (`fontshp`).
    pub text_sheet: String,
    /// Glyph advances per sprite (width - 1).
    advances: Vec<i32>,
    /// Status icons by id: indices into the layout images, all
    /// `icon_side` square.
    pub icons: HashMap<u16, usize>,
    pub icon_side: u32,
    /// Help strings by (record, element).
    help: HashMap<(String, usize), String>,
    /// The job/level label sheet (`pname`), when the art has it.
    pub job_sheet: Option<String>,
}

/// Appends [`KEY_ITEMS_ROW`] to the main menu: the label of the social
/// menu's own row, one row under the last, with the window a row taller. A
/// record of another shape (another client, the tests' menus) stays as it
/// is; the social menu's row is there either way.
fn add_key_items_row(layout: &mut LayoutArt) -> Option<()> {
    const ROWS: std::ops::RangeInclusive<usize> = 1..=12;
    let social = layout.menu(MenuKind::Social.record())?;
    let label = social.elements.get(SOCIAL_KEY_ITEMS)?.refs.clone();
    let main = MenuKind::Main.record();
    let at = layout.menus.iter().position(|m| m.name == main)?;
    let mut menu = layout.menus[at].clone();
    if menu.elements.len() != KEY_ITEMS_ROW || label.is_empty() {
        return None;
    }
    let y = |i: &usize| menu.elements[*i].y;
    let (first, last) = (ROWS.min_by_key(y)?, ROWS.max_by_key(y)?);
    let mut row = menu.elements[last].clone();
    let (bottom, pitch) = (row.y, row.h);
    row.y += pitch;
    row.refs = label;
    // Up to the old last row; Down where that one went (round to the
    // first); the other links stay on the row itself.
    let (own, over) = (KEY_ITEMS_ROW as u8, last as u8);
    for (k, n) in row.nav.iter_mut().enumerate().take(7).skip(1) {
        match k {
            1 | 3 => *n = over,
            _ if *n == over => *n = own,
            _ => {}
        }
    }
    for k in [1, 3] {
        let n = &mut menu.elements[first].nav[k];
        if *n == over {
            *n = own;
        }
    }
    for k in [2, 4] {
        menu.elements[last].nav[k] = own;
    }
    menu.elements.push(row);
    // The window's picture: what reaches its foot stretches, and the dark
    // band under the last row's words comes once more.
    let foot = menu.elements[0].h;
    menu.elements[0].h += pitch;
    for r in &mut menu.elements[0].refs {
        let sheet = layout.sheets.get_mut(&r.sheet)?;
        let mut quads = sheet.get(usize::from(r.sprite))?.clone();
        if !quads.iter().any(|q| q.verts.iter().any(|v| v.1 >= foot)) {
            continue;
        }
        let bands: Vec<Quad> = quads
            .iter()
            .filter(|q| q.verts.iter().all(|v| v.1 >= bottom && v.1 < foot))
            .cloned()
            .collect();
        for v in quads.iter_mut().flat_map(|q| &mut q.verts) {
            if v.1 >= foot {
                v.1 += pitch;
            }
        }
        quads.extend(bands.into_iter().map(|mut q| {
            for v in &mut q.verts {
                v.1 += pitch;
            }
            q
        }));
        r.sprite = u16::try_from(sheet.len()).ok()?;
        sheet.push(quads);
    }
    layout.menus[at] = menu;
    Some(())
}

impl FieldArt {
    pub fn new(
        mut layout: LayoutArt,
        corners: HashMap<String, u8>,
        text_sheet: &str,
        icons: HashMap<u16, Image>,
        icon_side: u32,
    ) -> Result<Self, String> {
        add_key_items_row(&mut layout);
        layout.validate()?;
        let glyphs = layout
            .sheets
            .get(text_sheet)
            .ok_or("HUD art has no text sheet.")?;
        let advances = glyphs.iter().map(|quads| advance(quads)).collect();
        for m in &layout.menus {
            if !corners.contains_key(&m.name) {
                return Err(format!("HUD record {} has no corner.", m.name));
            }
        }
        if !matches!(icon_side, 16 | 32)
            || icons.values().any(|i| {
                i.width != icon_side
                    || i.height != icon_side
                    || i.rgba.len() != (icon_side * icon_side * 4) as usize
            })
        {
            return Err("HUD status icons are not square at the icon size.".into());
        }
        let mut index = HashMap::new();
        let mut sorted: Vec<_> = icons.into_iter().collect();
        sorted.sort_by_key(|(id, _)| *id);
        for (id, image) in sorted {
            index.insert(id, layout.images.len());
            layout.images.push(image);
        }
        Ok(Self {
            layout,
            corners,
            text_sheet: text_sheet.into(),
            advances,
            icons: index,
            icon_side,
            help: HashMap::new(),
            job_sheet: None,
        })
    }
    /// Attach the help strings by (record, element).
    pub fn with_help(mut self, help: HashMap<(String, usize), String>) -> Self {
        self.help = help;
        let social = (MenuKind::Social.record().to_string(), SOCIAL_KEY_ITEMS);
        let added = self.menu(MenuKind::Main.record());
        if added.is_some_and(|m| m.focusable(KEY_ITEMS_ROW)) {
            if let Some(text) = self.help.get(&social).cloned() {
                let row = (MenuKind::Main.record().to_string(), KEY_ITEMS_ROW);
                self.help.insert(row, text);
            }
        }
        self
    }
    /// Attach the job/level sheet; it must hold the frame, the job labels
    /// 1..=22 and the ten digits.
    pub fn with_job_sheet(mut self, sheet: &str) -> Result<Self, String> {
        let n = self.layout.sheets.get(sheet).map_or(0, Vec::len);
        if n < JOB_DIGIT0 + 10 {
            return Err("HUD job label sheet is incomplete.".into());
        }
        self.job_sheet = Some(sheet.into());
        Ok(self)
    }
    /// The help string of `record` element `element`.
    pub fn help(&self, record: &str, element: usize) -> Option<&str> {
        self.help
            .get(&(record.to_string(), element))
            .map(String::as_str)
    }
    pub fn menu(&self, name: &str) -> Option<&Menu> {
        self.layout.menu(name)
    }
    /// The design rect (x, y, w, h) a record's window covers when drawn:
    /// its root rect and every element's normal sprite (a title tab such
    /// as "Target" or "Party" stands above the root rect).
    pub fn drawn_rect(&self, name: &str) -> Option<(i32, i32, i32, i32)> {
        let menu = self.menu(name)?;
        let r = menu.rect(0);
        let (mut x0, mut y0, mut x1, mut y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
        for (i, e) in menu.elements.iter().enumerate() {
            let Some(s) = e.refs.iter().find(|s| s.slot == crate::layout::SLOT_NORMAL) else {
                continue;
            };
            let Some(quads) = self
                .layout
                .sheets
                .get(&s.sheet)
                .and_then(|q| q.get(s.sprite as usize))
            else {
                continue;
            };
            let (ax, ay) = menu.anchor(i);
            for q in quads {
                for (vx, vy) in q.verts {
                    let (vx, vy) = (ax + i32::from(vx), ay + i32::from(vy));
                    x0 = x0.min(vx);
                    y0 = y0.min(vy);
                    x1 = x1.max(vx);
                    y1 = y1.max(vy);
                }
            }
        }
        Some((x0, y0, x1 - x0, y1 - y0))
    }
    /// The 1:1 pixel transform for a record at window size `screen`.
    pub fn place(&self, name: &str, screen: (u32, u32)) -> Transform {
        let corner = self.corners.get(name).copied().unwrap_or(0);
        place(corner, screen)
    }
    fn glyph(&self, c: char) -> usize {
        // The sheet has no long dashes: they draw as its '-'.
        let c = if matches!(c, '\u{2013}' | '\u{2014}') {
            '-'
        } else {
            c
        };
        let n = self.advances.len();
        let i = (c as u32).wrapping_sub(0x20) as usize;
        if i < n {
            i
        } else {
            // Outside the sheet: '?'.
            (('?' as usize) - 0x20).min(n.saturating_sub(1))
        }
    }
    /// re841: the advance of `c`: none for a colour code, a gaiji's
    /// stand-in text (the HUD sheet has no gaiji).
    fn char_advance(&self, c: char) -> i32 {
        if crate::font::is_colour_code(c) {
            return 0;
        }
        if let Some(face) = crate::font::engine_text_face() {
            return engine_advance(&face, c);
        }
        if let Some((s, _)) = crate::font::gaiji_stand_in(c) {
            return s.chars().map(|c| self.advances[self.glyph(c)]).sum();
        }
        self.advances[self.glyph(c)]
    }
    /// Pixel width of `text` in the owned glyphs.
    pub fn text_width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.char_advance(c)).sum()
    }
    /// Paint `text` with its top-left at design point `at`, tinted by `rgb`
    /// (0x80 = 1.0 on the owned quads), clipped to `max_width` pixels.
    /// Returns the pixel width painted.
    pub fn paint_text(
        &self,
        canvas: &mut crate::hud::Canvas,
        t: Transform,
        text: &str,
        at: (i32, i32),
        rgba: [f32; 4],
        max_width: i32,
    ) -> i32 {
        let mut x = 0;
        // re908: the outline font's pens advance by its exact advances (the
        // whole-pixel sums still measure and clip), so letters keep even
        // spacing at any scale.
        let exact = crate::font::text_mode() == crate::font::TextMode::Outline;
        let mut fx = 0f32;
        // re910: and its kerning pairs.
        let mut previous: Option<char> = None;
        // re841: in-string colour codes retint the rest of the text (the
        // client's colours are in the quads' 0x80 = 1.0 units).
        let mut tint = rgba;
        for c in text.chars() {
            if let Some(code) = crate::font::code_tint(c) {
                tint = code.map_or(rgba, |k| [k[0], k[1], k[2], rgba[3]]);
                continue;
            }
            let (run, own) = match crate::font::gaiji_stand_in(c) {
                Some((s, own)) => (s.to_string(), own),
                None => (c.to_string(), None),
            };
            let tint = own.map_or(tint, |k| {
                let [r, g, b] = k.map(|v| f32::from(v) / 255.);
                [r, g, b, rgba[3]]
            });
            let engine = crate::font::engine_text_face();
            // re894: in a stretched viewport the game font's glyphs are the
            // owned Name face (the same `fontshp` glyphs), noted and drawn
            // sharp at the screen's size; the sheet's own advances.
            let classic = engine
                .is_none()
                .then(|| deferring().then(crate::font::owned_text_face))
                .flatten()
                .flatten();
            for c in run.chars() {
                let g = self.glyph(c);
                let adv = match &engine {
                    Some(face) => engine_advance(face, c),
                    None => self.advances[g],
                };
                if x + adv > max_width {
                    return x;
                }
                // The sheet's character for `c` (unknown ones are its '?').
                let drawn = char::from_u32(0x20 + g as u32).unwrap_or('?');
                if let (Some(face), true) = (&engine, exact) {
                    fx += face.scaled(engine_size(face)).kern(previous, c);
                }
                previous = Some(c);
                match (&engine, &classic) {
                    (Some(face), _) if exact => paint_engine_glyph_at(
                        canvas,
                        t,
                        face,
                        c,
                        (at.0 as f32 + fx, at.1 as f32),
                        1.,
                        tint,
                    ),
                    (Some(face), _) => {
                        paint_engine_glyph(canvas, t, face, c, (at.0 + x, at.1), tint)
                    }
                    (None, Some(face)) => {
                        paint_engine_glyph(canvas, t, face, drawn, (at.0 + x, at.1), tint)
                    }
                    (None, None) => self.layout.paint_tinted(
                        canvas,
                        t,
                        &self.text_sheet,
                        g,
                        (at.0 + x, at.1),
                        tint,
                    ),
                }
                x += adv;
                fx += match &engine {
                    Some(face) if exact => face.scaled(engine_size(face)).advance(c),
                    _ => adv as f32,
                };
            }
        }
        x
    }
    /// The longest prefix of `text` that fits `max_width`.
    pub fn fit(&self, text: &str, max_width: i32) -> String {
        let mut w = 0;
        text.chars()
            .take_while(|c| {
                w += self.char_advance(*c);
                w <= max_width
            })
            .collect()
    }
    /// Clip a label to its actual pixel budget while retaining an ellipsis.
    pub fn fit_ellipsis(&self, text: &str, width: i32) -> String {
        if self.text_width(text) <= width {
            return text.into();
        }
        let ellipsis = self.text_width(&ELLIPSIS.to_string());
        if width < ellipsis {
            return String::new();
        }
        let mut out = self.fit(text, width - ellipsis);
        out.push(ELLIPSIS);
        out
    }
    /// Word-wrap `text` to `width` pixels.
    pub fn wrap(&self, text: &str, width: i32) -> Vec<String> {
        crate::hud::wrap_text(text, width.max(1) as f32, |c| self.char_advance(c) as f32)
    }
}

/// re868: the engine font's size and baseline in the field's design pixels
/// when the player chose it over the owned `fontshp` glyphs (their letters
/// hang 0..11 below the line top, descenders to 13).
const ENGINE_TEXT_SIZE: f32 = 13.;
const ENGINE_TEXT_BASELINE: f32 = 11.;
/// re872: the owned Name face drawn sharp is the same `fontshp` glyphs at
/// their own 14 px line (baseline 11), so it keeps the sheet's metrics.
const SHARP_TEXT_SIZE: f32 = 14.;

fn engine_size(face: &crate::font::Face) -> f32 {
    if face.is_owned() {
        SHARP_TEXT_SIZE
    } else {
        ENGINE_TEXT_SIZE
    }
}

/// re868: an engine-font advance in whole design pixels.
fn engine_advance(face: &crate::font::Face, c: char) -> i32 {
    face.scaled(engine_size(face)).advance(c).round() as i32
}

/// re868: one engine-font glyph with its line top at design point `at`,
/// over a one-pixel dark shadow (the owned glyphs carry a dark edge; re872:
/// so does the sharp owned face, which draws no shadow). re892: while the
/// owned field is painted in a UI viewport that is stretched over the
/// screen ([`defer_text`]), the glyph is noted instead and drawn later at
/// the screen's own size ([`draw_deferred`]), never as stretched pixels.
/// re894: the same for the game font's glyphs (the owned Name face, the
/// `fontshp` glyphs themselves).
fn paint_engine_glyph(
    canvas: &mut crate::hud::Canvas,
    t: Transform,
    face: &crate::font::Face,
    c: char,
    at: (i32, i32),
    tint: [f32; 4],
) {
    paint_engine_glyph_at(canvas, t, face, c, (at.0 as f32, at.1 as f32), 1., tint);
}

/// re908: [`paint_engine_glyph`] at a design point and `f` times the
/// field's text size.
fn paint_engine_glyph_at(
    canvas: &mut crate::hud::Canvas,
    t: Transform,
    face: &crate::font::Face,
    c: char,
    at: (f32, f32),
    f: f32,
    tint: [f32; 4],
) {
    let (x, top) = t.point(at.0, at.1);
    let mark = Mark::Hud {
        face: face.clone(),
        c,
        scale: t.sy * f,
        tint,
    };
    if note(canvas, mark, (x, top)) {
        return;
    }
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    engine_glyph(face, c, x, top, t.sy * f, &mut |px, py, a, rgb| {
        if px < 0 || py < 0 || px >= w || py >= h {
            return;
        }
        blend_glyph_pixel(canvas, px, py, a, rgb, tint);
    });
}

/// re892: one engine-font glyph with its line top at pixel (`x`, `top`) at
/// `scale` times the field's text size; `put` receives (x, y, coverage,
/// colour before the tint), the dark shadow pass first.
fn engine_glyph(
    face: &crate::font::Face,
    c: char,
    x: f32,
    top: f32,
    scale: f32,
    put: &mut dyn FnMut(i32, i32, f32, [f32; 3]),
) {
    let scaled = face.scaled(engine_size(face) * scale);
    let baseline = if face.is_owned() {
        top + scaled.ascent()
    } else {
        top + ENGINE_TEXT_BASELINE * scale
    };
    let shadow = scale.round().max(1.) as i32;
    let passes: &[(i32, bool)] = if face.is_owned() {
        &[(0, false)]
    } else {
        &[(shadow, true), (0, false)]
    };
    for &(offset, dark) in passes {
        scaled.draw(c, x, baseline, |px, py, cov, ink| {
            let rgb = if dark {
                [-1.; 3]
            } else {
                ink.on([255; 3]).map(f32::from)
            };
            put(px + offset, py + offset, cov, rgb);
        });
    }
}

/// re892: blend one engine-font pixel (`rgb` before the tint; negative =
/// the dark shadow) into `canvas`.
fn blend_glyph_pixel(
    canvas: &mut crate::hud::Canvas,
    px: i32,
    py: i32,
    cov: f32,
    rgb: [f32; 3],
    tint: [f32; 4],
) {
    let o = ((py * canvas.width as i32 + px) * 4) as usize;
    let (src, a) = if rgb[0] < 0. {
        ([0.; 3], cov * tint[3].min(1.) * 0.85)
    } else {
        (
            std::array::from_fn(|k| rgb[k] * tint[k]),
            cov * tint[3].min(1.),
        )
    };
    crate::layout::blend_pixel(
        &mut canvas.pixels[o..o + 4],
        src,
        a,
        crate::layout::Blend::Alpha,
    );
}

/// re894: what a noted mark draws.
#[derive(Clone)]
enum Mark {
    /// re892: a field HUD glyph ([`paint_engine_glyph`]): its line top at
    /// the mark's point, at `scale` times the field's text size.
    Hud {
        face: crate::font::Face,
        c: char,
        scale: f32,
        tint: [f32; 4],
    },
    /// re894: a text glyph of a face (the log, menus, help): its pen and
    /// baseline at the mark's point, `size` in viewport pixels, drawn in
    /// `colour` inside `clip` (viewport pixels, exclusive ends).
    Text {
        face: crate::font::Face,
        c: char,
        size: f32,
        colour: [u8; 3],
        clip: (i32, i32, i32, i32),
    },
    /// re894: owned art drawn as text (the job labels): its box's top-left
    /// at the mark's point, `size` viewport pixels, tinted.
    Art {
        art: std::sync::Arc<crate::font::sharp::PixelArt>,
        size: (f32, f32),
        tint: [f32; 4],
    },
}

impl Mark {
    /// Draw the mark with its point at pixel `at`, `scale` screen pixels
    /// per viewport pixel (`clip` scaled with it); `put` receives (x, y,
    /// coverage, colour before the tint, tint).
    fn draw(
        &self,
        at: (f32, f32),
        scale: (f32, f32),
        put: &mut dyn FnMut(i32, i32, f32, [f32; 3]),
    ) {
        match self {
            Self::Hud {
                face, c, scale: s, ..
            } => {
                engine_glyph(face, *c, at.0, at.1, s * scale.1, put);
            }
            Self::Text {
                face,
                c,
                size,
                colour,
                clip,
            } => {
                let (x0, y0) = (clip.0 as f32 * scale.0, clip.1 as f32 * scale.1);
                let (x1, y1) = (clip.2 as f32 * scale.0, clip.3 as f32 * scale.1);
                face.scaled(size * scale.1)
                    .draw(*c, at.0, at.1, |px, py, cov, ink| {
                        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                        if fx >= x0 && fy >= y0 && fx < x1 && fy < y1 {
                            put(px, py, cov, ink.on(*colour).map(f32::from));
                        }
                    });
            }
            Self::Art { art, size, .. } => {
                art.draw(
                    at.0,
                    at.1,
                    size.0 * scale.0,
                    size.1 * scale.1,
                    &mut |px, py, cov, ink| put(px, py, cov, ink.on([255; 3]).map(f32::from)),
                );
            }
        }
    }
    fn tint(&self) -> [f32; 4] {
        match self {
            Self::Hud { tint, .. } | Self::Art { tint, .. } => *tint,
            Self::Text { .. } => [1.; 4],
        }
    }
}

/// re892: a mark noted while the field paints in a stretched UI viewport:
/// what it draws, its point in the viewport, its footprint there and the
/// viewport's pixels under it when it was noted.
pub(crate) struct Deferred {
    mark: Mark,
    at: (f32, f32),
    /// (x0, y0, x1, y1), exclusive ends.
    rect: (i32, i32, i32, i32),
    under: Vec<u8>,
}

thread_local! {
    static DEFERRED: std::cell::RefCell<Option<Vec<Deferred>>> =
        const { std::cell::RefCell::new(None) };
}

fn snapshot(canvas: &crate::hud::Canvas, r: (i32, i32, i32, i32)) -> Vec<u8> {
    let w = canvas.width as usize;
    let mut out = Vec::with_capacity(((r.2 - r.0) * (r.3 - r.1) * 4) as usize);
    for y in r.1..r.3 {
        let o = (y as usize * w + r.0 as usize) * 4;
        out.extend_from_slice(&canvas.pixels[o..o + (r.2 - r.0) as usize * 4]);
    }
    out
}

/// re894: whether marks are being noted (the field paints in a stretched
/// viewport).
pub(crate) fn deferring() -> bool {
    DEFERRED.with(|d| d.borrow().is_some())
}

/// re894: note `mark` at viewport point `at` while marks are noted (with
/// its footprint and the viewport's pixels under it); returns whether it
/// was noted (the caller then paints nothing).
fn note(canvas: &crate::hud::Canvas, mark: Mark, at: (f32, f32)) -> bool {
    if !deferring() {
        return false;
    }
    // The mark's footprint in the viewport (one pixel of margin): anything
    // painted over it later changes the pixels there, which hides it there.
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    mark.draw(at, (1., 1.), &mut |px, py, _, _| {
        (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px), y1.max(py));
    });
    if x0 > x1 {
        return true;
    }
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    let rect = (
        (x0 - 1).max(0),
        (y0 - 1).max(0),
        (x1 + 2).min(w),
        (y1 + 2).min(h),
    );
    if rect.0 >= rect.2 || rect.1 >= rect.3 {
        return true;
    }
    let under = snapshot(canvas, rect);
    DEFERRED.with(|d| {
        if let Some(list) = d.borrow_mut().as_mut() {
            list.push(Deferred {
                mark,
                at,
                rect,
                under,
            });
        }
    });
    true
}

/// re894: note a face's text glyph (pen `x`, `baseline`, `size` in
/// viewport pixels, `colour`, clipped to `clip`) to be drawn after the
/// stretch at the screen's size; false when nothing is being noted.
pub(crate) fn defer_face_glyph(
    canvas: &crate::hud::Canvas,
    face: &crate::font::Face,
    c: char,
    at: (f32, f32),
    size: f32,
    colour: [u8; 3],
    clip: (i32, i32, i32, i32),
) -> bool {
    let mark = Mark::Text {
        face: face.clone(),
        c,
        size,
        colour,
        clip,
    };
    note(canvas, mark, at)
}

/// re894: paint `quads` (owned art drawn as text: the job labels) at
/// `anchor` through `t`, or, while marks are noted and the art is grey
/// text art, note each quad's art to be drawn sharp after the stretch.
pub(crate) fn paint_or_defer_quads(
    canvas: &mut crate::hud::Canvas,
    layout: &crate::layout::LayoutArt,
    t: Transform,
    quads: &[Quad],
    anchor: (i32, i32),
    tint: [f32; 4],
) {
    for q in quads {
        let art = deferring()
            .then(|| layout.quad_texels(q))
            .flatten()
            .and_then(|(w, h, rgba)| crate::font::sharp::pixel_art(w, h, &rgba));
        let (x0, y0) = t.point(
            (anchor.0 + q.verts[0].0 as i32) as f32,
            (anchor.1 + q.verts[0].1 as i32) as f32,
        );
        let (x1, y1) = t.point(
            (anchor.0 + q.verts[3].0 as i32) as f32,
            (anchor.1 + q.verts[3].1 as i32) as f32,
        );
        let colour: [f32; 4] = std::array::from_fn(|k| q.colors[0][k] as f32 / 128. * tint[k]);
        let uniform = q.colors.iter().all(|c| *c == q.colors[0]);
        match art {
            Some(art) if uniform && x1 > x0 && y1 > y0 => {
                let mark = Mark::Art {
                    art,
                    size: (x1 - x0, y1 - y0),
                    tint: colour,
                };
                note(canvas, mark, (x0, y0));
            }
            _ => layout.paint_quads(canvas, t, std::slice::from_ref(q), anchor, tint),
        }
    }
}

/// re900: the most texels across and down of a window record's sprite that
/// is drawn as a letter (the `Party`/`Target` title letters are 6..9).
const TITLE_LETTER: i16 = 12;

/// re900: paint an owned window record (each element's normal sprite, as
/// [`crate::layout::LayoutArt::paint_menu`] with the default look); in a
/// stretched viewport its title letters (small grey sprites, such as the
/// party and target windows' "Party" and "Target") are noted and drawn
/// sharp at the screen's size like the job labels, instead of stretched
/// with the frame (which blurred them at 1.5x).
pub(crate) fn paint_window_record(
    canvas: &mut crate::hud::Canvas,
    layout: &crate::layout::LayoutArt,
    menu: &Menu,
    t: Transform,
) {
    // re908: with the outline font the known titles are text, not the
    // letter sprites.
    if let Some(title) = window_title(&menu.name)
        .filter(|_| crate::font::text_mode() == crate::font::TextMode::Outline)
    {
        if let Some(face) = crate::font::engine_text_face().filter(|f| f.is_owned()) {
            paint_window_titled(canvas, layout, menu, t, &face, title);
            return;
        }
    }
    if !deferring() {
        layout.paint_menu(canvas, menu, t, |_| crate::layout::Look::default());
        return;
    }
    for (i, e) in menu.elements.iter().enumerate() {
        let Some(r) = e.refs.iter().find(|r| r.slot == crate::layout::SLOT_NORMAL) else {
            continue;
        };
        let Some(quads) = layout
            .sheets
            .get(&r.sheet)
            .and_then(|s| s.get(r.sprite as usize))
        else {
            continue;
        };
        let anchor = menu.anchor(i);
        for q in quads {
            // Drawn 1:1 (never a stretched strip) and small.
            let size = (q.verts[3].0 - q.verts[0].0, q.verts[3].1 - q.verts[0].1);
            let letter =
                size == (q.src.0, q.src.1) && q.src.0 <= TITLE_LETTER && q.src.1 <= TITLE_LETTER;
            if letter {
                paint_or_defer_quads(canvas, layout, t, std::slice::from_ref(q), anchor, [1.; 4]);
            } else {
                layout.paint_quads(canvas, t, std::slice::from_ref(q), anchor, [1.; 4]);
            }
        }
    }
}

/// re908: the title a field window record's letter sprites spell (the
/// records whose titles are drawn as text with the outline font).
fn window_title(record: &str) -> Option<&'static str> {
    match record {
        "targetwi" => Some("Target"),
        r if r.starts_with("ptw") && r[3..].parse::<u8>().is_ok() => Some("Party"),
        _ => None,
    }
}

/// Whether quad `q` is drawn 1:1 and small (a title letter).
fn is_letter(q: &Quad) -> bool {
    let size = (q.verts[3].0 - q.verts[0].0, q.verts[3].1 - q.verts[0].1);
    size == (q.src.0, q.src.1) && q.src.0 <= TITLE_LETTER && q.src.1 <= TITLE_LETTER
}

/// re908: a window record with its title letters replaced by `title` in the
/// outline font: the text's cap height is the first letter's light core
/// (its box less the dark edge), its baseline that core's foot and its
/// colour the letters' own bright texels'; the letters' subtractive drop
/// shadows are left out (the outline font draws its own); everything else
/// (frame, groove, glow) is painted as before.
fn paint_window_titled(
    canvas: &mut crate::hud::Canvas,
    layout: &crate::layout::LayoutArt,
    menu: &Menu,
    t: Transform,
    face: &crate::font::Face,
    title: &str,
) {
    // Each letter's box (x0, y0, x1, y1) in design pixels and its colour.
    type Letter = ((i32, i32, i32, i32), [f32; 4]);
    let mut letters: Vec<Letter> = Vec::new();
    for (i, e) in menu.elements.iter().enumerate() {
        let Some(r) = e.refs.iter().find(|r| r.slot == crate::layout::SLOT_NORMAL) else {
            continue;
        };
        let Some(quads) = layout
            .sheets
            .get(&r.sheet)
            .and_then(|s| s.get(r.sprite as usize))
        else {
            continue;
        };
        let anchor = menu.anchor(i);
        for q in quads {
            if is_letter(q) {
                // The letters' subtractive drop shadows go too (the outline
                // font draws its own).
                if q.blend == crate::layout::Blend::Subtract {
                    continue;
                }
                let x0 = anchor.0 + i32::from(q.verts[0].0);
                let y0 = anchor.1 + i32::from(q.verts[0].1);
                let rect = (x0, y0, x0 + i32::from(q.src.0), y0 + i32::from(q.src.1));
                letters.push((rect, letter_colour(layout, q)));
                continue;
            }
            // re910: the subtractive band the original darkens under its
            // title letters (29 x 4 at the frame's top edge for "Party")
            // is replaced by a tab the drawn title's width ([`paint_tab`]);
            // kept, it showed as a dark block past the end of the text.
            if q.blend == crate::layout::Blend::Subtract {
                continue;
            }
            layout.paint_quads(canvas, t, std::slice::from_ref(q), anchor, [1.; 4]);
        }
    }
    let Some(&(first, tint)) = letters.iter().min_by_key(|(r, _)| r.0) else {
        return;
    };
    // The letter's light core is its box less one pixel of dark edge each
    // side; the outline font's Name cap is 8.6 of its 14 px line, baseline
    // 11 below the line top.
    let f = ((first.3 - first.1 - 2) as f32 / 8.6).max(0.5);
    let top = (first.3 - 1) as f32 - 11. * f;
    let s = face.scaled(SHARP_TEXT_SIZE * f);
    // re910: the title is seated on a dark tab over the frame's edge, as
    // the original seats its letters on a subtractive band and their
    // shadows: without it the text's upper half floated over the scene.
    // The tab spans the drawn title (2 px either side) and the letters'
    // rows, a pixel of fade round.
    let width = s.width(title);
    let (y0, y1) = letters
        .iter()
        .fold((first.1, first.3), |(a, b), ((_, tp, _, bt), _)| {
            (a.min(*tp), b.max(*bt))
        });
    let x0 = first.0 as f32;
    paint_tab(
        canvas,
        t,
        (x0 - 2., y0 as f32 - 1., x0 + width + 1., y1 as f32 + 1.),
    );
    let mut x = first.0 as f32;
    let mut previous = None;
    for c in title.chars() {
        x += s.kern(previous, c);
        paint_engine_glyph_at(canvas, t, face, c, (x, top), f, tint);
        x += s.advance(c);
        previous = Some(c);
    }
}

/// re910: the dark tab under a window title drawn in the outline font: the
/// design-pixel box `r` through `t`, the window's dark ink at 70 %, its
/// edges faded over one screen pixel.
fn paint_tab(canvas: &mut crate::hud::Canvas, t: Transform, r: (f32, f32, f32, f32)) {
    const INK: [u8; 3] = [8, 8, 20];
    const ALPHA: f32 = 0.6;
    let (ax, ay) = t.point(r.0, r.1);
    let (bx, by) = t.point(r.2, r.3);
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    let (px0, py0) = ((ax.floor() as i32).max(0), (ay.floor() as i32).max(0));
    let (px1, py1) = ((bx.ceil() as i32).min(w), (by.ceil() as i32).min(h));
    for py in py0..py1 {
        for px in px0..px1 {
            // Coverage of the pixel by the box, less a one-pixel fade.
            let edge =
                |p: f32, a: f32, b: f32| ((p + 0.5 - a).min(b - p - 0.5) + 0.5).clamp(0., 1.);
            let cov = edge(px as f32, ax + 0.5, bx - 0.5) * edge(py as f32, ay + 0.5, by - 0.5);
            if cov <= 0. {
                continue;
            }
            let i = ((py * w + px) * 4) as usize;
            crate::hud::blend(&mut canvas.pixels[i..i + 4], INK, cov * ALPHA);
        }
    }
}

/// re908: the colour of a title letter sprite: its bright texels' mean
/// times the quad's colour (0x80 = 1.0).
fn letter_colour(layout: &crate::layout::LayoutArt, q: &Quad) -> [f32; 4] {
    let quad: [f32; 4] = std::array::from_fn(|k| f32::from(q.colors[0][k]) / 128.);
    let Some((_, _, rgba)) = layout.quad_texels(q) else {
        return quad;
    };
    let px = rgba.as_chunks::<4>().0;
    let peak = px
        .iter()
        .map(|p| p[0].max(p[1]).max(p[2]))
        .max()
        .unwrap_or(0);
    let bright: Vec<&[u8; 4]> = px
        .iter()
        .filter(|p| p[3] >= 64 && u16::from(p[0].max(p[1]).max(p[2])) * 4 >= u16::from(peak) * 3)
        .collect();
    if bright.is_empty() {
        return quad;
    }
    let mean = |k: usize| bright.iter().map(|p| f32::from(p[k])).sum::<f32>() / bright.len() as f32;
    [
        mean(0) / 255. * quad[0],
        mean(1) / 255. * quad[1],
        mean(2) / 255. * quad[2],
        quad[3],
    ]
}

/// re892: note the field's glyphs from now on instead of drawing them
/// (returns whether glyphs are noted). [`draw_deferred`] ends it. re894:
/// with the game font too (its glyphs drawn sharp in their pixel look),
/// whenever the owned font is there to draw them.
pub(crate) fn defer_text() -> bool {
    let on = crate::font::engine_text_face().is_some() || crate::font::owned_text_face().is_some();
    DEFERRED.with(|d| *d.borrow_mut() = on.then(Vec::new));
    on
}

/// re892: how many glyphs are noted so far (none while not noting).
pub(crate) fn deferred_len() -> usize {
    DEFERRED.with(|d| d.borrow().as_ref().map_or(0, Vec::len))
}

/// re892: the glyphs noted since `from` were painted on a layer that has
/// been composited `offset` pixels away onto `canvas`: move them with it
/// and take the pixels under them again.
pub(crate) fn defer_moved(from: usize, offset: (i32, i32), canvas: &crate::hud::Canvas) {
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    DEFERRED.with(|d| {
        let mut d = d.borrow_mut();
        let Some(list) = d.as_mut() else {
            return;
        };
        for g in list.iter_mut().skip(from) {
            g.at = (g.at.0 + offset.0 as f32, g.at.1 + offset.1 as f32);
            if let Mark::Text { clip, .. } = &mut g.mark {
                *clip = (
                    clip.0 + offset.0,
                    clip.1 + offset.1,
                    clip.2 + offset.0,
                    clip.3 + offset.1,
                );
            }
            let r = g.rect;
            g.rect = (
                (r.0 + offset.0).clamp(0, w),
                (r.1 + offset.1).clamp(0, h),
                (r.2 + offset.0).clamp(0, w),
                (r.3 + offset.1).clamp(0, h),
            );
            g.under = if g.rect.0 < g.rect.2 && g.rect.1 < g.rect.3 {
                snapshot(canvas, g.rect)
            } else {
                Vec::new()
            };
        }
        list.retain(|g| !g.under.is_empty());
    });
}

/// re892: stop noting and draw the noted glyphs onto `screen`, the UI
/// viewport `small` stretched over it, at the screen's own size: each
/// glyph only where the viewport's pixels under it did not change after it
/// was noted (nothing was painted over it).
pub(crate) fn draw_deferred(small: &crate::hud::Canvas, screen: &mut crate::hud::Canvas) {
    let Some(list) = DEFERRED.with(|d| d.borrow_mut().take()) else {
        return;
    };
    if small.width == 0 || small.height == 0 {
        return;
    }
    let sx = screen.width as f32 / small.width as f32;
    let sy = screen.height as f32 / small.height as f32;
    let (w, h) = (screen.width as i32, screen.height as i32);
    for g in list {
        let (x0, y0, x1, y1) = g.rect;
        let rw = (x1 - x0) as usize;
        let now = snapshot(small, g.rect);
        let open: Vec<bool> = now
            .as_chunks::<4>()
            .0
            .iter()
            .zip(g.under.as_chunks::<4>().0)
            .map(|(a, b)| a == b)
            .collect();
        let tint = g.mark.tint();
        g.mark.draw(
            (g.at.0 * sx, g.at.1 * sy),
            (sx, sy),
            &mut |px, py, a, rgb| {
                if px < 0 || py < 0 || px >= w || py >= h {
                    return;
                }
                let (ux, uy) = (
                    ((px as f32 + 0.5) / sx).floor() as i32,
                    ((py as f32 + 0.5) / sy).floor() as i32,
                );
                if ux < x0 || uy < y0 || ux >= x1 || uy >= y1 {
                    return;
                }
                if open[(uy - y0) as usize * rw + (ux - x0) as usize] {
                    blend_glyph_pixel(screen, px, py, a, rgb, tint);
                }
            },
        );
    }
}

/// A glyph's advance: its sprite box width - 1.
fn advance(quads: &[Quad]) -> i32 {
    let xs = quads
        .iter()
        .flat_map(|q| q.verts.iter().map(|v| v.0 as i32));
    let (lo, hi) = xs.fold((i32::MAX, i32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    if lo > hi {
        0
    } else {
        (hi - lo - 1).max(0)
    }
}

/// Pixel transform for a corner anchor at window size `screen`.
pub fn place(corner: u8, screen: (u32, u32)) -> Transform {
    let dx = if corner & 1 != 0 {
        screen.0 as i32 - DESIGN.0
    } else {
        0
    };
    let dy = if corner & 2 != 0 {
        screen.1 as i32 - DESIGN.1
    } else {
        0
    };
    Transform {
        sx: 1.,
        sy: 1.,
        ox: dx as f32,
        oy: dy as f32,
    }
}

/// A textured quad over `image` covering design rect (x, y, w, h) relative to
/// an anchor, sampling texel rect `src`, with ARGB-style colour `rgba`
/// (0x80 = 1.0).
pub fn quad(
    image: usize,
    rect: (i32, i32, i32, i32),
    src: (i16, i16, i16, i16),
    rgba: [u8; 4],
) -> Quad {
    let (x, y, w, h) = (rect.0 as i16, rect.1 as i16, rect.2 as i16, rect.3 as i16);
    Quad {
        verts: [(x, y), (x + w, y), (x, y + h), (x + w, y + h)],
        src,
        colors: [rgba; 4],
        blend: crate::layout::Blend::Alpha,
        image,
    }
}

/// A job id (1..=22, the `pname` label) and its level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobLevel {
    pub job: u8,
    pub level: u8,
}

/// re915: the scale that fits text `width` wide into `room`: 1 when it
/// fits, else smaller, but never under `min` (the caller then cuts the
/// text with the ellipsis at that scale).
pub fn fit_scale(width: f32, room: f32, min: f32) -> f32 {
    if !(width.is_finite() && room.is_finite()) || width <= room || width <= 0. {
        return 1.;
    }
    (room / width).clamp(min.clamp(0.01, 1.), 1.)
}

/// The name as the party list shows it: over 8 characters, the first 7 and
/// the ellipsis glyph.
pub fn party_name(name: &str) -> String {
    if name.chars().count() > 8 {
        name.chars().take(7).chain([ELLIPSIS]).collect()
    } else {
        name.to_string()
    }
}

/// One party-list row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// Main job and level, shown left of the row.
    pub job: Option<JobLevel>,
    /// Support job and level.
    pub sub: Option<JobLevel>,
    /// A zero maximum means HP and TP are unavailable, not that the member
    /// has been defeated. MP can still be independently known.
    pub hp: (u32, u32),
    pub mp: (u32, u32),
    pub tp: u32,
    /// re778: the owned status ids a companion carries (icons of the cache),
    /// drawn small left of its row. The player's own statuses stay in the
    /// status strip ([`FieldState::statuses`]).
    pub statuses: Vec<u16>,
}

/// One status icon cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// The owned status id (an icon of the cache).
    pub id: u16,
    /// Whole seconds remaining, when the effect has a timer.
    pub seconds: Option<u32>,
    /// Drawn faded this frame (the last-16-seconds blink).
    pub faded: bool,
    /// The letters drawn when the cache holds no icon for `id`.
    pub mark: String,
}

/// The menus the HUD can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    /// `menuwind`.
    Main,
    /// `normalmo`: no target.
    Normal,
    /// `battlemo`: a hostile target.
    Battle,
    /// `attackmo`: engaged.
    Attack,
    /// `socialme`: the main menu's other page.
    Social,
    /// Owned spell-school category menu.
    Magic,
    /// Owned action category menu.
    Abilities,
}
impl MenuKind {
    pub fn record(self) -> &'static str {
        match self {
            Self::Main => "menuwind",
            Self::Normal => "normalmo",
            Self::Battle => "battlemo",
            Self::Attack => "attackmo",
            Self::Social => "socialme",
            Self::Magic => "mgcmenu",
            Self::Abilities => "abimenu",
        }
    }
}

/// An open HUD menu and its cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuView {
    pub kind: MenuKind,
    /// The focused element index of the owned record.
    pub focus: usize,
    /// Element indices drawn dimmed (no engine action).
    pub disabled: Vec<usize>,
    /// The hand cursor's frame (0..6).
    pub frame: usize,
    /// The focused element was just confirmed (drawn pressed; input closed).
    pub pressed: bool,
    /// Engine hotkeys for the focused entry, shown after its help string.
    pub hotkeys: String,
    /// Ticks since the focus last changed (re924: the help line's page).
    pub focus_ticks: u32,
}

/// One slot of the Classic hotbar as drawn (ENGINE-AUTHORED: the client
/// has no hotbar; the bar is drawn on its window theme).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotbarSlot {
    /// The entry's name (empty: an empty slot).
    pub label: String,
    /// An item slot's item (its owned icon when the item records load).
    pub item: Option<u32>,
    /// An item's count carried, or a fixed action key's count.
    pub count: Option<u16>,
    /// Whole seconds of recast left and of the whole recast (whole seconds
    /// keep the bar's paint to one a second while a recast runs).
    pub recast: Option<(u32, u32)>,
    /// Drawn dimmed: the engine would refuse it now.
    pub blocked: bool,
    /// An empty slot showing the fixed action key its digit keeps.
    pub fallback: bool,
}

/// The Classic hotbar: the shown set's ten slots (keys 1..9, 0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassicHotbar {
    /// The shown set (0-based) and how many there are.
    pub set: u8,
    pub sets: u8,
    /// The slots are locked (the padlock beside the bar).
    pub locked: bool,
    pub slots: Vec<HotbarSlot>,
    /// A line over the bar ("Hotbar 2-1: Cure", how to fill it).
    pub hint: Option<String>,
}

/// The macro palette shown while Ctrl or Alt is held, as the original
/// client shows its own (Classic: its `mcr1pall`/`mcr2pall` windows when
/// the UI data has them; the book and set tab, the title text in the
/// cells and the Modern look are ENGINE-AUTHORED).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroPalette {
    /// The shown book and set (0-based).
    pub book: u8,
    pub set: u8,
    /// The held row: Alt (true) or Ctrl.
    pub alt: bool,
    /// The keys that run the row ("Ctrl", "Alt", "Ctrl+Shift").
    pub keys: String,
    /// The row's ten titles, keys 1..9 then 0 ("": an empty slot).
    pub titles: Vec<String>,
}
impl MacroPalette {
    /// The set slot (0..20: the Ctrl row then the Alt row) of cell `i`.
    pub fn slot(&self, i: usize) -> u8 {
        (i + if self.alt { 10 } else { 0 }) as u8
    }
    /// The tab's line: "Ctrl  Book 1  Set 3".
    pub fn heading(&self) -> String {
        format!(
            "{}  Book {}  Set {}",
            self.keys,
            u16::from(self.book) + 1,
            u16::from(self.set) + 1
        )
    }
}

/// The engine's state as the owned HUD shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldState {
    /// Row 0 is the player.
    pub party: Vec<Member>,
    pub statuses: Vec<Status>,
    /// The cast in progress: label and progress in thousandths.
    pub cast: Option<(String, u16)>,
    /// Log lines, oldest first.
    pub log: Vec<String>,
    pub full_log: bool,
    pub menu: Option<MenuView>,
    /// Gate E1: an event (cutscene) is playing. Only the log window is
    /// drawn, holding the event's message (and its choice options).
    pub event: Option<EventWindow>,
    /// An action list, backed by the ordinary validated modal commands.
    pub actions: Option<ActionList>,
    /// re732: the item or equipment windows, drawn from the owned records.
    pub items: Option<ItemView>,
}

/// re732: which owned item windows are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemScreen {
    /// `inventor` with the help panel.
    Items,
    /// `equip`; its candidate list is an `inventor` beside it.
    Equipment,
}

/// One row of an owned item list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRow {
    /// The engine item (its owned name and icon), or `None` for an empty
    /// equipment choice.
    pub item: Option<u32>,
    /// The engine label (used without an owned record).
    pub label: String,
    pub count: u16,
    pub equipped: bool,
    /// Drawn dimmed: no engine action for it here.
    pub dim: bool,
    pub choose: crate::game::Hit,
}

/// The help panel's subject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub item: Option<u32>,
    pub label: String,
    /// The engine's own lines, drawn when the item has no owned record.
    pub lines: Vec<String>,
    /// What the engine adds under either: the charges an enchantment has left
    /// and when it is ready.
    pub note: Option<String>,
}
impl ItemInfo {
    /// The help shown: the owned record's lines (`entry`), else the engine's
    /// own, then the note.
    pub fn help(&self, entry: Option<&crate::items::ItemEntry>) -> Vec<String> {
        let mut out = entry.map_or_else(|| self.lines.clone(), crate::items::help_lines);
        out.extend(self.note.clone());
        out
    }
}

/// The second-level windows over the item list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemStage {
    /// The list (or, on the equipment screen, the slot grid) has the cursor.
    Browse,
    /// `iuse`: the focused element (1 Use, 2 Drop) and dimmed elements.
    Command { focus: usize, disabled: Vec<usize> },
    /// `itemctrl`: the count and the most allowed.
    Quantity { count: u16, max: u16 },
    /// `yesno`: the question and whether Yes (element 1) has the cursor.
    Confirm { question: String, yes: bool },
    /// `itmsortw`: the focused element (1 Auto, 2 Manual).
    Sort { focus: usize },
    /// The equipment screen's candidate list has the cursor.
    Choose,
}

/// re732: everything the owned item and equipment windows show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemView {
    pub screen: ItemScreen,
    /// The bag's name and its used/capacity counter.
    pub bag: String,
    pub used: usize,
    pub capacity: usize,
    pub rows: Vec<ItemRow>,
    pub selected: usize,
    /// The first visible row.
    pub top: usize,
    pub stage: ItemStage,
    pub info: Option<ItemInfo>,
    /// Equipment: the item in each `equip` element (1..=16), in element
    /// order, and the element's pointer action.
    pub slots: Vec<(Option<u32>, crate::game::Hit)>,
    /// Equipment: the focused `equip` element.
    pub slot: usize,
    /// Equipment: the values beside the owned Attack/Defense labels.
    pub stats: (Option<u16>, Option<u16>),
    /// Equipment: the wearer's HP, MP and attributes: the label, the own
    /// value and what gear, food and effects add to it. Empty: not shown.
    pub sheet: Vec<(&'static str, u16, i32)>,
    /// Equipment: Attack, Defense and the others: the label, the value and,
    /// with a piece being tried on, how far it moves from what is worn.
    pub combat: Vec<(&'static str, i32, i32)>,
    /// Equipment: the eight elemental resistances ([`ELEMENTS`]), as
    /// `combat`. Empty: not shown.
    pub resists: Vec<(i32, i32)>,
    /// The help window's line: the focused window's owned help string, then
    /// the engine's notice or blocker.
    pub help: Option<String>,
    pub notice: Option<String>,
    pub hotkeys: String,
    /// The cursor's frame (0..6).
    pub frame: usize,
    pub focus_ticks: u32,
}

/// The elements in the client's order: the letters shown where the font has no
/// icon of them, and their colour.
pub const ELEMENTS: [(&str, [u8; 3]); 8] = [
    ("Fi", [232, 104, 84]),
    ("Ic", [150, 214, 240]),
    ("Wi", [126, 214, 120]),
    ("Ea", [214, 176, 96]),
    ("Th", [206, 146, 236]),
    ("Wa", [110, 150, 240]),
    ("Li", [240, 236, 214]),
    ("Da", [150, 130, 170]),
];
/// The client's own icon of element `i` (a glyph of its text font).
pub fn element_glyph(i: usize) -> char {
    char::from_u32(0xE01F + i as u32).unwrap_or(' ')
}

/// Rows an owned item list shows at once.
pub const ITEM_ROWS: usize = 10;
/// Rows the Modern item windows show at once, and how high one is. Never
/// fewer than [`ITEM_ROWS`], which the host's scrolling keeps on screen.
pub const MODERN_ITEM_ROWS: usize = 15;
pub(crate) const MODERN_ITEM_PITCH: f32 = 20.;

/// The event message window: the page's lines, then the choice options
/// (the selected one marked).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventWindow {
    /// Optional absolute screen coordinates supplied by event window codes.
    pub position: (Option<i32>, Option<i32>),
    pub lines: Vec<String>,
    pub options: Vec<String>,
    /// The item each option names, beside `options` (short or empty: none):
    /// its icon stands before the row, and the selected one's owned
    /// description is shown.
    pub items: Vec<Option<u16>>,
    pub selected: usize,
}
impl EventWindow {
    /// The item option `row` names.
    pub fn item(&self, row: usize) -> Option<u32> {
        self.items.get(row).copied().flatten().map(u32::from)
    }
}

/// Twelve-row owned action-list presentation. IDs and commands remain in the
/// ordinary modal model; this describes only its filtered visible rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionList {
    pub title: String,
    pub record: &'static str,
    pub selected: usize,
    pub rows: Vec<ActionRow>,
    pub target: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRow {
    pub id: u16,
    pub label: String,
    pub details: Vec<String>,
    pub blocker: Option<String>,
    pub choose: crate::game::Hit,
    pub confirm: crate::game::Hit,
}

/// Event window coordinates use pixels when nonnegative and viewport
/// percentages when negative. Centering on the current window dimensions is
/// an engine adaptation of the observed legacy 352x64 dialogue window.
pub fn event_window_origin(
    position: (Option<i32>, Option<i32>),
    viewport: (u32, u32),
    window: (i32, i32),
    default: (i32, i32),
) -> (i32, i32) {
    let axis = |value: Option<i32>, extent: u32, size: i32, fallback: i32| match value {
        None => fallback,
        Some(n) if n >= 0 => n,
        Some(n) => ((i64::from(extent) * -i64::from(n)) / 100 - i64::from(size) / 2)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    };
    (
        axis(position.0, viewport.0, window.0, default.0),
        axis(position.1, viewport.1, window.1, default.1),
    )
}

/// re837: the retail field presentation of the owned HUD (the Classic
/// style's default). Without it (`GameHud::set_retail_field(None)`, the
/// development panels setting, verification routes and every offscreen
/// capture) the field keeps the engine's development panels: the
/// objective/status panel and the always-open `gaugewin` self panel.
///
/// Clean-room findings (owned FFXiMain.dll, the log controller's
/// constructor and per-frame update): the log window's height is kept in
/// line units of 20 that grow by one unit for each new line, capped at the
/// window's 8 lines, and shrink back to its minimum of 0 while no new line
/// is pending, unless the log has the focus or an event holds it open; the
/// window is drawn with as many 16 px lines as that height holds, its
/// bottom fixed (the `log1`..`log8` frames are 22 + 16 (n - 1) tall). The
/// self panel is not opened in the field (the party list carries the
/// player's HP/MP/TP); the field shows no compass or clock window.
///
/// The client draws its HUD 1:1 at its menu resolution and stretches that
/// over the window. Engine policy: the retail field's menu resolution is
/// the window divided by [`retail_ui_percent`] (a whole factor per 720
/// rows, so 2560x1440 draws the 1280x720 layout at twice the size, times
/// the HUD scale setting); how long a new line keeps the log open
/// ([`LOG_HOLD_TICKS`]) and the shrink pace ([`LOG_STEP_TICKS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetailField {
    /// Log lines the window shows now (0 hides it).
    pub log_rows: usize,
    /// The HUD's UI scale in percent (see [`retail_ui_percent`]).
    pub ui_percent: u16,
}

/// re837: the retail field's UI scale in percent for a window of `height`
/// rows at `display` scale with the HUD scale setting `hud` (1.0 = 100 %):
/// the larger of the display scale and the whole number of 720-row steps,
/// times the HUD scale.
pub fn retail_ui_percent(height: u32, display: f32, hud: f32) -> u16 {
    let steps = (height / 720).max(1) as f32;
    let display = if display.is_finite() { display } else { 1. };
    let hud = if hud.is_finite() { hud } else { 1. };
    (display.max(steps) * hud * 100.).round().clamp(100., 1600.) as u16
}

/// re837: ticks (60 per second) the log stays open after its newest line.
pub const LOG_HOLD_TICKS: u64 = 15 * 60;
/// re837: ticks between the collapsing log's line steps.
pub const LOG_STEP_TICKS: u64 = 4;

/// re837: the retail log window's open height (see [`RetailField`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogCollapse {
    seen: Vec<String>,
    rows: usize,
    newest: u64,
    stepped: u64,
}

impl LogCollapse {
    /// The rows to show at `tick` for the log's current `lines` (oldest
    /// first); `hold` keeps every row open (focus, typing, scrolling).
    pub fn update(&mut self, lines: &[String], tick: u64, hold: bool) -> usize {
        self.update_with(lines, tick, hold, LOG_LINES, Some(LOG_HOLD_TICKS))
    }
    /// re843: as [`Self::update`] with the player's log settings: at most
    /// `max` rows (1..=8; re844: up to 16 for a log resized in the HUD
    /// layout) and `hold_ticks` after the newest line before it shrinks
    /// (`None`: it stays open).
    pub fn update_with(
        &mut self,
        lines: &[String],
        tick: u64,
        hold: bool,
        max: usize,
        hold_ticks: Option<u64>,
    ) -> usize {
        let max = max.clamp(1, crate::placement::LOG_LINES.1 as usize);
        let fresh = fresh_lines(&self.seen, lines);
        if self.seen != lines {
            self.seen = lines.to_vec();
        }
        if fresh > 0 {
            self.rows = (self.rows + fresh).min(max);
            self.newest = tick;
            self.stepped = tick;
        }
        let Some(wait) = hold_ticks else {
            self.rows = max;
            return self.rows;
        };
        self.rows = self.rows.min(max);
        if hold {
            self.rows = max;
            self.newest = tick;
            self.stepped = tick;
        } else if self.rows > 0
            && tick >= self.newest.saturating_add(wait)
            && tick >= self.stepped.saturating_add(LOG_STEP_TICKS)
        {
            self.rows -= 1;
            self.stepped = tick;
        }
        self.rows
    }
}

/// How many of `now`'s last lines are new since `before`: the fewest
/// trailing lines whose removal leaves a tail of `before`.
fn fresh_lines(before: &[String], now: &[String]) -> usize {
    (0..=now.len())
        .find(|&k| before.ends_with(&now[..now.len() - k]))
        .unwrap_or(now.len())
}

/// The remaining-time label: seconds under a minute (down to the last,
/// where the client stops at 6; a tester's wish),
/// minutes under an hour, else hours capped at 99.
pub fn duration_label(seconds: u32) -> Option<String> {
    match seconds {
        0 => None,
        1..60 => Some(seconds.to_string()),
        60..3600 => Some(format!("{}m", seconds / 60)),
        _ => Some(format!("{}h", (seconds / 3600).min(99))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A main menu of the client's shape (twelve rows, two page arrows and
    /// the title) gets Key Items as its thirteenth row; the window and its
    /// picture grow by it. A menu of another shape is left alone.
    #[test]
    fn the_main_menu_gets_a_key_items_row() {
        use crate::layout::{Dir, Element, SpriteRef};
        let el = |x: i16, y: i16, w: i16, h: i16, nav: [u8; 12], sprite: u16| Element {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav,
            refs: vec![SpriteRef {
                slot: 0,
                sheet: "s".into(),
                sprite,
            }],
        };
        let menu = |name: &str, rows: u8| {
            let mut elements = vec![el(384, 48, 112, 202, [0; 12], 0)];
            for i in 1..=rows {
                let up = if i == 1 { rows } else { i - 1 };
                let down = if i == rows { 1 } else { i + 1 };
                let nav = [0, up, down, up, down, i, i, 0, 0, 0, 0, 0];
                elements.push(el(16, 6 + 16 * (i16::from(i) - 1), 88, 16, nav, 1));
            }
            for i in rows + 1..=rows + 3 {
                elements.push(el(0, 0, 15, 9, [0, i, i, i, i, i, i, 0, 0, 0, 0, 0], 1));
            }
            Menu {
                name: name.into(),
                space: (512, 448),
                elements,
            }
        };
        let mut social = menu("socialme", 12);
        social.elements[SOCIAL_KEY_ITEMS].refs[0].sprite = 2;
        let q = |y: i32, h: i32| quad(0, (0, y, 88, h), (1, 1, 0, 0), [0x80; 4]);
        let art = |rows: u8| {
            let mut layout = LayoutArt {
                menus: vec![menu("menuwind", rows), social.clone()],
                sheets: HashMap::from([(
                    "s".to_string(),
                    vec![
                        vec![q(0, 202), q(168, 16), q(184, 16)],
                        vec![q(0, 16)],
                        vec![],
                    ],
                )]),
                images: Vec::new(),
            };
            (add_key_items_row(&mut layout), layout)
        };
        let (added, layout) = art(12);
        assert!(added.is_some());
        let main = layout.menu("menuwind").unwrap();
        assert_eq!(main.elements.len(), KEY_ITEMS_ROW + 1);
        let row = &main.elements[KEY_ITEMS_ROW];
        assert_eq!((row.y, row.refs[0].sprite), (198, 2));
        assert_eq!(main.rect(0).3, 218);
        for (from, dir, to) in [
            (12, Dir::Down, KEY_ITEMS_ROW),
            (KEY_ITEMS_ROW, Dir::Down, 1),
            (1, Dir::Up, KEY_ITEMS_ROW),
            (KEY_ITEMS_ROW, Dir::Up, 12),
            (KEY_ITEMS_ROW, Dir::Left, KEY_ITEMS_ROW),
            (11, Dir::Down, 12),
        ] {
            assert_eq!(main.step(from, dir), to, "{from} {dir:?}");
        }
        let picture = &layout.sheets["s"][usize::from(main.elements[0].refs[0].sprite)];
        let spans: Vec<(i16, i16)> = picture
            .iter()
            .map(|q| (q.verts[0].1, q.verts[2].1))
            .collect();
        assert_eq!(spans, [(0, 218), (168, 184), (184, 200), (200, 216)]);
        // The social page keeps its own picture and rows.
        let social = layout.menu("socialme").unwrap();
        assert_eq!(social.elements[0].refs[0].sprite, 0);
        assert_eq!(layout.sheets["s"][0][0].verts[2].1, 202);
        let (added, layout) = art(11);
        assert!(added.is_none());
        assert_eq!(layout.menu("menuwind").unwrap().elements.len(), 15);
    }

    /// re908: the field windows whose title letters become text with the
    /// outline font, and what counts as a letter sprite.
    #[test]
    fn window_titles_and_letter_sprites() {
        assert_eq!(window_title("targetwi"), Some("Target"));
        for n in 1..=6 {
            assert_eq!(window_title(&format!("ptw{n}")), Some("Party"));
        }
        assert_eq!(window_title("ptwx"), None);
        assert_eq!(window_title("casttime"), None);
        let quad = |w: i16, h: i16, sw: i16, sh: i16| Quad {
            verts: [(0, 0), (w, 0), (0, h), (w, h)],
            src: (sw, sh, 0, 0),
            colors: [[128; 4]; 4],
            blend: Default::default(),
            image: 0,
        };
        assert!(is_letter(&quad(7, 9, 7, 9)));
        assert!(!is_letter(&quad(14, 9, 7, 9)), "stretched");
        assert!(!is_letter(&quad(20, 20, 20, 20)), "too large");
    }

    /// re892: while the field paints in a stretched UI viewport with the
    /// engine font chosen, its glyphs leave the viewport untouched and are
    /// drawn after the stretch at the screen's size: a 9 px wide stem at 2x
    /// is 18 white screen pixels in a 2 px dark edge with no stretched
    /// half-steps, and a glyph
    /// something was painted over stays hidden under it.
    #[test]
    fn engine_glyphs_draw_at_the_screen_size_after_the_stretch() {
        let font = crate::font::tests::synthetic();
        crate::font::Face::from_bytes(font.encode().unwrap()).unwrap();
        crate::font::use_engine_font(true);
        let face = crate::font::engine_text_face().unwrap();
        assert!(face.is_owned());
        let blank = |w: u32, h: u32| crate::hud::Canvas {
            width: w,
            height: h,
            pixels: vec![0; (w * h * 4) as usize],
        };
        let one = Transform {
            sx: 1.,
            sy: 1.,
            ox: 0.,
            oy: 0.,
        };
        assert!(defer_text());
        let mut small = blank(40, 20);
        paint_engine_glyph(&mut small, one, &face, 'B', (2, 2), [1.; 4]);
        paint_engine_glyph(&mut small, one, &face, 'B', (22, 2), [1.; 4]);
        assert!(
            small.pixels.iter().all(|p| *p == 0),
            "nothing in the viewport"
        );
        assert_eq!(deferred_len(), 2);
        // Paint over the second glyph's place (another window, say).
        for y in 0..20 {
            for x in 20..40 {
                let o = (y * 40 + x) * 4;
                small.pixels[o..o + 4].copy_from_slice(&[10, 20, 30, 255]);
            }
        }
        let mut screen = blank(80, 40);
        crate::layout::stretch(&small, &mut screen);
        draw_deferred(&small, &mut screen);
        assert_eq!(deferred_len(), 0);
        let alpha = |x: usize, y: usize| screen.pixels[(y * 80 + x) * 4 + 3];
        let row = 14;
        let solid = (0..40).filter(|x| alpha(*x, row) == 255).count();
        let soft = (0..40)
            .filter(|x| (1..255).contains(&alpha(*x, row)))
            .count();
        // The stem and its dark edge (one design pixel a side).
        assert_eq!(solid, 18 + 4, "{solid} solid px");
        let white = (0..40)
            .filter(|x| screen.pixels[(row * 80 + x) * 4] > 240)
            .count();
        assert_eq!(white, 18);
        assert!(soft <= 2, "{soft} soft px");
        // The covered glyph is not drawn over the window painted on it.
        assert!((40..80).all(|x| screen.pixels[(row * 80 + x) * 4..][..3] == [10, 20, 30]));
        // re894: the game font's glyphs (the owned Name face) are noted too
        // and drawn sharp after the stretch: the same 18 white px at 2x,
        // with no stretched half-steps.
        crate::font::use_engine_font(false);
        assert!(defer_text(), "the game font's glyphs are noted too");
        let face = crate::font::owned_text_face().unwrap();
        let mut small = blank(40, 20);
        paint_engine_glyph(&mut small, one, &face, 'B', (2, 2), [1.; 4]);
        assert!(small.pixels.iter().all(|p| *p == 0));
        assert_eq!(deferred_len(), 1);
        let mut screen = blank(80, 40);
        crate::layout::stretch(&small, &mut screen);
        draw_deferred(&small, &mut screen);
        let white = (0..40)
            .filter(|x| screen.pixels[(row * 80 + x) * 4] > 240 && alpha(*x, row) > 0)
            .count();
        assert_eq!(white, 18, "{white} white px");
        let soft = (0..40)
            .filter(|x| {
                let a = screen.pixels[(row * 80 + x) * 4 + 3];
                (1..250).contains(&a) && screen.pixels[(row * 80 + x) * 4] > 20
            })
            .count();
        assert!(soft <= 2, "{soft} soft px");
    }

    #[test]
    fn corners_follow_the_window_without_scaling() {
        let s = (1280, 720);
        assert_eq!((place(0, s).ox, place(0, s).oy), (0., 0.));
        assert_eq!((place(1, s).ox, place(1, s).oy), (768., 0.));
        assert_eq!((place(2, s).ox, place(2, s).oy), (0., 272.));
        assert_eq!((place(3, s).ox, place(3, s).oy), (768., 272.));
        assert_eq!((place(3, s).sx, place(3, s).sy), (1., 1.));
        // Study example: the six-member party list at (384, 298) lands at (1152, 570).
        assert_eq!(place(3, s).point(384., 298.), (1152., 570.));
    }

    #[test]
    fn long_names_keep_seven_characters_and_the_ellipsis() {
        assert_eq!(party_name("Curilla"), "Curilla");
        assert_eq!(party_name("Traveler"), "Traveler");
        assert_eq!(party_name("Trion the Brave"), "Trion t\u{8c}");
    }

    #[test]
    fn durations_take_the_original_units() {
        assert_eq!(duration_label(0), None);
        assert_eq!(duration_label(5).as_deref(), Some("5"));
        assert_eq!(duration_label(59).as_deref(), Some("59"));
        assert_eq!(duration_label(60).as_deref(), Some("1m"));
        assert_eq!(duration_label(3599).as_deref(), Some("59m"));
        assert_eq!(duration_label(7200).as_deref(), Some("2h"));
        assert_eq!(duration_label(1_000_000).as_deref(), Some("99h"));
    }
    #[test]
    fn event_dialogue_pixels_percentages_and_disabled_coordinates_are_distinct() {
        assert_eq!(
            event_window_origin((Some(20), Some(30)), (1280, 720), (352, 64), (16, 298)),
            (20, 30)
        );
        assert_eq!(
            event_window_origin((Some(-50), Some(-50)), (1280, 720), (352, 64), (16, 298)),
            (464, 328)
        );
        assert_eq!(
            event_window_origin((Some(-1), Some(-1)), (1280, 720), (352, 64), (16, 298)),
            (-164, -25)
        );
        assert_eq!(
            event_window_origin((None, None), (1280, 720), (352, 64), (16, 298)),
            (16, 298)
        );
    }

    #[test]
    fn retail_ui_scale_steps_per_720_rows_and_takes_the_hud_scale() {
        assert_eq!(retail_ui_percent(720, 1., 1.), 100);
        assert_eq!(retail_ui_percent(1080, 1., 1.), 100);
        assert_eq!(retail_ui_percent(1440, 1., 1.), 200);
        assert_eq!(retail_ui_percent(1440, 2., 1.), 200);
        assert_eq!(retail_ui_percent(1440, 1., 1.25), 250);
        assert_eq!(retail_ui_percent(2160, 1., 0.75), 225);
        assert_eq!(retail_ui_percent(480, 1., 0.75), 100);
        assert_eq!(retail_ui_percent(720, f32::NAN, 1.), 100);
    }

    #[test]
    fn retail_log_opens_per_new_line_and_collapses_after_the_hold() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut c = LogCollapse::default();
        assert_eq!(c.update(&[], 0, false), 0);
        assert_eq!(c.update(&l(&["a"]), 10, false), 1);
        assert_eq!(c.update(&l(&["a", "b", "c"]), 20, false), 3);
        // Unchanged lines keep the window open until the hold ends.
        assert_eq!(
            c.update(&l(&["a", "b", "c"]), 20 + LOG_HOLD_TICKS - 1, false),
            3
        );
        let end = 20 + LOG_HOLD_TICKS;
        assert_eq!(c.update(&l(&["a", "b", "c"]), end, false), 2);
        assert_eq!(c.update(&l(&["a", "b", "c"]), end + 1, false), 2);
        assert_eq!(
            c.update(&l(&["a", "b", "c"]), end + LOG_STEP_TICKS, false),
            1
        );
        assert_eq!(
            c.update(&l(&["a", "b", "c"]), end + 2 * LOG_STEP_TICKS, false),
            0
        );
        // A scrolled-out oldest line still counts one new line.
        let full = l(&["1", "2", "3", "4", "5", "6", "7", "8"]);
        let shifted = l(&["2", "3", "4", "5", "6", "7", "8", "9"]);
        let mut c = LogCollapse::default();
        assert_eq!(c.update(&full, 0, false), LOG_LINES);
        let t = LOG_HOLD_TICKS + 6 * LOG_STEP_TICKS;
        for k in 0..=6 {
            c.update(&full, LOG_HOLD_TICKS + k * LOG_STEP_TICKS, false);
        }
        assert_eq!(c.update(&full, t + 1, false), 1);
        assert_eq!(c.update(&shifted, t + 2, false), 2);
        // Focus holds all eight rows open, even with no lines.
        let mut c = LogCollapse::default();
        assert_eq!(c.update(&[], 0, true), LOG_LINES);
        assert_eq!(c.update(&[], LOG_HOLD_TICKS, false), LOG_LINES - 1);
    }

    /// re843: the player's log settings: fewer rows, a shorter or longer
    /// hold, or always open.
    #[test]
    fn log_settings_cap_the_rows_and_change_or_drop_the_hold() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let lines = l(&["a", "b", "c", "d", "e"]);
        let mut c = LogCollapse::default();
        assert_eq!(c.update_with(&lines, 0, false, 3, Some(300)), 3);
        assert_eq!(c.update_with(&lines, 299, false, 3, Some(300)), 3);
        assert_eq!(c.update_with(&lines, 300, false, 3, Some(300)), 2);
        // Focus opens only up to the cap.
        assert_eq!(c.update_with(&lines, 301, true, 3, Some(300)), 3);
        // Always open: the cap at once, whatever the time.
        let mut c = LogCollapse::default();
        assert_eq!(c.update_with(&[], 0, false, 4, None), 4);
        assert_eq!(c.update_with(&[], 1_000_000, false, 4, None), 4);
        // Out-of-range caps are kept to 1..=16 (re844).
        assert_eq!(c.update_with(&[], 0, false, 0, None), 1);
        assert_eq!(
            c.update_with(&[], 0, false, 99, None),
            16,
            "re844: a resized log"
        );
        // The defaults are re837's.
        let (mut a, mut b) = (LogCollapse::default(), LogCollapse::default());
        for t in [0, 10, LOG_HOLD_TICKS + 10, LOG_HOLD_TICKS + 20] {
            assert_eq!(
                a.update(&lines, t, false),
                b.update_with(&lines, t, false, LOG_LINES, Some(LOG_HOLD_TICKS))
            );
        }
    }
}
