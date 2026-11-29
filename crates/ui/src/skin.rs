//! Caller-supplied owned window textures. No copyrighted pixels are embedded.
//!
//! re821: windows are assembled as the client assembles them (clean-room spec
//! from the owned FFXiMain.dll, FUN_1022a290, and the owned theme sheet
//! `win00` of ROM/0/14; see RE_COMPLETION_PROGRAM re821):
//! - theme sprite #0: the `newtex` background over the whole window, tiled
//!   one texel per UI pixel, vertex colours 0x40404020 at the top and
//!   0x7f7f7f60 at the bottom (RGBA, 0x80 = 1.0), alpha blended;
//! - the frame: `hfr1` top and bottom lines 5 px thick between 24 px corners,
//!   `vfr1` left and right lines (only when the window is taller than 48 px)
//!   and four 24x24 `corner` pieces, all added to what is under them with
//!   the vertex alphas of [`FRAME`];
//! - then the window's own sprite. Owned HUD windows draw their own record
//!   sprite ([`WindowSkin::paint_theme`]); engine-authored windows get the
//!   `windowps` body every HUD window carries: `newtex` with vertex colours
//!   0x7f7f7f7f at the top and 0x40404040 at the bottom ([`WindowSkin::paint`]).
//!
//! DPI sizing of engine-authored windows stays engine policy (thicknesses and
//! texels scale with it).
use crate::{
    game::Rect,
    hud::Canvas,
    layout::{blend_pixel, vertex_colour, Blend},
};

/// Image indices (the cache order): background, horizontal line, corner,
/// vertical line.
const NEWTEX: usize = 0;
const HFR1: usize = 1;
const CORNER: usize = 2;
const VFR1: usize = 3;
/// Corner side and line thickness in UI pixels.
pub const THEME_CORNER: u32 = 24;
pub const THEME_LINE: u32 = 5;

/// One theme piece: image, texel origin (u, v), and vertex alphas TL, TR,
/// BL, BR (RGB is 0x7f for every frame piece).
type Piece = (usize, (u32, u32), [u8; 4]);
/// `win00` #1..#8 in the order FUN_1022a290 draws them is #2, #7, #4, #5,
/// #1, #3, #6, #8: top, bottom, left, right, then the corners TL, TR, BL, BR.
pub const FRAME: [Piece; 8] = [
    (HFR1, (0, 1), [0x40; 4]),
    (HFR1, (0, 26), [0x40; 4]),
    (VFR1, (1, 0), [0x00, 0x08, 0x00, 0x08]),
    (VFR1, (26, 0), [0x08, 0x00, 0x08, 0x00]),
    (CORNER, (1, 1), [0x00, 0x40, 0x00, 0x00]),
    (CORNER, (7, 1), [0x40, 0x00, 0x00, 0x00]),
    (CORNER, (1, 7), [0x00, 0x00, 0x00, 0x40]),
    (CORNER, (7, 7), [0x00, 0x00, 0x40, 0x00]),
];
/// Theme background (#0) and window body vertex colours, TL, TR, BL, BR.
pub const BACKGROUND: [[u8; 4]; 4] = [
    [0x40, 0x40, 0x40, 0x20],
    [0x40, 0x40, 0x40, 0x20],
    [0x7f, 0x7f, 0x7f, 0x60],
    [0x7f, 0x7f, 0x7f, 0x60],
];
pub const BODY: [[u8; 4]; 4] = [
    [0x7f, 0x7f, 0x7f, 0x7f],
    [0x7f, 0x7f, 0x7f, 0x7f],
    [0x40, 0x40, 0x40, 0x40],
    [0x40, 0x40, 0x40, 0x40],
];

#[derive(Clone, Debug)]
pub struct WindowSkin {
    images: [Vec<u8>; 4],
}
impl WindowSkin {
    pub fn new(images: [Vec<u8>; 4]) -> Result<Self, String> {
        if images
            .iter()
            .enumerate()
            .any(|(i, p)| p.len() != if i == 0 { 128 * 128 * 4 } else { 32 * 32 * 4 })
        {
            return Err("Window skin needs one 128x128 and three 32x32 RGBA images.".into());
        }
        Ok(Self { images })
    }
    fn pixel(&self, image: usize, x: u32, y: u32) -> [u8; 4] {
        let width = if image == 0 { 128 } else { 32 };
        let i = (((y % width) * width + x % width) * 4) as usize;
        self.images[image][i..i + 4].try_into().unwrap()
    }
    /// An engine-authored window: the theme background and frame, then the
    /// standard window body.
    pub fn paint(&self, canvas: &mut Canvas, r: Rect, dpi: f32) {
        let d = scale(dpi);
        self.paint_theme(canvas, r, d);
        self.layer(canvas, r, NEWTEX, (0, 0), d, BODY, Blend::Alpha);
    }
    /// re821 (engine policy in the client's materials): a row or panel
    /// inside an engine-authored window. The client's own lists put their
    /// rows straight on the window with the hand cursor; the engine's rows are
    /// also mouse targets, so each gets a recessed slot like the main menu's
    /// button slots (`comwin` #11: black at alpha 0x70, here half that) with
    /// the theme's lines added along its top and bottom at half the frame's
    /// alpha.
    pub fn paint_inset(&self, canvas: &mut Canvas, r: Rect, dpi: f32) {
        if r.w == 0 || r.h == 0 {
            return;
        }
        let d = scale(dpi);
        self.layer(
            canvas,
            r,
            NEWTEX,
            (0, 0),
            d,
            [[0, 0, 0, 0x38]; 4],
            Blend::Alpha,
        );
        let e = ((2. * d).round() as u32).clamp(1, r.h);
        let line = [[0x7f, 0x7f, 0x7f, 0x20]; 4];
        for (y, v) in [(r.y, 1), (r.y + r.h - e, 26)] {
            let strip = Rect { y, h: e, ..r };
            self.layer(canvas, strip, HFR1, (0, v), d, line, Blend::Add);
        }
    }
    /// The theme background and frame the client draws under every window
    /// (FUN_1022a290); `scale` is UI pixels per texel (1 for owned HUD
    /// windows, which draw 1:1).
    pub fn paint_theme(&self, canvas: &mut Canvas, r: Rect, scale_: f32) {
        if r.w == 0 || r.h == 0 {
            return;
        }
        let d = scale(scale_);
        self.layer(canvas, r, NEWTEX, (0, 0), d, BACKGROUND, Blend::Alpha);
        let c = ((THEME_CORNER as f32 * d).round() as u32).max(1);
        let e = ((THEME_LINE as f32 * d).round() as u32).max(1);
        let (x, y, w, h) = (r.x, r.y, r.w, r.h);
        let at = |dx: u32, dy: u32, rw: u32, rh: u32| Rect {
            x: x + dx,
            y: y + dy,
            w: rw,
            h: rh,
        };
        let mut rects = vec![
            at(c.min(w), 0, w.saturating_sub(2 * c), e.min(h)),
            at(
                c.min(w),
                h.saturating_sub(e),
                w.saturating_sub(2 * c),
                e.min(h),
            ),
        ];
        if h > 2 * c {
            rects.push(at(0, c, e.min(w), h - 2 * c));
            rects.push(at(w.saturating_sub(e), c, e.min(w), h - 2 * c));
        } else {
            rects.push(Rect { w: 0, ..r });
            rects.push(Rect { w: 0, ..r });
        }
        let (cw, ch) = (c.min(w), c.min(h));
        rects.push(at(0, 0, cw, ch));
        rects.push(at(w - cw, 0, cw, ch));
        rects.push(at(0, h - ch, cw, ch));
        rects.push(at(w - cw, h - ch, cw, ch));
        for (piece, rect) in FRAME.iter().zip(rects) {
            let (image, uv, alpha) = *piece;
            let colors = alpha.map(|a| [0x7f, 0x7f, 0x7f, a]);
            self.layer(canvas, rect, image, uv, d, colors, Blend::Add);
        }
    }
    /// One theme piece over `r`: `image` tiled from texel `uv` at `d` UI
    /// pixels per texel, modulated by the interpolated vertex colours.
    #[allow(clippy::too_many_arguments)]
    fn layer(
        &self,
        canvas: &mut Canvas,
        r: Rect,
        image: usize,
        uv: (u32, u32),
        d: f32,
        colors: [[u8; 4]; 4],
        blend: Blend,
    ) {
        if r.w == 0 || r.h == 0 {
            return;
        }
        for y in 0..r.h.min(canvas.height.saturating_sub(r.y)) {
            let ty = (y as f32 + 0.5) / r.h as f32;
            let v = uv.1 + (y as f32 / d) as u32;
            for x in 0..r.w.min(canvas.width.saturating_sub(r.x)) {
                let tx = (x as f32 + 0.5) / r.w as f32;
                let texel = self.pixel(image, uv.0 + (x as f32 / d) as u32, v);
                let c = vertex_colour(&colors, tx, ty);
                let a = texel[3] as f32 / 255. * c[3];
                if a <= 0. {
                    continue;
                }
                let src = std::array::from_fn(|k| texel[k] as f32 * c[k]);
                let i = (((r.y + y) * canvas.width + r.x + x) * 4) as usize;
                blend_pixel(&mut canvas.pixels[i..i + 4], src, a, blend);
            }
        }
    }
}
fn scale(dpi: f32) -> f32 {
    if dpi.is_finite() {
        dpi.clamp(0.25, 4.)
    } else {
        1.
    }
}
/// Straight-alpha source-over, including transparent destinations.
pub(crate) fn over_pixel(under: [u8; 4], over: [u8; 4]) -> [u8; 4] {
    let a = u32::from(over[3]);
    let b = u32::from(under[3]) * (255 - a);
    let alpha = a * 255 + b;
    if alpha == 0 {
        return [0; 4];
    }
    let mut out = [0; 4];
    for i in 0..3 {
        out[i] =
            ((u32::from(over[i]) * a * 255 + u32::from(under[i]) * b + alpha / 2) / alpha) as u8;
    }
    out[3] = ((alpha + 127) / 255) as u8;
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Background 60,60,60 opaque; every frame image a uniform white line.
    fn skin() -> WindowSkin {
        let images = std::array::from_fn(|i| {
            let n = if i == 0 { 128 * 128 } else { 32 * 32 };
            if i == 0 {
                [60, 60, 60, 255]
            } else {
                [200, 200, 200, 255]
            }
            .repeat(n)
        });
        WindowSkin::new(images).unwrap()
    }
    fn canvas() -> Canvas {
        Canvas {
            width: 120,
            height: 100,
            pixels: vec![0; 120 * 100 * 4],
        }
    }
    fn px(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * c.width + x) * 4) as usize;
        c.pixels[i..i + 4].try_into().unwrap()
    }
    #[test]
    fn theme_background_fades_in_toward_the_bottom_and_frame_lines_add() {
        let s = skin();
        let mut c = canvas();
        let r = Rect {
            x: 10,
            y: 0,
            w: 100,
            h: 100,
        };
        s.paint_theme(&mut c, r, 1.);
        // Background alpha goes from 0x20 (a quarter) near the top to 0x60
        // (three quarters) near the bottom.
        let top = px(&c, 60, 10)[3];
        let low = px(&c, 60, 80)[3];
        assert!(top < 110 && low > 150 && low > top, "{top} {low}");
        // The bottom line (x between the corners) is added: brighter than
        // the background just above it.
        assert!(px(&c, 60, 97)[0] > px(&c, 60, 90)[0]);
        // The left line is almost invisible (vertex alpha 0..8).
        assert!(px(&c, 11, 50)[0] <= px(&c, 60, 50)[0] + 10);
        // Outside the window nothing is painted.
        assert_eq!(px(&c, 5, 50), [0; 4]);
    }
    #[test]
    fn authored_windows_get_the_opaque_top_body_and_tiny_windows_clip() {
        let s = skin();
        let mut c = canvas();
        s.paint(
            &mut c,
            Rect {
                x: 0,
                y: 0,
                w: 120,
                h: 100,
            },
            1.,
        );
        assert!(px(&c, 60, 2)[3] >= 250, "body opaque at the top");
        assert!(px(&c, 60, 95)[3] > 200);
        for (w, h, d) in [(1, 1, 1.), (2, 3, 4.), (70, 50, f32::NAN)] {
            s.paint(
                &mut c,
                Rect {
                    x: 119,
                    y: 99,
                    w,
                    h,
                },
                d,
            );
            s.paint_theme(&mut c, Rect { x: 0, y: 0, w, h }, d);
        }
        assert_eq!(
            over_pixel([40, 80, 120, 0], [20, 60, 100, 128]),
            [20, 60, 100, 128]
        );
        assert!(WindowSkin::new(std::array::from_fn(|_| vec![])).is_err());
    }
}
