//! re858: the title logo's subtitle.
//!
//! The owned logo (the lobby `loby1win` art and the title key art) carries
//! "O N L I N E" between two rules under FINAL FANTASY XI. This engine plays
//! offline, so that lettering is cleared from the owned texels at load and
//! [`SUBTITLE`] is painted in its place: letter-spaced serif capitals in the
//! owned lettering's own fill and edge colours, between the owned rules
//! resampled shorter, so their blue-to-pale fade still runs toward the text.
//!
//! The band is found in the owned texels (two long rules with lettering
//! between them and clear rows above and below), never assumed. Spacing,
//! proportions and the fallback colours are authored engine policy.
use crate::{font::Face, hud::Canvas, skin::over_pixel};

/// The subtitle, in spaced capitals like the owned "ONLINE".
pub const SUBTITLE: &str = "TEARS OF ALTANA : OFFLINE";

/// Texels whose alpha is above this are lettering or rule.
const INK: u8 = 8;
/// Authored: the subtitle's cap height as a share of the owned lettering
/// rows (the longer text is set a little smaller than "ONLINE").
const CAP_SHARE: f32 = 0.68;
/// Authored letter spacing, in ems: preferred and narrowest.
const TRACKING: f32 = 0.36;
const TRACKING_MIN: f32 = 0.14;
/// Authored: a shortened rule keeps at least this share of the band.
const MIN_BAR: f32 = 0.15;
/// Authored: space between a rule and the text, in lettering rows (the owned
/// gap is about 0.8).
const GAP: f32 = 0.8;

/// A straight-RGBA texel block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The subtitle band found in (or authored for) a logo image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subtitle {
    /// The cleared box (x0, y0, x1, y1), ends exclusive, in source texels.
    pub band: (u32, u32, u32, u32),
    /// Rows of the rules (y0, y1), end exclusive.
    pub bar_rows: (u32, u32),
    /// Rows of the lettering (y0, y1), end exclusive.
    pub text_rows: (u32, u32),
    /// The left and right rules as found, outer ends at the band's edges.
    pub bars: [Block; 2],
    /// Lettering fill and dark edge (straight RGBA; alpha = mean opacity).
    pub fill: [u8; 4],
    pub edge: [u8; 4],
}

/// Texel-to-window mapping of the logo image (axis aligned).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    pub ox: f32,
    pub oy: f32,
    pub sx: f32,
    pub sy: f32,
}
impl Map {
    fn x(&self, u: f32) -> f32 {
        self.ox + u * self.sx
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.sy
    }
}

/// Where the subtitle lands in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Font size (px) and letter spacing (px).
    pub size: f32,
    pub tracking: f32,
    /// Pen start and the text's advance width (no trailing spacing).
    pub x: f32,
    pub width: f32,
    pub baseline: f32,
    /// Window x spans of the left and right rules.
    pub left: (f32, f32),
    pub right: (f32, f32),
    /// Window y span of the rules.
    pub bar_y: (f32, f32),
}

fn runs(rgba: &[u8], stride: u32, y: u32, x0: u32, x1: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut start = None;
    for x in x0..=x1 {
        let on = x < x1 && rgba[((y * stride + x) * 4 + 3) as usize] > INK;
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                out.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Finds the subtitle band inside `rect` (x, y, w, h) of an RGBA image
/// `stride` texels wide: the lowest rows holding a long rule at each side
/// with lettering in the gap between, and clear rows above and below.
pub fn find(rgba: &[u8], stride: u32, rect: (u32, u32, u32, u32)) -> Option<Subtitle> {
    let (rx, ry, rw, rh) = rect;
    if rw < 64 || rh < 8 || rgba.len() < ((ry + rh) * stride * 4) as usize || rx + rw > stride {
        return None;
    }
    let (rx1, ry1) = (rx + rw, ry + rh);
    let ink = |x: u32, y: u32| rgba[((y * stride + x) * 4 + 3) as usize] > INK;
    let long = rw / 8;
    let mid = rx + rw / 2;
    let rule_row = |y: u32| {
        let r = runs(rgba, stride, y, rx, rx1);
        let (a, b) = (*r.first()?, *r.last()?);
        (r.len() >= 2 && a.1 - a.0 >= long && b.1 - b.0 >= long && a.1 <= mid && b.0 >= mid)
            .then_some((a, b))
    };
    let by1 = (ry..ry1).rev().find(|&y| rule_row(y).is_some())? + 1;
    let mut by0 = by1 - 1;
    while by0 > ry && rule_row(by0 - 1).is_some() {
        by0 -= 1;
    }
    let (mut l, mut r) = ((u32::MAX, 0), (u32::MAX, 0));
    for y in by0..by1 {
        let (a, b) = rule_row(y)?;
        l = (l.0.min(a.0), l.1.max(a.1));
        r = (r.0.min(b.0), r.1.max(b.1));
    }
    if r.0 <= l.1 + 8 {
        return None;
    }
    let gap_ink = |y: u32| (l.1..r.0).any(|x| ink(x, y));
    let mut ty0 = by0;
    while ty0 > ry && gap_ink(ty0 - 1) {
        ty0 -= 1;
    }
    let mut ty1 = by1;
    while ty1 < ry1 && gap_ink(ty1) {
        ty1 += 1;
    }
    let rows: Vec<u32> = (ty0..ty1).filter(|&y| gap_ink(y)).collect();
    let (ty0, ty1) = (*rows.first()?, *rows.last()? + 1);
    let band = (l.0, ty0.min(by0), r.1, ty1.max(by1));
    let clear = |y: u32| (band.0..band.2).all(|x| !ink(x, y));
    if band.1 == ry || band.3 >= ry1 || !clear(band.1 - 1) || !clear(band.3) {
        return None;
    }
    let (th, bh) = (ty1 - ty0, by1 - by0);
    if th < bh || th > bh * 4 {
        return None;
    }
    // The lettering sits centred between the rules.
    let cols: Vec<u32> = (l.1..r.0)
        .filter(|&x| (ty0..ty1).any(|y| ink(x, y)))
        .collect();
    let centre = (cols.first()? + cols.last()? + 1) as i64;
    if (centre - i64::from(band.0 + band.2)).abs() > i64::from(band.2 - band.0) / 10 {
        return None;
    }
    // Fill (light) and edge (dark) colours of the owned lettering.
    let mut light = [0u64; 5];
    let mut dark = [0u64; 5];
    for y in ty0..ty1 {
        for &x in &cols {
            let p = &rgba[((y * stride + x) * 4) as usize..][..4];
            if p[3] <= INK {
                continue;
            }
            let lum = (u32::from(p[0]) * 2 + u32::from(p[1]) * 5 + u32::from(p[2])) / 8;
            let acc = if lum >= 160 {
                &mut light
            } else if lum <= 64 {
                &mut dark
            } else {
                continue;
            };
            for k in 0..3 {
                acc[k] += u64::from(p[k]) * u64::from(p[3]);
            }
            acc[3] += u64::from(p[3]);
            acc[4] += 1;
        }
    }
    let mean = |a: [u64; 5]| -> [u8; 4] {
        if a[4] == 0 {
            return [0; 4];
        }
        [
            (a[0] / a[3]) as u8,
            (a[1] / a[3]) as u8,
            (a[2] / a[3]) as u8,
            (a[3] / a[4]) as u8,
        ]
    };
    if light[4] == 0 {
        return None;
    }
    let block = |x0: u32, x1: u32| Block {
        width: x1 - x0,
        height: bh,
        rgba: (by0..by1)
            .flat_map(|y| {
                rgba[((y * stride + x0) * 4) as usize..((y * stride + x1) * 4) as usize]
                    .iter()
                    .copied()
            })
            .collect(),
    };
    Some(Subtitle {
        band,
        bar_rows: (by0, by1),
        text_rows: (ty0, ty1),
        bars: [block(l.0, l.1), block(r.0, r.1)],
        fill: mean(light),
        edge: mean(dark),
    })
}

/// Clears the band's texels (lettering and rules) from the image.
pub fn clear(rgba: &mut [u8], stride: u32, s: &Subtitle) {
    let (x0, y0, x1, y1) = s.band;
    for y in y0..y1 {
        rgba[((y * stride + x0) * 4) as usize..((y * stride + x1) * 4) as usize].fill(0);
    }
}

/// Authored stand-in when no owned logo is loaded: the owned band's
/// proportions, blue-to-pale rules and the fallback title's colour.
pub fn authored() -> Subtitle {
    const W: u32 = 300;
    const H: u32 = 16;
    let rule = |mirror: bool| {
        let mut rgba = Vec::with_capacity((W * H * 4) as usize);
        for y in 0..H {
            for x in 0..W {
                let t = if mirror { W - 1 - x } else { x } as f32 / (W - 1) as f32;
                let edge = y == 0 || y == H - 1;
                let (blue, pale) = ([62., 92., 168.], [222., 230., 242.]);
                let c: [f32; 3] = std::array::from_fn(|k| blue[k] + (pale[k] - blue[k]) * t);
                let (c, a) = if edge {
                    ([235., 240., 250.], 150)
                } else {
                    (c, 235)
                };
                rgba.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, a]);
            }
        }
        Block {
            width: W,
            height: H,
            rgba,
        }
    };
    Subtitle {
        band: (0, 0, 909, 25),
        bar_rows: (3, 3 + H),
        text_rows: (0, 25),
        bars: [rule(false), rule(true)],
        fill: [190, 198, 222, 255],
        edge: [10, 11, 18, 140],
    }
}

/// Cap height of `face` per pixel of font size (rasterised 'H').
fn cap_ratio(face: &Face) -> f32 {
    let size = 100.;
    let (mut top, mut bottom) = (i32::MAX, i32::MIN);
    face.scaled(size).draw('H', 0., size, |_, y, cov, _| {
        if cov > 0.5 {
            top = top.min(y);
            bottom = bottom.max(y + 1);
        }
    });
    if bottom > top {
        (bottom - top) as f32 / size
    } else {
        0.7
    }
}

/// Lays the subtitle out over the band: centred text, rules shortened to
/// leave an authored gap either side.
pub fn place(face: &Face, s: &Subtitle, map: Map, text: &str) -> Option<Layout> {
    let n = text.chars().count();
    if n == 0 || map.sx <= 0. || map.sy <= 0. {
        return None;
    }
    let (bx0, bx1) = (map.x(s.band.0 as f32), map.x(s.band.2 as f32));
    let rows = (s.text_rows.1 - s.text_rows.0) as f32 * map.sy;
    let gap = rows * GAP;
    let room = (bx1 - bx0) * (1. - 2. * MIN_BAR) - 2. * gap;
    let mut size = rows * CAP_SHARE / cap_ratio(face);
    let advance = |size: f32| -> f32 { text.chars().map(|c| face.scaled(size).advance(c)).sum() };
    let spaces = (n - 1) as f32;
    let mut tracking = TRACKING * size;
    let mut width = advance(size) + tracking * spaces;
    if width > room {
        tracking = ((room - advance(size)) / spaces).max(TRACKING_MIN * size);
        width = advance(size) + tracking * spaces;
    }
    if width > room {
        let k = room / width;
        size *= k;
        tracking *= k;
        width = advance(size) + tracking * spaces;
    }
    if size < 1. {
        return None;
    }
    let x = (bx0 + bx1 - width) / 2.;
    let centre = map.y((s.text_rows.0 + s.text_rows.1) as f32 / 2.);
    let cap = cap_ratio(face) * size;
    Some(Layout {
        size,
        tracking,
        x,
        width,
        baseline: (centre + cap / 2.).round(),
        left: (bx0, x - gap),
        right: (x + width + gap, bx1),
        bar_y: (map.y(s.bar_rows.0 as f32), map.y(s.bar_rows.1 as f32)),
    })
}

fn gained(c: [u8; 4], gain: u32) -> [f32; 4] {
    let g = |v: u8| (u32::from(v) * gain / 10).min(255) as f32;
    [g(c[0]), g(c[1]), g(c[2]), f32::from(c[3]) / 255.]
}

/// Paints the subtitle (rules and lettering) for a logo drawn with `map`;
/// `gain` (tenths) is the RGB gain the logo itself is drawn with.
pub fn paint(
    canvas: &mut Canvas,
    face: &Face,
    s: &Subtitle,
    map: Map,
    gain: u32,
) -> Option<Layout> {
    let l = place(face, s, map, SUBTITLE)?;
    let (y0, y1) = (
        l.bar_y.0.round(),
        l.bar_y.1.round().max(l.bar_y.0.round() + 1.),
    );
    for (bar, span) in s.bars.iter().zip([l.left, l.right]) {
        let (x0, x1) = (span.0.round(), span.1.round());
        if x1 <= x0 || x0 < 0. || y0 < 0. {
            continue;
        }
        crate::title::blit(
            canvas,
            &bar.rgba,
            bar.width,
            (0, 0, bar.width, bar.height),
            crate::game::Rect {
                x: x0 as u32,
                y: y0 as u32,
                w: (x1 - x0) as u32,
                h: (y1 - y0) as u32,
            },
            gain,
        );
    }
    // Lettering: coverage into a mask, a one-pixel dark edge around it, then
    // fill and edge composited together over the canvas.
    let scaled = face.scaled(l.size);
    let pad = 3;
    let mx0 = l.x.floor() as i32 - pad;
    let my0 = (l.baseline - scaled.ascent()).floor() as i32 - pad;
    let mw = (l.width.ceil() as i32 + 2 * pad).max(1) as usize;
    let mh = ((scaled.ascent() - scaled.descent()).ceil() as i32 + 2 * pad).max(1) as usize;
    let mut mask = vec![0f32; mw * mh];
    let mut pen = l.x;
    for c in SUBTITLE.chars() {
        scaled.draw(c, pen.round(), l.baseline, |px, py, cov, _| {
            let (x, y) = (px - mx0, py - my0);
            if x >= 0 && y >= 0 && (x as usize) < mw && (y as usize) < mh {
                let m = &mut mask[y as usize * mw + x as usize];
                *m = (*m + cov).min(1.);
            }
        });
        pen += scaled.advance(c) + l.tracking;
    }
    let (fill, edge) = (gained(s.fill, gain), gained(s.edge, gain));
    for y in 0..mh {
        for x in 0..mw {
            let f = mask[y * mw + x];
            let mut o = f;
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < mw && (ny as usize) < mh {
                    o = o.max(mask[ny as usize * mw + nx as usize]);
                }
            }
            let (fa, ea) = (fill[3] * f, edge[3] * (1. - f) * o);
            let a = fa + ea;
            if a <= 0.004 {
                continue;
            }
            let (cx, cy) = (mx0 + x as i32, my0 + y as i32);
            if cx < 0 || cy < 0 || cx >= canvas.width as i32 || cy >= canvas.height as i32 {
                continue;
            }
            let rgb: [u8; 3] =
                std::array::from_fn(|k| ((fill[k] * fa + edge[k] * ea) / a).round() as u8);
            let at = ((cy as u32 * canvas.width + cx as u32) * 4) as usize;
            let under = canvas.pixels[at..at + 4].try_into().unwrap();
            let over = [rgb[0], rgb[1], rgb[2], (a.min(1.) * 255.).round() as u8];
            canvas.pixels[at..at + 4].copy_from_slice(&over_pixel(under, over));
        }
    }
    Some(l)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn font() -> Option<Face> {
        [
            "/usr/share/fonts/truetype/liberation2/LiberationSerif-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .and_then(|b| Face::from_bytes(b).ok())
    }

    /// A 200x60 image shaped like the owned band: rules at x 10..70 and
    /// 130..190 on rows 40..46, lettering at x 80..120, rows 38..49, and
    /// something else (the logo) above row 30.
    pub(crate) fn image() -> Vec<u8> {
        let mut px = vec![0u8; 200 * 60 * 4];
        let mut put = |x: u32, y: u32, c: [u8; 4]| {
            px[((y * 200 + x) * 4) as usize..][..4].copy_from_slice(&c);
        };
        for y in 0..30 {
            for x in 30..170 {
                put(x, y, [90, 120, 200, 200]);
            }
        }
        for y in 40..46 {
            for x in (10..70).chain(130..190) {
                put(x, y, [100, 130, 200, 136]);
            }
        }
        for y in 38..49 {
            for x in 80..120 {
                let edge = y == 38 || y == 48 || x == 80 || x == 119;
                let c = if edge {
                    [8, 8, 8, 119]
                } else {
                    [255, 255, 255, 136]
                };
                if x % 8 < 5 {
                    put(x, y, c);
                }
            }
        }
        px
    }

    #[test]
    fn finds_and_clears_the_band_only() {
        let mut px = image();
        let s = find(&px, 200, (0, 0, 200, 60)).expect("band");
        assert_eq!(s.band, (10, 38, 190, 49));
        assert_eq!(s.bar_rows, (40, 46));
        assert_eq!(s.text_rows, (38, 49));
        assert_eq!((s.bars[0].width, s.bars[1].width), (60, 60));
        assert_eq!(&s.fill[..3], &[255, 255, 255]);
        assert_eq!(s.fill[3], 136);
        assert!(s.edge[0] < 20 && s.edge[3] == 119);
        clear(&mut px, 200, &s);
        let alpha = |x: u32, y: u32| px[((y * 200 + x) * 4 + 3) as usize];
        assert!((38..49).all(|y| (0..200).all(|x| alpha(x, y) == 0)));
        assert_eq!(alpha(100, 10), 200, "the logo above stays");
        // Nothing left to find once cleared.
        assert!(find(&px, 200, (0, 0, 200, 60)).is_none());
    }

    #[test]
    fn refuses_art_without_a_clean_band() {
        let mut px = image();
        // Ink touching the band from above: not a separable subtitle.
        px[((37 * 200 + 50) * 4 + 3) as usize] = 255;
        assert!(find(&px, 200, (0, 0, 200, 60)).is_none());
        assert!(find(&[0; 200 * 60 * 4], 200, (0, 0, 200, 60)).is_none());
        assert!(
            find(&image(), 200, (0, 0, 300, 60)).is_none(),
            "rect too wide"
        );
    }

    #[test]
    fn layout_is_centred_and_rules_clear_the_text() {
        let Some(face) = font() else {
            return;
        };
        let s = authored();
        // The owned band at the lobby logo's scale for 1280x720 and 1920x1080.
        for (sx, ox) in [(0.608, 208.), (0.912, 312.), (2.0, 10.)] {
            let map = Map {
                ox,
                oy: 300.,
                sx,
                sy: sx,
            };
            let l = place(&face, &s, map, SUBTITLE).unwrap();
            let (bx0, bx1) = (map.x(0.), map.x(909.));
            let mid = (bx0 + bx1) / 2.;
            assert!((l.x + l.width / 2. - mid).abs() < 0.01, "centred");
            assert!(
                l.left.0 == bx0 && l.right.1 == bx1,
                "rules keep their outer ends"
            );
            assert!(l.left.1 < l.x && l.right.0 > l.x + l.width, "no overlap");
            let bar = (bx1 - bx0) * MIN_BAR;
            assert!(l.left.1 - l.left.0 >= bar - 0.01 && l.right.1 - l.right.0 >= bar - 0.01);
            assert!((l.left.1 - l.left.0 - (l.right.1 - l.right.0)).abs() < 0.01);
            assert!(l.tracking >= TRACKING_MIN * l.size - 0.01);
            // Cap height in proportion to the band at every scale.
            let cap = cap_ratio(&face) * l.size;
            assert!(cap <= 25. * sx && cap > 10. * sx, "{cap} at {sx}");
            assert!(l.baseline > l.bar_y.0 && l.baseline - cap < l.bar_y.1);
        }
    }

    #[test]
    fn paints_rules_and_text_inside_the_band() {
        let Some(face) = font() else {
            return;
        };
        let s = authored();
        let mut canvas = Canvas {
            width: 640,
            height: 80,
            pixels: [10, 11, 18, 255].repeat(640 * 80),
        };
        let map = Map {
            ox: 20.,
            oy: 20.,
            sx: 0.66,
            sy: 0.66,
        };
        let l = paint(&mut canvas, &face, &s, map, 10).unwrap();
        let px = |x: f32, y: f32| {
            let o = ((y as u32 * 640 + x as u32) * 4) as usize;
            <[u8; 4]>::try_from(&canvas.pixels[o..o + 4]).unwrap()
        };
        let mid_y = (l.bar_y.0 + l.bar_y.1) / 2.;
        // Rules: blue at the outer end, pale near the text.
        let outer = px(l.left.0 + 1., mid_y);
        let inner = px(l.left.1 - 2., mid_y);
        assert!(outer[2] > outer[0] + 40, "{outer:?}");
        assert!(inner[0] > outer[0] + 60, "{inner:?}");
        // Between a rule's end and the text: untouched backdrop.
        assert_eq!(px((l.left.1 + l.x) / 2., mid_y), [10, 11, 18, 255]);
        // Lettering is drawn: something bright inside the text span.
        let lit = (l.x as u32..(l.x + l.width) as u32)
            .flat_map(|x| (20..60).map(move |y| (x, y)))
            .filter(|&(x, y)| px(x as f32, y as f32)[0] > 150)
            .count();
        assert!(lit > 50, "{lit}");
        // Nothing painted past the band.
        assert_eq!(px(map.x(909.) + 2., mid_y), [10, 11, 18, 255]);
    }
}
