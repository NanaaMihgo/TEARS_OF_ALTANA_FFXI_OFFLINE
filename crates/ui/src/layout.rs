//! Owned menu-layout compositor and nav-table cursor (front end S2c/S2d).
//!
//! The caller converts decoded owned menu records (`formats::menu_layout`, via
//! the private `asset_cache::ui_lobby` cache) into the plain types here. This
//! module then paints a menu's sprites onto a [`Canvas`] and moves a cursor
//! along the menu's own nav links.
//!
//! Decoded from the data: element anchors and rects, sprite quads, vertex
//! colours, the state slots (0 normal, 4 focused, 1 lit),
//! the nav links and the root's hand-cursor sheet.
//!
//! Authored engine policy:
//! - the design-space -> window transform: every space (1024x768, 640x480
//!   and the PS2 frame 512x448) fills one centred 4:3 screen box, so 512x448
//!   records get non-square scaling as on a TV;
//! - bilinear sampling;
//! - the hand's frame choice and placement.
//!
//! re821 (clean-room, owned FFXiMain.dll, see RE_COMPLETION_PROGRAM re821):
//! the client interpolates the four vertex colours across a quad (they are
//! plain D3D vertex colours; window bodies fade from 0x7f at the top to 0x40
//! at the bottom) and blends each quad by its own flags, the PS2 alpha
//! formula (A - B) * As + D ([`Blend`]). The overlay canvas has no scene
//! colour, so additive and subtractive quads are approximated there (see
//! [`blend_pixel`]).
use crate::hud::Canvas;
use std::collections::HashMap;

/// Visual state slots in the owned refs.
pub const SLOT_NORMAL: u16 = 0;
pub const SLOT_LIT: u16 = 1;
pub const SLOT_FOCUSED: u16 = 4;
pub const SLOT_CURSOR: u16 = 6;
/// re821: how a quad combines with what is under it. The owned quad flags
/// (bytes 41..44 of a 0x31 quad: enable, A, B, D) pick the client's PS2-style
/// formula (A - B) * As + D, each of A, B, D the source colour (0), the
/// destination (1) or zero (2); the client turns it into D3D blend states
/// (FUN_1011bc10: source alpha / one with add or reverse subtract).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// (Cs - Cd) * As + Cd: window bodies, icons, plain text (flags 1,0,1,1).
    #[default]
    Alpha,
    /// Cs * As + Cd: theme frame lines, button faces, bright label text
    /// (flags 1,0,2,1).
    Add,
    /// Cd - Cs * As: label drop shadows and title grooves (flags 1,2,0,1).
    Subtract,
}
impl Blend {
    /// The blend the owned quad flags name; formulas the HUD art does not
    /// use fall back to [`Blend::Alpha`].
    pub fn from_flags(flags: [u8; 4]) -> Self {
        match (flags[1], flags[2], flags[3]) {
            (0, 2, 1) => Blend::Add,
            (2, 0, 1) => Blend::Subtract,
            _ => Blend::Alpha,
        }
    }
}

/// re821: blend one source texel `src` (0..=255 RGB) of coverage `a` (0..=1)
/// into a straight-alpha overlay pixel. Over an opaque pixel this is the
/// client's formula exactly. Over a translucent overlay pixel the scene under
/// it is unknown: an added colour that no longer fits the pixel's own alpha
/// raises the alpha (the glow then covers a little of the scene), and a
/// subtraction larger than the overlay holds becomes black coverage.
pub(crate) fn blend_pixel(dst: &mut [u8], src: [f32; 3], a: f32, blend: Blend) {
    let a = a.clamp(0., 1.);
    if a <= 0. {
        return;
    }
    let da = dst[3] as f32 / 255.;
    match blend {
        Blend::Alpha => {
            let out = a + da * (1. - a);
            for k in 0..3 {
                let s = src[k].min(255.);
                dst[k] = ((s * a + dst[k] as f32 * da * (1. - a)) / out)
                    .round()
                    .min(255.) as u8;
            }
            dst[3] = (out * 255.).round() as u8;
        }
        Blend::Add => {
            let p: [f32; 3] = std::array::from_fn(|k| dst[k] as f32 * da + src[k].min(255.) * a);
            let need = p.iter().cloned().fold(0., f32::max) / 255.;
            let out = da.max(need).min(1.);
            if out <= 0. {
                return;
            }
            for k in 0..3 {
                dst[k] = (p[k] / out).round().min(255.) as u8;
            }
            dst[3] = (out * 255.).round() as u8;
        }
        Blend::Subtract => {
            let mut rest = 0f32;
            let p: [f32; 3] = std::array::from_fn(|k| {
                let v = dst[k] as f32 * da - src[k].min(255.) * a;
                rest = rest.max(-v);
                v.max(0.)
            });
            let out = (da + (1. - da) * (rest / 255.)).min(1.);
            if out <= 0. {
                return;
            }
            for k in 0..3 {
                dst[k] = (p[k] / out).round().min(255.) as u8;
            }
            dst[3] = (out * 255.).round() as u8;
        }
    }
}

/// re821: stretch `src` over all of `dst` (both straight-alpha RGBA): nearest
/// at whole-number scales, otherwise bilinear on premultiplied colour.
pub fn stretch(src: &Canvas, dst: &mut Canvas) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    let (sx, sy) = (
        src.width as f32 / dst.width.max(1) as f32,
        src.height as f32 / dst.height.max(1) as f32,
    );
    let whole = dst.width.is_multiple_of(src.width) && dst.height.is_multiple_of(src.height);
    let at = |x: i64, y: i64| -> [f32; 4] {
        let x = x.clamp(0, src.width as i64 - 1) as usize;
        let y = y.clamp(0, src.height as i64 - 1) as usize;
        let o = (y * src.width as usize + x) * 4;
        let p = &src.pixels[o..o + 4];
        let a = p[3] as f32 / 255.;
        [
            p[0] as f32 * a,
            p[1] as f32 * a,
            p[2] as f32 * a,
            p[3] as f32,
        ]
    };
    for y in 0..dst.height {
        let fy = (y as f32 + 0.5) * sy - 0.5;
        for x in 0..dst.width {
            let fx = (x as f32 + 0.5) * sx - 0.5;
            let p = if whole {
                at(
                    ((x as f32 + 0.5) * sx) as i64,
                    ((y as f32 + 0.5) * sy) as i64,
                )
            } else {
                let (x0, y0) = (fx.floor(), fy.floor());
                let (ax, ay) = (fx - x0, fy - y0);
                let (x0, y0) = (x0 as i64, y0 as i64);
                let (a, b, c, d) = (
                    at(x0, y0),
                    at(x0 + 1, y0),
                    at(x0, y0 + 1),
                    at(x0 + 1, y0 + 1),
                );
                std::array::from_fn(|k| {
                    let top = a[k] + (b[k] - a[k]) * ax;
                    let bottom = c[k] + (d[k] - c[k]) * ax;
                    top + (bottom - top) * ay
                })
            };
            let o = ((y * dst.width + x) * 4) as usize;
            if p[3] <= 0. {
                continue;
            }
            let a = p[3] / 255.;
            let out = &mut dst.pixels[o..o + 4];
            for k in 0..3 {
                out[k] = (p[k] / a).round().min(255.) as u8;
            }
            out[3] = p[3].round().min(255.) as u8;
        }
    }
}

/// re821: the four vertex colours (TL, TR, BL, BR; 0x80 = 1.0) at quad
/// position (tx, ty) in 0..=1, bilinear as the rasteriser interpolates them.
pub(crate) fn vertex_colour(colors: &[[u8; 4]; 4], tx: f32, ty: f32) -> [f32; 4] {
    std::array::from_fn(|k| {
        let c = |i: usize| colors[i][k] as f32 / 128.;
        let top = c(0) + (c(1) - c(0)) * tx;
        let bottom = c(2) + (c(3) - c(2)) * tx;
        top + (bottom - top) * ty
    })
}

/// A nav link value meaning "not focusable".
pub const NOT_FOCUSABLE: u8 = 0xff;

/// A decoded straight-RGBA texture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One textured quad of a sprite, in design-space units relative to the
/// element anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quad {
    /// TL, TR, BL, BR.
    pub verts: [(i16, i16); 4],
    /// Source texel rect (w, h, u, v); may tile past the texture edge.
    pub src: (i16, i16, i16, i16),
    /// Vertex colours TL, TR, BL, BR, 0x80 = 1.0, interpolated across the
    /// quad.
    pub colors: [[u8; 4]; 4],
    /// The quad's blend (re821: decoded from the owned quad flags).
    pub blend: Blend,
    /// Index into [`LayoutArt::images`].
    pub image: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteRef {
    pub slot: u16,
    pub sheet: String,
    pub sprite: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// Anchor: absolute for the root, relative to the root for a child.
    pub x: i16,
    pub y: i16,
    /// Rect: anchor + (c, d), size w x h.
    pub w: i16,
    pub h: i16,
    pub c: i16,
    pub d: i16,
    pub nav: [u8; 12],
    pub refs: Vec<SpriteRef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub name: String,
    /// The record's design space (width, height); authored per record.
    pub space: (u32, u32),
    /// `elements[0]` is the root.
    pub elements: Vec<Element>,
}

/// Cursor directions in a child's nav table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Prev,
    Next,
    Up,
    Down,
    Right,
    Left,
}

impl Menu {
    pub fn anchor(&self, i: usize) -> (i32, i32) {
        let r = &self.elements[0];
        let e = &self.elements[i];
        if i == 0 {
            (r.x as i32, r.y as i32)
        } else {
            (r.x as i32 + e.x as i32, r.y as i32 + e.y as i32)
        }
    }
    /// Design-space rect (x, y, w, h) of element `i`.
    pub fn rect(&self, i: usize) -> (i32, i32, i32, i32) {
        let (ax, ay) = self.anchor(i);
        let e = &self.elements[i];
        (ax + e.c as i32, ay + e.d as i32, e.w as i32, e.h as i32)
    }
    pub fn focusable(&self, i: usize) -> bool {
        i > 0 && i < self.elements.len() && self.elements[i].nav[1] != NOT_FOCUSABLE
    }
    /// The first focusable child in tab order from element 1.
    pub fn first_focus(&self) -> Option<usize> {
        (1..self.elements.len()).find(|&i| self.focusable(i))
    }
    /// The element the owned nav table links to from `from` in `dir`.
    /// A self link (an edge) or a missing/unfocusable target stays put.
    pub fn step(&self, from: usize, dir: Dir) -> usize {
        if !self.focusable(from) {
            return self.first_focus().unwrap_or(from);
        }
        let k = match dir {
            Dir::Prev => 1,
            Dir::Next => 2,
            Dir::Up => 3,
            Dir::Down => 4,
            Dir::Right => 5,
            Dir::Left => 6,
        };
        let to = self.elements[from].nav[k] as usize;
        if self.focusable(to) {
            to
        } else {
            from
        }
    }
    /// The focusable children in tab order from the first, without repeats.
    pub fn tab_order(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.first_focus();
        while let Some(i) = at {
            if out.contains(&i) {
                break;
            }
            out.push(i);
            let next = self.step(i, Dir::Next);
            at = (next != i).then_some(next);
        }
        out
    }
    /// The root's hand-cursor sheet name (slot 6, e.g. `anc_s`).
    pub fn cursor_sheet(&self) -> Option<&str> {
        self.elements[0]
            .refs
            .iter()
            .find(|r| r.slot == SLOT_CURSOR)
            .map(|r| r.sheet.as_str())
    }
}

/// Design-space -> window transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub sx: f32,
    pub sy: f32,
    pub ox: f32,
    pub oy: f32,
}
/// The largest centred 4:3 box (x, y, w, h) inside `window`.
pub fn screen_box(window: (u32, u32)) -> (f32, f32, f32, f32) {
    let (w, h) = (window.0 as f32, window.1 as f32);
    let bw = w.min(h * 4. / 3.);
    let bh = bw * 3. / 4.;
    ((w - bw) / 2., (h - bh) / 2., bw, bh)
}
impl Transform {
    /// Map `space` onto the centred 4:3 screen box (authored policy).
    pub fn fit(space: (u32, u32), window: (u32, u32)) -> Self {
        let (x, y, w, h) = screen_box(window);
        Self {
            sx: (w / space.0.max(1) as f32).max(0.001),
            sy: (h / space.1.max(1) as f32).max(0.001),
            ox: x,
            oy: y,
        }
    }
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + x * self.sx, self.oy + y * self.sy)
    }
}

/// How one element should look this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Look {
    pub focused: bool,
    pub lit: bool,
    pub hidden: bool,
    /// Unavailable here: painted at reduced brightness (authored).
    pub dim: bool,
    /// Design-pixel offset of the element's sprite this frame (the HUD's
    /// focus pop and press offset).
    pub nudge: (i8, i8),
    /// Leave out the sprite's quads that cover the whole menu design space
    /// (a window's backdrop panel), so what is behind the canvas shows
    /// (re713: the title scenery behind `loby1win`).
    pub bare: bool,
}
const DIM: f32 = 0.45;

/// The quad, placed at `anchor`, covers the whole design space.
fn covers_space(q: &Quad, anchor: (i32, i32), space: (u32, u32)) -> bool {
    let xs = q.verts.map(|v| i32::from(v.0) + anchor.0);
    let ys = q.verts.map(|v| i32::from(v.1) + anchor.1);
    xs.iter().min().is_some_and(|x| *x <= 0)
        && ys.iter().min().is_some_and(|y| *y <= 0)
        && xs.iter().max().is_some_and(|x| *x >= space.0 as i32)
        && ys.iter().max().is_some_and(|y| *y >= space.1 as i32)
}

/// The owned menus and the sheets/images they draw from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutArt {
    pub menus: Vec<Menu>,
    /// Sheet name -> sprites -> quads.
    pub sheets: HashMap<String, Vec<Vec<Quad>>>,
    pub images: Vec<Image>,
}

impl LayoutArt {
    pub fn menu(&self, name: &str) -> Option<&Menu> {
        self.menus.iter().find(|m| m.name == name)
    }
    /// Every quad must name an existing image and every ref an existing
    /// sheet sprite.
    pub fn validate(&self) -> Result<(), String> {
        for (name, sprites) in &self.sheets {
            for q in sprites.iter().flatten() {
                if q.image >= self.images.len() {
                    return Err(format!("Layout sheet {name} names a missing image."));
                }
            }
        }
        for img in &self.images {
            if img.width == 0
                || img.height == 0
                || img.rgba.len() != (img.width * img.height * 4) as usize
            {
                return Err("Invalid layout image size.".into());
            }
        }
        for m in &self.menus {
            if m.elements.is_empty() || m.space.0 == 0 || m.space.1 == 0 {
                return Err(format!("Layout menu {} is empty.", m.name));
            }
            for r in m.elements.iter().flat_map(|e| &e.refs) {
                if r.slot == SLOT_CURSOR {
                    continue;
                }
                let ok = self
                    .sheets
                    .get(&r.sheet)
                    .is_some_and(|s| (r.sprite as usize) < s.len());
                if !ok {
                    return Err(format!(
                        "Layout menu {} names a missing sprite {}#{}.",
                        m.name, r.sheet, r.sprite
                    ));
                }
            }
        }
        Ok(())
    }

    /// Paint one sprite with its anchor at design point (ax, ay).
    pub fn paint_sprite(
        &self,
        canvas: &mut Canvas,
        t: Transform,
        sheet: &str,
        sprite: usize,
        anchor: (i32, i32),
    ) {
        self.paint_tinted(canvas, t, sheet, sprite, anchor, [1.; 4]);
    }
    /// Paint one sprite with its vertex colours multiplied by `tint` (RGBA).
    pub fn paint_tinted(
        &self,
        canvas: &mut Canvas,
        t: Transform,
        sheet: &str,
        sprite: usize,
        anchor: (i32, i32),
        tint: [f32; 4],
    ) {
        let Some(quads) = self.sheets.get(sheet).and_then(|s| s.get(sprite)) else {
            return;
        };
        self.paint_quads(canvas, t, quads, anchor, tint);
    }
    /// re894: a quad's source texels as (width, height, straight RGBA),
    /// for an upright quad whose source rect lies inside its image.
    pub fn quad_texels(&self, q: &Quad) -> Option<(usize, usize, Vec<u8>)> {
        let img = self.images.get(q.image)?;
        let (w, h, u, v) = q.src;
        let upright = q.verts[0].0 < q.verts[1].0 && q.verts[0].1 < q.verts[2].1;
        if w <= 0 || h <= 0 || u < 0 || v < 0 || !upright {
            return None;
        }
        let (w, h, u, v) = (w as usize, h as usize, u as usize, v as usize);
        let iw = img.width as usize;
        if u + w > iw || v + h > img.height as usize {
            return None;
        }
        let mut out = Vec::with_capacity(w * h * 4);
        for y in v..v + h {
            out.extend_from_slice(&img.rgba[(y * iw + u) * 4..(y * iw + u + w) * 4]);
        }
        Some((w, h, out))
    }
    /// Paint caller-adjusted quads (e.g. a resized window or a gauge fill)
    /// that name this art's images.
    pub fn paint_quads(
        &self,
        canvas: &mut Canvas,
        t: Transform,
        quads: &[Quad],
        anchor: (i32, i32),
        tint: [f32; 4],
    ) {
        for q in quads {
            if let Some(img) = self.images.get(q.image) {
                paint_quad(canvas, img, q, t, anchor, tint);
            }
        }
    }

    /// The pixels (x0, y0, x1, y1) that [`Self::paint_quads`] can touch on
    /// `canvas`, or `None` when it touches none.
    pub(crate) fn quads_extent(
        &self,
        canvas: &Canvas,
        t: Transform,
        quads: &[Quad],
        anchor: (i32, i32),
    ) -> Option<Area> {
        let mut out: Option<Area> = None;
        for q in quads {
            if self.images.get(q.image).is_none() {
                continue;
            }
            let Some(r) = quad_pixels(canvas, q, t, anchor) else {
                continue;
            };
            out = union_area(out, Some(r));
        }
        out.filter(|r| r.0 < r.2 && r.1 < r.3)
    }

    /// Paint `menu` in element order. `look(i)` picks each element's state;
    /// a focused element without a slot-4 sprite falls back to slot 0.
    /// Returns each painted element's window-space hit rect.
    pub fn paint_menu(
        &self,
        canvas: &mut Canvas,
        menu: &Menu,
        t: Transform,
        look: impl Fn(usize) -> Look,
    ) -> Vec<(usize, [f32; 4])> {
        let mut hits = Vec::new();
        for (i, e) in menu.elements.iter().enumerate() {
            let l = look(i);
            if l.hidden {
                continue;
            }
            let pick = |slot: u16| e.refs.iter().find(|r| r.slot == slot);
            let r = (l.focused.then(|| pick(SLOT_FOCUSED)).flatten())
                .or_else(|| l.lit.then(|| pick(SLOT_LIT)).flatten())
                .or_else(|| pick(SLOT_NORMAL));
            let anchor = menu.anchor(i);
            let anchor = (
                anchor.0 + i32::from(l.nudge.0),
                anchor.1 + i32::from(l.nudge.1),
            );
            if let Some(r) = r {
                let tint = if l.dim { [DIM, DIM, DIM, 1.] } else { [1.; 4] };
                if l.bare {
                    let quads = self
                        .sheets
                        .get(&r.sheet)
                        .and_then(|s| s.get(r.sprite as usize));
                    let kept: Vec<Quad> = quads
                        .into_iter()
                        .flatten()
                        .filter(|q| !covers_space(q, anchor, menu.space))
                        .cloned()
                        .collect();
                    self.paint_quads(canvas, t, &kept, anchor, tint);
                } else {
                    self.paint_tinted(canvas, t, &r.sheet, r.sprite as usize, anchor, tint);
                }
            }
            if i > 0 {
                let (x, y, w, h) = menu.rect(i);
                let (wx, wy) = t.point(x as f32, y as f32);
                hits.push((i, [wx, wy, w as f32 * t.sx, h as f32 * t.sy]));
            }
        }
        hits
    }

    /// Paint the menu's own hand cursor beside element `focus` (`frame`
    /// picks one of the cursor sheet's sprites).
    pub fn paint_cursor(
        &self,
        canvas: &mut Canvas,
        menu: &Menu,
        t: Transform,
        focus: usize,
        frame: usize,
    ) {
        let Some(sheet) = menu.cursor_sheet() else {
            return;
        };
        if focus == 0 || focus >= menu.elements.len() {
            return;
        }
        let n = self.sheets.get(sheet).map_or(0, |s| s.len());
        if n == 0 {
            return;
        }
        let (x, y, _, _) = menu.rect(focus);
        self.paint_sprite(canvas, t, sheet, frame % n, (x, y));
    }
}

impl LayoutArt {
    /// re732: paint a sprite whose quads are turned a quarter (TL->TR spans
    /// y, TL->BL spans x, as the owned `numctrl` up/down arrows), by the
    /// quad's own affine frame. Only the item windows' scroll marks use it;
    /// [`LayoutArt::paint_sprite`] keeps its axis-aligned path unchanged.
    pub fn paint_turned_sprite(
        &self,
        canvas: &mut Canvas,
        t: Transform,
        sheet: &str,
        sprite: usize,
        anchor: (i32, i32),
    ) {
        let Some(quads) = self.sheets.get(sheet).and_then(|s| s.get(sprite)) else {
            return;
        };
        for q in quads {
            let Some(img) = self.images.get(q.image) else {
                continue;
            };
            let p = q
                .verts
                .map(|(x, y)| t.point((anchor.0 + x as i32) as f32, (anchor.1 + y as i32) as f32));
            let e1 = (p[1].0 - p[0].0, p[1].1 - p[0].1);
            let e2 = (p[2].0 - p[0].0, p[2].1 - p[0].1);
            let det = e1.0 * e2.1 - e1.1 * e2.0;
            if det.abs() < 0.01 || q.src.0 == 0 || q.src.1 == 0 {
                continue;
            }
            let color: [f32; 4] = std::array::from_fn(|k| {
                q.colors.iter().map(|c| c[k] as f32).sum::<f32>() / 4. / 128.
            });
            let xs = p.map(|v| v.0);
            let ys = p.map(|v| v.1);
            let lo =
                |v: [f32; 4]| v.iter().cloned().fold(f32::MAX, f32::min).floor().max(0.) as u32;
            let hi = |v: [f32; 4], m: u32| {
                (v.iter().cloned().fold(f32::MIN, f32::max).ceil().max(0.) as u32).min(m)
            };
            for py in lo(ys)..hi(ys, canvas.height) {
                for px in lo(xs)..hi(xs, canvas.width) {
                    let (rx, ry) = (px as f32 + 0.5 - p[0].0, py as f32 + 0.5 - p[0].1);
                    let tx = (rx * e2.1 - ry * e2.0) / det;
                    let ty = (e1.0 * ry - e1.1 * rx) / det;
                    if !(0. ..=1.).contains(&tx) || !(0. ..=1.).contains(&ty) {
                        continue;
                    }
                    let s = sample(img, q.src, tx, ty);
                    let a = (s[3] * color[3] / 255.).clamp(0., 1.);
                    if a <= 0. {
                        continue;
                    }
                    let o = ((py * canvas.width + px) * 4) as usize;
                    let dst = &mut canvas.pixels[o..o + 4];
                    let da = dst[3] as f32 / 255.;
                    let out = a + da * (1. - a);
                    for k in 0..3 {
                        let src = (s[k] * color[k]).min(255.);
                        dst[k] = ((src * a + dst[k] as f32 * da * (1. - a)) / out)
                            .round()
                            .min(255.) as u8;
                    }
                    dst[3] = (out * 255.).round() as u8;
                }
            }
        }
    }
}

fn sample(img: &Image, src: (i16, i16, i16, i16), s: f32, t: f32) -> [f32; 4] {
    let (w, h, u, v) = (src.0 as f32, src.1 as f32, src.2 as f32, src.3 as f32);
    let (iw, ih) = (img.width as i32, img.height as i32);
    // Texel-centre coordinates inside the source rect.
    let fx = u + s * w - 0.5;
    let fy = v + t * h - 0.5;
    let inside = src.2 >= 0
        && src.3 >= 0
        && src.2 as i32 + src.0.unsigned_abs() as i32 <= iw
        && src.3 as i32 + src.1.unsigned_abs() as i32 <= ih;
    let (lo_x, hi_x) = (u.min(u + w), u.max(u + w) - 1.);
    let (lo_y, hi_y) = (v.min(v + h), v.max(v + h) - 1.);
    // Clamp to the source rect when it fits the texture (no atlas bleed);
    // otherwise wrap, which tiles the texture.
    let at = |x: i32, y: i32| -> [f32; 4] {
        let (x, y) = if inside {
            (
                (x as f32).clamp(lo_x, hi_x) as i32,
                (y as f32).clamp(lo_y, hi_y) as i32,
            )
        } else {
            (x.rem_euclid(iw), y.rem_euclid(ih))
        };
        let o = ((y * iw + x) * 4) as usize;
        let p = &img.rgba[o..o + 4];
        [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
    };
    let (x0, y0) = (fx.floor(), fy.floor());
    let (ax, ay) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let (a, b, c, d) = (
        at(x0, y0),
        at(x0 + 1, y0),
        at(x0, y0 + 1),
        at(x0 + 1, y0 + 1),
    );
    let mut out = [0f32; 4];
    for k in 0..4 {
        let top = a[k] + (b[k] - a[k]) * ax;
        let bot = c[k] + (d[k] - c[k]) * ax;
        out[k] = top + (bot - top) * ay;
    }
    out
}

/// A box of pixels (x0, y0, x1, y1), x1 and y1 excluded.
pub type Area = (u32, u32, u32, u32);

/// The smallest box holding both.
pub fn union_area(a: Option<Area>, b: Option<Area>) -> Option<Area> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
        (a, b) => a.or(b),
    }
}

/// The last few paints of a window, keyed by everything they depend on.
/// [`PaintCache::paint`] copies a kept paint back when the window's area
/// is still blank (a window painted on a fresh frame), instead of
/// sampling its sprites again; the bytes are the same either way.
/// Presentation only: it spares repainting a wide window each time
/// another window's gauge moves.
pub struct PaintCache<K> {
    entries: Vec<(K, Area, Vec<u8>)>,
}

impl<K> Default for PaintCache<K> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<K: PartialEq> PaintCache<K> {
    /// Paints kept (a log opening row by row is one each).
    const ENTRIES: usize = 12;

    /// Run `paint` on `canvas`, or copy its kept result back. `area` must
    /// hold every pixel `paint` can change, and `key` everything else its
    /// result depends on; a blank area then always ends with the same
    /// bytes. Over anything already drawn it paints.
    pub fn paint(
        &mut self,
        canvas: &mut Canvas,
        key: K,
        area: Option<Area>,
        paint: impl FnOnce(&mut Canvas),
    ) {
        let area = area.map(|(x0, y0, x1, y1)| {
            (
                x0.min(canvas.width),
                y0.min(canvas.height),
                x1.min(canvas.width),
                y1.min(canvas.height),
            )
        });
        let Some(area) = area.filter(|a| a.0 < a.2 && a.1 < a.3) else {
            paint(canvas);
            return;
        };
        if !blank(canvas, area) {
            paint(canvas);
            return;
        }
        if let Some(i) = self.entries.iter().position(|e| e.0 == key && e.1 == area) {
            let entry = self.entries.remove(i);
            copy_area(&entry.2, canvas, area);
            self.entries.push(entry);
            return;
        }
        paint(canvas);
        let (x0, y0, x1, y1) = area;
        let row = ((x1 - x0) * 4) as usize;
        let mut pixels = Vec::with_capacity(row * (y1 - y0) as usize);
        for y in y0..y1 {
            let o = ((y * canvas.width + x0) * 4) as usize;
            pixels.extend_from_slice(&canvas.pixels[o..o + row]);
        }
        if self.entries.len() >= Self::ENTRIES {
            self.entries.remove(0);
        }
        self.entries.push((key, area, pixels));
    }
}

fn blank(canvas: &Canvas, (x0, y0, x1, y1): Area) -> bool {
    (y0..y1).all(|y| {
        let o = ((y * canvas.width + x0) * 4) as usize;
        canvas.pixels[o..o + ((x1 - x0) * 4) as usize]
            .iter()
            .all(|b| *b == 0)
    })
}

fn copy_area(pixels: &[u8], canvas: &mut Canvas, (x0, y0, x1, y1): Area) {
    let row = ((x1 - x0) * 4) as usize;
    for (y, src) in (y0..y1).zip(pixels.chunks_exact(row)) {
        let o = ((y * canvas.width + x0) * 4) as usize;
        canvas.pixels[o..o + row].copy_from_slice(src);
    }
}

/// The pixel box [`paint_quad`] walks for `q`, or `None` when it paints
/// nothing.
fn quad_pixels(canvas: &Canvas, q: &Quad, t: Transform, anchor: (i32, i32)) -> Option<Area> {
    if q.src.0 == 0 || q.src.1 == 0 || canvas.width == 0 {
        return None;
    }
    let p = q
        .verts
        .map(|(x, y)| t.point((anchor.0 + x as i32) as f32, (anchor.1 + y as i32) as f32));
    let (x_l, x_r, y_t, y_b) = (p[0].0, p[1].0, p[0].1, p[2].1);
    if (x_r - x_l).abs() < 0.01 || (y_b - y_t).abs() < 0.01 {
        return None;
    }
    let x0 = x_l.min(x_r).floor().max(0.) as u32;
    let y0 = y_t.min(y_b).floor().max(0.) as u32;
    let x1 = (x_l.max(x_r).ceil().max(0.) as u32).min(canvas.width);
    let y1 = (y_t.max(y_b).ceil().max(0.) as u32).min(canvas.height);
    (x0 < x1 && y0 < y1).then_some((x0, y0, x1, y1))
}

fn paint_quad(
    canvas: &mut Canvas,
    img: &Image,
    q: &Quad,
    t: Transform,
    anchor: (i32, i32),
    tint: [f32; 4],
) {
    let (sw, sh) = (q.src.0, q.src.1);
    if sw == 0 || sh == 0 || canvas.width == 0 {
        return;
    }
    let p = q
        .verts
        .map(|(x, y)| t.point((anchor.0 + x as i32) as f32, (anchor.1 + y as i32) as f32));
    // Owned quads are axis aligned (possibly mirrored): TL->TR spans x,
    // TL->BL spans y.
    let (x_l, x_r, y_t, y_b) = (p[0].0, p[1].0, p[0].1, p[2].1);
    let (dx, dy) = (x_r - x_l, y_b - y_t);
    if dx.abs() < 0.01 || dy.abs() < 0.01 {
        return;
    }
    let uniform = q.colors.iter().all(|c| *c == q.colors[0]);
    let flat: [f32; 4] = std::array::from_fn(|k| q.colors[0][k] as f32 / 128. * tint[k]);
    // The same box the cache checks (`quad_pixels`).
    let Some((x0, y0, x1, y1)) = quad_pixels(canvas, q, t, anchor) else {
        return;
    };
    for py in y0..y1 {
        let ty = (py as f32 + 0.5 - y_t) / dy;
        if !(0. ..=1.).contains(&ty) {
            continue;
        }
        for px in x0..x1 {
            let tx = (px as f32 + 0.5 - x_l) / dx;
            if !(0. ..=1.).contains(&tx) {
                continue;
            }
            let color = if uniform {
                flat
            } else {
                let c = vertex_colour(&q.colors, tx, ty);
                std::array::from_fn(|k| c[k] * tint[k])
            };
            let s = sample(img, q.src, tx, ty);
            let a = (s[3] * color[3] / 255.).clamp(0., 1.);
            if a <= 0. {
                continue;
            }
            let o = ((py * canvas.width + px) * 4) as usize;
            let src = [s[0] * color[0], s[1] * color[1], s[2] * color[2]];
            blend_pixel(&mut canvas.pixels[o..o + 4], src, a, q.blend);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(verts: [(i16, i16); 4], src: (i16, i16, i16, i16), additive: bool) -> Quad {
        Quad {
            verts,
            src,
            colors: [[0x80; 4]; 4],
            blend: if additive { Blend::Add } else { Blend::Alpha },
            image: 0,
        }
    }
    fn art() -> LayoutArt {
        // 4x2 image: left half red, right half blue, all opaque.
        let mut rgba = Vec::new();
        for _y in 0..2 {
            for x in 0..4 {
                rgba.extend(if x < 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                });
            }
        }
        let el = |x, y, nav: [u8; 12], refs: Vec<SpriteRef>| Element {
            x,
            y,
            w: 4,
            h: 2,
            c: 0,
            d: 0,
            nav,
            refs,
        };
        let r = |slot, sprite| SpriteRef {
            slot,
            sheet: "s".into(),
            sprite,
        };
        LayoutArt {
            menus: vec![Menu {
                name: "m".into(),
                space: (16, 8),
                elements: vec![
                    el(
                        2,
                        2,
                        [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                        vec![SpriteRef {
                            slot: 6,
                            sheet: "c".into(),
                            sprite: 0,
                        }],
                    ),
                    // 1 <-> 2 vertically; 3 is decoration.
                    el(
                        0,
                        0,
                        [0, 2, 2, 1, 2, 1, 1, 2, 0, 0, 0, 0],
                        vec![r(0, 0), r(4, 1)],
                    ),
                    el(0, 4, [0, 1, 1, 1, 2, 2, 2, 1, 0, 0, 0, 0], vec![r(0, 0)]),
                    el(
                        8,
                        0,
                        [0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0, 0],
                        vec![r(0, 1)],
                    ),
                ],
            }],
            sheets: HashMap::from([
                (
                    "s".to_string(),
                    vec![
                        vec![quad([(0, 0), (4, 0), (0, 2), (4, 2)], (4, 2, 0, 0), false)],
                        // Mirrored left-right: blue ends up on the left.
                        vec![quad([(4, 0), (0, 0), (4, 2), (0, 2)], (4, 2, 0, 0), false)],
                    ],
                ),
                (
                    "c".to_string(),
                    vec![vec![quad(
                        [(-2, 0), (0, 0), (-2, 2), (0, 2)],
                        (2, 2, 0, 0),
                        true,
                    )]],
                ),
            ]),
            images: vec![Image {
                width: 4,
                height: 2,
                rgba,
            }],
        }
    }
    fn blank(w: u32, h: u32) -> Canvas {
        Canvas {
            width: w,
            height: h,
            pixels: [0, 0, 0, 255].repeat((w * h) as usize),
        }
    }
    fn px(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * c.width + x) * 4) as usize;
        c.pixels[o..o + 4].try_into().unwrap()
    }

    #[test]
    fn nav_follows_owned_links_and_skips_decoration() {
        let a = art();
        a.validate().unwrap();
        let m = a.menu("m").unwrap();
        assert_eq!(m.first_focus(), Some(1));
        assert_eq!(m.step(1, Dir::Down), 2);
        assert_eq!(m.step(2, Dir::Down), 2, "self link is an edge");
        assert_eq!(m.step(2, Dir::Up), 1);
        assert_eq!(m.step(3, Dir::Up), 1, "unfocusable start resets");
        assert_eq!(m.tab_order(), [1, 2]);
        assert_eq!(m.cursor_sheet(), Some("c"));
    }

    #[test]
    fn paints_states_mirroring_and_hit_rects() {
        let a = art();
        let m = a.menu("m").unwrap();
        // An exact 2x transform keeps the pixel assertions simple.
        let t = Transform {
            sx: 2.,
            sy: 2.,
            ox: 0.,
            oy: 0.,
        };
        let mut c = blank(32, 16);
        let hits = a.paint_menu(&mut c, m, t, |i| Look {
            focused: i == 1,
            ..Look::default()
        });
        // Element 1 at design (2,2): focused -> mirrored sprite, blue on the left.
        assert_eq!(px(&c, 5, 5), [0, 0, 255, 255]);
        assert_eq!(px(&c, 10, 5), [255, 0, 0, 255]);
        // Element 2 at design (2,6): normal, red on the left.
        assert_eq!(px(&c, 5, 13), [255, 0, 0, 255]);
        let mut d = blank(32, 16);
        a.paint_menu(&mut d, m, t, |_| Look {
            dim: true,
            ..Look::default()
        });
        assert!(px(&d, 5, 13)[0] < 128, "dimmed");
        // Hit rects are in window space.
        assert_eq!(hits[0], (1, [4., 4., 8., 4.]));
        assert_eq!(hits.len(), 3);
        // The additive hand lands left of the focused rect.
        let before = px(&c, 1, 5);
        a.paint_cursor(&mut c, m, t, 1, 7);
        assert!(px(&c, 1, 5)[0] > before[0]);
    }

    /// A kept paint gives the same bytes as painting: on a blank area
    /// from its copy, over a painted area by painting; and another key or
    /// place paints anew.
    #[test]
    fn cached_paints_give_the_same_bytes() {
        let a = art();
        let clear = |w: u32, h: u32| Canvas {
            width: w,
            height: h,
            pixels: vec![0; (w * h * 4) as usize],
        };
        // Stretched, offset by a fraction and tinted, so sampling matters.
        let t = Transform {
            sx: 2.5,
            sy: 1.75,
            ox: 1.3,
            oy: 0.6,
        };
        let quads = vec![
            quad([(0, 0), (4, 0), (0, 2), (4, 2)], (4, 2, 0, 0), false),
            quad([(1, 0), (3, 0), (1, 2), (3, 2)], (2, 2, 2, 0), true),
        ];
        let tint = [0.9, 0.8, 1., 0.7];
        let mut cache = PaintCache::default();
        let mut cached = |c: &mut Canvas, anchor: (i32, i32)| {
            let area = a.quads_extent(c, t, &quads, anchor);
            cache.paint(c, anchor, area, |c| {
                a.paint_quads(c, t, &quads, anchor, tint)
            });
        };
        for anchor in [(1, 1), (1, 1), (2, 1), (1, 1)] {
            let mut want = clear(32, 16);
            a.paint_quads(&mut want, t, &quads, anchor, tint);
            let mut got = clear(32, 16);
            cached(&mut got, anchor);
            assert!(want.pixels.iter().any(|b| *b != 0));
            assert_eq!(got.pixels, want.pixels, "{anchor:?}");
        }
        // Over something already drawn it blends, as painting does.
        let mut want = clear(32, 16);
        want.pixels[(3 * 32 + 4) * 4..][..4].copy_from_slice(&[10, 200, 30, 128]);
        let mut got = want.clone();
        a.paint_quads(&mut want, t, &quads, (1, 1), tint);
        cached(&mut got, (1, 1));
        assert_eq!(got.pixels, want.pixels);
        assert_eq!(cache.entries.len(), 2, "one entry per place");
    }

    #[test]
    fn bare_leaves_out_only_the_quads_covering_the_whole_menu() {
        let mut a = art();
        // Element 3's sprite gains a backdrop quad spanning the 16x8 menu
        // from its anchor (10,2), beside its own 4x2 quad.
        a.sheets.get_mut("s").unwrap()[1].insert(
            0,
            quad([(-10, -2), (6, -2), (-10, 6), (6, 6)], (4, 2, 0, 0), false),
        );
        let m = a.menu("m").unwrap().clone();
        let t = Transform {
            sx: 1.,
            sy: 1.,
            ox: 0.,
            oy: 0.,
        };
        let only3 = |bare| {
            let mut c = Canvas {
                width: 16,
                height: 8,
                pixels: vec![0; 16 * 8 * 4],
            };
            a.paint_menu(&mut c, &m, t, |i| Look {
                hidden: i != 3,
                bare,
                ..Look::default()
            });
            c
        };
        let full = only3(false);
        assert_eq!(px(&full, 0, 7)[3], 255, "backdrop painted");
        let bare = only3(true);
        assert_eq!(px(&bare, 0, 7), [0; 4], "backdrop left out");
        // The element's own (mirrored) quad still paints.
        assert_eq!(px(&bare, 10, 2), [0, 0, 255, 255]);
        assert_eq!(px(&bare, 13, 3), [255, 0, 0, 255]);
    }

    #[test]
    fn fit_centres_and_validate_rejects_dangling_refs() {
        // 1280x720 -> a 960x720 box at x=160; 512x448 gets non-square scale.
        let t = Transform::fit((512, 448), (1280, 720));
        assert_eq!((t.ox, t.oy), (160., 0.));
        assert!((t.sx - 960. / 512.).abs() < 1e-6 && (t.sy - 720. / 448.).abs() < 1e-6);
        let t = Transform::fit((640, 480), (640, 960));
        assert_eq!((t.sx, t.sy, t.ox, t.oy), (1., 1., 0., 240.));
        let mut a = art();
        a.menus[0].elements[1].refs[0].sprite = 9;
        assert!(a.validate().is_err());
        let mut a = art();
        a.sheets.get_mut("s").unwrap()[0][0].image = 3;
        assert!(a.validate().is_err());
    }
}
