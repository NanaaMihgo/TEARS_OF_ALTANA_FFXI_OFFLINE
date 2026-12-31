//! re820: procedural drawing for the Modern interface. Everything here is
//! engine-authored: translucent panels with thin gold trim, gradient bars,
//! anti-aliased circles and rings, chevrons and text with a soft shadow.
//! No textures, icons or fonts of any other game are used.
use crate::font::Face;
use crate::hud::Canvas;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub type Rgba = [u8; 4];

/// Gold trim (outer line of every panel).
pub const GOLD: Rgba = [196, 160, 92, 235];
/// The trim's dark inner line.
pub const GOLD_DARK: Rgba = [70, 52, 26, 220];
/// Panel body: warm near-black, translucent.
pub const PANEL: Rgba = [14, 12, 10, 196];
pub const TEXT: [u8; 3] = [236, 230, 214];
/// ENGINE: the ink of an HP number: `usual` above three quarters, then the
/// client's yellow, orange and red ([`crate::game::hp_colour_index`]) in
/// tones that stand out on the Modern layout.
pub fn hp_ink(hp: u32, max: u32, usual: [u8; 3]) -> [u8; 3] {
    let percent = u64::from(hp.min(max)) * 100 / u64::from(max.max(1));
    match crate::game::hp_colour_index(percent as i32) {
        0 => usual,
        1 => [250, 230, 90],
        2 => [255, 156, 48],
        _ => [255, 74, 62],
    }
}
pub const TEXT_DIM: [u8; 3] = [140, 132, 118];
pub const TEXT_GOLD: [u8; 3] = [232, 200, 126];
/// Equipment names (the original's green item text has an equivalent here).
pub const TEXT_GEAR: [u8; 3] = [150, 222, 140];
pub const HP: [u8; 3] = [220, 92, 92];
pub const MP: [u8; 3] = [214, 206, 96];
pub const TP: [u8; 3] = [104, 200, 116];

/// The box (x0, y0, x1, y1 inclusive) of the pixels drawn since it was last
/// taken: [`put`] and [`crate::placement::composite_alpha`] widen it, so a
/// reused layer is cleared only where it was drawn on.
pub type Ink = [i32; 4];
/// Nothing drawn.
pub const NO_INK: Ink = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
thread_local! {
    static INK: std::cell::Cell<Ink> = const { std::cell::Cell::new(NO_INK) };
}
/// Widen this thread's [`Ink`] to the pixels `x0..=x1` x `y0..=y1`.
#[inline]
pub fn mark_ink(x0: i32, y0: i32, x1: i32, y1: i32) {
    INK.with(|c| {
        let b = c.get();
        if x0 < b[0] || y0 < b[1] || x1 > b[2] || y1 > b[3] {
            c.set([b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)]);
        }
    });
}
/// This thread's [`Ink`], replaced by `with`.
pub fn swap_ink(with: Ink) -> Ink {
    INK.with(|c| c.replace(with))
}
/// Clear `ink`'s pixels of `c` (to transparent).
pub fn clear_ink(c: &mut Canvas, ink: Ink) {
    let (x0, y0) = (ink[0].max(0), ink[1].max(0));
    let (x1, y1) = (
        ink[2].min(c.width as i32 - 1),
        ink[3].min(c.height as i32 - 1),
    );
    if x0 > x1 || y0 > y1 {
        return;
    }
    for y in y0..=y1 {
        let at = (y as usize * c.width as usize + x0 as usize) * 4;
        c.pixels[at..at + (x1 - x0 + 1) as usize * 4].fill(0);
    }
}

/// Source-over compositing of a straight-alpha colour onto a straight-alpha
/// canvas pixel, with `coverage` scaling the source alpha.
#[inline]
pub fn put(c: &mut Canvas, x: i32, y: i32, color: Rgba, coverage: f32) {
    if x < 0 || y < 0 || x >= c.width as i32 || y >= c.height as i32 {
        return;
    }
    let a = f32::from(color[3]) / 255. * coverage.clamp(0., 1.);
    if a <= 0. {
        return;
    }
    mark_ink(x, y, x, y);
    let i = (y as usize * c.width as usize + x as usize) * 4;
    let d = &mut c.pixels[i..i + 4];
    // The blend below gives exactly these where nothing lies beneath or
    // the source is opaque.
    if d[3] == 0 {
        d.copy_from_slice(&[color[0], color[1], color[2], (a * 255.).round() as u8]);
        return;
    }
    if a >= 1. {
        d.copy_from_slice(&[color[0], color[1], color[2], 255]);
        return;
    }
    let da = f32::from(d[3]) / 255.;
    let oa = a + da * (1. - a);
    for k in 0..3 {
        d[k] = ((f32::from(color[k]) * a + f32::from(d[k]) * da * (1. - a)) / oa).round() as u8;
    }
    d[3] = (oa * 255.).round() as u8;
}

pub fn with_alpha(rgb: [u8; 3], a: u8) -> Rgba {
    [rgb[0], rgb[1], rgb[2], a]
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| (f32::from(a[i]) * (1. - t) + f32::from(b[i]) * t).round() as u8)
}

/// A rectangle in physical pixels (float, so layouts scale smoothly).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn inset(self, by: f32) -> Self {
        Self::new(self.x + by, self.y + by, self.w - 2. * by, self.h - 2. * by)
    }
    pub fn contains(self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.x + self.w && p.1 < self.y + self.h
    }
    pub fn rect(self) -> crate::game::Rect {
        let x = self.x.max(0.) as u32;
        let y = self.y.max(0.) as u32;
        crate::game::Rect {
            x,
            y,
            w: (self.x + self.w).max(0.) as u32 - x,
            h: (self.y + self.h).max(0.) as u32 - y,
        }
    }
}

/// Coverage of a rounded rectangle at a pixel centre (1 px anti-aliasing).
fn rounded_coverage(r: R, radius: f32, px: f32, py: f32) -> f32 {
    let cx = r.x + r.w / 2.;
    let cy = r.y + r.h / 2.;
    let hx = r.w / 2. - radius;
    let hy = r.h / 2. - radius;
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    let outside = (qx.max(0.).powi(2) + qy.max(0.).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.);
    let d = outside + inside - radius;
    (0.5 - d).clamp(0., 1.)
}

/// Fill a rounded rectangle with a vertical gradient from `top` to `bottom`.
pub fn fill_round(c: &mut Canvas, r: R, radius: f32, top: Rgba, bottom: Rgba) {
    let radius = radius.min(r.w / 2.).min(r.h / 2.).max(0.);
    let (x0, y0) = (r.x.floor() as i32, r.y.floor() as i32);
    let (x1, y1) = ((r.x + r.w).ceil() as i32, (r.y + r.h).ceil() as i32);
    for y in y0.max(0)..y1.min(c.height as i32) {
        let t = ((y as f32 + 0.5 - r.y) / r.h.max(1.)).clamp(0., 1.);
        let color = mix(top, bottom, t);
        for x in x0.max(0)..x1.min(c.width as i32) {
            let cov = rounded_coverage(r, radius, x as f32 + 0.5, y as f32 + 0.5);
            if cov > 0. {
                put(c, x, y, color, cov);
            }
        }
    }
}

/// A `width`-pixel outline of a rounded rectangle.
pub fn stroke_round(c: &mut Canvas, r: R, radius: f32, width: f32, color: Rgba) {
    let radius = radius.min(r.w / 2.).min(r.h / 2.).max(0.);
    let inner = r.inset(width);
    let ir = (radius - width).max(0.);
    let (x0, y0) = (r.x.floor() as i32, r.y.floor() as i32);
    let (x1, y1) = ((r.x + r.w).ceil() as i32, (r.y + r.h).ceil() as i32);
    // Pixels a whole pixel inside the inner edge's straight run are covered
    // by both shapes: nothing is drawn there.
    let hollow = |y: i32| {
        let py = y as f32 + 0.5;
        if inner.w > 0.
            && inner.h > 0.
            && py >= inner.y + ir + 1.
            && py <= inner.y + inner.h - ir - 1.
        {
            (
                (inner.x + 1. - 0.5).ceil() as i32,
                (inner.x + inner.w - 1. - 0.5).floor() as i32,
            )
        } else {
            (i32::MAX, i32::MIN)
        }
    };
    for y in y0.max(0)..y1.min(c.height as i32) {
        let (h0, h1) = hollow(y);
        for x in x0.max(0)..x1.min(c.width as i32) {
            if x >= h0 && x <= h1 {
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cov = rounded_coverage(r, radius, px, py)
                - if inner.w > 0. && inner.h > 0. {
                    rounded_coverage(inner, ir, px, py)
                } else {
                    0.
                };
            if cov > 0. {
                put(c, x, y, color, cov);
            }
        }
    }
}

/// The Modern window: translucent body, gold outer line and a dark inner
/// line, with a faint top highlight.
pub fn panel(c: &mut Canvas, r: R, s: f32) {
    let radius = 5. * s;
    fill_round(
        c,
        r,
        radius,
        [24, 21, 17, PANEL[3]],
        [8, 7, 6, PANEL[3].saturating_add(20)],
    );
    stroke_round(c, r, radius, (1.2 * s).max(1.), GOLD);
    stroke_round(
        c,
        r.inset((1.2 * s).max(1.)),
        (radius - s).max(0.),
        (1. * s).max(1.),
        GOLD_DARK,
    );
}

/// A thin gold rule with fading ends.
pub fn rule(c: &mut Canvas, x: f32, y: f32, w: f32, s: f32) {
    let h = (1. * s).max(1.);
    for px in x as i32..(x + w) as i32 {
        let t = (px as f32 - x) / w.max(1.);
        let fade = (t * 6.).min((1. - t) * 6.).clamp(0., 1.);
        for py in y as i32..(y + h).ceil() as i32 {
            put(c, px, py, GOLD, fade * 0.8);
        }
    }
}

/// The highlighted selection row: a gold gradient bar with a bright edge.
pub fn selection(c: &mut Canvas, r: R, s: f32) {
    fill_round(c, r, 3. * s, [150, 112, 46, 230], [86, 62, 24, 230]);
    stroke_round(c, r, 3. * s, (1. * s).max(1.), [238, 206, 128, 250]);
}

/// Two gold chevrons pointing right (the cursor beside a selected row).
pub fn pointer(c: &mut Canvas, x: f32, cy: f32, s: f32) {
    for (i, a) in [(0., 0.55), (7. * s, 1.)] {
        chevron(c, x + i, cy, 6. * s, [255, 214, 120, 255], a);
    }
}

/// A filled right-pointing triangle-ish chevron of half-height `h`.
pub fn chevron(c: &mut Canvas, x: f32, cy: f32, h: f32, color: Rgba, alpha: f32) {
    triangle(
        c,
        [(x, cy - h), (x + h * 1.1, cy), (x, cy + h)],
        color,
        alpha,
    );
}

/// An anti-aliased filled triangle (4x4 supersampled).
/// A view cone: a wedge from `at` toward `bearing` (radians clockwise from
/// up), `half` radians either side and `length` long, `color` fading out
/// toward its far edge. Drawn per pixel so its soft sides have no seams.
pub fn cone(c: &mut Canvas, at: (f32, f32), bearing: f32, half: f32, length: f32, color: Rgba) {
    if !(at.0.is_finite() && at.1.is_finite() && bearing.is_finite()) || length <= 0. {
        return;
    }
    let (lo_x, hi_x) = (
        (at.0 - length).floor() as i32,
        (at.0 + length).ceil() as i32,
    );
    let (lo_y, hi_y) = (
        (at.1 - length).floor() as i32,
        (at.1 + length).ceil() as i32,
    );
    let (sin, cos) = bearing.sin_cos();
    for y in lo_y.max(0)..hi_y.min(c.height as i32) {
        for x in lo_x.max(0)..hi_x.min(c.width as i32) {
            let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
            // Along the cone's axis and across it.
            let (along, across) = (dx * sin - dy * cos, dx * cos + dy * sin);
            let d = (dx * dx + dy * dy).sqrt();
            if along <= 0. || d >= length {
                continue;
            }
            let off = across.abs().atan2(along);
            let side = ((half - off) * d.max(1.) + 0.5).clamp(0., 1.);
            let fade = 1. - d / length;
            let a = side * fade * fade.sqrt();
            if a > 0. {
                put(c, x, y, color, a);
            }
        }
    }
}
/// A line one pixel wide, its ends in pixels.
pub fn hairline(c: &mut Canvas, [a, b]: [(f32, f32); 2], color: Rgba) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let steep = dy.abs() > dx.abs();
    // Along the longer axis, each pixel's cover shared by the two it lies
    // between on the other.
    let (from, to, side, slope) = if steep {
        let (a, b) = if dy < 0. { (b, a) } else { (a, b) };
        (a.1, b.1, a.0, dx / dy)
    } else {
        let (a, b) = if dx < 0. { (b, a) } else { (a, b) };
        (a.0, b.0, a.1, if dx == 0. { 0. } else { dy / dx })
    };
    if !(from.is_finite() && to.is_finite() && side.is_finite() && slope.is_finite()) {
        return;
    }
    let limit = c.width.max(c.height) as f32;
    for i in from.max(0.).round() as i32..to.min(limit).round() as i32 {
        let at = side + (i as f32 + 0.5 - from) * slope - 0.5;
        let near = at.floor();
        for (j, cover) in [(near, 1. - (at - near)), (near + 1., at - near)] {
            let (x, y) = if steep { (j as i32, i) } else { (i, j as i32) };
            put(c, x, y, color, cover);
        }
    }
}
pub fn triangle(c: &mut Canvas, p: [(f32, f32); 3], color: Rgba, alpha: f32) {
    let minx = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
    let maxx = p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
    let miny = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
    let maxy = p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
    let edge = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| {
        (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
    };
    let area = edge(p[0], p[1], p[2].0, p[2].1);
    if area.abs() < 1e-3 {
        return;
    }
    for y in miny.max(0)..=maxy.min(c.height as i32 - 1) {
        for x in minx.max(0)..=maxx.min(c.width as i32 - 1) {
            let mut hits = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let (fx, fy) = (
                        x as f32 + (sx as f32 + 0.5) / 4.,
                        y as f32 + (sy as f32 + 0.5) / 4.,
                    );
                    let w0 = edge(p[1], p[2], fx, fy) * area.signum();
                    let w1 = edge(p[2], p[0], fx, fy) * area.signum();
                    let w2 = edge(p[0], p[1], fx, fy) * area.signum();
                    if w0 >= 0. && w1 >= 0. && w2 >= 0. {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                put(c, x, y, color, alpha * hits as f32 / 16.);
            }
        }
    }
}

/// A filled disc with a radial shade (centre colour to edge colour).
/// The columns of row `y` (of `lo..hi`) whose pixel centres may lie within
/// `reach` of (`cx`, `cy`), with a pixel to spare.
fn row_span(cx: f32, cy: f32, reach: f32, y: i32, (lo, hi): (i32, i32)) -> std::ops::Range<i32> {
    let dy = y as f32 + 0.5 - cy;
    if !(reach.is_finite() && dy.is_finite()) {
        // (NaN or endless geometry tests every column, as before.)
        return lo..hi;
    }
    if dy.abs() >= reach + 1. {
        return 0..0;
    }
    let half = (reach * reach - dy * dy).max(0.).sqrt() + 1.;
    let a = (cx - half - 0.5).floor() as i32;
    let b = (cx + half - 0.5).ceil() as i32 + 1;
    a.max(lo)..b.min(hi)
}

pub fn disc(c: &mut Canvas, cx: f32, cy: f32, r: f32, centre: Rgba, edge: Rgba) {
    let (x0, x1) = ((cx - r - 1.).floor() as i32, (cx + r + 1.).ceil() as i32);
    let (y0, y1) = ((cy - r - 1.).floor() as i32, (cy + r + 1.).ceil() as i32);
    for y in y0.max(0)..y1.min(c.height as i32) {
        for x in row_span(cx, cy, r + 0.5, y, (x0.max(0), x1.min(c.width as i32))) {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (r - d + 0.5).clamp(0., 1.);
            if cov > 0. {
                put(c, x, y, mix(centre, edge, d / r.max(1.)), cov);
            }
        }
    }
}

/// A ring of `width` px at radius `r` (the stroke centred inside `r`).
pub fn ring(c: &mut Canvas, cx: f32, cy: f32, r: f32, width: f32, color: Rgba) {
    let (x0, x1) = ((cx - r - 1.).floor() as i32, (cx + r + 1.).ceil() as i32);
    let (y0, y1) = ((cy - r - 1.).floor() as i32, (cy + r + 1.).ceil() as i32);
    // Pixels a whole pixel inside the stroke's inner edge are covered by
    // both discs: nothing is drawn there.
    let hole = r - width - 1.;
    for y in y0.max(0)..y1.min(c.height as i32) {
        let dy = y as f32 + 0.5 - cy;
        let (h0, h1) = if hole > 1. && dy.abs() < hole - 1. {
            let half = (hole * hole - dy * dy).sqrt() - 1.;
            (
                (cx - half - 0.5).ceil() as i32,
                (cx + half - 0.5).floor() as i32,
            )
        } else {
            (i32::MAX, i32::MIN)
        };
        let row = row_span(cx, cy, r + 0.5, y, (x0.max(0), x1.min(c.width as i32)));
        let (left, right) = if h0 <= h1 {
            (row.start..h0.min(row.end), (h1 + 1).max(row.start)..row.end)
        } else {
            (row, 0..0)
        };
        for x in left.chain(right) {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let cov = (r - d + 0.5).clamp(0., 1.) - (r - width - d + 0.5).clamp(0., 1.);
            if cov > 0. {
                put(c, x, y, color, cov);
            }
        }
    }
}

/// The hotbar's padlock in a square of `side`: closed and gold when
/// `locked`, else open (its shackle to one side) and grey.
pub fn padlock(c: &mut Canvas, x: f32, y: f32, side: f32, locked: bool) {
    let color: Rgba = if locked {
        [236, 196, 110, 255]
    } else {
        [176, 180, 192, 235]
    };
    let u = side / 12.;
    // The shackle, then the body over its lower half.
    let shift = if locked { 0. } else { 3.5 * u };
    ring(c, x + 6. * u + shift, y + 4. * u, 3.4 * u, 1.6 * u, color);
    fill_round(
        c,
        R::new(x + 1.5 * u, y + 5. * u, 9. * u, 7. * u),
        1.2 * u,
        color,
        color,
    );
    fill_round(
        c,
        R::new(x + 5.2 * u, y + 7.2 * u, 1.6 * u, 2.8 * u),
        0.6 * u,
        [30, 28, 34, 255],
        [30, 28, 34, 255],
    );
}

/// A clockwise pie sector darkening a disc from 12 o'clock, `fraction` of
/// the full turn (recast shading).
pub fn pie(c: &mut Canvas, cx: f32, cy: f32, r: f32, fraction: f32, color: Rgba) {
    let fraction = fraction.clamp(0., 1.);
    if fraction <= 0. {
        return;
    }
    let (x0, x1) = ((cx - r - 1.).floor() as i32, (cx + r + 1.).ceil() as i32);
    let (y0, y1) = ((cy - r - 1.).floor() as i32, (cy + r + 1.).ceil() as i32);
    for y in y0.max(0)..y1.min(c.height as i32) {
        for x in row_span(cx, cy, r + 0.5, y, (x0.max(0), x1.min(c.width as i32))) {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = (dx * dx + dy * dy).sqrt();
            let cov = (r - d + 0.5).clamp(0., 1.);
            if cov <= 0. {
                continue;
            }
            let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.);
            if turn <= fraction {
                put(c, x, y, color, cov);
            }
        }
    }
}

/// A horizontal gauge: dark rounded track, gradient fill to `value/max`,
/// a bright top line on the fill.
pub fn gauge(c: &mut Canvas, r: R, value: u32, max: u32, rgb: [u8; 3], s: f32) {
    let radius = r.h / 2.;
    fill_round(c, r, radius, [18, 16, 14, 220], [36, 32, 28, 220]);
    let fraction = if max == 0 {
        0.
    } else {
        (value.min(max) as f32 / max as f32).clamp(0., 1.)
    };
    if fraction > 0. {
        let fill = R::new(r.x, r.y, (r.w * fraction).max(r.h.min(r.w)), r.h);
        let bright: Rgba = std::array::from_fn(|i| {
            if i == 3 {
                250
            } else {
                rgb[i].saturating_add(40)
            }
        });
        let dark: Rgba = std::array::from_fn(|i| {
            if i == 3 {
                250
            } else {
                (f32::from(rgb[i]) * 0.55) as u8
            }
        });
        fill_round(c, fill, radius, bright, dark);
    }
    stroke_round(c, r, radius, (0.8 * s).max(1.), [0, 0, 0, 160]);
}

/// re924: the reach of the dark outline under the Classic (game) Name
/// face's labels: one pixel at label sizes (the name plates' 1.5 merged a
/// small label's letters into one dark slab), up to two for large text.
pub fn ring_radius(size: f32) -> f32 {
    if size.is_finite() {
        (size / 16.).clamp(1., 2.)
    } else {
        1.
    }
}

/// Text painter over one canvas with a regular and an italic face.
pub struct Fonts {
    pub regular: Face,
    pub italic: Face,
    /// The drawn text's pixels, shared by the painters made from these
    /// faces ([`TextCache`]).
    pub cache: Arc<Mutex<TextCache>>,
}

/// One pixel a text draw blends: [`put`]'s arguments.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Op {
    x: i32,
    y: i32,
    color: Rgba,
    coverage: f32,
}

/// What a text draw is keyed on: the text, its pen, baseline and size (as
/// bits: the same call), its colour, the face's style and italic.
type TextKey = (String, [u32; 3], [u8; 3], u8, bool);

struct Drawn {
    ops: Vec<Op>,
    advance: f32,
    /// The repaint that last drew it.
    used: u64,
}

/// The Modern interface's drawn text: the pixels a text draw blends (its
/// outline or shadow and its glyphs, in order), kept per exact call and
/// replayed through [`put`], so a repaint that draws the same text at the
/// same place blends exactly the same pixels without sampling the glyphs
/// or building the outline again. Cleared when the font or the text mode
/// changes; text not drawn for [`TextCache::KEEP`] repaints is dropped.
#[derive(Default)]
pub struct TextCache {
    drawn: HashMap<TextKey, Drawn>,
    /// Measured advance widths: text, size bits, style, italic.
    widths: HashMap<(String, u32, u8, bool), f32>,
    /// The ops held in all.
    ops: usize,
    repaint: u64,
    /// The font generation and text mode the entries were drawn in.
    drawn_in: Option<(u64, crate::font::TextMode)>,
    pub hits: u64,
    pub misses: u64,
}

impl TextCache {
    /// Repaints a text stays cached without being drawn.
    const KEEP: u64 = 30;
    /// The most ops held (16 bytes each) before only this repaint's stay.
    const MOST_OPS: usize = 4 << 20;
    /// The most widths held before they are measured again.
    const MOST_WIDTHS: usize = 8192;
    /// After a repaint: drop what has not been drawn lately.
    pub fn end_repaint(&mut self) {
        let now = self.repaint;
        self.repaint += 1;
        if self.drawn.len() < 64 && self.ops < Self::MOST_OPS {
            return;
        }
        let keep = if self.ops >= Self::MOST_OPS {
            0
        } else {
            Self::KEEP
        };
        self.drawn.retain(|_, d| now - d.used <= keep);
        self.ops = self.drawn.values().map(|d| d.ops.len()).sum();
    }
    pub fn len(&self) -> usize {
        self.drawn.len()
    }
    pub fn is_empty(&self) -> bool {
        self.drawn.is_empty()
    }
    fn current(&mut self) {
        let now = (crate::font::generation(), crate::font::text_mode());
        if self.drawn_in != Some(now) {
            self.drawn.clear();
            self.widths.clear();
            self.ops = 0;
            self.drawn_in = Some(now);
        }
    }
}

fn shown(c: char) -> char {
    // The owned glyph set's ellipsis code (`ui::field::ELLIPSIS`).
    if c == crate::field::ELLIPSIS {
        '…'
    } else {
        c
    }
}

impl Fonts {
    pub fn new(regular: Face, italic: Face) -> Self {
        Self {
            regular,
            italic,
            cache: Default::default(),
        }
    }
    /// The same cache with other faces (a styled regular face).
    pub fn with(&self, regular: Face, italic: Face) -> Self {
        Self {
            regular,
            italic,
            cache: self.cache.clone(),
        }
    }
    pub fn face(&self, italic: bool) -> &Face {
        if italic {
            &self.italic
        } else {
            &self.regular
        }
    }
    /// The text's advance width in px.
    pub fn width(&self, text: &str, size: f32, italic: bool) -> f32 {
        let key = (text.to_string(), size.to_bits(), self.style(italic), italic);
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.current();
        if let Some(w) = cache.widths.get(&key) {
            return *w;
        }
        if cache.widths.len() >= TextCache::MOST_WIDTHS {
            cache.widths.clear();
        }
        let w = self.measure(text, size, italic);
        cache.widths.insert(key, w);
        w
    }
    /// The face's style as the caches key it.
    fn style(&self, italic: bool) -> u8 {
        match self.face(italic) {
            Face::Owned(_, s) => *s as u8 + 1,
            Face::Vector(_) => 0,
        }
    }
    fn measure(&self, text: &str, size: f32, italic: bool) -> f32 {
        let font = self.face(italic).scaled(size);
        let mut w = 0.;
        let mut prev = None;
        for c in text.chars().map(shown) {
            w += font.kern(prev, c) + font.advance(c);
            prev = Some(c);
        }
        w
    }
    /// The longest prefix of `text` within `max` px, with an ellipsis when cut.
    pub fn fit(&self, text: &str, size: f32, italic: bool, max: f32) -> String {
        if self.width(text, size, italic) <= max {
            return text.to_string();
        }
        let mut out = String::new();
        for c in text.chars() {
            let next = format!("{out}{c}…");
            if self.width(&next, size, italic) > max {
                break;
            }
            out.push(c);
        }
        out.push('…');
        out
    }
    /// Word wrap to `max` px.
    pub fn wrap(&self, text: &str, size: f32, max: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                // re840: the owned face's client widths are wider than the
                // font files'; a word wider than the line (a job list) is
                // broken after its last '/' that fits, else by character.
                if self.regular.is_owned() && self.width(word, size, false) > max {
                    if !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                    }
                    let mut rest = word;
                    while self.width(rest, size, false) > max {
                        let mut cut = 0;
                        let mut slash = None;
                        for (i, ch) in rest.char_indices() {
                            let end = i + ch.len_utf8();
                            if self.width(&rest[..end], size, false) > max {
                                break;
                            }
                            cut = end;
                            if ch == '/' {
                                slash = Some(end);
                            }
                        }
                        let cut = slash
                            .unwrap_or(cut)
                            .max(rest.chars().next().map_or(1, char::len_utf8));
                        lines.push(rest[..cut].to_string());
                        rest = &rest[cut..];
                    }
                    line = rest.to_string();
                    continue;
                }
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.width(&candidate, size, false) > max {
                    lines.push(std::mem::take(&mut line));
                    line = word.to_string();
                } else {
                    line = candidate;
                }
            }
            lines.push(line);
        }
        while lines.last().is_some_and(String::is_empty) && lines.len() > 1 {
            lines.pop();
        }
        lines
    }
    /// Draw `text` with its baseline at `y`, left edge `x`, a 1-px soft
    /// shadow under it. Returns the advance.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        c: &mut Canvas,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        rgb: [u8; 3],
        italic: bool,
    ) -> f32 {
        if text.is_empty() {
            return 0.;
        }
        let style = self.style(italic);
        let key = (
            text.to_string(),
            [x.to_bits(), y.to_bits(), size.to_bits()],
            rgb,
            style,
            italic,
        );
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.current();
        let repaint = cache.repaint;
        if let Some(d) = cache.drawn.get_mut(&key) {
            d.used = repaint;
            for o in &d.ops {
                put(c, o.x, o.y, o.color, o.coverage);
            }
            let advance = d.advance;
            cache.hits += 1;
            return advance;
        }
        let mut ops = Vec::new();
        let advance = self.paint(
            text,
            x,
            y,
            size,
            rgb,
            italic,
            &mut |x, y, color, coverage| {
                // `put` blends nothing for these (a NaN is kept, as `put`
                // takes it).
                if coverage > 0. || coverage.is_nan() {
                    ops.push(Op {
                        x,
                        y,
                        color,
                        coverage,
                    });
                }
            },
        );
        for o in &ops {
            put(c, o.x, o.y, o.color, o.coverage);
        }
        cache.misses += 1;
        cache.ops += ops.len();
        cache.drawn.insert(
            key,
            Drawn {
                ops,
                advance,
                used: repaint,
            },
        );
        advance
    }
    /// [`Fonts::draw`] without the cache: every pixel it blends, in order,
    /// through `out`.
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        rgb: [u8; 3],
        italic: bool,
        out: &mut impl FnMut(i32, i32, Rgba, f32),
    ) -> f32 {
        // re840: the owned faces carry the client's own dark edge.
        if self.face(italic).is_owned() {
            // re924: the Classic (game) font on the world as the name
            // plates stand: a dark outline all round its strokes, so it
            // reads on white snow as the engine font does.
            if crate::font::text_mode() == crate::font::TextMode::Game {
                self.ring(out, text, x, y, size, italic);
            }
            return self.raw(out, text, x, y, size, with_alpha(rgb, 255), italic);
        }
        let shadow = (size / 14.).clamp(1., 3.);
        self.raw(
            out,
            text,
            x + shadow * 0.7,
            y + shadow,
            size,
            [0, 0, 0, 200],
            italic,
        );
        self.raw(out, text, x, y, size, with_alpha(rgb, 255), italic)
    }
    /// Right-aligned at `right`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_right(
        &self,
        c: &mut Canvas,
        text: &str,
        right: f32,
        y: f32,
        size: f32,
        rgb: [u8; 3],
        italic: bool,
    ) {
        let w = self.width(text, size, italic);
        self.draw(c, text, right - w, y, size, rgb, italic);
    }
    /// Centred on `cx`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_centre(
        &self,
        c: &mut Canvas,
        text: &str,
        cx: f32,
        y: f32,
        size: f32,
        rgb: [u8; 3],
        italic: bool,
    ) {
        let w = self.width(text, size, italic);
        self.draw(c, text, cx - w / 2., y, size, rgb, italic);
    }
    /// re924: a dark outline under `text`'s glyphs (as
    /// [`crate::hud::paint_outline`] draws round the name plates): every
    /// pixel within [`ring_radius`] of the glyphs' coverage
    /// (half coverage or more counting whole) darkened, fading over the
    /// last pixel of the reach.
    fn ring(
        &self,
        out: &mut impl FnMut(i32, i32, Rgba, f32),
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        italic: bool,
    ) {
        let mut ink: Vec<(i32, i32, f32)> = Vec::new();
        self.walk(text, x, y, size, italic, |px, py, cov, ink_of| {
            // The ring hugs the bright stroke; the face's own grey edge
            // lies inside it.
            let stroke = match ink_of {
                crate::font::Ink::Lum(l) => ((l - 0.3) / 0.4).clamp(0., 1.),
                crate::font::Ink::Rgb(_) => 1.,
            };
            ink.push((px, py, cov * stroke));
        });
        let Some(x0) = ink.iter().map(|p| p.0).min() else {
            return;
        };
        let radius = ring_radius(size);
        let reach = radius.ceil() as i32 + 1;
        let x0 = x0 - reach;
        let y0 = ink.iter().map(|p| p.1).min().unwrap_or(0) - reach;
        let w = (ink.iter().map(|p| p.0).max().unwrap_or(0) + reach + 1 - x0) as usize;
        let h = (ink.iter().map(|p| p.1).max().unwrap_or(0) + reach + 1 - y0) as usize;
        let mut mask = vec![0f32; w * h];
        for (px, py, cov) in ink {
            let m = &mut mask[(py - y0) as usize * w + (px - x0) as usize];
            *m = m.max((cov * 2.).min(1.));
        }
        let mut ring = vec![0f32; w * h];
        for (i, &m) in mask.iter().enumerate() {
            if m <= 0. {
                continue;
            }
            let (mx, my) = ((i % w) as i32, (i / w) as i32);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (sx, sy) = (mx + dx, my + dy);
                    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                        continue;
                    }
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    let o = &mut ring[sy as usize * w + sx as usize];
                    *o = o.max(m * (radius + 1. - d).clamp(0., 1.));
                }
            }
        }
        for (i, &o) in ring.iter().enumerate() {
            if o > 0. {
                let (px, py) = (x0 + (i % w) as i32, y0 + (i / w) as i32);
                out(px, py, [0, 0, 0, 255], o);
            }
        }
    }
    /// Every pixel of `text`'s glyphs with its pen at `x`, baseline `y`:
    /// (x, y, coverage, ink); colour codes are passed as ink-less calls
    /// through `code`. re924: the coverage is the face's own opacity
    /// brought to opaque ([`crate::font::Scaled::ink_gain`]).
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        italic: bool,
        mut put: impl FnMut(i32, i32, f32, crate::font::Ink),
    ) -> f32 {
        self.walk_codes(text, x, y, size, italic, |_| {}, &mut put)
    }
    #[allow(clippy::too_many_arguments)]
    fn walk_codes(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        italic: bool,
        mut code: impl FnMut(Option<[u8; 3]>),
        put: &mut impl FnMut(i32, i32, f32, crate::font::Ink),
    ) -> f32 {
        let font = self.face(italic).scaled(size);
        let gain = font.ink_gain();
        let mut pen = x;
        let mut prev = None;
        for ch in text.chars().map(shown) {
            // re841: in-string colour codes.
            if let Some(c) = crate::font::code_colour(ch) {
                code(c);
                continue;
            }
            pen += font.kern(prev, ch);
            font.draw(ch, pen, y, |px, py, cov, ink| {
                put(px, py, (cov * gain).min(1.), ink)
            });
            pen += font.advance(ch);
            prev = Some(ch);
        }
        pen - x
    }
    #[allow(clippy::too_many_arguments)]
    fn raw(
        &self,
        out: &mut impl FnMut(i32, i32, Rgba, f32),
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        italic: bool,
    ) -> f32 {
        let base = color;
        let color = std::cell::Cell::new(color);
        self.walk_codes(
            text,
            x,
            y,
            size,
            italic,
            // re841: in-string colour codes (a shadow pass keeps its own).
            |code| {
                if base[..3] != [0, 0, 0] {
                    color.set(code.map_or(base, |c| [c[0], c[1], c[2], base[3]]));
                }
            },
            &mut |px, py, cov, ink| {
                let color = color.get();
                let [r, g, b] = if base[..3] == [0, 0, 0] {
                    [0, 0, 0]
                } else {
                    ink.on([color[0], color[1], color[2]])
                };
                out(px, py, [r, g, b, color[3]], cov);
            },
        )
    }
}

/// Blit a straight-RGBA image scaled (bilinear) into `r`, with `alpha`.
pub fn image(c: &mut Canvas, rgba: &[u8], size: (u32, u32), r: R, alpha: f32) {
    if size.0 == 0 || size.1 == 0 || rgba.len() < (size.0 * size.1 * 4) as usize {
        return;
    }
    let sample = |u: f32, v: f32| -> [f32; 4] {
        let x = (u * size.0 as f32 - 0.5).clamp(0., size.0 as f32 - 1.);
        let y = (v * size.1 as f32 - 0.5).clamp(0., size.1 as f32 - 1.);
        let (x0, y0) = (x.floor() as u32, y.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(size.0 - 1), (y0 + 1).min(size.1 - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |x: u32, y: u32| {
            let i = ((y * size.0 + x) * 4) as usize;
            [
                f32::from(rgba[i]),
                f32::from(rgba[i + 1]),
                f32::from(rgba[i + 2]),
                f32::from(rgba[i + 3]),
            ]
        };
        let (a, b, cc, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
        std::array::from_fn(|k| {
            // Premultiplied interpolation keeps transparent edges clean.
            let w = [
                (1. - fx) * (1. - fy),
                fx * (1. - fy),
                (1. - fx) * fy,
                fx * fy,
            ];
            if k == 3 {
                a[3] * w[0] + b[3] * w[1] + cc[3] * w[2] + d[3] * w[3]
            } else {
                a[k] * a[3] * w[0] + b[k] * b[3] * w[1] + cc[k] * cc[3] * w[2] + d[k] * d[3] * w[3]
            }
        })
    };
    for y in r.y.floor() as i32..(r.y + r.h).ceil() as i32 {
        for x in r.x.floor() as i32..(r.x + r.w).ceil() as i32 {
            let u = (x as f32 + 0.5 - r.x) / r.w;
            let v = (y as f32 + 0.5 - r.y) / r.h;
            if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) {
                continue;
            }
            let p = sample(u, v);
            if p[3] <= 0. {
                continue;
            }
            let rgb = [
                (p[0] / p[3]).round() as u8,
                (p[1] / p[3]).round() as u8,
                (p[2] / p[3]).round() as u8,
            ];
            put(c, x, y, [rgb[0], rgb[1], rgb[2], 255], p[3] / 255. * alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn canvas(w: u32, h: u32) -> Canvas {
        Canvas {
            width: w,
            height: h,
            pixels: vec![0; (w * h * 4) as usize],
        }
    }
    /// re924: the Classic (game) Name face draws opaque in the Modern
    /// interface, on a dark outline that hugs its strokes.
    #[test]
    fn game_font_labels_are_opaque_on_a_dark_outline() {
        use crate::font::{use_text_mode, Style, TextMode};
        let owned = Face::from_bytes(crate::font::tests::d3d_name().encode().unwrap()).unwrap();
        let fonts = Fonts::new(owned.clone(), owned.styled(Style::Name));
        use_text_mode(TextMode::Game);
        let mut c = canvas(40, 30);
        fonts.draw(&mut c, "H", 10., 20., 14., [255, 255, 255], true);
        let at = |x: usize, y: usize| (y * 40 + x) * 4;
        let all = || (0..30).flat_map(|y| (0..40).map(move |x| (x, y)));
        let bright = all()
            .filter(|&(x, y)| c.pixels[at(x, y) + 3] >= 250 && c.pixels[at(x, y)] >= 230)
            .count();
        assert!(bright >= 8, "{bright} opaque stroke pixels");
        let dark = all()
            .filter(|&(x, y)| c.pixels[at(x, y) + 3] >= 200 && c.pixels[at(x, y)] <= 60)
            .count();
        assert!(dark >= 12, "{dark} outline pixels");
        // The outline stays within two pixels of the glyph box.
        for (x, y) in all() {
            if !(7..22).contains(&x) || !(6..23).contains(&y) {
                assert_eq!(c.pixels[at(x, y) + 3], 0, "{x},{y}");
            }
        }
    }

    /// Text drawn again from the cache blends exactly the pixels a fresh
    /// draw blends, over whatever is beneath it.
    #[test]
    fn cached_text_draws_exactly_as_uncached() {
        use crate::font::{use_text_mode, Style, TextMode};
        let owned = Face::from_bytes(crate::font::tests::full_ascii().encode().unwrap()).unwrap();
        let fonts = Fonts::new(owned.clone(), owned.styled(Style::Name));
        for mode in [TextMode::Game, TextMode::Smoothed] {
            use_text_mode(mode);
            for (text, x, y, size, italic) in [
                ("Forest Hare 70%", 10.3, 30.7, 21., false),
                ("Cure", 4., 20., 14., true),
                ("12:34 Firesday", 0.5, 40.25, 33.5, false),
            ] {
                let base = || {
                    let mut c = canvas(160, 60);
                    panel(&mut c, R::new(2., 2., 150., 50.), 1.);
                    c
                };
                let mut fresh = base();
                let advance = fonts.paint(text, x, y, size, TEXT, italic, &mut |px, py, k, v| {
                    put(&mut fresh, px, py, k, v)
                });
                let (misses, hits) = {
                    let cache = fonts.cache.lock().unwrap();
                    (cache.misses, cache.hits)
                };
                // (Tests beside this one may change the font generation,
                // which empties the cache.)
                let generation = crate::font::generation();
                for round in 0..2 {
                    let mut c = base();
                    let a = fonts.draw(&mut c, text, x, y, size, TEXT, italic);
                    assert_eq!(a, advance, "{text} {round}");
                    assert!(c.pixels == fresh.pixels, "{text} {mode:?} round {round}");
                }
                let cache = fonts.cache.lock().unwrap();
                if crate::font::generation() == generation {
                    assert_eq!((cache.misses, cache.hits), (misses + 1, hits + 1), "{text}");
                }
            }
        }
        use_text_mode(TextMode::Game);
    }
    /// Text not drawn for a while leaves the cache; a font or mode change
    /// empties it.
    #[test]
    fn the_text_cache_forgets_old_text() {
        use crate::font::{use_text_mode, TextMode};
        use_text_mode(TextMode::Game);
        let owned = Face::from_bytes(crate::font::tests::full_ascii().encode().unwrap()).unwrap();
        let fonts = Fonts::new(owned.clone(), owned);
        let mut c = canvas(100, 30);
        for i in 0..80 {
            fonts.draw(&mut c, &format!("{i}"), 2., 20., 14., TEXT, false);
            fonts.draw(&mut c, "Kept", 40., 20., 14., TEXT, false);
            fonts.cache.lock().unwrap().end_repaint();
        }
        let cache = fonts.cache.lock().unwrap();
        assert!(cache.len() <= 64, "{}", cache.len());
        assert!(!cache.drawn.keys().any(|k| k.0 == "0"), "dropped");
        let kept = (
            "Kept".to_string(),
            [40f32.to_bits(), 20f32.to_bits(), 14f32.to_bits()],
        );
        assert!(cache.drawn.keys().any(|k| (k.0.clone(), k.1) == kept));
        drop(cache);
        use_text_mode(TextMode::Smoothed);
        fonts.draw(&mut c, "Kept", 40., 20., 14., TEXT, false);
        assert_eq!(fonts.cache.lock().unwrap().len(), 1);
        use_text_mode(TextMode::Game);
    }
    /// The blend in full, as `put` had it before its shortcuts.
    fn put_reference(c: &mut Canvas, x: i32, y: i32, color: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= c.width as i32 || y >= c.height as i32 {
            return;
        }
        let a = f32::from(color[3]) / 255. * coverage.clamp(0., 1.);
        if a <= 0. {
            return;
        }
        let i = (y as usize * c.width as usize + x as usize) * 4;
        let d = &mut c.pixels[i..i + 4];
        let da = f32::from(d[3]) / 255.;
        let oa = a + da * (1. - a);
        for k in 0..3 {
            d[k] = ((f32::from(color[k]) * a + f32::from(d[k]) * da * (1. - a)) / oa).round() as u8;
        }
        d[3] = (oa * 255.).round() as u8;
    }
    #[test]
    fn put_shortcuts_blend_as_the_full_blend() {
        for src in [
            [200, 100, 50, 255],
            [0, 0, 0, 200],
            [255, 255, 255, 7],
            [9, 250, 3, 128],
        ] {
            for dst in [
                [0, 0, 0, 0],
                [40, 80, 120, 0],
                [12, 34, 56, 255],
                [90, 60, 30, 77],
            ] {
                for k in 0..=64 {
                    let coverage = k as f32 / 64.;
                    let mut a = canvas(1, 1);
                    a.pixels.copy_from_slice(&dst);
                    let mut b = canvas(1, 1);
                    b.pixels.copy_from_slice(&dst);
                    put(&mut a, 0, 0, src, coverage);
                    put_reference(&mut b, 0, 0, src, coverage);
                    assert_eq!(a.pixels, b.pixels, "{src:?} over {dst:?} at {coverage}");
                }
            }
        }
    }
    /// Strokes and rings skip their hollow middles, and round shapes the
    /// corners of their boxes: what they draw is what testing every pixel
    /// draws.
    #[test]
    fn hollow_shapes_draw_as_every_pixel_tested() {
        fn stroke_reference(c: &mut Canvas, r: R, radius: f32, width: f32, color: Rgba) {
            let radius = radius.min(r.w / 2.).min(r.h / 2.).max(0.);
            let inner = r.inset(width);
            let ir = (radius - width).max(0.);
            for y in 0..c.height as i32 {
                for x in 0..c.width as i32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let cov = rounded_coverage(r, radius, px, py)
                        - if inner.w > 0. && inner.h > 0. {
                            rounded_coverage(inner, ir, px, py)
                        } else {
                            0.
                        };
                    if cov > 0. {
                        put_reference(c, x, y, color, cov);
                    }
                }
            }
        }
        fn ring_reference(c: &mut Canvas, cx: f32, cy: f32, r: f32, width: f32, color: Rgba) {
            for y in 0..c.height as i32 {
                for x in 0..c.width as i32 {
                    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                    let cov = (r - d + 0.5).clamp(0., 1.) - (r - width - d + 0.5).clamp(0., 1.);
                    if cov > 0. {
                        put_reference(c, x, y, color, cov);
                    }
                }
            }
        }
        fn disc_reference(c: &mut Canvas, cx: f32, cy: f32, r: f32, centre: Rgba, edge: Rgba) {
            for y in 0..c.height as i32 {
                for x in 0..c.width as i32 {
                    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                    let cov = (r - d + 0.5).clamp(0., 1.);
                    if cov > 0. {
                        put_reference(c, x, y, mix(centre, edge, d / r.max(1.)), cov);
                    }
                }
            }
        }
        fn pie_reference(c: &mut Canvas, cx: f32, cy: f32, r: f32, fraction: f32, color: Rgba) {
            let fraction = fraction.clamp(0., 1.);
            if fraction <= 0. {
                return;
            }
            for y in 0..c.height as i32 {
                for x in 0..c.width as i32 {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let d = (dx * dx + dy * dy).sqrt();
                    let cov = (r - d + 0.5).clamp(0., 1.);
                    let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.);
                    if cov > 0. && turn <= fraction {
                        put_reference(c, x, y, color, cov);
                    }
                }
            }
        }
        let base = || {
            let mut c = canvas(90, 70);
            fill_round(
                &mut c,
                R::new(3., 4., 80., 60.),
                6.,
                PANEL,
                [30, 30, 30, 120],
            );
            c
        };
        for i in 0..200 {
            let f = i as f32;
            let r = R::new(
                (f * 0.37) % 9. - 2.,
                (f * 0.71) % 7. - 1.,
                2. + (f * 1.3) % 80.,
                2. + (f * 2.9) % 64.,
            );
            let radius = (f * 0.23) % 12.;
            let width = 0.6 + (f * 0.17) % 4.;
            let (mut a, mut b) = (base(), base());
            stroke_round(&mut a, r, radius, width, GOLD);
            stroke_reference(&mut b, r, radius, width, GOLD);
            assert!(a.pixels == b.pixels, "stroke {i}: {r:?} {radius} {width}");
            let (cx, cy) = (20. + (f * 0.61) % 50., 15. + (f * 0.43) % 40.);
            let rr = 1. + (f * 0.53) % 40.;
            let (mut a, mut b) = (base(), base());
            ring(&mut a, cx, cy, rr, width, GOLD_DARK);
            ring_reference(&mut b, cx, cy, rr, width, GOLD_DARK);
            assert!(a.pixels == b.pixels, "ring {i}: {cx},{cy} {rr} {width}");
            let (mut a, mut b) = (base(), base());
            disc(&mut a, cx, cy, rr, GOLD, PANEL);
            disc_reference(&mut b, cx, cy, rr, GOLD, PANEL);
            assert!(a.pixels == b.pixels, "disc {i}: {cx},{cy} {rr}");
            let turn = (f * 0.29) % 1.1;
            let (mut a, mut b) = (base(), base());
            pie(&mut a, cx, cy, rr, turn, [0, 0, 0, 150]);
            pie_reference(&mut b, cx, cy, rr, turn, [0, 0, 0, 150]);
            assert!(a.pixels == b.pixels, "pie {i}: {cx},{cy} {rr} {turn}");
        }
    }
    #[test]
    fn ring_reach_grows_with_size() {
        assert_eq!(ring_radius(11.), 1.);
        assert_eq!(ring_radius(24.), 1.5);
        assert_eq!(ring_radius(80.), 2.);
        assert_eq!(ring_radius(f32::NAN), 1.);
    }

    #[test]
    fn source_over_keeps_straight_alpha() {
        let mut c = canvas(1, 1);
        put(&mut c, 0, 0, [200, 100, 50, 255], 0.5);
        assert_eq!(c.pixels, [200, 100, 50, 128]);
        put(&mut c, 0, 0, [0, 0, 0, 255], 1.);
        assert_eq!(c.pixels, [0, 0, 0, 255]);
        put(&mut c, 5, 5, [1, 1, 1, 255], 1.);
    }
    #[test]
    fn panels_and_discs_stay_inside_their_bounds() {
        let mut c = canvas(40, 40);
        panel(&mut c, R::new(10., 10., 20., 20.), 1.);
        disc(&mut c, 20., 20., 5., GOLD, GOLD);
        for y in 0..40 {
            for x in 0..40 {
                let a = c.pixels[(y * 40 + x) * 4 + 3];
                if !(9..31).contains(&x) || !(9..31).contains(&y) {
                    assert_eq!(a, 0, "{x},{y}");
                }
            }
        }
        assert!(c.pixels[(20 * 40 + 20) * 4 + 3] > 200);
    }
    #[test]
    fn pie_shades_a_clockwise_sector_from_the_top() {
        let mut c = canvas(21, 21);
        pie(&mut c, 10.5, 10.5, 10., 0.25, [255, 0, 0, 255]);
        // Upper right quadrant shaded, upper left not.
        assert!(c.pixels[(4 * 21 + 15) * 4 + 3] > 0);
        assert_eq!(c.pixels[(4 * 21 + 5) * 4 + 3], 0);
        assert_eq!(c.pixels[(15 * 21 + 15) * 4 + 3], 0);
    }
}
