//! re908: the "Engine (sharp)" text font: real outline glyphs rasterised at
//! the exact on-screen pixel size, with a dark outline and drop shadow drawn
//! at screen resolution (what a modern game shows), instead of an enlarged
//! or traced copy of the client's bitmap font.
//!
//! **Font.** Fira Sans Condensed 4.203 (SIL Open Font License 1.1; the
//! unmodified files are in `crates/ui/fonts/` with `OFL.txt`, and embedded
//! here so the game never depends on system fonts). Chosen by measuring the
//! owned faces (re908 survey): FFXI's window text is a plain condensed sans
//! (lower-case advance 0.77 of the cap height including its one-pixel dark
//! edge; Fira Sans Condensed 0.68 + the outline = 0.77), and FF14's UI is a
//! humanist sans with strong condensed numerals. Cuts: Regular for window
//! text ([`Style::Text`]), Medium Italic for the HUD and name-plate face
//! ([`Style::Name`], the client's `fontshp` is italic) and SemiBold for heavy
//! HUD figures ([`Style::Figure`]); re912: with Figure style = Italic the
//! figures take SemiBold Italic and the plain HUD figures
//! ([`Style::Numeral`], otherwise the Regular cut) Italic.
//!
//! **Size.** A request keeps the owned face's line (em, ascent, the Engine
//! [`super::sharp::crisp_scale`]), so layouts measure as with the Engine font
//! before; the outline font is scaled so its cap height is the owned face's
//! (11 of 16 for text, 8.6 of 14 for names) times that scale, rounded to whole
//! pixels, so flat tops, the baseline and every glyph of one size share the
//! same pixel rows. Glyphs are rasterised from the outlines at that final
//! size (never small and stretched).
//!
//! **Stems and spacing.** re910: a glyph is drawn at its exact pen to an
//! eighth of a pixel (one raster per pen phase), so the font's advances and
//! kerning ([`kern`], from its GPOS `kern` pairs) set the letter gaps, not
//! the rounding of each pen; then it is nudged at most 3/8 px (upright cuts)
//! or 1/8 px (the italic, whose slanted stems never land on pixel columns)
//! to the offset that leaves the fewest part-covered pixels (its vertical
//! stems on pixel boundaries: hinted-looking). re908 rounded every pen to a
//! whole pixel and then nudged up to 3/8 px, so neighbouring gaps differed
//! by up to 1.75 px ("rea ch", "disengage s"). Advances scale linearly with
//! the size (the nominal cap height, not the rounded one), so a line laid
//! out at the design size and drawn at the screen's keeps its spacing.
//!
//! **Outline and shadow.** Drawn as their own pass from the glyph's coverage
//! at four samples per pixel: the outline is everything within `r` pixels of
//! the ink (exact Euclidean distance, so its thickness is even all round), the
//! shadow that outline shape offset down and right at partial opacity; the
//! fill is blended over them in linear light (gamma 2.2), so light text on
//! its dark outline keeps its true weight.
//!
//! **Digits** are tabular (every digit the widest digit's advance, each
//! centred in it), so changing numbers never shift.
//!
//! **Cache.** Every glyph raster is kept per (cut, character, size, outline
//! width); nothing is rasterised again for a glyph already drawn at that
//! size.
use super::{Ink, Style};
use ab_glyph::{point, Font, FontRef, GlyphId, OutlinedGlyph, PxScaleFactor};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

static REGULAR: &[u8] = include_bytes!("../../fonts/FiraSansCondensed-Regular.otf");
static SEMIBOLD: &[u8] = include_bytes!("../../fonts/FiraSansCondensed-SemiBold.otf");
static MEDIUM_ITALIC: &[u8] = include_bytes!("../../fonts/FiraSansCondensed-MediumItalic.otf");
/// re910: the italic of the figure cut, for the italic HUD figures and
/// damage numbers variant ([`use_italic_figures`]; not chosen by default).
static SEMIBOLD_ITALIC: &[u8] = include_bytes!("../../fonts/FiraSansCondensed-SemiBoldItalic.otf");
/// re912: the italic of the text cut, for the plain HUD figures
/// ([`Style::Numeral`]) with Figure style = Italic.
static ITALIC: &[u8] = include_bytes!("../../fonts/FiraSansCondensed-Italic.otf");
/// re910: every cut's bytes, in [`Cut`] order.
const CUTS: [&[u8]; 5] = [REGULAR, SEMIBOLD, MEDIUM_ITALIC, SEMIBOLD_ITALIC, ITALIC];

/// re910: whether [`Style::Figure`] draws the italic figure cut. Off by
/// default; re912: Settings > Interface > Figure style chooses it (the
/// capture tools also take `FFXI_CAPTURE_ITALIC_FIGURES=1`).
static ITALIC_FIGURES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// re910: draw the HUD figures and damage numbers in the italic figure cut
/// (`true`) or upright (`false`, the default). re912: a change moves
/// [`super::generation`], so painters that keep a canvas repaint.
pub fn use_italic_figures(on: bool) {
    if ITALIC_FIGURES.swap(on, std::sync::atomic::Ordering::AcqRel) != on {
        super::GENERATION.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

/// re912: whether the italic figure cut is chosen ([`use_italic_figures`]).
pub fn italic_figures() -> bool {
    ITALIC_FIGURES.load(std::sync::atomic::Ordering::Acquire)
}

/// Cap height of each owned face's light stroke as a fraction of its line
/// (em), its dark edge outside it as the outline is: the Text face's
/// capitals are 11 px of its 16 px cell, the Name face's 8.6 of 14 (19 of
/// its 23 texels to 11 px, measured from the owned cache, re908).
const CAP_TEXT: f32 = 11. / 16.;
const CAP_NAME: f32 = 8.6 / 14.;
/// The drop shadow's opacity.
const SHADOW: f32 = 0.45;
/// Display gamma used to blend the fill over its outline.
const GAMMA: f32 = 2.2;
/// Sideways nudges tried per glyph, in eighths of a pixel (re910: around
/// the exact pen, not a rounded one; an eighth at most in the italic).
const NUDGES_UPRIGHT: [i8; 7] = [0, -1, 1, -2, 2, -3, 3];
const NUDGES_ITALIC: [i8; 3] = [0, -1, 1];
/// Most cached glyph rasters before the cache is emptied (re910: one per
/// pen phase too).
const MAX_CACHED: usize = 65_536;

/// One cut of the bundled font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cut {
    Regular,
    SemiBold,
    MediumItalic,
    /// re910: the italic figure variant ([`use_italic_figures`]).
    SemiBoldItalic,
    /// re912: the plain figures' italic ([`Style::Numeral`] with
    /// [`use_italic_figures`]).
    Italic,
}

impl Cut {
    /// The cut drawn for a face style.
    pub fn of(style: Style) -> Self {
        match style {
            Style::Text => Self::Regular,
            Style::Name => Self::MediumItalic,
            Style::Figure if italic_figures() => Self::SemiBoldItalic,
            Style::Figure => Self::SemiBold,
            // re912: upright it is the text cut itself (byte-identical).
            Style::Numeral if italic_figures() => Self::Italic,
            Style::Numeral => Self::Regular,
        }
    }
    fn index(self) -> usize {
        self as usize
    }
    fn nudges(self) -> &'static [i8] {
        match self {
            Self::MediumItalic | Self::SemiBoldItalic | Self::Italic => &NUDGES_ITALIC,
            Self::Regular | Self::SemiBold => &NUDGES_UPRIGHT,
        }
    }
}

/// The owned face's cap height per em for `style`.
pub fn cap_per_em(style: Style) -> f32 {
    match style {
        Style::Name => CAP_NAME,
        Style::Text | Style::Figure | Style::Numeral => CAP_TEXT,
    }
}

/// The bundled cuts and what is measured from them once.
pub struct Fonts {
    faces: [FontRef<'static>; 5],
    /// Cap height ('H') in font units.
    cap: [f32; 5],
    /// The widest digit's advance in font units.
    digit: [f32; 5],
    /// re910: each cut's GPOS table and its `kern` feature's lookups.
    gpos: [Option<(ttf_parser::opentype_layout::LayoutTable<'static>, Vec<u16>)>; 5],
}

/// The bundled font (parsed on first use; the bytes are always present).
pub fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let faces = CUTS.map(|b| FontRef::try_from_slice(b).expect("bundled font parses"));
        let cap = std::array::from_fn(|i| {
            let f = &faces[i];
            f.outline(f.glyph_id('H'))
                // ab_glyph's unscaled bounds keep the top in `min.y`.
                .map_or(f.ascent_unscaled() * 0.7, |o| {
                    o.bounds.min.y.max(o.bounds.max.y)
                })
        });
        let digit = std::array::from_fn(|i| {
            let f = &faces[i];
            ('0'..='9')
                .map(|c| f.h_advance_unscaled(f.glyph_id(c)))
                .fold(0., f32::max)
        });
        let gpos = CUTS.map(|b| {
            let face = ttf_parser::Face::parse(b, 0).ok()?;
            let table = face.tables().gpos?;
            let mut lookups: Vec<u16> = table
                .features
                .into_iter()
                .filter(|f| f.tag == ttf_parser::Tag::from_bytes(b"kern"))
                .flat_map(|f| f.lookup_indices.into_iter())
                .collect();
            lookups.sort_unstable();
            lookups.dedup();
            Some((table, lookups))
        });
        Fonts {
            faces,
            cap,
            digit,
            gpos,
        }
    })
}

impl Fonts {
    fn face(&self, cut: Cut) -> &FontRef<'static> {
        &self.faces[cut.index()]
    }
    /// The glyph for `c`, `None` when the font lacks it (the caller falls
    /// back to the owned font's path).
    pub fn glyph(&self, cut: Cut, c: char) -> Option<GlyphId> {
        let id = self.face(cut).glyph_id(c);
        (id.0 != 0).then_some(id)
    }
    /// Whether `c` is drawn from the outline font.
    pub fn has(&self, cut: Cut, c: char) -> bool {
        self.glyph(cut, c).is_some()
    }
    /// re910: the pair adjustment between `a` and `b` in font units (the
    /// GPOS `kern` feature's pair lookups: the first matching subtable of
    /// each lookup, summed over the lookups).
    fn kern_units(&self, cut: Cut, a: GlyphId, b: GlyphId) -> f32 {
        use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
        let Some((table, lookups)) = &self.gpos[cut.index()] else {
            return 0.;
        };
        let (a, b) = (ttf_parser::GlyphId(a.0), ttf_parser::GlyphId(b.0));
        let mut sum = 0i32;
        for &i in lookups {
            let Some(lookup) = table.lookups.get(i) else {
                continue;
            };
            for sub in lookup.subtables.into_iter::<PositioningSubtable>() {
                let PositioningSubtable::Pair(pair) = sub else {
                    continue;
                };
                let first = match pair {
                    PairAdjustment::Format1 { coverage, sets } => coverage
                        .get(a)
                        .and_then(|i| sets.get(i))
                        .and_then(|set| set.get(b))
                        .map(|(v, _)| v.x_advance),
                    PairAdjustment::Format2 {
                        coverage,
                        classes,
                        matrix,
                    } => coverage
                        .contains(a)
                        .then(|| matrix.get((classes.0.get(a), classes.1.get(b))))
                        .flatten()
                        .map(|(v, _)| v.x_advance),
                };
                if let Some(v) = first {
                    sum += i32::from(v);
                    break;
                }
            }
        }
        sum as f32
    }
}

/// re910: the kerning between `a` and `b` in `cut` at `s` in pixels (the
/// font's GPOS pairs; digits keep their tabular advance and take none).
pub fn kern(cut: Cut, a: char, b: char, s: Size) -> f32 {
    if a.is_ascii_digit() || b.is_ascii_digit() {
        return 0.;
    }
    type Pairs = HashMap<(Cut, char, char), f32>;
    static MEMO: OnceLock<Mutex<Pairs>> = OnceLock::new();
    let memo = MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (cut, a, b);
    if let Some(k) = memo.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return k * s.advance_unit;
    }
    let f = fonts();
    let k = match (f.glyph(cut, a), f.glyph(cut, b)) {
        (Some(x), Some(y)) => f.kern_units(cut, x, y),
        _ => 0.,
    };
    let mut map = memo.lock().unwrap_or_else(|e| e.into_inner());
    if map.len() >= MAX_CACHED {
        map.clear();
    }
    map.insert(key, k);
    k * s.advance_unit
}

/// Size of one drawing of a cut: pixels per font unit and the outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Pixels per font unit (the glyphs: a whole-pixel cap height).
    pub unit: f32,
    /// re910: pixels per font unit of the advances and kerning: the
    /// nominal size, linear in the scale (a line laid out at one size and
    /// drawn at another keeps its spacing).
    pub advance_unit: f32,
    /// Outline width in pixels.
    pub ring: f32,
    /// Extra advance per glyph (room for the outline, as the client's own
    /// advances include its dark edge).
    pub track: f32,
}

/// The drawing size for `style` at scale `k` (the owned face's line
/// scale) on a face of line height `em`.
pub fn size(style: Style, em: f32, k: f32) -> Size {
    size_in(Cut::of(style), style, em, k)
}

/// [`size`] for a given cut (re912: the tests compare the figure cuts
/// without the process-wide choice).
fn size_in(cut: Cut, style: Style, em: f32, k: f32) -> Size {
    let f = fonts();
    let nominal = cap_per_em(style) * em * k;
    // Whole-pixel cap heights (flat tops and the baseline on pixel rows).
    let cap = if nominal >= 4. {
        nominal.round()
    } else {
        nominal.max(0.5)
    };
    let unit = cap / f.cap[cut.index()].max(1.);
    let advance_unit = nominal.max(0.5) / f.cap[cut.index()].max(1.);
    // The client's dark edge is one design pixel (one at 1:1), drawn in
    // quarter pixels so it scales evenly with the text.
    let ring = ((k * 4.).round() / 4.).max(1.);
    Size {
        unit,
        advance_unit,
        ring,
        track: ring,
    }
}

/// The advance of `c` in `cut` at `s`; digits are tabular.
pub fn advance(cut: Cut, c: char, s: Size) -> Option<f32> {
    let f = fonts();
    let id = f.glyph(cut, c)?;
    let units = if c.is_ascii_digit() {
        f.digit[cut.index()]
    } else {
        f.face(cut).h_advance_unscaled(id)
    };
    Some(units * s.advance_unit + s.track)
}

/// One glyph's pixels: straight coverage and ink luminance, relative to a
/// whole-pixel pen and baseline.
#[derive(Debug)]
pub struct Raster {
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    /// (coverage, luminance) per pixel, row-major, 0..255.
    pub px: Vec<[u8; 2]>,
}

/// (cut, character, size, outline, pen phase in eighths of a pixel).
type Key = (Cut, char, u32, u32, u8);

fn cache() -> &'static Mutex<HashMap<Key, Arc<Raster>>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<Raster>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Glyphs rasterised since start (for tests and the frame-cost probe).
static RASTERISED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many glyph rasters have been made (each once per cut, character,
/// size and outline).
pub fn rasterised() -> u64 {
    RASTERISED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The raster of `c` in `cut` at `s` for a pen `phase` eighths of a pixel
/// right of a whole pixel (cached).
pub fn raster(cut: Cut, c: char, s: Size, phase: u8) -> Option<Arc<Raster>> {
    let phase = phase.min(SX as u8 - 1);
    let key = (cut, c, s.unit.to_bits(), s.ring.to_bits(), phase);
    if let Some(r) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(r.clone());
    }
    let r = Arc::new(make(cut, c, s, phase)?);
    RASTERISED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut map = cache().lock().unwrap_or_else(|e| e.into_inner());
    if map.len() >= MAX_CACHED {
        map.clear();
    }
    // Another thread may have made the same raster meanwhile: keep the first.
    Some(map.entry(key).or_insert(r).clone())
}

/// Draw `c` with its pen at `x` (to an eighth of a pixel, re910) and its
/// baseline at `baseline` (snapped to a whole pixel). `false` when the font
/// lacks `c`.
pub fn draw(
    cut: Cut,
    c: char,
    s: Size,
    x: f32,
    baseline: f32,
    put: &mut impl FnMut(i32, i32, f32, Ink),
) -> bool {
    if !(x.is_finite() && baseline.is_finite()) {
        return fonts().has(cut, c);
    }
    let (whole, phase) = pen(x);
    let Some(r) = raster(cut, c, s, phase) else {
        return false;
    };
    let (ox, oy) = (whole + r.left, baseline.round() as i32 + r.top);
    for y in 0..r.h {
        for xx in 0..r.w {
            let [cov, lum] = r.px[y * r.w + xx];
            if cov > 0 {
                put(
                    ox + xx as i32,
                    oy + y as i32,
                    f32::from(cov) / 255.,
                    Ink::Lum(f32::from(lum) / 255.),
                );
            }
        }
    }
    true
}

/// re910: a pen as a whole pixel and a phase in eighths of a pixel.
pub fn pen(x: f32) -> (i32, u8) {
    let eighths = (f64::from(x) * SX as f64).round() as i64;
    (
        eighths.div_euclid(SX as i64) as i32,
        eighths.rem_euclid(SX as i64) as u8,
    )
}

/// Samples per pixel across (stems are placed in eighths of a pixel).
const SX: usize = 8;
/// Samples per pixel down.
const SY: usize = 4;

/// The glyph's ink as a sample mask (SX x SY samples per pixel) over a box
/// whose corner is a whole pixel: (left px, top px, w px, h px, mask).
struct Mask {
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    inside: Vec<bool>,
}

impl Mask {
    fn at(&self, x: isize, y: isize) -> bool {
        let (gw, gh) = ((self.w * SX) as isize, (self.h * SY) as isize);
        x >= 0 && y >= 0 && x < gw && y < gh && self.inside[y as usize * gw as usize + x as usize]
    }
}

/// The ink of `id` at `unit` px per font unit, its origin at (`ox`, 0) px,
/// sampled SX x SY per pixel (a sample is inside when the outline covers
/// half of it), with `pad` empty pixels around.
fn mask(face: &FontRef<'static>, id: GlyphId, unit: f32, ox: f32, pad: i32) -> Option<Mask> {
    let outline = face.outline(id)?;
    let glyph = id.with_scale_and_position(1., point(ox * SX as f32, 0.));
    let g = OutlinedGlyph::new(
        glyph,
        outline,
        PxScaleFactor {
            horizontal: unit * SX as f32,
            vertical: unit * SY as f32,
        },
    );
    let b = g.px_bounds();
    let (bw, bh) = (b.width() as usize, b.height() as usize);
    if bw == 0 || bh == 0 || bw > 1 << 14 || bh > 1 << 13 {
        return None;
    }
    let (bx, by) = (b.min.x as i32, b.min.y as i32);
    let left = bx.div_euclid(SX as i32) - pad;
    let top = by.div_euclid(SY as i32) - pad;
    let right = (bx + bw as i32).div_euclid(SX as i32) + 1 + pad;
    let bottom = (by + bh as i32).div_euclid(SY as i32) + 1 + pad;
    let (w, h) = ((right - left) as usize, (bottom - top) as usize);
    let gw = w * SX;
    let mut inside = vec![false; gw * h * SY];
    let (ox0, oy0) = (bx - left * SX as i32, by - top * SY as i32);
    g.draw(|x, y, c| {
        if c >= 0.5 {
            let (gx, gy) = (ox0 + x as i32, oy0 + y as i32);
            inside[gy as usize * gw + gx as usize] = true;
        }
    });
    Some(Mask {
        left,
        top,
        w,
        h,
        inside,
    })
}

/// Widen (`m` > 0) or narrow (`m` < 0) every horizontal run of ink by `m`
/// samples in all, half on each side (the odd sample on the right):
/// vertical stems change width, nothing moves up or down.
fn morph(mask: &mut Mask, m: i32) {
    if m == 0 {
        return;
    }
    let gw = mask.w * SX;
    let n = m.unsigned_abs() as usize;
    let (left, right) = (n / 2, n - n / 2);
    for row in mask.inside.chunks_mut(gw) {
        let src = row.to_vec();
        for (x, out) in row.iter_mut().enumerate() {
            *out = if m > 0 {
                // A run [a, b] becomes [a - left, b + right].
                let (a, b) = (x.saturating_sub(right), (x + left).min(gw - 1));
                src[a..=b].iter().any(|v| *v)
            } else {
                // A run [a, b] becomes [a + left, b - right].
                x >= left && x + right < gw && src[x - left..=x + right].iter().all(|v| *v)
            };
        }
    }
}

/// Fill coverage per pixel with the mask moved `n` samples right.
fn fill(mask: &Mask, n: isize) -> Vec<f32> {
    let mut out = vec![0f32; mask.w * mask.h];
    for py in 0..mask.h {
        for px in 0..mask.w {
            let mut k = 0;
            for sy in 0..SY {
                for sx in 0..SX {
                    let (x, y) = ((px * SX + sx) as isize - n, (py * SY + sy) as isize);
                    k += usize::from(mask.at(x, y));
                }
            }
            out[py * mask.w + px] = k as f32 / (SX * SY) as f32;
        }
    }
    out
}

/// The move in samples (the pen `phase` plus at most the cut's nudge) that
/// leaves the fewest part-covered pixels, preferring the exact pen.
fn nudge(mask: &Mask, phase: u8, nudges: &[i8]) -> isize {
    let phase = isize::from(phase);
    let mut best = (f32::MAX, phase);
    for &n in nudges {
        let cov = fill(mask, phase + n as isize);
        let soft: f32 = cov.iter().map(|c| c * (1. - c)).sum();
        let ink: f32 = cov.iter().sum::<f32>().max(1e-3);
        let score = soft / ink + 0.02 * f32::from(n.unsigned_abs());
        if score < best.0 - 1e-4 {
            best = (score, phase + n as isize);
        }
    }
    best.1
}

/// re908: the stem width (px) of `cut` at `unit`: the 'l' stem's width
/// across its middle row.
fn stem(face: &FontRef<'static>, unit: f32) -> Option<f32> {
    let m = mask(face, face.glyph_id('l'), unit, 0., 0)?;
    let gw = m.w * SX;
    let gh = m.h * SY;
    let row = &m.inside[(gh / 2) * gw..(gh / 2 + 1) * gw];
    let n = row.iter().filter(|v| **v).count();
    (n > 0).then_some(n as f32 / SX as f32)
}

/// re908: samples to widen (or narrow) the stems by so the
/// reference stem comes out a whole number of pixels (at least one), as a
/// hinter would; per cut and size.
fn stem_morph(cut: Cut, unit: f32) -> i32 {
    static MEMO: OnceLock<Mutex<HashMap<(Cut, u32), i32>>> = OnceLock::new();
    let memo = MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (cut, unit.to_bits());
    if let Some(m) = memo.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return *m;
    }
    let m = stem(fonts().face(cut), unit).map_or(0, |w| {
        let goal = w.round().max(1.);
        // In whole samples (1/8 px), at most half a pixel either way.
        ((goal - w) * SX as f32)
            .round()
            .clamp(-(SX as f32) / 2., SX as f32 / 2.) as i32
    });
    memo.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, m);
    m
}

/// Squared distance transform of one line (Felzenszwalb), samples `step`
/// apart.
fn edt_line(f: &[f64], d: &mut [f64], v: &mut [usize], z: &mut [f64], step: f64) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let s2 = step * step;
    let mut k = 0;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let fq = f[q] + (q * q) as f64 * s2;
        let mut s;
        loop {
            let p = v[k];
            s = (fq - (f[p] + (p * p) as f64 * s2)) / (2. * s2 * (q as f64 - p as f64));
            // z[0] is -inf, so k never passes below 0.
            if s <= z[k] {
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        let dq = (q as f64 - p as f64) * step;
        *out = dq * dq + f[p];
    }
}

/// Distance in pixels from each sample of a `gw` x `gh` grid (SX x SY
/// samples per pixel) to the nearest inside sample.
fn distance(inside: &[bool], gw: usize, gh: usize) -> Vec<f32> {
    let (dx, dy) = (1. / SX as f64, 1. / SY as f64);
    // Farther than any distance in the box, small enough to stay exact.
    let far = ((gw as f64 * dx + gh as f64 * dy) + 1.).powi(2) * 4.;
    let mut g: Vec<f64> = inside.iter().map(|&i| if i { 0. } else { far }).collect();
    let n = gw.max(gh);
    let (mut f, mut d) = (vec![0f64; n], vec![0f64; n]);
    let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
    for x in 0..gw {
        for y in 0..gh {
            f[y] = g[y * gw + x];
        }
        edt_line(&f[..gh], &mut d[..gh], &mut v, &mut z, dy);
        for y in 0..gh {
            g[y * gw + x] = d[y];
        }
    }
    for y in 0..gh {
        f[..gw].copy_from_slice(&g[y * gw..(y + 1) * gw]);
        edt_line(&f[..gw], &mut d[..gw], &mut v, &mut z, dx);
        g[y * gw..(y + 1) * gw].copy_from_slice(&d[..gw]);
    }
    g.iter().map(|v| v.sqrt() as f32).collect()
}

fn make(cut: Cut, c: char, s: Size, phase: u8) -> Option<Raster> {
    let f = fonts();
    let face = f.face(cut);
    let id = f.glyph(cut, c)?;
    if !(s.unit > 0. && s.unit.is_finite() && (0. ..=64.).contains(&s.ring)) {
        return None;
    }
    // Tabular digits sit centred in the widest digit's advance.
    let centre = if c.is_ascii_digit() {
        (f.digit[cut.index()] - face.h_advance_unscaled(id)) * s.unit / 2.
    } else {
        0.
    };
    let shadow = (s.ring * 0.75).round().max(1.) as usize;
    // Room for the pen phase and nudge (under 1.25 px) besides the ring.
    let pad = s.ring.ceil() as i32 + 3 + shadow as i32;
    let Some(mut m) = mask(face, id, s.unit, centre, pad) else {
        // A blank glyph (space): advance only.
        return Some(Raster {
            left: 0,
            top: 0,
            w: 0,
            h: 0,
            px: Vec::new(),
        });
    };
    morph(&mut m, stem_morph(cut, s.unit));
    // Place the stems on pixel boundaries, then work on the moved mask.
    let n = nudge(&m, phase, cut.nudges());
    let cov = fill(&m, n);
    let (gw, gh) = (m.w * SX, m.h * SY);
    let mut moved = vec![false; gw * gh];
    for y in 0..gh {
        for x in 0..gw {
            moved[y * gw + x] = m.at(x as isize - n, y as isize);
        }
    }
    let dist = distance(&moved, gw, gh);
    // Outline coverage per pixel: the mean of its samples, each inside the
    // ring up to `ring` px from the ink with a one-sample ramp.
    let mut ring = vec![0f32; m.w * m.h];
    for py in 0..m.h {
        for px in 0..m.w {
            let mut sum = 0.;
            for sy in 0..SY {
                let row = (py * SY + sy) * gw + px * SX;
                for sx in 0..SX {
                    sum += ((s.ring - dist[row + sx]) * SX as f32 + 0.5).clamp(0., 1.);
                }
            }
            ring[py * m.w + px] = sum / (SX * SY) as f32;
        }
    }
    let (w, h) = (m.w, m.h);
    let mut px = vec![[0u8; 2]; w * h];
    for y in 0..h {
        for x in 0..w {
            let fill = cov[y * w + x];
            let o = ring[y * w + x].max(fill);
            let sh = if x >= shadow && y >= shadow {
                ring[(y - shadow) * w + (x - shadow)] * SHADOW
            } else {
                0.
            };
            let dark = o + sh * (1. - o);
            let a = dark.max(fill);
            if a <= 0.5 / 255. {
                continue;
            }
            // The fill over its outline in linear light.
            let lum = (fill / a).clamp(0., 1.).powf(1. / GAMMA);
            px[y * w + x] = [(a * 255.).round() as u8, (lum * 255.).round() as u8];
        }
    }
    Some(Raster {
        left: m.left,
        top: m.top,
        w,
        h,
        px,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The extents of `text` drawn right-aligned to `right` on baseline 100:
    /// (fill left, fill right, fill top, fill bottom, any coverage right),
    /// the fill being the light, mostly covered pixels.
    fn right_aligned(cut: Cut, s: Size, text: &str, right: f32) -> [i32; 5] {
        let w: f32 = text.chars().map(|c| advance(cut, c, s).unwrap()).sum();
        let mut x = right - w;
        let mut e = [i32::MAX, i32::MIN, i32::MAX, i32::MIN, i32::MIN];
        for c in text.chars() {
            draw(cut, c, s, x, 100., &mut |px, py, cov, ink| {
                let Ink::Lum(l) = ink else { return };
                e[4] = e[4].max(px);
                if cov > 0.5 && l > 0.5 {
                    e[0] = e[0].min(px);
                    e[1] = e[1].max(px);
                    e[2] = e[2].min(py);
                    e[3] = e[3].max(py);
                }
            });
            x += advance(cut, c, s).unwrap();
        }
        e
    }

    /// re912: the italic figures (Figure style = Italic) keep tabular
    /// digits, stand on the same whole-pixel baseline and cap line as the
    /// upright ones, and a right-aligned italic figure ends where the
    /// upright one does: its fill never passes the pen's end, and its
    /// faint edge (outline and shadow) reaches at most one pixel past the
    /// upright figures' own furthest edge, whatever the last digit. Both
    /// pairs: the heavy figures ([`Style::Figure`], SemiBold / SemiBold
    /// Italic) and the plain ones ([`Style::Numeral`], Regular / Italic).
    #[test]
    fn italic_figures_keep_widths_baselines_and_right_edges() {
        for (style, upright, italic) in [
            (Style::Figure, Cut::SemiBold, Cut::SemiBoldItalic),
            (Style::Numeral, Cut::Regular, Cut::Italic),
        ] {
            for k in [1., 1.25, 1.5, 1.875, 2., 2.5] {
                let up = size_in(upright, style, 16., k);
                let it = size_in(italic, style, 16., k);
                let a: Vec<f32> = ('0'..='9')
                    .map(|c| advance(italic, c, it).unwrap())
                    .collect();
                assert!(a.iter().all(|v| (v - a[0]).abs() < 1e-4), "{a:?}");
                let up_w = advance(upright, '0', up).unwrap();
                assert!((a[0] - up_w).abs() < 0.03 * up_w, "{} vs {up_w}", a[0]);
                for right in [200., 200.375, 200.75] {
                    let edge = f32::ceil(right) as i32;
                    let lasts = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '%', '/'];
                    let up_far = lasts
                        .iter()
                        .map(|l| right_aligned(upright, up, &format!("12{l}"), right)[4])
                        .max()
                        .unwrap();
                    for last in lasts {
                        let text = format!("12{last}");
                        let u = right_aligned(upright, up, &text, right);
                        let i = right_aligned(italic, it, &text, right);
                        // The baseline and cap line, on digits with flat
                        // feet (round digits overshoot by phase; the
                        // font's '7' dips 14 units below the line).
                        if "124".contains(last) {
                            assert_eq!((i[2], i[3]), (u[2], u[3]), "rows {text} {style:?} {k}");
                        }
                        assert!(i[1] < edge, "fill past the end: {text} {style:?} {k} {i:?}");
                        assert!(
                            i[4] <= up_far + 1,
                            "{text} {style:?} {k}: {i:?} vs {up_far}"
                        );
                    }
                }
            }
        }
    }

    /// re912: upright, the plain figures are the text itself: the same cut
    /// and size as [`Style::Text`], so every pixel is unchanged.
    #[test]
    fn upright_numerals_are_the_text_cut() {
        assert!(!italic_figures());
        assert_eq!(Cut::of(Style::Numeral), Cut::of(Style::Text));
        for k in [1., 1.5, 2., 2.7] {
            let (a, b) = (size(Style::Numeral, 16., k), size(Style::Text, 16., k));
            assert_eq!(
                (a.unit, a.advance_unit, a.ring, a.track),
                (b.unit, b.advance_unit, b.ring, b.track)
            );
        }
    }

    fn white_run(r: &Raster, row: usize) -> Vec<usize> {
        // Lengths of the runs of fully lit, fully covered pixels on a row.
        let mut runs = Vec::new();
        let mut n = 0;
        for x in 0..r.w {
            let [c, l] = r.px[row * r.w + x];
            if c == 255 && l >= 250 {
                n += 1;
            } else if n > 0 {
                runs.push(n);
                n = 0;
            }
        }
        if n > 0 {
            runs.push(n);
        }
        runs
    }

    #[test]
    fn the_bundled_cuts_parse_and_cover_latin() {
        let f = fonts();
        for cut in [
            Cut::Regular,
            Cut::SemiBold,
            Cut::MediumItalic,
            Cut::SemiBoldItalic,
            Cut::Italic,
        ] {
            for c in (' '..='~').chain("éüßÀ…".chars()) {
                assert!(f.has(cut, c), "{cut:?} {c:?}");
            }
            assert!(!f.has(cut, '\u{E01F}'), "gaiji fall back");
        }
    }

    #[test]
    fn digits_are_tabular_and_cap_heights_whole_pixels() {
        for k in [1., 1.25, 1.5, 2., 2.7] {
            let s = size(Style::Text, 16., k);
            let a: Vec<f32> = ('0'..='9')
                .map(|c| advance(Cut::Regular, c, s).unwrap())
                .collect();
            assert!(a.iter().all(|v| (v - a[0]).abs() < 1e-4), "{a:?}");
            let cap = s.unit * fonts().cap[0];
            assert!((cap - cap.round()).abs() < 1e-3, "cap {cap} at {k}");
        }
    }

    /// The same glyph at the same size draws the same pixels wherever the
    /// pen is (whole pixels), and it is rasterised once.
    #[test]
    fn a_glyph_is_rasterised_once_per_size() {
        let s = size(Style::Name, 14., 1.75);
        let a = raster(Cut::MediumItalic, 'Q', s, 2).unwrap();
        let before = rasterised();
        let b = raster(Cut::MediumItalic, 'Q', s, 2).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert!(rasterised() >= before);
        let mut p1 = Vec::new();
        draw(Cut::MediumItalic, 'Q', s, 10.25, 30.4, &mut |x, y, c, _| {
            p1.push((x - 10, y - 30, c))
        });
        let mut p2 = Vec::new();
        draw(Cut::MediumItalic, 'Q', s, 52.25, 7.6, &mut |x, y, c, _| {
            p2.push((x - 52, y - 8, c))
        });
        assert_eq!(p1, p2);
    }

    /// Stems: the 'l' stem is whole lit pixels with an outline of even
    /// width (the same dark run on both sides) at seven of the eight pen
    /// phases (re910: the nudge stays within 3/8 px of the exact pen).
    #[test]
    fn stems_are_whole_pixels_with_an_even_outline() {
        for k in [1., 1.5, 2., 3.] {
            let s = size(Style::Text, 16., k);
            let crisp = (0..8u8)
                .filter(|p| {
                    let r = raster(Cut::Regular, 'l', s, *p).unwrap();
                    white_run(&r, r.h / 2).len() == 1
                })
                .count();
            assert!(crisp >= 7, "crisp at {crisp} of 8 phases at {k}");
            let r = raster(Cut::Regular, 'l', s, 0).unwrap();
            let mid = r.h / 2;
            let runs = white_run(&r, mid);
            assert_eq!(runs.len(), 1, "one stem at {k}: {runs:?}");
            // Partial pixels beside the lit run: at most one each side.
            let row = &r.px[mid * r.w..(mid + 1) * r.w];
            let lit: Vec<usize> = (0..r.w)
                .filter(|x| row[*x][1] >= 250 && row[*x][0] == 255)
                .collect();
            let (a, b) = (lit[0], *lit.last().unwrap());
            let soft = |x: usize| row[x][1] > 8 && row[x][1] < 250;
            let soft_left = (0..a).filter(|x| soft(*x)).count();
            let soft_right = (b + 1..r.w).filter(|x| soft(*x)).count();
            assert!(
                soft_left + soft_right <= 2,
                "soft stem edge at {k}: {row:?}"
            );
            // The dark outline either side: covered, dark pixels.
            let dark = |x: usize| row[x][0] >= 128 && row[x][1] <= 8;
            let dl = (0..a)
                .rev()
                .take_while(|x| dark(*x) || soft(*x))
                .filter(|x| dark(*x))
                .count();
            let dr = (b + 1..r.w)
                .take_while(|x| dark(*x) || soft(*x))
                .filter(|x| dark(*x))
                .count();
            // The right side also carries the drop shadow.
            assert!(
                dl >= 1 && dr >= dl && dr <= dl + 2,
                "outline {dl}/{dr} at {k}"
            );
        }
    }

    /// Neighbouring glyphs' outlines never cover a glyph's fill: the
    /// tracking leaves room for the ring.
    #[test]
    fn outlines_leave_the_neighbours_fill_alone() {
        for k in [1., 1.5, 2.] {
            let s = size(Style::Figure, 16., k);
            let a = raster(Cut::SemiBold, '1', s, 0).unwrap();
            let adv = advance(Cut::SemiBold, '1', s).unwrap();
            // Rightmost lit pixel of the first '1' and the leftmost dark
            // pixel of the second, at the pen one advance on.
            let lit_right = (0..a.h)
                .flat_map(|y| (0..a.w).map(move |x| (x, y)))
                .filter(|(x, y)| a.px[y * a.w + x][1] > 200)
                .map(|(x, _)| a.left + x as i32)
                .max()
                .unwrap();
            let dark_left = (0..a.h)
                .flat_map(|y| (0..a.w).map(move |x| (x, y)))
                .filter(|(x, y)| a.px[y * a.w + x][0] > 0)
                .map(|(x, _)| a.left + x as i32)
                .min()
                .unwrap()
                + adv.round() as i32;
            assert!(dark_left > lit_right, "k {k}: {dark_left} <= {lit_right}");
        }
    }
}
