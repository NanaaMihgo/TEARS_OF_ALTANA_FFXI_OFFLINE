//! re872: the sharp ("Engine") text font: the client's own faces rebuilt as
//! resolution-independent shapes from the owned font cache, on the user's
//! machine (no font bytes ship with the engine).
//!
//! Each owned glyph's 16 px texels (the Text face; the Name face's are two
//! per pixel) are read as stroke coverage (the white luminance; the dark
//! edge is dropped and redrawn), resampled with a cubic B-spline (re892;
//! re872's Catmull-Rom left large glyphs lumpy) eight times finer, cut at
//! half coverage and turned into a signed distance field (exact Euclidean distance, Felzenszwalb-Huttenlocher), kept at four
//! samples per texel. Drawing evaluates that field at every target pixel's
//! centre at the requested size: the stroke edge is a one-pixel ramp at
//! distance zero and the client's dark edge a ring one design pixel wide
//! (at least one screen pixel) around it, so text is as sharp at 150 % or
//! 1440p as at 1:1 and never a stretched bitmap. The colour gaiji (element
//! icons, auto-translate brackets) take their outline from their alpha the
//! same way and their colour from the texels.
//!
//! Metrics stay the client's: advances, boxes, line height and baseline
//! are the owned glyphs' scaled by the size (see [`crisp_scale`]).
//!
//! re894: the same machinery draws the Classic ("game") font sharp above
//! 1:1 ([`Look::Pixel`]): the glyph's own texels are reconstructed with a
//! sharpened bilinear (each texel keeps its square, the edge between two
//! texels is placed by their values and only a quarter texel of each step
//! is cut to a diagonal), cut at half coverage, and the bitmap's own dark
//! edge (its alpha) is rebuilt the same way instead of a drawn ring, so
//! the client's shapes, weight, pixel steps and edge come out at the exact
//! on-screen size with a one-pixel ramp: no stretched blocks, no blur.
//! [`PixelArt`] does the same for the owned HUD art drawn as text (the
//! `pname` job labels, the `dmgnum` damage digits).
//!
//! re900: convex corners stay square (a lone texel is a full square, not
//! cut), the ramp is two thirds of a pixel ([`PIXEL_RAMP`]), and art keeps
//! its own texels' greys inside what it covers ([`Shade`]: the job
//! digits' mid-grey counters no longer fill with the stroke's ink, the
//! damage digits keep their top-to-bottom shading).
use super::{alias, fnv, BitmapFace, Glyph, Ink, OwnedFont, Style};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Fine samples per texel used to find the outline.
const FINE: usize = 8;
/// Stored field samples per texel.
const KEEP: usize = 4;
/// Texels of empty margin kept around each glyph's ink (room for the dark
/// edge ring, up to two texels).
const PAD: i32 = 3;
/// Field units per texel in storage.
const UNIT: f32 = 256.;

/// One glyph's distance field over its ink box.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Texel coordinates of the field's top-left corner.
    pub ox: i32,
    pub oy: i32,
    /// Samples across and down ([`KEEP`] per texel).
    pub w: usize,
    pub h: usize,
    /// Signed distance to the outline in 1/[`UNIT`] texels (outside > 0).
    pub d: Vec<i16>,
}

impl Field {
    /// The distance (texels) at texel coordinates (u, v), bilinear; far
    /// outside past the field.
    fn at(&self, u: f32, v: f32) -> f32 {
        let gx = (u - self.ox as f32) * KEEP as f32 - 0.5;
        let gy = (v - self.oy as f32) * KEEP as f32 - 0.5;
        let (w, h) = (self.w as f32, self.h as f32);
        if !(gx > -1. && gy > -1. && gx < w && gy < h) {
            return f32::from(PAD as i16 + 1);
        }
        let (x0, y0) = (gx.floor(), gy.floor());
        let (tx, ty) = (gx - x0, gy - y0);
        let get = |x: f32, y: f32| {
            let x = x.clamp(0., w - 1.) as usize;
            let y = y.clamp(0., h - 1.) as usize;
            f32::from(self.d[y * self.w + x]) / UNIT
        };
        let top = get(x0, y0) * (1. - tx) + get(x0 + 1., y0) * tx;
        let bottom = get(x0, y0 + 1.) * (1. - tx) + get(x0 + 1., y0 + 1.) * tx;
        top * (1. - ty) + bottom * ty
    }
}

/// How a sharp glyph draws.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// No ink (space).
    Blank,
    /// A stroke glyph drawn in the text's tint with the dark edge.
    Stroke(Field),
    /// A colour image: the outline of its alpha, its own colours.
    Colour(Field, Glyph),
    /// re894: a Classic glyph: its stroke and its own dark edge.
    Pixel(PixelShape),
    /// re913: a Classic glyph magnified ([`Look::Clean`]).
    Clean(PixelShape),
}

/// re894: a bitmap's stroke and outer edge rebuilt with [`Look::Pixel`],
/// with the inks the bitmap draws them in.
#[derive(Clone, Debug, PartialEq)]
pub struct PixelShape {
    /// The bright stroke (none for a glyph that is all edge).
    pub stroke: Option<Field>,
    /// Everything the bitmap covers (stroke and its dark edge).
    pub outline: Field,
    /// The stroke's and the edge's luminance (0..1).
    pub stroke_lum: f32,
    pub edge_lum: f32,
    /// The bitmap's opacity where it covers (its alpha / 255, as the
    /// Classic font has always read it).
    pub alpha: f32,
    /// re900: art's own shading (its texels' luminance, drawn inside what
    /// it covers instead of one flat stroke and edge ink); `None` for the
    /// font's glyphs, whose strokes stay one clean ink.
    pub shade: Option<Shade>,
}

/// re900: a bitmap's luminance (0..1) per texel where it covers, read with
/// the same sharpened bilinear as its outline, so each texel keeps its own
/// grey inside its square at any size (the `dmgnum` digits' top-to-bottom
/// shading, the job art's mid-grey counters).
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    w: usize,
    h: usize,
    /// Luminance where covered, `None` elsewhere.
    lum: Vec<Option<f32>>,
}

impl Shade {
    /// The luminance at texel coordinates (u, v): the covered texels'
    /// sharpened-bilinear mean, `None` away from any.
    fn at(&self, u: f32, v: f32) -> Option<f32> {
        self.sample(u, v, true)
    }
    /// re913: the same with a plain bilinear (a smooth gradient: the clean
    /// look's stroke shading).
    fn at_smooth(&self, u: f32, v: f32) -> Option<f32> {
        self.sample(u, v, false)
    }
    fn sample(&self, u: f32, v: f32, sharp: bool) -> Option<f32> {
        let (gx, gy) = (u - 0.5, v - 0.5);
        let (x0, y0) = (gx.floor(), gy.floor());
        let (tx, ty) = if sharp {
            (sharpen(gx - x0), sharpen(gy - y0))
        } else {
            (gx - x0, gy - y0)
        };
        let (mut sum, mut weight) = (0., 0.);
        for (j, wy) in [(0, 1. - ty), (1, ty)] {
            for (i, wx) in [(0, 1. - tx), (1, tx)] {
                let (x, y) = (x0 as i64 + i, y0 as i64 + j);
                if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
                    continue;
                }
                if let Some(l) = self.lum[y as usize * self.w + x as usize] {
                    sum += l * wx * wy;
                    weight += wx * wy;
                }
            }
        }
        (weight > 1e-6).then_some(sum / weight)
    }
}

/// re894: how a sharp face rebuilds the owned texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Engine (sharp): smoothed outlines (cubic B-spline) and a drawn dark
    /// edge ring.
    Smooth,
    /// Classic (game): the bitmap's own pixels and edge, sharp (see the
    /// module notes). re913: only where the glyph's texels are finer than
    /// the screen's pixels (the Name face's two texels per pixel, drawn up
    /// to twice its line: the name plates).
    Pixel,
    /// re913: Classic (game) magnified: the bitmap's own stroke
    /// reconstructed by interpolation (a stroke keeps the width its texels
    /// give it, no smoothing filter), with an even dark edge one design
    /// pixel wide in the bitmap's own edge ink, anti-aliased at the exact
    /// size and pen.
    Clean,
}

/// One sharp glyph: the owned glyph's metrics and its shape.
#[derive(Clone, Debug, PartialEq)]
pub struct SharpGlyph {
    pub advance: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Texels per design pixel across and down.
    pub per_px: [f32; 2],
    pub shape: Shape,
}

/// One sharp face (the owned face's line metrics).
#[derive(Clone, Debug, PartialEq)]
pub struct SharpFace {
    pub em: f32,
    pub ascent: f32,
    /// The owned face's whole-cell policy (the Text face): never drawn
    /// smaller than its cell once a request reaches 3/4 of it.
    pub snap: bool,
    /// re894: how the glyphs were rebuilt.
    pub look: Look,
    pub glyphs: HashMap<char, SharpGlyph>,
}

impl SharpFace {
    /// The drawing scale for a `size` request: the Engine look's
    /// [`crisp_scale`]; re894: the Classic look keeps the game font's own
    /// sizes (the Text face whole cells from 3/4 of one, the Name face the
    /// exact ratio), so layouts measure as they always have.
    pub fn scale(&self, size: f32) -> f32 {
        match self.look {
            Look::Smooth => crisp_scale(size, self.em, self.snap),
            Look::Pixel => {
                let s = if size.is_finite() && self.em > 0. {
                    size.max(0.) / self.em
                } else {
                    0.
                };
                if self.snap && s >= 0.75 {
                    s.round_ties_even().max(1.)
                } else {
                    s
                }
            }
            Look::Clean => clean_scale(size, self.em, self.snap),
        }
    }
}

/// re913: the Classic (game) drawing scale for a `size` request on a face
/// of line height `em`: the Text face (`snap`) as the traced font always
/// measured ([`crisp_scale`]: 1:1 from 3/4 of its cell, whole multiples
/// within 6 %, the exact ratio otherwise), the Name face the exact ratio
/// (as before: its texels are finer than its pixels up to twice its line).
pub fn clean_scale(size: f32, em: f32, snap: bool) -> f32 {
    if snap {
        return crisp_scale(size, em, true);
    }
    if size.is_finite() && em > 0. {
        size.max(0.) / em
    } else {
        0.
    }
}

/// Both sharp faces.
#[derive(Clone, Debug, PartialEq)]
pub struct SharpFont {
    pub text: SharpFace,
    pub name: SharpFace,
}

/// re872: the drawing scale for a request `size` on a face of line height
/// `em`: the exact ratio, except within 6 % of a whole multiple (1:1, 2:1,
/// ...), where it takes the whole multiple so the client's stems land on
/// whole pixels. A `snap` face (the Text face, drawn 1:1 from 3/4 of its
/// cell as the classic font is) is never drawn smaller than 1:1 there.
/// Every size gets its own rasterisation; nothing is ever a scaled bitmap.
pub fn crisp_scale(size: f32, em: f32, snap: bool) -> f32 {
    let mut s = if size.is_finite() && em > 0. {
        size.max(0.) / em
    } else {
        0.
    };
    if snap && (0.75..1.).contains(&s) {
        s = 1.;
    }
    let whole = s.round();
    if whole >= 1. && (s - whole).abs() <= 0.06 * s {
        whole
    } else {
        s
    }
}

/// Stroke coverage (0..1) of one owned texel. The Text face's strokes are
/// white (0xF0..0xFF) on an opaque near-black edge; the Name face's white
/// on a grey (0x20..0x3F) edge.
fn coverage(face: Style, g: &Glyph, i: usize) -> f32 {
    if g.color {
        // The icons' alpha is a D3D value (0x80 = opaque), dithered 0x76 /
        // 0x87 across their insides.
        return (f32::from(g.texels[i * 4 + 3]) / 128.).min(1.);
    }
    let (lum, alpha) = (g.texels[i * 2], g.texels[i * 2 + 1]);
    if alpha == 0 {
        return 0.;
    }
    let edge = match face.owned() {
        Style::Name => 48.,
        _ => 0.,
    };
    ((f32::from(lum) - edge) / (240. - edge)).clamp(0., 1.)
}

/// re913: [`Look::Clean`]'s share of the cubic B-spline in the fonts'
/// reconstruction on the doubled texels (the rest is the bilinear; see
/// [`field_of`]). All of it for the fonts: on the Scale2x grid the
/// B-spline spans half a texel, so it rounds the 16 px cell's curves
/// without thinning one-texel strokes or filling their joins.
const CLEAN_SPLINE: f32 = 1.;

/// re913: the Text face's dark edge is not one value: its texels are
/// near black (0x00..0x0A) or a dark grey (0x52..0x5B), alternating along
/// a stem ("00 FD 54", "54 FD 54"); read as a third of a stroke the grey
/// ones pushed a reconstructed stem's side out by a fraction of a texel row
/// by row, a wavy edge once magnified. Below this luminance a Text texel is
/// edge, not stroke; the stroke's own greys (0xA0 and up) are kept.
const TEXT_EDGE_MAX: u8 = 0x60;

/// re913: the Text face's edge ink for [`Look::Clean`]: the mean of its
/// near-black edge texels over the face. The grey ones (see
/// [`TEXT_EDGE_MAX`]) only alternate with them along a stem at 1:1; as one
/// even ring they made a light grey halo that read soft at 1.5x to 3x, and
/// glyphs without near-black texels ('1', 'I') a bolder one.
fn text_edge_ink<'a>(glyphs: impl Iterator<Item = &'a Glyph>) -> Option<f32> {
    let (sum, n) = glyphs
        .flat_map(|g| g.texels.as_chunks::<2>().0)
        .filter(|t| t[1] > 0 && t[0] <= TEXT_EDGE_DARK)
        .fold((0., 0.), |(s, n), t| (s + f32::from(t[0]) / 255., n + 1.));
    (n > 0.).then_some(sum / n)
}

/// re913: the Text face's near-black edge texels (0x00..0x0A) and below.
const TEXT_EDGE_DARK: u8 = 0x10;

/// re913: [`coverage`] for [`Look::Clean`]: the Text face's grey edge
/// texels read as edge.
fn clean_coverage(face: Style, g: &Glyph, i: usize) -> f32 {
    if !g.color && face.owned() == Style::Text && g.texels[i * 2] <= TEXT_EDGE_MAX {
        return 0.;
    }
    coverage(face, g, i)
}

/// re892: how far inside the interpolating cubic's half-coverage edge a
/// lone texel's dot is kept.
const DOT_KEEP: f32 = 0.2;

/// The Catmull-Rom weights (re872's resampling; re892 keeps it for dots).
fn catmull_rom(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        0.5 * (-t3 + 2. * t2 - t),
        0.5 * (3. * t3 - 5. * t2 + 2.),
        0.5 * (-3. * t3 + 4. * t2 + t),
        0.5 * (t3 - t2),
    ]
}

/// re892: the uniform cubic B-spline's weights for the four texels around
/// `t` (0..1 past the second). re872 interpolated with Catmull-Rom, which
/// passes through every texel, so a 16 px glyph's stair-stepped diagonals
/// and curves came out as wavy, lumpy outlines once drawn large (the HUD's
/// 28 px numbers at 150 %); the B-spline smooths the steps into straight
/// diagonals and round curves while a step edge still crosses 1/2 exactly
/// where the texels change (stems keep their width and place) and one-texel
/// strokes keep their ink.
fn cubic(t: f32) -> [f32; 4] {
    let u = 1. - t;
    let t2 = t * t;
    let t3 = t2 * t;
    [
        u * u * u / 6.,
        (3. * t3 - 6. * t2 + 4.) / 6.,
        (-3. * t3 + 3. * t2 + 3. * t + 1.) / 6.,
        t3 / 6.,
    ]
}

/// Squared Euclidean distance transform of one line (Felzenszwalb and
/// Huttenlocher), `f` 0 at sites and `INF` elsewhere.
fn edt_line(f: &[f32], out: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    let mut k = 0;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2. * (q - p) as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f32::INFINITY;
                break;
            }
        }
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - v[k] as f32;
        *o = d * d + f[v[k]];
    }
}

const INF: f32 = 1e20;

/// Squared distance from every cell to the nearest cell where `site`.
fn edt(site: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut g: Vec<f32> = site.iter().map(|s| if *s { 0. } else { INF }).collect();
    let n = w.max(h);
    let (mut f, mut out, mut v, mut z) = (vec![0.; n], vec![0.; n], vec![0; n], vec![0.; n + 1]);
    for x in 0..w {
        for y in 0..h {
            f[y] = g[y * w + x];
        }
        edt_line(&f[..h], &mut out[..h], &mut v, &mut z);
        for y in 0..h {
            g[y * w + x] = out[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&g[y * w..(y + 1) * w]);
        edt_line(&f[..w], &mut out[..w], &mut v, &mut z);
        g[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
    }
    g
}

/// The distance field of one owned glyph, or `None` without ink.
pub fn field(face: Style, g: &Glyph) -> Option<Field> {
    let (tw, th) = (usize::from(g.tw), usize::from(g.th));
    if tw == 0 || th == 0 || g.texels.len() < tw * th * if g.color { 4 } else { 2 } {
        return None;
    }
    let cov: Vec<f32> = (0..tw * th).map(|i| coverage(face, g, i)).collect();
    field_of(&cov, tw, th, Look::Smooth, 0.)
}

/// re894: how much of each texel step the Classic look cuts to a diagonal
/// (the sharpened bilinear's slope: 1 = plain bilinear, half of each step
/// cut; 2 = a quarter texel either side of the step).
const PIXEL_SHARPNESS: f32 = 2.;

/// re894: the sharpened bilinear's weight past the first texel.
fn sharpen(t: f32) -> f32 {
    ((t - 0.5) * PIXEL_SHARPNESS + 0.5).clamp(0., 1.)
}

/// The distance field of a `tw` x `th` coverage grid (0..1 per texel)
/// rebuilt with `look`, or `None` without ink. re913: `spline_share` is
/// [`Look::Clean`]'s share of the B-spline against the bilinear
/// ([`CLEAN_SPLINE`] for the fonts, none for art).
fn field_of(cov: &[f32], tw: usize, th: usize, look: Look, spline_share: f32) -> Option<Field> {
    if tw == 0 || th == 0 || cov.len() < tw * th {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (i, c) in cov.iter().take(tw * th).enumerate() {
        if *c > 0. {
            let (x, y) = ((i % tw) as i32, (i / tw) as i32);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 > x1 {
        return None;
    }
    let (ox, oy) = (x0 - PAD, y0 - PAD);
    let (cw, ch) = (
        (x1 - x0 + 1 + 2 * PAD) as usize,
        (y1 - y0 + 1 + 2 * PAD) as usize,
    );
    let texel = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= tw as i32 || y >= th as i32 {
            0.
        } else {
            cov[y as usize * tw + x as usize]
        }
    };
    // re913: a texel at least half covered with no neighbour (of eight)
    // that is.
    let lone = |x: i32, y: i32| {
        texel(x, y) >= 0.5
            && (-1..=1).all(|j| (-1..=1).all(|i| (i, j) == (0, 0) || texel(x + i, y + j) < 0.5))
    };
    // re913: the texels doubled by Scale2x (AdvMAME2x) on their half-covered
    // shapes before [`Look::Clean`]'s interpolation: a one-texel diagonal
    // (a staircase whose texels only touch at corners) becomes a staircase
    // of half-texel steps the interpolation can join into a straight
    // stroke, where it alone left a string of beads. A doubled texel takes
    // the mean of the two neighbours that decide it, else its own value.
    let doubled = |x2: i32, y2: i32| -> f32 {
        let (x, y) = (x2.div_euclid(2), y2.div_euclid(2));
        let e = texel(x, y);
        let (b, d, f, h) = (
            texel(x, y - 1),
            texel(x - 1, y),
            texel(x + 1, y),
            texel(x, y + 1),
        );
        let on = |t: f32| t >= 0.5;
        let (bo, d_o, fo, ho) = (on(b), on(d), on(f), on(h));
        match (x2.rem_euclid(2), y2.rem_euclid(2)) {
            (0, 0) if d_o == bo && bo != fo && d_o != ho => 0.5 * (d + b),
            (1, 0) if bo == fo && bo != d_o && fo != ho => 0.5 * (b + f),
            (0, 1) if d_o == ho && d_o != bo && ho != fo => 0.5 * (d + h),
            (1, 1) if ho == fo && d_o != ho && bo != fo => 0.5 * (h + f),
            _ => e,
        }
    };
    // Fine inside / outside: the reconstructed coverage, cut at 1/2.
    let (fw, fh) = (cw * FINE, ch * FINE);
    let mut inside = vec![false; fw * fh];
    for fy in 0..fh {
        let v = oy as f32 + (fy as f32 + 0.5) / FINE as f32 - 0.5;
        let vy = v.floor();
        let (wy, ry) = (cubic(v - vy), catmull_rom(v - vy));
        let sy = sharpen(v - vy);
        for fx in 0..fw {
            let u = ox as f32 + (fx as f32 + 0.5) / FINE as f32 - 0.5;
            let ux = u.floor();
            let (xi, yi) = (ux as i32, vy as i32);
            if look == Look::Clean {
                // re913: the doubled texels interpolated, a share
                // (`spline_share`, [`CLEAN_SPLINE`] for the fonts) by the
                // cubic B-spline (smoothing: a 16 px glyph's stair-stepped
                // curves come out round) and the rest bilinear (art: its
                // one-texel serifs and counters stay as they are), cut at
                // 1/2. On the original texels the B-spline (re872's look)
                // thinned one-texel strokes and filled joins ("blobby"),
                // and the bilinear left curves faceted and diagonals beaded.
                let (u2, v2) = (2. * u + 0.5, 2. * v + 0.5);
                let (x2, y2) = (u2.floor(), v2.floor());
                let (tx, ty) = (u2 - x2, v2 - y2);
                let (x2, y2) = (x2 as i32, y2 as i32);
                let top = doubled(x2, y2) * (1. - tx) + doubled(x2 + 1, y2) * tx;
                let bottom = doubled(x2, y2 + 1) * (1. - tx) + doubled(x2 + 1, y2 + 1) * tx;
                let linear = top * (1. - ty) + bottom * ty;
                let (wx, wy) = (cubic(tx), cubic(ty));
                let mut spline = 0.;
                for (j, wyj) in wy.iter().enumerate() {
                    let ty = y2 - 1 + j as i32;
                    for (i, wxi) in wx.iter().enumerate() {
                        spline += wyj * wxi * doubled(x2 - 1 + i as i32, ty);
                    }
                }
                // A lone texel (the dot of 'i' and 'j', a full stop) would
                // shrink to a speck under the B-spline: it keeps its own
                // square with rounded corners, the width of a one-texel
                // stem.
                let (nx, ny) = (u.round(), v.round());
                let dot = lone(nx as i32, ny as i32) && {
                    let (du, dv) = ((u - nx).abs(), (v - ny).abs());
                    let (cu, cv) = ((du - 0.25).max(0.), (dv - 0.25).max(0.));
                    du <= 0.5 && dv <= 0.5 && cu * cu + cv * cv <= 0.0625
                };
                let value = linear + (spline - linear) * spline_share;
                inside[fy * fw + fx] = dot || value >= 0.5;
                continue;
            }
            if look == Look::Pixel {
                let sx = sharpen(u - ux);
                let top = texel(xi, yi) * (1. - sx) + texel(xi + 1, yi) * sx;
                let bottom = texel(xi, yi + 1) * (1. - sx) + texel(xi + 1, yi + 1) * sx;
                // re900: the product cuts every convex corner (a lone
                // texel's most): along each axis from the nearest texel the
                // step is placed as before, and an inked texel stays inside
                // where both its axes hold it (a covered texel next to an
                // inked one is reached along either), so corners are
                // square; the bilinear still joins diagonal steps.
                let (nx, ny) = (
                    if u - ux < 0.5 { xi } else { xi + 1 },
                    if v - vy < 0.5 { yi } else { yi + 1 },
                );
                let across = texel(xi, ny) * (1. - sx) + texel(xi + 1, ny) * sx;
                let down = texel(nx, yi) * (1. - sy) + texel(nx, yi + 1) * sy;
                let square = if texel(nx, ny) >= 0.5 {
                    across.min(down)
                } else {
                    across.max(down)
                };
                inside[fy * fw + fx] = top * (1. - sy) + bottom * sy >= 0.5 || square >= 0.5;
                continue;
            }
            let (wx, rx) = (cubic(u - ux), catmull_rom(u - ux));
            let (mut s, mut r) = (0., 0.);
            for j in 0..4 {
                let ty = yi - 1 + j as i32;
                for i in 0..4 {
                    let c = texel(xi - 1 + i as i32, ty);
                    s += wy[j] * wx[i] * c;
                    r += ry[j] * rx[i] * c;
                }
            }
            // A lone texel (a dot of the Name face, say) peaks below 1/2
            // under the B-spline: the interpolating cubic, held well inside
            // its own edge, keeps such dots without bringing back its
            // wobble along longer strokes.
            inside[fy * fw + fx] = s.max(r - DOT_KEEP) >= 0.5;
        }
    }
    if look != Look::Smooth && !inside.contains(&true) {
        return None;
    }
    let outside: Vec<bool> = inside.iter().map(|i| !i).collect();
    let to_in = edt(&inside, fw, fh);
    let to_out = edt(&outside, fw, fh);
    // Signed distance in texels at each fine cell, kept at KEEP per texel.
    let signed = |i: usize| -> f32 {
        let d = if inside[i] {
            -(to_out[i].sqrt() - 0.5)
        } else {
            to_in[i].sqrt() - 0.5
        };
        d / FINE as f32
    };
    let r = FINE / KEEP;
    let (w, h) = (cw * KEEP, ch * KEEP);
    let mut d = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.;
            for j in 0..r {
                for i in 0..r {
                    sum += signed((y * r + j) * fw + x * r + i);
                }
            }
            let v = sum / (r * r) as f32 * UNIT;
            d.push(v.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16);
        }
    }
    Some(Field { ox, oy, w, h, d })
}

/// re894: a Classic glyph's stroke, edge and inks from its (luminance,
/// alpha) texels; `stroke_of` reads a texel's stroke coverage.
fn pixel_shape(
    texels: &[u8],
    tw: usize,
    th: usize,
    stroke_of: impl Fn(usize) -> f32,
    look: Look,
    spline_share: f32,
) -> Option<PixelShape> {
    let n = tw * th;
    if n == 0 || texels.len() < n * 2 {
        return None;
    }
    let stroke: Vec<f32> = (0..n).map(&stroke_of).collect();
    // Covered: at least half the bitmap's own opacity (a font's alpha is
    // one value, dithered or not; art's faint shadow texels stay out).
    let most = (0..n).map(|i| texels[i * 2 + 1]).max().unwrap_or(0);
    let covered: Vec<f32> = (0..n)
        .map(|i| {
            f32::from(u8::from(
                texels[i * 2 + 1] > 0 && texels[i * 2 + 1] >= most / 2,
            ))
        })
        .collect();
    let mean = |keep: &dyn Fn(usize) -> bool, of: &dyn Fn(usize) -> f32, or: f32| {
        let (sum, count) = (0..n)
            .filter(|i| keep(*i))
            .fold((0., 0.), |(s, c), i| (s + of(i), c + 1.));
        if count > 0. {
            sum / count
        } else {
            or
        }
    };
    let lum = |i: usize| f32::from(texels[i * 2]) / 255.;
    let alpha = mean(
        &|i| covered[i] > 0.,
        &|i| f32::from(texels[i * 2 + 1]) / 255.,
        1.,
    );
    Some(PixelShape {
        stroke: field_of(&stroke, tw, th, look, spline_share),
        outline: field_of(&covered, tw, th, look, spline_share)?,
        stroke_lum: mean(&|i| stroke[i] >= 0.99, &lum, 1.),
        edge_lum: mean(&|i| covered[i] > 0. && stroke[i] <= 0., &lum, 0.),
        alpha,
        shade: None,
    })
}

fn sharp_face(style: Style, face: &BitmapFace, look: Look) -> SharpFace {
    // re913: one edge ink for the whole Text face (some glyphs, '1' and
    // 'I', have no near-black edge texels of their own).
    let edge_ink = text_edge_ink(face.glyphs.values().filter(|g| !g.color)).unwrap_or(0.);
    let glyphs = face
        .glyphs
        .iter()
        .map(|(c, g)| {
            let per_px = [
                if g.w > 0. { f32::from(g.tw) / g.w } else { 1. },
                if g.h > 0. { f32::from(g.th) / g.h } else { 1. },
            ];
            let n = usize::from(g.tw) * usize::from(g.th);
            let shape = match look {
                Look::Pixel if g.color => {
                    let cov: Vec<f32> = (0..n).map(|i| coverage(style, g, i)).collect();
                    field_of(&cov, g.tw.into(), g.th.into(), Look::Pixel, 0.)
                        .map_or(Shape::Blank, |f| Shape::Colour(f, g.clone()))
                }
                Look::Pixel if g.texels.len() < n * 2 => Shape::Blank,
                Look::Pixel => pixel_shape(
                    &g.texels,
                    g.tw.into(),
                    g.th.into(),
                    |i| coverage(style, g, i),
                    Look::Pixel,
                    0.,
                )
                .map_or(Shape::Blank, Shape::Pixel),
                // re913: the colour gaiji are icons, not text: drawn as
                // re894's pixel look draws them.
                Look::Clean if g.color => {
                    let cov: Vec<f32> = (0..n).map(|i| coverage(style, g, i)).collect();
                    field_of(&cov, g.tw.into(), g.th.into(), Look::Pixel, 0.)
                        .map_or(Shape::Blank, |f| Shape::Colour(f, g.clone()))
                }
                Look::Clean if g.texels.len() < n * 2 => Shape::Blank,
                Look::Clean => pixel_shape(
                    &g.texels,
                    g.tw.into(),
                    g.th.into(),
                    |i| clean_coverage(style, g, i),
                    Look::Clean,
                    CLEAN_SPLINE,
                )
                .map_or(Shape::Blank, |mut p| {
                    if style.owned() == Style::Text {
                        p.edge_lum = edge_ink;
                    }
                    Shape::Clean(p)
                }),
                Look::Smooth => match field(style, g) {
                    None => Shape::Blank,
                    Some(f) if g.color => Shape::Colour(f, g.clone()),
                    Some(f) => Shape::Stroke(f),
                },
            };
            (
                *c,
                SharpGlyph {
                    advance: g.advance,
                    x: g.x,
                    y: g.y,
                    w: g.w,
                    h: g.h,
                    per_px,
                    shape,
                },
            )
        })
        .collect();
    SharpFace {
        em: face.em,
        ascent: face.ascent,
        snap: face.snap,
        look,
        glyphs,
    }
}

impl SharpFont {
    /// Rebuild both owned faces (the Engine look).
    pub fn derive(font: &OwnedFont) -> Self {
        Self::derive_look(font, Look::Smooth)
    }
    /// re894: rebuild both owned faces in `look`.
    pub fn derive_look(font: &OwnedFont, look: Look) -> Self {
        Self {
            text: sharp_face(Style::Text, &font.text, look),
            name: sharp_face(Style::Name, &font.name, look),
        }
    }
    pub(super) fn face(&self, style: Style) -> &SharpFace {
        match style.owned() {
            Style::Name => &self.name,
            _ => &self.text,
        }
    }
    /// Whether `style` has a glyph of its own (or the Text face's) for `c`.
    pub fn has(&self, style: Style, c: char) -> bool {
        self.face(style).glyphs.contains_key(&c) || self.text.glyphs.contains_key(&c)
    }
    /// The glyph for `c` in `style`, its face and scale for `size` (the
    /// owned font's fallbacks: the Text glyph at the Name line's size, a
    /// typographic stand-in, '?').
    pub(super) fn resolve(
        &self,
        style: Style,
        c: char,
        size: f32,
    ) -> Option<(&SharpFace, &SharpGlyph, f32)> {
        let own = self.face(style);
        let mut c = c;
        for _ in 0..3 {
            if let Some(g) = own.glyphs.get(&c) {
                return Some((own, g, own.scale(size)));
            }
            if style.owned() == Style::Name {
                if let Some(g) = self.text.glyphs.get(&c) {
                    let size = size * self.text.em / own.em;
                    return Some((&self.text, g, self.text.scale(size)));
                }
            }
            c = alias(c).unwrap_or('?');
        }
        None
    }
}

/// Draw one sharp glyph at scale `k` with its pen at `x` and the baseline
/// at `baseline` (both snapped to whole pixels, so 1:1 and whole multiples
/// put the client's stems on pixel boundaries).
pub(super) fn draw(
    face: &SharpFace,
    g: &SharpGlyph,
    k: f32,
    x: f32,
    baseline: f32,
    put: &mut impl FnMut(i32, i32, f32, Ink),
) {
    if !(k > 0. && k.is_finite() && x.is_finite() && baseline.is_finite()) {
        return;
    }
    let left = (x + g.x * k).round();
    let top = baseline.round() - (face.ascent - g.y) * k;
    let (f, colour) = match &g.shape {
        Shape::Blank => return,
        Shape::Stroke(f) => (f, None),
        Shape::Colour(f, image) => (f, Some(image)),
        Shape::Pixel(p) => {
            let [px_u, px_v] = g.per_px;
            draw_pixel(p, left, top, [k / px_u, k / px_v], put);
            return;
        }
        Shape::Clean(p) => {
            // re913: the exact pen (sub-pixel), so advances scale exactly.
            let [px_u, px_v] = g.per_px;
            draw_clean(
                p,
                x + g.x * k,
                top,
                [k / px_u, k / px_v],
                Some(k.max(1.)),
                put,
            );
            return;
        }
    };
    let sharp_colour = face.look != Look::Smooth;
    // The client's dark edge: one design pixel, at least one screen pixel.
    let edge = if colour.is_some() { 0. } else { k.max(1.) };
    let [px_u, px_v] = g.per_px;
    // Screen pixels per texel (for distances).
    let to_px = k / ((px_u + px_v) * 0.5);
    let reach = edge + 1.;
    let (fx0, fy0) = (f.ox as f32 / px_u * k, f.oy as f32 / px_v * k);
    let (fx1, fy1) = (
        (f.ox as f32 + (f.w / KEEP) as f32) / px_u * k,
        (f.oy as f32 + (f.h / KEEP) as f32) / px_v * k,
    );
    let x0 = (left + fx0 - reach).floor() as i32;
    let x1 = (left + fx1 + reach).ceil() as i32;
    let y0 = (top + fy0 - reach).floor() as i32;
    let y1 = (top + fy1 + reach).ceil() as i32;
    for py in y0..y1 {
        let v = (py as f32 + 0.5 - top) / k * px_v;
        for px in x0..x1 {
            let u = (px as f32 + 0.5 - left) / k * px_u;
            let d = f.at(u, v) * to_px;
            let fill = (0.5 - d).clamp(0., 1.);
            let ring = (0.5 - (d - edge)).clamp(0., 1.);
            let a = fill.max(ring);
            if a <= 0. {
                continue;
            }
            match colour {
                Some(image) => {
                    if let Some(rgb) = colour_at(image, u, v, sharp_colour) {
                        put(px, py, fill, Ink::Rgb(rgb));
                    }
                }
                None => put(px, py, a, Ink::Lum(fill / a)),
            }
        }
    }
}

/// re900: the Classic look's edge ramp, in pixels across. A pixel whose
/// centre is half a pixel inside a texel corner (every corner pixel at 2x)
/// reads the stored field up to a sixth of a pixel shallow there (the
/// bilinear of a square corner's distance rounds it), which re894's
/// one-pixel ramp drew about 0.84 covered; at whole multiples every texel
/// edge is a pixel edge, so a two-thirds ramp changes nothing else.
const PIXEL_RAMP: f32 = 2. / 3.;

/// re900: a Classic edge's coverage at `d` pixels outside it.
fn pixel_ramp(d: f32) -> f32 {
    (0.5 - d / PIXEL_RAMP).clamp(0., 1.)
}

/// re894: draw a Classic shape with its texel (0, 0) corner at pixel
/// (`left`, `top`) and `k` screen pixels per texel across and down: the
/// stroke and the bitmap's own edge, each with a short ramp
/// ([`PIXEL_RAMP`]).
fn draw_pixel(
    p: &PixelShape,
    left: f32,
    top: f32,
    k: [f32; 2],
    put: &mut impl FnMut(i32, i32, f32, Ink),
) {
    let [kx, ky] = k;
    if !(kx > 0. && ky > 0. && kx.is_finite() && ky.is_finite())
        || !(left.is_finite() && top.is_finite())
    {
        return;
    }
    let f = &p.outline;
    let to_px = (kx + ky) * 0.5;
    let edge = (0.5 * to_px).max(1.);
    let x0 = (left + f.ox as f32 * kx - 1.).floor() as i32;
    let x1 = (left + (f.ox as f32 + (f.w / KEEP) as f32) * kx + 1.).ceil() as i32;
    let y0 = (top + f.oy as f32 * ky - 1.).floor() as i32;
    let y1 = (top + (f.oy as f32 + (f.h / KEEP) as f32) * ky + 1.).ceil() as i32;
    for py in y0..y1 {
        let v = (py as f32 + 0.5 - top) / ky;
        for px in x0..x1 {
            let u = (px as f32 + 0.5 - left) / kx;
            let covered = pixel_ramp(f.at(u, v) * to_px);
            let d = p
                .stroke
                .as_ref()
                .map_or(f32::INFINITY, |s| s.at(u, v) * to_px);
            let fill = pixel_ramp(d);
            // The bitmap's edge texels are sparse where its stroke is
            // anti-aliased (a one-texel edge only in places), which reads as
            // dots once large: the edge also closes around the stroke,
            // half a texel wide (one screen pixel at least).
            let out = covered.max(pixel_ramp(d - edge));
            let a = out.max(fill);
            if a <= 0. {
                continue;
            }
            // re900: art keeps its own texels' greys where it covers (the
            // closing ring outside them is the edge ink).
            let lum = match p.shade.as_ref().and_then(|s| s.at(u, v)) {
                Some(own) => {
                    let inner = covered.max(fill);
                    (inner * own + (a - inner) * p.edge_lum) / a
                }
                None => (fill * p.stroke_lum + (a - fill) * p.edge_lum) / a,
            };
            put(px, py, a * p.alpha, Ink::Lum(lum));
        }
    }
}

/// re913: draw a [`Look::Clean`] shape with its texel (0, 0) corner at
/// pixel (`left`, `top`) (fractional: the exact pen) and `k` screen pixels
/// per texel across and down: the stroke with a one-pixel anti-aliased
/// edge and, around it, the bitmap's dark edge as an even ring `edge`
/// pixels wide (one design pixel), in the bitmap's own edge ink.
fn draw_clean(
    p: &PixelShape,
    left: f32,
    top: f32,
    k: [f32; 2],
    edge: Option<f32>,
    put: &mut impl FnMut(i32, i32, f32, Ink),
) {
    let [kx, ky] = k;
    if !(kx > 0. && ky > 0. && kx.is_finite() && ky.is_finite())
        || !(left.is_finite() && top.is_finite())
    {
        return;
    }
    let ring = edge;
    let to_px = (kx + ky) * 0.5;
    let f = match ring {
        Some(_) => p.stroke.as_ref().unwrap_or(&p.outline),
        None => &p.outline,
    };
    let reach = ring.unwrap_or(0.) + 1.;
    let x0 = (left + f.ox as f32 * kx - reach).floor() as i32;
    let x1 = (left + (f.ox as f32 + (f.w / KEEP) as f32) * kx + reach).ceil() as i32;
    let y0 = (top + f.oy as f32 * ky - reach).floor() as i32;
    let y1 = (top + (f.oy as f32 + (f.h / KEEP) as f32) * ky + reach).ceil() as i32;
    for py in y0..y1 {
        let v = (py as f32 + 0.5 - top) / ky;
        for px in x0..x1 {
            let u = (px as f32 + 0.5 - left) / kx;
            let d = p
                .stroke
                .as_ref()
                .map_or(f32::INFINITY, |s| s.at(u, v) * to_px);
            let fill = (0.5 - d).clamp(0., 1.);
            let out = match ring {
                Some(edge) if p.stroke.is_some() => (0.5 - (d - edge)).clamp(0., 1.),
                // Art's own silhouette, or a glyph that is all edge.
                _ => (0.5 - p.outline.at(u, v) * to_px).clamp(0., 1.),
            };
            let a = out.max(fill);
            if a <= 0. {
                continue;
            }
            // Art's stroke keeps its own shading (the damage digits'
            // top-to-bottom gradient) as a smooth gradient of its stroke
            // texels; a glyph's stroke is one ink. The edge is the edge ink.
            let stroke = p
                .shade
                .as_ref()
                .and_then(|s| s.at_smooth(u, v))
                .unwrap_or(p.stroke_lum);
            let lum = (fill * stroke + (a - fill) * p.edge_lum) / a;
            put(px, py, a * p.alpha, Ink::Lum(lum));
        }
    }
}

/// re894: owned HUD art drawn as text (the `pname` job labels, the
/// `dmgnum` digits: grey strokes on a darker edge) rebuilt with
/// [`Look::Pixel`], so it draws sharp at any size as the Classic font does.
#[derive(Clone, Debug, PartialEq)]
pub struct PixelArt {
    /// Texels across and down.
    pub w: usize,
    pub h: usize,
    shape: PixelShape,
    /// re913: the same art in [`Look::Clean`], drawn when magnified.
    clean: PixelShape,
}

impl PixelArt {
    /// `w` x `h` straight RGBA texels, or `None` for art that is not grey
    /// (coloured art keeps its own drawing) or has no ink.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Option<Self> {
        let n = w.checked_mul(h)?;
        if n == 0 || rgba.len() < n * 4 {
            return None;
        }
        let mut texels = Vec::with_capacity(n * 2);
        for p in rgba.as_chunks::<4>().0.iter().take(n) {
            let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            if p[3] > 0 && hi - lo > 24 {
                return None;
            }
            texels.extend([hi, p[3]]);
        }
        // Stroke coverage: from the edge's (darkest covered) luminance up
        // to the brightest.
        let most = (0..n).map(|i| texels[i * 2 + 1]).max().unwrap_or(0);
        let covered = |i: usize| texels[i * 2 + 1] > 0 && texels[i * 2 + 1] >= most / 2;
        let (edge, top) = (0..n)
            .filter(|i| covered(*i))
            .map(|i| texels[i * 2])
            .fold((255u8, 0u8), |(a, b), l| (a.min(l), b.max(l)));
        let span = f32::from(top.saturating_sub(edge)).max(1.);
        let stroke_of = |i: usize| {
            if !covered(i) || top <= edge {
                0.
            } else {
                (f32::from(texels[i * 2].saturating_sub(edge)) / span).clamp(0., 1.)
            }
        };
        // re900: the art's own greys inside what it covers.
        let shade = Shade {
            w,
            h,
            lum: (0..n)
                .map(|i| covered(i).then(|| f32::from(texels[i * 2]) / 255.))
                .collect(),
        };
        let mut shape = pixel_shape(&texels, w, h, stroke_of, Look::Pixel, 0.)?;
        shape.shade = Some(shade);
        // re913: magnified, the art is rebuilt as the Classic font is: its
        // stroke clean with its own shading as a gradient of the stroke
        // texels, inside its own silhouette in its edge ink
        // ([`Self::draw_clean`]).
        let mut clean = pixel_shape(&texels, w, h, stroke_of, Look::Clean, CLEAN_SPLINE)?;
        clean.shade = Some(Shade {
            w,
            h,
            lum: (0..n)
                .map(|i| (stroke_of(i) >= 0.5).then(|| f32::from(texels[i * 2]) / 255.))
                .collect(),
        });
        Some(Self { w, h, shape, clean })
    }
    /// The art's opacity where it covers (its alpha / 255), which
    /// [`Self::draw`]'s coverage includes.
    pub fn opacity(&self) -> f32 {
        self.shape.alpha
    }
    /// Draw the art over the pixel box (`left`, `top`, `w`, `h`); `put`
    /// receives (x, y, coverage, ink) as a glyph's draw does.
    pub fn draw(
        &self,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
        put: &mut impl FnMut(i32, i32, f32, Ink),
    ) {
        let k = [w / self.w as f32, h / self.h as f32];
        draw_pixel(&self.shape, left, top, k, put);
    }
    /// re913: [`Self::draw`], but rebuilt clean ([`Look::Clean`]: its own
    /// silhouette and shading, smooth) wherever it is magnified. For the
    /// damage digits, which rebuild cleanly. The field's job labels, their
    /// brackets and the window titles' letters (6 to 10 rows of one-texel
    /// serifs and corners) do not, so they keep [`Self::draw`]: rebuilt,
    /// a 'D' whose counter is one grey texel came out an 'O' ("RDM" read
    /// "ROM"), a '[' came out a '(' and smoothing their inside blurred them.
    pub fn draw_clean(
        &self,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
        put: &mut impl FnMut(i32, i32, f32, Ink),
    ) {
        let k = [w / self.w as f32, h / self.h as f32];
        if k[0].max(k[1]) > 1. + 1e-3 {
            draw_clean(&self.clean, left, top, k, None, put);
        } else {
            draw_pixel(&self.shape, left, top, k, put);
        }
    }
}

/// One rebuilt art by its texels' fingerprint (`None`: drawn as before).
type ArtEntry = (u64, Option<Arc<PixelArt>>);

/// re894: art rebuilt by its texels, shared (the same few labels and
/// digits are drawn every frame).
static ARTS: Mutex<Vec<ArtEntry>> = Mutex::new(Vec::new());

/// re894: [`PixelArt::from_rgba`], rebuilt once per distinct art.
pub fn pixel_art(w: usize, h: usize, rgba: &[u8]) -> Option<Arc<PixelArt>> {
    let key = fnv(rgba) ^ ((w as u64) << 48) ^ ((h as u64) << 32);
    let mut memo = ARTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, art)) = memo.iter().find(|(k, _)| *k == key) {
        return art.clone();
    }
    let art = PixelArt::from_rgba(w, h, rgba).map(Arc::new);
    if memo.len() >= 512 {
        memo.clear();
    }
    memo.push((key, art.clone()));
    art
}

/// A colour glyph's colour at texel coordinates (u, v): the alpha-weighted
/// bilinear mean of its texels (re894: `sharp`, the Classic look's
/// sharpened bilinear, which keeps each texel's colour to its square).
fn colour_at(g: &Glyph, u: f32, v: f32, sharp: bool) -> Option<[u8; 3]> {
    let (tw, th) = (i32::from(g.tw), i32::from(g.th));
    let (gx, gy) = (u - 0.5, v - 0.5);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (tx, ty) = if sharp {
        (sharpen(gx - x0), sharpen(gy - y0))
    } else {
        (gx - x0, gy - y0)
    };
    let mut sum = [0f32; 3];
    let mut weight = 0.;
    for (j, wy) in [(0, 1. - ty), (1, ty)] {
        for (i, wx) in [(0, 1. - tx), (1, tx)] {
            let x = (x0 as i32 + i).clamp(0, tw - 1);
            let y = (y0 as i32 + j).clamp(0, th - 1);
            let at = ((y * tw + x) * 4) as usize;
            let a = f32::from(g.texels[at + 3]) / 255. * wx * wy;
            for (k, s) in sum.iter_mut().enumerate() {
                *s += a * f32::from(g.texels[at + k]);
            }
            weight += a;
        }
    }
    (weight > 0.).then(|| sum.map(|s| (s / weight).round().clamp(0., 255.) as u8))
}

/// One derivation: the owned font, the look and the rebuilt font (set
/// once; a second caller waits for the first rather than deriving again).
type Derived = (Weak<OwnedFont>, Look, Arc<OnceLock<Arc<SharpFont>>>);

/// Derived fonts by owned font and look, so every painter built from the
/// same cache shares one derivation.
static DERIVED: Mutex<Vec<Derived>> = Mutex::new(Vec::new());

/// The sharp (Engine) font of `font`, derived on first use.
pub fn of(font: &Arc<OwnedFont>) -> Arc<SharpFont> {
    of_look(font, Look::Smooth)
}

/// re894: `font` rebuilt in `look`, derived on first use (each look on its
/// own, so deriving one never waits for the other).
pub fn of_look(font: &Arc<OwnedFont>, look: Look) -> Arc<SharpFont> {
    let cell = {
        let mut memo = DERIVED.lock().unwrap_or_else(|e| e.into_inner());
        memo.retain(|(w, _, _)| w.strong_count() > 0);
        let found = memo
            .iter()
            .find(|(w, l, _)| *l == look && std::ptr::eq(w.as_ptr(), Arc::as_ptr(font)))
            .map(|(_, _, cell)| cell.clone());
        found.unwrap_or_else(|| {
            let cell = Arc::new(OnceLock::new());
            memo.push((Arc::downgrade(font), look, cell.clone()));
            cell
        })
    };
    cell.get_or_init(|| Arc::new(SharpFont::derive_look(font, look)))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::{metrics_fixture, BitmapFace};

    /// A Text-like face whose 'I' is a white stem two texels wide (columns
    /// 3..5, rows 3..14) on the client's one-texel dark edge, and whose 'O'
    /// is a ring.
    fn stems() -> OwnedFont {
        let cell = |advance: f32, ink: &dyn Fn(usize, usize) -> u8| {
            let mut texels = vec![0u8; 16 * 16 * 2];
            for y in 0..16 {
                for x in 0..16 {
                    let lum = ink(x, y);
                    let edge = (0..16).any(|v: usize| {
                        (0..16).any(|u: usize| {
                            ink(u, v) > 0 && u.abs_diff(x) <= 1 && v.abs_diff(y) <= 1
                        })
                    });
                    let i = (y * 16 + x) * 2;
                    texels[i] = lum;
                    texels[i + 1] = if edge { 255 } else { 0 };
                }
            }
            Glyph {
                advance,
                x: 0.,
                y: 0.,
                w: 16.,
                h: 16.,
                tw: 16,
                th: 16,
                texels,
                color: false,
            }
        };
        let mut glyphs = HashMap::new();
        glyphs.insert(' ', cell(7., &|_, _| 0));
        glyphs.insert(
            '?',
            cell(9., &|x, y| if x == 2 && y == 8 { 255 } else { 0 }),
        );
        glyphs.insert(
            'I',
            cell(6., &|x, y| {
                if (3..5).contains(&x) && (3..14).contains(&y) {
                    255
                } else {
                    0
                }
            }),
        );
        glyphs.insert(
            'O',
            cell(11., &|x, y| {
                let (dx, dy) = (x as f32 - 5.5, y as f32 - 8.5);
                let r = (dx * dx + dy * dy).sqrt();
                if (3.0..5.2).contains(&r) {
                    255
                } else {
                    0
                }
            }),
        );
        let mut font = metrics_fixture();
        font.text = BitmapFace {
            em: 16.,
            ascent: 14.,
            snap: true,
            glyphs,
        };
        font
    }

    fn row(sharp: &SharpFont, c: char, size: f32, at_y: f32) -> Vec<(i32, f32, Ink)> {
        let (face, g, k) = sharp.resolve(Style::Text, c, size).unwrap();
        let mut out = vec![];
        let y = (at_y * k).floor() as i32;
        draw(face, g, k, 0., 14. * k, &mut |px, py, cov, ink| {
            if py == y {
                out.push((px, cov, ink));
            }
        });
        out.sort_by_key(|p| p.0);
        out
    }

    /// re872: the crisp size selection: exact sizes, whole multiples within
    /// 6 %, and the Text face never under 1:1 from 3/4 of its cell.
    #[test]
    fn crisp_scale_snaps_near_whole_multiples_only() {
        assert_eq!(crisp_scale(16., 16., true), 1.);
        assert_eq!(crisp_scale(14., 16., true), 1., "the HUD's 14 px is 1:1");
        assert_eq!(crisp_scale(15.5, 16., false), 1.);
        assert_eq!(crisp_scale(24., 16., true), 1.5, "150 %: no rounding to 2x");
        assert_eq!(crisp_scale(31., 16., true), 2.);
        assert_eq!(crisp_scale(33.5, 16., true), 2.);
        assert_eq!(crisp_scale(36., 16., true), 2.25);
        assert_eq!(crisp_scale(21., 14., false), 1.5);
        assert_eq!(crisp_scale(8., 16., true), 0.5);
        assert_eq!(crisp_scale(f32::NAN, 16., true), 0.);
        assert_eq!(crisp_scale(-3., 16., true), 0.);
    }

    /// re872: drawn sharp at every scale: a two-texel stem is 2k pixels of
    /// full white with at most one partly covered pixel per side (never a
    /// stretched bitmap's blur), inside the client's dark edge, which is a
    /// design pixel wide (one screen pixel at least).
    #[test]
    fn stems_stay_sharp_at_every_scale() {
        let sharp = SharpFont::derive(&stems());
        for size in [16., 20., 24., 32., 40., 48., 64.] {
            let k = crisp_scale(size, 16., true);
            let r = row(&sharp, 'I', size, 8.5);
            let white = r
                .iter()
                .filter(|(_, c, i)| *c > 0.99 && *i == Ink::Lum(1.))
                .count() as f32;
            let soft = r
                .iter()
                .filter(|(_, c, i)| {
                    let Ink::Lum(l) = i else { return false };
                    l * c > 0.02 && l * c < 0.98
                })
                .count();
            assert!(
                (white - 2. * k).abs() <= 1.,
                "{size}: {white} white px for a {k}x stem"
            );
            assert!(soft <= 2, "{size}: {soft} blurred px");
            // The dark edge's ink (coverage times darkness) per side.
            let dark: f32 = r
                .iter()
                .map(|(_, c, i)| match i {
                    Ink::Lum(l) => c * (1. - l),
                    Ink::Rgb(_) => 0.,
                })
                .sum();
            assert!(
                (dark - 2. * k.max(1.)).abs() <= 0.5,
                "{size}: a {dark} px edge for {k}x: {r:?}"
            );
            if k.fract() == 0. {
                // Whole multiples: the stem's sides on pixel boundaries.
                assert_eq!(soft, 0, "{size}");
                let first = r.iter().find(|(_, c, i)| *c > 0.99 && *i == Ink::Lum(1.));
                assert_eq!(first.unwrap().0, (3. * k) as i32, "{size}");
            }
        }
        // A curve keeps its hole at every scale.
        for size in [16., 24., 48.] {
            let k = crisp_scale(size, 16., true);
            let r = row(&sharp, 'O', size, 8.5);
            let centre = (5.5 * k + 0.5) as i32;
            assert!(r.iter().all(|(x, c, i)| *x != centre
                || *c < 0.01
                || matches!(i, Ink::Lum(l) if *l < 0.02)));
            assert!(r.iter().any(|(_, c, i)| *c > 0.99 && *i == Ink::Lum(1.)));
        }
    }

    /// re894: the Classic pixel look keeps the game font's sizes and draws
    /// sharp: a two-texel stem is 2k full white pixels on pixel boundaries
    /// with no soft pixel, inside the bitmap's own one-texel edge, and it
    /// is not the Engine look's smoothed shape.
    #[test]
    fn classic_pixel_look_keeps_the_bitmaps_steps_sharp() {
        let owned = stems();
        let pixel = SharpFont::derive_look(&owned, Look::Pixel);
        let smooth = SharpFont::derive(&owned);
        assert_eq!(pixel.text.scale(24.), 2., "the game font's whole cells");
        assert_eq!(pixel.text.scale(15.), 1.);
        assert_eq!(pixel.name.scale(21.), 1.5, "the Name face's exact ratio");
        for size in [32., 48., 64.] {
            let k = size / 16.;
            let r = row(&pixel, 'I', size, 8.5);
            let white: Vec<i32> = r
                .iter()
                .filter(|(_, c, i)| *c > 0.99 && matches!(i, Ink::Lum(l) if *l > 0.99))
                .map(|p| p.0)
                .collect();
            assert_eq!(white.len() as f32, 2. * k, "{size}: {r:?}");
            assert_eq!(white[0], (3. * k) as i32, "{size}");
            let soft = r.iter().filter(|(_, c, _)| *c > 0.01 && *c < 0.99).count();
            assert_eq!(soft, 0, "{size}: {r:?}");
            let dark = r
                .iter()
                .filter(|(_, c, i)| *c > 0.99 && matches!(i, Ink::Lum(l) if *l < 0.01))
                .count() as f32;
            assert_eq!(dark, 2. * k, "{size}: one texel of edge a side");
        }
        assert_ne!(row(&pixel, 'O', 48., 5.), row(&smooth, 'O', 48., 5.));
    }

    /// re900: a lone texel (the fixture's '?') draws as a full square at
    /// whole multiples, its corners no longer cut: k x k pixels of full
    /// white coverage (re894 drew them about 0.8; the square corners alone
    /// still drew 0.84, the shorter ramp alone 0.97).
    #[test]
    fn a_lone_texel_keeps_its_square_corners() {
        let pixel = SharpFont::derive_look(&stems(), Look::Pixel);
        for size in [32f32, 48.] {
            let (face, g, k) = pixel.resolve(Style::Text, '?', size).unwrap();
            let mut white = vec![];
            draw(face, g, k, 0., 14. * k, &mut |px, py, cov, ink| {
                if matches!(ink, Ink::Lum(l) if l > 0.99) && cov > 0.99 {
                    white.push((px, py));
                }
            });
            assert_eq!(white.len() as f32, k * k, "{size}: {white:?}");
            let xs: Vec<i32> = white.iter().map(|p| p.0).collect();
            assert_eq!(
                xs.iter().max().unwrap() - xs.iter().min().unwrap() + 1,
                k as i32
            );
        }
    }

    /// re900: art keeps its own greys: a mid-grey texel inside the stroke
    /// (a job digit's counter, a damage digit's shading) draws at its own
    /// grey at 2x, not the stroke's flat ink, and the bright ones stay
    /// bright.
    #[test]
    fn pixel_art_keeps_its_own_shading() {
        let mut rgba = vec![0u8; 6 * 6 * 4];
        for y in 1..5 {
            for x in 1..5 {
                let v = match (x, y) {
                    (3, 3) => 120,
                    (2..4, 2..4) => 220,
                    _ => 40,
                };
                rgba[(y * 6 + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let art = PixelArt::from_rgba(6, 6, &rgba).unwrap();
        let mut at = HashMap::new();
        art.draw(0., 0., 12., 12., &mut |px, py, cov, ink| {
            if let Ink::Lum(l) = ink {
                at.insert((px, py), (cov, l));
            }
        });
        // Texel (3, 3) is pixels 6..8; texel (2, 2) is 4..6.
        for p in [(6, 6), (7, 7)] {
            let (cov, l) = at[&p];
            assert!(cov > 0.99 && (l - 120. / 255.).abs() < 0.02, "{p:?}: {l}");
        }
        for p in [(4, 4), (5, 5)] {
            let (_, l) = at[&p];
            assert!((l - 220. / 255.).abs() < 0.02, "{p:?}: {l}");
        }
    }

    /// re894: grey HUD art (job labels, damage digits) is rebuilt and drawn
    /// sharp at any box size; coloured art is left to its own drawing.
    #[test]
    fn pixel_art_draws_grey_art_sharp_at_any_size() {
        // A 6x6 grey square stroke (2..4) on a darker one-texel edge.
        let mut rgba = vec![0u8; 6 * 6 * 4];
        for y in 1..5 {
            for x in 1..5 {
                let v = if (2..4).contains(&x) && (2..4).contains(&y) {
                    200
                } else {
                    40
                };
                rgba[(y * 6 + x) * 4..][..4].copy_from_slice(&[v, v, v, 128]);
            }
        }
        let art = PixelArt::from_rgba(6, 6, &rgba).unwrap();
        assert!((art.opacity() - 128. / 255.).abs() < 1e-3);
        for k in [1.5f32, 2.5, 3.] {
            let mut white = 0;
            let mut soft = 0;
            art.draw(0., 0., 6. * k, 6. * k, &mut |_, _, c, ink| {
                let full = c > art.opacity() - 0.01;
                if full && matches!(ink, Ink::Lum(l) if l > 0.75) {
                    white += 1;
                } else if !full {
                    soft += 1;
                }
            });
            let side = 2. * k;
            assert!(
                (white as f32 - side * side).abs() <= 4. * side,
                "{k}: {white}"
            );
            assert!(soft as f32 <= 4. * (4. * k + 2.), "{k}: {soft} soft px");
        }
        rgba[(2 * 6 + 2) * 4..][..3].copy_from_slice(&[220, 40, 40]);
        assert!(PixelArt::from_rgba(6, 6, &rgba).is_none(), "coloured art");
        assert!(
            PixelArt::from_rgba(6, 6, &[0; 6 * 6 * 4]).is_none(),
            "no ink"
        );
    }

    /// re872: the sharp font keeps every owned glyph and its metrics (layouts
    /// measure the same at 1:1); blank glyphs and spaces draw nothing.
    #[test]
    fn metrics_and_glyph_set_are_the_owned_fonts() {
        let owned = metrics_fixture();
        let sharp = SharpFont::derive(&owned);
        for (style, a, b) in [
            (Style::Text, &owned.text, &sharp.text),
            (Style::Name, &owned.name, &sharp.name),
        ] {
            assert_eq!((a.em, a.ascent, a.snap), (b.em, b.ascent, b.snap));
            assert_eq!(a.glyphs.len(), b.glyphs.len());
            for (c, g) in &a.glyphs {
                let s = &b.glyphs[c];
                assert_eq!(
                    (s.advance, s.x, s.y, s.w, s.h),
                    (g.advance, g.x, g.y, g.w, g.h)
                );
                assert!(sharp.has(style, *c));
            }
        }
        // Printable ASCII and the gaiji resolve to glyphs of their own.
        for c in (' '..='~').chain('\u{E01F}'..='\u{E028}') {
            assert!(sharp.has(Style::Text, c), "{c:?}");
        }
        let (_, g, _) = sharp.resolve(Style::Text, ' ', 16.).unwrap();
        assert_eq!(g.shape, Shape::Blank);
        // Unknown characters fall back like the owned font: a stand-in or '?'.
        let (_, g, _) = sharp.resolve(Style::Text, '—', 16.).unwrap();
        assert_eq!(g.advance, owned.text.glyphs[&'-'].advance);
        let (_, g, _) = sharp.resolve(Style::Text, '\u{4E00}', 16.).unwrap();
        assert_eq!(g.advance, owned.text.glyphs[&'?'].advance);
    }

    /// re872: a colour icon's outline comes from its (D3D, 0x80 = opaque,
    /// dithered) alpha and its pixels take the icon's colours, solid.
    #[test]
    fn colour_icons_draw_solid_in_their_own_colours() {
        let mut texels = vec![0u8; 8 * 8 * 4];
        for y in 2..6 {
            for x in 2..6 {
                let a = if (x + y) % 2 == 0 { 0x76 } else { 0x87 };
                texels[(y * 8 + x) * 4..][..4].copy_from_slice(&[200, 40, 10, a]);
            }
        }
        let g = Glyph {
            advance: 8.,
            x: 0.,
            y: 0.,
            w: 8.,
            h: 8.,
            tw: 8,
            th: 8,
            texels,
            color: true,
        };
        let face = SharpFace {
            em: 16.,
            ascent: 8.,
            snap: true,
            look: Look::Smooth,
            glyphs: HashMap::new(),
        };
        let shape = match field(Style::Text, &g) {
            Some(f) => Shape::Colour(f, g.clone()),
            None => panic!("ink"),
        };
        let sg = SharpGlyph {
            advance: 8.,
            x: 0.,
            y: 0.,
            w: 8.,
            h: 8.,
            per_px: [1., 1.],
            shape,
        };
        for k in [1., 1.5, 2., 3.] {
            let mut solid = 0;
            let mut any = 0;
            draw(&face, &sg, k, 0., 8. * k, &mut |_, _, c, ink| {
                assert_eq!(ink, Ink::Rgb([200, 40, 10]));
                any += 1;
                solid += (c > 0.99) as i32;
            });
            let side = (4. * k) as i32;
            assert!((solid - side * side).abs() <= 4 * side, "{k}: {solid}");
            assert!(any <= (side + 2) * (side + 2), "{k}: {any}");
        }
    }

    /// re913: Classic (game) magnified is rebuilt clean: a two-texel stem
    /// carries 2k pixels of stroke at every scale and sub-pixel pen (one
    /// weight along a line, no rounding to whole pixels), inside an even
    /// dark edge.
    #[test]
    fn clean_stems_keep_one_weight_at_every_scale_and_pen() {
        let sharp = SharpFont::derive_look(&stems(), Look::Clean);
        for k in [1.5f32, 2., 2.5, 3.] {
            let (face, g, kk) = sharp.resolve(Style::Text, 'I', 16. * k).unwrap();
            assert_eq!(kk, k);
            for pen in [0., 0.25, 0.5, 0.75] {
                let y = (8.5 * k).floor() as i32;
                let (mut stroke, mut edge) = (0., 0.);
                draw(face, g, k, pen, 14. * k, &mut |_, py, cov, ink| {
                    if py == y {
                        let Ink::Lum(l) = ink else { panic!() };
                        stroke += cov * l;
                        edge += cov * (1. - l);
                    }
                });
                assert!((stroke - 2. * k).abs() < 0.12, "{k} {pen}: {stroke}");
                assert!((edge - 2. * k).abs() < 0.3, "{k} {pen}: edge {edge}");
            }
        }
    }

    /// re913: a one-texel diagonal (a 45-degree staircase in the bitmap)
    /// drawn at 3x is a straight anti-aliased stroke: its left edge moves
    /// about 3 px a row of texels, a pixel at a time, never in 3 px stair
    /// steps as the pixel look kept them; a lone texel keeps its square.
    #[test]
    fn clean_diagonals_have_no_stair_steps() {
        let mut font = stems();
        let template = font.text.glyphs[&'?'].clone();
        let mut diagonal = template.clone();
        diagonal.texels.iter_mut().for_each(|t| *t = 0);
        for i in 2..12usize {
            let at = (i * 16 + i) * 2;
            diagonal.texels[at] = 255;
            diagonal.texels[at + 1] = 255;
        }
        font.text.glyphs.insert('\\', diagonal);
        let sharp = SharpFont::derive_look(&font, Look::Clean);
        let (face, g, k) = sharp.resolve(Style::Text, '\\', 48.).unwrap();
        assert_eq!(k, 3.);
        let mut fill = HashMap::new();
        draw(face, g, k, 0., 42., &mut |px, py, cov, ink| {
            let Ink::Lum(l) = ink else { panic!() };
            fill.insert((px, py), cov * l);
        });
        let left = |py: i32| (0..48).find(|px| fill.get(&(*px, py)).is_some_and(|f| *f >= 0.5));
        let rows: Vec<i32> = (12..30).filter_map(left).collect();
        assert_eq!(rows.len(), 18);
        for w in rows.windows(2) {
            assert!((0..=2).contains(&(w[1] - w[0])), "{rows:?}");
        }
        // The lone '?' texel (2, 8): about a 3x3 block of stroke at 3x.
        let (face, g, k) = sharp.resolve(Style::Text, '?', 48.).unwrap();
        let mut solid = 0;
        draw(face, g, k, 0., 42., &mut |_, _, cov, ink| {
            if matches!(ink, Ink::Lum(l) if cov * l >= 0.9) {
                solid += 1;
            }
        });
        assert!((5..=9).contains(&solid), "{solid}");
    }

    /// re913: art drawn clean (the damage digits) magnified is
    /// rebuilt clean: a one-texel diagonal is a straight stroke at 3x (no
    /// 3 px stair steps), and a stroke's own top-to-bottom shading is a
    /// smooth gradient, not texel bands.
    #[test]
    fn tall_pixel_art_is_rebuilt_clean_with_its_shading() {
        let mut rgba = vec![0u8; 16 * 16 * 4];
        let mut put = |x: usize, y: usize, v: u8| {
            rgba[(y * 16 + x) * 4..][..4].copy_from_slice(&[v, v, v, 128]);
        };
        for i in 2..14i32 {
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                put((i + dx) as usize, (i + dy) as usize, 40);
            }
        }
        for i in 2..14usize {
            put(i, i, 100 + 10 * i as u8);
        }
        let art = PixelArt::from_rgba(16, 16, &rgba).unwrap();
        let mut fill = HashMap::new();
        art.draw_clean(0., 0., 48., 48., &mut |px, py, cov, ink| {
            let Ink::Lum(l) = ink else { panic!() };
            fill.insert((px, py), (cov, l));
        });
        let bright = |p: &(f32, f32)| p.0 > art.opacity() * 0.5 && p.1 > 0.4;
        let rows: Vec<i32> = (9..39)
            .filter_map(|py| (0..48).find(|px| fill.get(&(*px, py)).is_some_and(bright)))
            .collect();
        assert!(rows.len() >= 24, "{rows:?}");
        for w in rows.windows(2) {
            assert!((0..=2).contains(&(w[1] - w[0])), "{rows:?}");
        }
        // Brighter down the stroke (past its rounded end), in small steps.
        let lum: Vec<f32> = (9..39)
            .filter_map(|py| {
                (0..48)
                    .filter_map(|px| fill.get(&(px, py)).filter(|p| bright(p)).map(|p| p.1))
                    .reduce(f32::max)
            })
            .collect();
        for w in lum[3..].windows(2) {
            assert!(w[1] >= w[0] - 0.02 && w[1] - w[0] < 0.08, "{lum:?}");
        }
    }
}
