//! re840: text faces. A [`Face`] is either a caller-supplied TrueType /
//! OpenType font (the behaviour before re840) or the client's own bitmap
//! faces from a private font cache (`FFXIUIFN`, baked from the user's owned
//! install by `asset-cache`'s `ui_font`). Every text painter in this crate
//! draws through a [`Face`], so handing the painters the cache's bytes where
//! they used to get a font file switches all text to the owned faces.
//!
//! The cache holds two faces:
//! - **Text**: the client's general text font (the `font moji` texture, a
//!   64 x 128 grid of 16 px cells; the menus, lists, help and dialogue). Each
//!   glyph is its whole 16 px cell, the baseline 14 px down the cell, with the
//!   client's own advance per cell (its width table). Texels are opaque white
//!   strokes on an opaque dark edge, so text is drawn as tint x luminance
//!   over full coverage: the dark edge is the client's outline.
//! - **Name**: the client's HUD / name-plate font (the `fontshp` sheet: italic
//!   glyphs on the `font` texture, letters and digits at two texels per UI
//!   pixel), advance = glyph width - 1, glyph boxes hang from the line top.
//!
//! Scaling (engine policy): a Text face is drawn at whole multiples of its
//! 16 px cell (nearest; the requested size rounded, at least 1x) once the
//! request is at least 3/4 of the cell, so menu text stays as crisp as the
//! client's at 1280x720 and 2560x1440; smaller requests and the Name face are
//! area-sampled at the exact size (the client scales names continuously).
//! re894: those sizes stand, but above 1:1 the glyphs are no longer
//! nearest / area-sampled texels: they draw sharp in the bitmap's own
//! pixel look ([`sharp::Look::Pixel`]); at 1:1 and below they are the
//! bitmap as before.
//! re913: that pixel look kept the 16 px cell's stair steps (2-3 screen
//! pixels each at 2x-3x) and the whole-multiple sizes made near-equal
//! requests jump (a 23.5 px line drawn 16 px, a 25.3 px one 32 px). The
//! game font now draws at the traced font's sizes ([`sharp::clean_scale`]:
//! 1:1 from 3/4 of the cell, whole multiples within 6 %, the exact ratio
//! otherwise) and, whenever its texels would be magnified, rebuilt clean
//! ([`sharp::Look::Clean`]) at the exact pen; at 1:1 and below it is the
//! stored bitmap, and the Name face (two texels per pixel) up to twice its
//! line keeps re894's look (the name plates, which never magnify a texel).
//!
//! re841: text codes. Strings carry the client's in-string codes as
//! private-use characters (`formats::text_codes`): the gaiji U+E01F..U+E02F
//! draw as the Text face's colour glyphs (the `usgaiji` element icons,
//! auto-translate brackets and on/off marks, version-2 caches), or, where a
//! face lacks them, as a plain stand-in (the element's name, a green `{` /
//! red `}`); the colour switches U+E100 + n (`1E n`) and U+E200 + n
//! (`1F n`) have no width and are read by the painters through
//! [`code_colour`] / [`code_tint`] with the client's own colour values.
//!
//! No font data is embedded here; the cache is private and read at run time.
//!
//! re872: the "engine" text font is the same owned font rebuilt sharp
//! ([`sharp`]): resolution-independent shapes derived from the cache on the
//! user's machine, drawn at the exact on-screen size with the client's
//! metrics and dark edge.
pub mod outline;
pub mod sharp;

use ab_glyph::{point, Font, FontArc, ScaleFont};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// Cache magic.
pub const MAGIC: &[u8; 8] = b"FFXIUIFN";
/// Cache version (re841: 2 adds colour glyphs; version 1 is still read).
pub const VERSION: u32 = 2;

/// re841: the client's colours for `1E n`, n < 17 (clean-room reading of
/// the owned client: a 17-entry table of D3D colours, 0x80 = 1.0; 0 keeps
/// the window's own colour). Larger n look up [`COLOUR_IDS`].
const STYLE_COLOURS: [u32; 17] = [
    0, 0, 0x4040c000, 0x604040a0, 0x604040a0, 0xffa02080, 0x60108080, 0x60c09060, 0x80804020, 0, 0,
    0, 0, 0, 0, 0, 0,
];
/// re841: the client's colour table by colour id (first match wins; ids
/// not listed draw 0x80808080).
const COLOUR_IDS: [(u8, u32); 49] = [
    (66, 0x60808080),
    (74, 0x80808080),
    (75, 0x80a0a0a0),
    (65, 0xff101010),
    (67, 0x60404040),
    (68, 0x60a02c34),
    (76, 0x30ff2020),
    (77, 0x60a08080),
    (72, 0xa0701090),
    (69, 0x60808010),
    (78, 0x60686840),
    (70, 0x60405080),
    (82, 0x5020c0a0),
    (71, 0x603050f0),
    (73, 0x50a040a0),
    (79, 0x4000c000),
    (83, 0x5010c040),
    (80, 0x4070f070),
    (111, 0x80802060),
    (81, 0xff5020ff),
    (84, 0x60808080),
    (85, 0x60a07060),
    (108, 0x60a06050),
    (86, 0x50a040a0),
    (87, 0x5020c0a0),
    (88, 0x5050ff60),
    (89, 0x606050a0),
    (90, 0x50a0d0d0),
    (91, 0x60808080),
    (92, 0x606090c0),
    (93, 0x70a0302c),
    (94, 0x60808080),
    (95, 0x60808080),
    (96, 0x60808050),
    (97, 0x60808080),
    (98, 0x5090c0f0),
    (99, 0x58c08080),
    (100, 0x60808080),
    (101, 0x60808080),
    (102, 0x60a08040),
    (103, 0x60707070),
    (104, 0x60808010),
    (105, 0x50c060d0),
    (106, 0x50f0f050),
    (107, 0x50f0f050),
    (108, 0x50f0f050),
    (109, 0x5080571f),
    (110, 0x5000cc00),
    (111, 0x5000cc00),
];
/// re841: `1F n` (the message-kind colours of chat and battle lines): n and
/// its colour id in [`COLOUR_IDS`] (first match wins; n not listed draws
/// 0x80808080).
#[rustfmt::skip]
const MESSAGE_COLOURS: [(u8, u8); 192] = [
    (1, 84), (2, 85), (3, 108), (4, 86), (5, 87), (6, 88), (7, 89), (8, 105), (9, 84), (10, 85),
    (11, 108), (12, 86), (13, 87), (14, 88), (15, 89), (16, 105), (17, 90), (18, 90), (20, 99),
    (21, 103), (28, 93), (29, 97), (36, 69), (38, 68), (20, 99), (21, 103), (22, 98), (23, 98),
    (24, 98), (25, 99), (26, 103), (27, 98), (28, 93), (29, 97), (30, 92), (31, 92), (32, 99),
    (33, 103), (34, 98), (35, 98), (36, 69), (37, 78), (38, 68), (39, 76), (40, 99), (41, 103),
    (42, 98), (43, 98), (44, 66), (50, 104), (51, 104), (52, 104), (53, 78), (54, 66), (55, 104),
    (56, 94), (57, 95), (58, 104), (59, 96), (60, 100), (61, 101), (62, 104), (63, 102), (64, 100),
    (65, 101), (66, 104), (67, 102), (68, 102), (69, 102), (70, 97), (71, 103), (72, 103),
    (80, 104), (81, 94), (82, 95), (83, 104), (84, 97), (85, 104), (86, 100), (87, 101), (88, 104),
    (89, 103), (90, 104), (91, 100), (92, 101), (93, 104), (94, 103), (100, 104), (101, 94),
    (102, 95), (103, 104), (104, 97), (105, 104), (106, 100), (107, 101), (108, 104), (109, 103),
    (110, 104), (111, 100), (112, 101), (113, 104), (114, 103), (191, 66), (121, 106), (122, 104),
    (123, 68), (124, 68), (125, 68), (126, 68), (127, 106), (128, 106), (129, 106), (130, 106),
    (131, 106), (132, 106), (133, 106), (134, 106), (135, 106), (136, 106), (137, 106), (138, 106),
    (139, 106), (140, 106), (141, 69), (142, 91), (143, 91), (144, 91), (145, 91), (146, 91),
    (147, 91), (148, 91), (149, 91), (150, 91), (151, 91), (152, 91), (190, 91), (153, 91),
    (154, 69), (155, 69), (156, 69), (157, 66), (158, 79), (159, 69), (160, 67), (161, 67),
    (162, 98), (163, 99), (164, 103), (165, 98), (166, 78), (167, 76), (168, 104), (169, 104),
    (170, 102), (171, 104), (172, 104), (173, 103), (174, 101), (175, 100), (176, 101), (177, 104),
    (178, 100), (179, 104), (180, 104), (181, 103), (182, 101), (183, 100), (184, 103), (185, 99),
    (186, 103), (187, 98), (188, 98), (189, 102), (200, 81), (201, 81), (200, 81), (201, 81),
    (204, 79), (205, 88), (206, 107), (207, 70), (208, 89), (209, 81), (210, 87), (211, 109),
    (212, 109), (213, 110), (214, 110), (215, 111), (216, 111), (217, 110), (218, 111),
];
/// The client's neutral colour.
const NEUTRAL: u32 = 0x8080_8080;

fn colour_id(id: u32) -> u32 {
    COLOUR_IDS
        .iter()
        .find(|(i, _)| u32::from(*i) == id)
        .map_or(NEUTRAL, |(_, c)| *c)
}

/// re841: the client's colour (a D3D colour, 0x80 = 1.0) a colour-code
/// character selects: `None` when `c` is no colour code, `Some(None)` when
/// it returns to the text's own colour.
pub fn code_dword(c: char) -> Option<Option<u32>> {
    let c = c as u32;
    match c {
        0xE100..=0xE1FF => {
            let n = c - 0xE100;
            Some(match STYLE_COLOURS.get(n as usize) {
                Some(0) => None,
                Some(v) => Some(*v),
                None => Some(colour_id(n)),
            })
        }
        0xE200..=0xE2FF => {
            let n = c - 0xE200;
            Some(Some(
                MESSAGE_COLOURS
                    .iter()
                    .find(|(m, _)| u32::from(*m) == n)
                    .map_or(NEUTRAL, |(_, id)| colour_id(u32::from(*id))),
            ))
        }
        // [`rgb_code`]: 5, 6 and 5 bits, back on the client's scale.
        0xF0000..=0xFFFFD => {
            let v = c - 0xF0000;
            let wide = |n: u32, max: u32| (n * 128 + max / 2) / max;
            Some(Some(
                0x8000_0000
                    | wide(v >> 11, 31).min(127) << 16
                    | wide((v >> 5) & 63, 63).min(127) << 8
                    | wide(v & 31, 31).min(127),
            ))
        }
        _ => None,
    }
}

/// The colour-code character of an engine colour (the player's log
/// colours): a private-use character holding it in 5, 6 and 5 bits.
pub fn rgb_code([r, g, b]: [u8; 3]) -> char {
    let v = (u32::from(r) >> 3) << 11 | (u32::from(g) >> 2) << 5 | u32::from(b) >> 3;
    // The plane's last two code points are no characters.
    char::from_u32(0xF0000 + v.min(0xFFFD)).unwrap_or('\u{E101}')
}

/// A client colour as straight RGB (texel white times the colour, 0x80 =
/// 1.0, saturating; the high byte is not used).
pub fn dword_rgb(v: u32) -> [u8; 3] {
    [16, 8, 0].map(|s| (((v >> s) & 0xff) * 2).min(255) as u8)
}

/// [`code_dword`] as straight RGB.
pub fn code_colour(c: char) -> Option<Option<[u8; 3]>> {
    code_dword(c).map(|v| v.map(dword_rgb))
}

/// [`code_dword`] as a quad tint (0x80 = 1.0, alpha 1).
pub fn code_tint(c: char) -> Option<Option<[f32; 4]>> {
    code_dword(c).map(|v| {
        v.map(|v| {
            let [r, g, b] = [16, 8, 0].map(|s| ((v >> s) & 0xff) as f32 / 128.);
            [r, g, b, 1.]
        })
    })
}

/// Whether `c` is a colour-code character (no width, nothing drawn).
pub fn is_colour_code(c: char) -> bool {
    matches!(c as u32, 0xE100..=0xE2FF | 0xF0000..=0xFFFFD)
}

/// Whether `c` is a gaiji character.
pub fn is_gaiji(c: char) -> bool {
    matches!(c as u32, 0xE01F..=0xE02F)
}

/// Green and red of the auto-translate brackets' stand-ins (engine policy,
/// near the `markgree` / `markred` images).
pub const TRANSLATE_GREEN: [u8; 3] = [72, 208, 88];
pub const TRANSLATE_RED: [u8; 3] = [232, 72, 64];

/// The stand-in for a gaiji a face cannot draw: its text and, for the
/// brackets, its own colour.
pub fn gaiji_stand_in(c: char) -> Option<(&'static str, Option<[u8; 3]>)> {
    const NAMES: [&str; 8] = [
        "Fire",
        "Ice",
        "Wind",
        "Earth",
        "Lightning",
        "Water",
        "Light",
        "Dark",
    ];
    const MARKS: [&str; 6] = ["ON", "OFF", "Oui", "Non", "EIN", "AUS"];
    if !is_gaiji(c) {
        return None;
    }
    let i = c as usize - 0xE01F;
    Some(match i {
        0..=7 => (NAMES[i], None),
        8 => ("{", Some(TRANSLATE_GREEN)),
        9 => ("}", Some(TRANSLATE_RED)),
        10..=15 => (MARKS[i - 10], None),
        _ => ("", None),
    })
}

/// `text` with every gaiji written as its stand-in text (for painters that
/// draw from a sheet without them).
pub fn spell_gaiji(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(is_gaiji) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match gaiji_stand_in(c) {
            Some((s, _)) => out.push_str(s),
            None => out.push(c),
        }
    }
    out.into()
}
/// Largest accepted cache.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Most glyphs per face.
pub const MAX_GLYPHS: usize = 4096;
/// Largest glyph texel side.
pub const MAX_TEXELS: u16 = 64;

/// Which owned face a [`Face`] draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The general text font (`moji`).
    Text,
    /// The HUD / name-plate font (`fontshp`).
    Name,
    /// re908: heavy HUD figures (gauge values, damage numbers): the Text
    /// face in the owned and traced fonts, the bold cut in the outline font.
    Figure,
    /// re912: plain HUD figures at the text weight (experience, party and
    /// target numbers, recasts): the Text face everywhere, and in the
    /// outline font the Regular cut, or its Italic with Figure style =
    /// Italic.
    Numeral,
}

impl Style {
    /// re908: the owned face this style draws from.
    pub fn owned(self) -> Self {
        match self {
            Self::Name => Self::Name,
            Self::Text | Self::Figure | Self::Numeral => Self::Text,
        }
    }
}

/// One bitmap glyph. Geometry is in design pixels of its face (scale 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub advance: f32,
    /// The box's offset from the pen and the line top.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Texel grid covering the box.
    pub tw: u16,
    pub th: u16,
    /// `tw * th` (luminance, alpha) pairs, row-major; for a colour glyph
    /// `tw * th` straight RGBA texels.
    pub texels: Vec<u8>,
    /// re841: a colour image (the `usgaiji` marks) drawn in its own colours
    /// instead of the text's tint.
    pub color: bool,
}

impl Glyph {
    fn texel_bytes(&self) -> usize {
        usize::from(self.tw) * usize::from(self.th) * if self.color { 4 } else { 2 }
    }
}

/// How a rasterised pixel takes its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// The text's tint times this luminance (0..1).
    Lum(f32),
    /// A colour of the glyph's own (a colour image or a coloured stand-in).
    Rgb([u8; 3]),
}

impl Ink {
    /// The pixel colour for text tinted `tint`.
    pub fn on(self, tint: [u8; 3]) -> [u8; 3] {
        match self {
            Self::Lum(l) => shade(tint, l),
            Self::Rgb(c) => c,
        }
    }
}

/// One owned face.
#[derive(Clone, Debug, PartialEq)]
pub struct BitmapFace {
    /// Design line height: a request of this size draws at scale 1.
    pub em: f32,
    /// Baseline below the line top at scale 1.
    pub ascent: f32,
    /// Whole-multiple scaling (see the module notes).
    pub snap: bool,
    pub glyphs: HashMap<char, Glyph>,
}

impl BitmapFace {
    fn scale(&self, size: f32) -> f32 {
        let s = if size.is_finite() { size.max(0.) } else { 0. } / self.em;
        if self.snap && s >= 0.75 {
            s.round_ties_even().max(1.)
        } else {
            s
        }
    }
    /// re924: the face's own opacity where its glyphs cover (0..1): the
    /// mean alpha of a letter's covered texels. The Text face's texels are
    /// nearly opaque (0xF0); the Name face's carry the client's D3D alpha
    /// (0x80 = opaque, dithered 0x78 / 0x88), so read as straight alpha it
    /// draws at half strength. 1 when the face has no such letter.
    pub fn opacity(&self) -> f32 {
        let Some(g) = ['H', 'A', 'a', '0']
            .iter()
            .filter_map(|c| self.glyphs.get(c))
            .find(|g| !g.color && g.texels.len() >= usize::from(g.tw) * usize::from(g.th) * 2)
        else {
            return 1.;
        };
        let (sum, n) = g
            .texels
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|t| t[1] > 0)
            .fold((0f32, 0f32), |(s, n), t| (s + f32::from(t[1]), n + 1.));
        if n > 0. {
            (sum / n / 255.).clamp(0., 1.)
        } else {
            1.
        }
    }
}

/// Both owned faces and the fingerprints of their owned sources.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedFont {
    /// Fingerprints of the owned menu set and client binary read by the bake.
    pub sources: [u64; 2],
    pub text: BitmapFace,
    pub name: BitmapFace,
}

/// FNV-1a 64.
pub fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Typographic stand-ins for characters a face lacks (engine policy).
fn alias(c: char) -> Option<char> {
    Some(match c {
        '\u{8c}' => '…',
        '−' | '‐' | '‑' | '‒' => '-',
        '–' | '—' | '―' => '-',
        '‘' | '’' | '′' => '\'',
        '“' | '”' | '″' => '"',
        '·' | '・' => '.',
        '\u{a0}' | '\t' => ' ',
        '…' => '.',
        '≈' => '~',
        '↔' => '-',
        _ => return None,
    })
}

impl OwnedFont {
    fn face(&self, style: Style) -> &BitmapFace {
        match style.owned() {
            Style::Name => &self.name,
            _ => &self.text,
        }
    }
    /// The glyph drawn for `c` in `style`, the face it comes from and its
    /// scale for a `size` request: the style's own glyph, else the Text
    /// glyph (for the Name face, sized to the Name line), else a typographic
    /// stand-in, else '?'.
    fn resolve(&self, style: Style, c: char, size: f32) -> Option<(&BitmapFace, &Glyph, f32)> {
        let own = self.face(style);
        let mut c = c;
        for _ in 0..3 {
            if let Some(g) = own.glyphs.get(&c) {
                return Some((own, g, own.scale(size)));
            }
            if style.owned() == Style::Name {
                if let Some(g) = self.text.glyphs.get(&c) {
                    return Some((&self.text, g, self.text.scale(size * self.text.em / own.em)));
                }
            }
            c = alias(c).unwrap_or('?');
        }
        None
    }

    /// Whether `style` draws `c` from a glyph of its own (or the Text
    /// face's, for the Name face), without a stand-in.
    fn has(&self, style: Style, c: char) -> bool {
        self.face(style).glyphs.contains_key(&c) || self.text.glyphs.contains_key(&c)
    }

    fn validate(&self) -> Result<(), String> {
        for face in [&self.text, &self.name] {
            if !(face.em.is_finite() && (4. ..=64.).contains(&face.em))
                || !(face.ascent.is_finite() && (0. ..=face.em).contains(&face.ascent))
                || face.glyphs.is_empty()
                || face.glyphs.len() > MAX_GLYPHS
            {
                return Err("Owned font face metrics are out of bounds.".into());
            }
            for g in face.glyphs.values() {
                let finite = [g.advance, g.x, g.y, g.w, g.h]
                    .iter()
                    .all(|v| v.is_finite() && (-64. ..=64.).contains(v));
                if !finite
                    || g.w < 0.
                    || g.h < 0.
                    || g.tw > MAX_TEXELS
                    || g.th > MAX_TEXELS
                    || g.texels.len() != g.texel_bytes()
                {
                    return Err("Owned font glyph is out of bounds.".into());
                }
            }
        }
        if !self.text.glyphs.contains_key(&'?') || !self.text.glyphs.contains_key(&' ') {
            return Err("Owned text face lacks '?' or space.".into());
        }
        Ok(())
    }

    /// The cache bytes.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.encode_version(VERSION)
    }

    /// The cache bytes in `version` (1 has no colour glyphs).
    fn encode_version(&self, version: u32) -> Result<Vec<u8>, String> {
        self.validate()?;
        if version == 1 && self.text.glyphs.values().any(|g| g.color) {
            return Err("A version 1 font cache has no colour glyphs.".into());
        }
        let mut body = Vec::new();
        for face in [&self.text, &self.name] {
            body.extend(face.em.to_le_bytes());
            body.extend(face.ascent.to_le_bytes());
            body.push(u8::from(face.snap));
            let mut glyphs: Vec<_> = face.glyphs.iter().collect();
            glyphs.sort_by_key(|(c, _)| **c);
            body.extend((glyphs.len() as u32).to_le_bytes());
            for (c, g) in glyphs {
                body.extend((*c as u32).to_le_bytes());
                for v in [g.advance, g.x, g.y, g.w, g.h] {
                    body.extend(v.to_le_bytes());
                }
                body.extend(g.tw.to_le_bytes());
                body.extend(g.th.to_le_bytes());
                if version >= 2 {
                    body.push(u8::from(g.color));
                }
                body.extend(&g.texels);
            }
        }
        let mut b = Vec::with_capacity(body.len() + 40);
        b.extend(MAGIC);
        b.extend(version.to_le_bytes());
        b.extend(self.sources[0].to_le_bytes());
        b.extend(self.sources[1].to_le_bytes());
        b.extend(fnv(&body).to_le_bytes());
        b.extend(body);
        if b.len() > MAX_BYTES {
            return Err("Owned font cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    /// Whether `b` starts like a font cache (callers then [`Self::decode`]).
    pub fn is_cache(b: &[u8]) -> bool {
        b.starts_with(MAGIC)
    }

    /// Strictly parse cache bytes.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() > MAX_BYTES || b.len() < 36 || !Self::is_cache(b) {
            return Err("Not an owned font cache.".into());
        }
        let mut r = Cursor { b, at: 8 };
        let version = r.u32()?;
        if !(1..=VERSION).contains(&version) {
            return Err("Unsupported owned font cache version.".into());
        }
        let sources = [r.u64()?, r.u64()?];
        let sum = r.u64()?;
        if fnv(&b[r.at..]) != sum || sources.contains(&0) {
            return Err("Owned font cache checksum or sources do not match.".into());
        }
        let mut faces = Vec::new();
        for _ in 0..2 {
            let em = r.f32()?;
            let ascent = r.f32()?;
            let snap = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("Invalid owned font snap flag.".into()),
            };
            let n = r.u32()? as usize;
            if n > MAX_GLYPHS {
                return Err("Owned font face has too many glyphs.".into());
            }
            let mut glyphs = HashMap::new();
            let mut last = None;
            for _ in 0..n {
                let c = char::from_u32(r.u32()?).ok_or("Invalid owned glyph character.")?;
                if last.is_some_and(|l| l >= c) {
                    return Err("Owned glyphs are not sorted and unique.".into());
                }
                last = Some(c);
                let [advance, x, y, w, h] = [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?];
                let (tw, th) = (r.u16()?, r.u16()?);
                if tw > MAX_TEXELS || th > MAX_TEXELS {
                    return Err("Owned glyph texels exceed their bound.".into());
                }
                let color = match version {
                    1 => false,
                    _ => match r.u8()? {
                        0 => false,
                        1 => true,
                        _ => return Err("Invalid owned glyph kind.".into()),
                    },
                };
                let texels = r
                    .take(usize::from(tw) * usize::from(th) * if color { 4 } else { 2 })?
                    .to_vec();
                glyphs.insert(
                    c,
                    Glyph {
                        advance,
                        x,
                        y,
                        w,
                        h,
                        tw,
                        th,
                        texels,
                        color,
                    },
                );
            }
            faces.push(BitmapFace {
                em,
                ascent,
                snap,
                glyphs,
            });
        }
        if r.at != b.len() {
            return Err("Owned font cache has trailing bytes.".into());
        }
        let name = faces.pop().unwrap();
        let text = faces.pop().unwrap();
        let font = Self {
            sources,
            text,
            name,
        };
        font.validate()?;
        Ok(font)
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self
            .b
            .get(self.at..self.at.checked_add(n).ok_or("Owned font cache overflow.")?)
            .ok_or("Owned font cache is truncated.")?;
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// Parsed caches by checksum, so the many painters built from the same
/// bytes (one per name plate) share one parse.
static PARSED: Mutex<Vec<(u64, usize, Weak<OwnedFont>)>> = Mutex::new(Vec::new());

fn owned_from(bytes: &[u8]) -> Result<Arc<OwnedFont>, String> {
    let key = (
        bytes
            .get(28..36)
            .map_or(0, |s| u64::from_le_bytes(s.try_into().unwrap())),
        bytes.len(),
    );
    let mut memo = PARSED.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(_, _, w)| w.strong_count() > 0);
    if let Some(font) = memo
        .iter()
        .find(|(s, n, _)| (*s, *n) == key)
        .and_then(|(_, _, w)| w.upgrade())
    {
        return Ok(font);
    }
    let font = Arc::new(OwnedFont::decode(bytes)?);
    memo.push((key.0, key.1, Arc::downgrade(&font)));
    Ok(font)
}

/// A text face: a font file or an owned bitmap face.
#[derive(Clone, Debug)]
pub enum Face {
    Vector(FontArc),
    Owned(Arc<OwnedFont>, Style),
}

impl Face {
    /// A font cache's bytes select the owned Text face; anything else is
    /// read as a TrueType / OpenType font.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        if OwnedFont::is_cache(&bytes) {
            let font = owned_from(&bytes)?;
            set_engine_source(&font);
            return Ok(Self::Owned(font, Style::Text));
        }
        FontArc::try_from_vec(bytes)
            .map(Self::Vector)
            .map_err(|e| e.to_string())
    }
    /// Whether this face draws with the owned faces (re872: also while the
    /// engine font is chosen, which is the owned font drawn sharp, with the
    /// client's own dark edge and metrics).
    pub fn is_owned(&self) -> bool {
        matches!(self, Self::Owned(..))
    }
    /// Whether painters may draw ASCII from the authored UI art's cells
    /// (re840: not with the owned font; re868: nor with the engine font
    /// chosen, which draws every character itself).
    pub fn takes_cell_art(&self) -> bool {
        !self.is_owned() && !engine_font_active()
    }
    /// re841: whether an owned face draws `c` from a glyph of its own (a
    /// gaiji of a version-2 cache, say) rather than a stand-in.
    pub fn draws(&self, c: char) -> bool {
        matches!(self, Self::Owned(f, s) if f.has(*s, c))
    }
    /// The same font in `style` (a font file has one style).
    pub fn styled(&self, style: Style) -> Self {
        match self {
            Self::Owned(f, _) => Self::Owned(f.clone(), style),
            v => v.clone(),
        }
    }
    /// This face at `size`. re872: an owned face measures and draws sharp
    /// ([`sharp`]) while the player has chosen the traced font
    /// ([`TextMode::Smoothed`]). re894: the game ("Classic") font is drawn
    /// sharp too above 1:1, in its own pixel look ([`sharp::Look::Pixel`]):
    /// the bitmap's own texels and edge at the exact on-screen size, never
    /// stretched blocks; at 1:1 and below it is the bitmap as the client
    /// draws it. re908: with [`TextMode::Outline`] (the default "Engine
    /// (sharp)") every character the bundled outline font has is drawn from
    /// it ([`outline`]); the rest (gaiji, Japanese) fall back to the traced
    /// font.
    pub fn scaled(&self, size: f32) -> Scaled<'_> {
        let mode = text_mode();
        let look = match self {
            Self::Owned(..) if mode == TextMode::Game => Some(sharp::Look::Clean),
            Self::Owned(..) => Some(sharp::Look::Smooth),
            Self::Vector(_) => None,
        };
        let outline = match self {
            Self::Owned(_, s) if mode == TextMode::Outline => Some(*s),
            _ => None,
        };
        Scaled {
            face: Cow::Borrowed(self),
            size,
            look,
            sharp: std::cell::OnceCell::new(),
            outline,
        }
    }
}

// re868: the player's text font. re908: three choices ([`TextMode`]): the
// outline font (the default "Engine (sharp)"), the owned game font as
// stored ("Classic (game)") and re872's traced rebuild of it ("Classic
// (smoothed)"). Every owned [`Face`] draws the chosen way, so one switch
// covers every painter, live; painters that keep a canvas between frames
// repaint when [`generation`] moves. Without the owned cache the choice
// only stops the authored ASCII cells (re868's font file,
// [`set_engine_font`], draws instead).

/// re908: how owned faces draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextMode {
    /// The owned game font as stored at 1:1 and below; re913: above 1:1
    /// rebuilt clean ([`sharp::Look::Clean`]), the name plates' finer Name
    /// face up to twice its line in re894's pixel look as before; the
    /// HUD's sprite text as art (rebuilt clean when magnified).
    #[default]
    Game,
    /// re872: the owned font traced and rebuilt smooth. re913: no longer a
    /// player's choice ("Classic (smoothed)" merged into Classic (game));
    /// kept for tests and review tools.
    Smoothed,
    /// re908: the bundled outline font ([`outline`]) at the screen's size.
    Outline,
}

impl TextMode {
    fn code(self) -> u8 {
        match self {
            Self::Game => 0,
            Self::Smoothed => 1,
            Self::Outline => 2,
        }
    }
    #[cfg_attr(test, allow(dead_code))]
    fn from_code(c: u8) -> Self {
        match c {
            1 => Self::Smoothed,
            2 => Self::Outline,
            _ => Self::Game,
        }
    }
}

/// The registered engine sources and the chosen mode.
struct Choice {
    font: Option<FontArc>,
    /// re872: the owned font the HUD sprite text draws sharp from.
    source: Option<Arc<OwnedFont>>,
    mode: TextMode,
}

impl Choice {
    /// The mode drawn: the choice once a source can draw it.
    fn drawn(&self) -> TextMode {
        if self.font.is_some() || self.source.is_some() {
            self.mode
        } else {
            TextMode::Game
        }
    }
}

#[cfg(not(test))]
mod choice_store {
    use super::{Choice, TextMode};
    use std::sync::RwLock;
    static CHOICE: RwLock<Choice> = RwLock::new(Choice {
        font: None,
        source: None,
        mode: TextMode::Game,
    });
    pub(super) fn with<R>(f: impl FnOnce(&Choice) -> R) -> R {
        f(&CHOICE.read().unwrap_or_else(|e| e.into_inner()))
    }
    pub(super) fn with_mut<R>(f: impl FnOnce(&mut Choice) -> R) -> R {
        f(&mut CHOICE.write().unwrap_or_else(|e| e.into_inner()))
    }
}

// Unit tests run on parallel threads: each keeps its own choice, so a test
// that switches fonts never changes another test's text.
#[cfg(test)]
mod choice_store {
    use super::{Choice, TextMode};
    use std::cell::RefCell;
    thread_local! {
        static CHOICE: RefCell<Choice> = const {
            RefCell::new(Choice {
                font: None,
                source: None,
                mode: TextMode::Game,
            })
        };
    }
    pub(super) fn with<R>(f: impl FnOnce(&Choice) -> R) -> R {
        CHOICE.with(|c| f(&c.borrow()))
    }
    pub(super) fn with_mut<R>(f: impl FnOnce(&mut Choice) -> R) -> R {
        CHOICE.with(|c| f(&mut c.borrow_mut()))
    }
}

/// The drawn mode as one byte (outside unit tests), read on every
/// [`Face::scaled`] without a lock.
static DRAWN: AtomicU8 = AtomicU8::new(0);
static GENERATION: AtomicU64 = AtomicU64::new(0);
// Unit tests count per thread, as they choose fonts.
#[cfg(test)]
thread_local! {
    static TEST_GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn next_generation() {
    #[cfg(test)]
    TEST_GENERATION.with(|g| g.set(g.get() + 1));
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

fn refresh_active() {
    let drawn = choice_store::with(Choice::drawn).code();
    let changed = if cfg!(test) {
        true
    } else {
        DRAWN.swap(drawn, Ordering::AcqRel) != drawn
    };
    if changed {
        next_generation();
    }
}

/// re868: register the engine font (a TrueType / OpenType file's bytes; the
/// owned font cache is refused). The first valid registration stays.
pub fn set_engine_font(bytes: Vec<u8>) -> Result<(), String> {
    if OwnedFont::is_cache(&bytes) {
        return Err("the engine font must be a font file, not the owned font cache".into());
    }
    if engine_font_available() {
        return Ok(());
    }
    let font = FontArc::try_from_vec(bytes).map_err(|e| e.to_string())?;
    choice_store::with_mut(|c| c.font = Some(font));
    refresh_active();
    Ok(())
}

/// re868: whether an engine font is registered (the choice can switch;
/// re872: the owned cache counts, its sharp form being the engine font).
pub fn engine_font_available() -> bool {
    choice_store::with(|c| c.font.is_some() || c.source.is_some())
}

/// re872: the owned font read first is the source of the sharp HUD sprite
/// text ([`engine_text_face`]); [`Face::from_bytes`] registers it.
fn set_engine_source(font: &Arc<OwnedFont>) {
    if choice_store::with(|c| c.source.is_some()) {
        return;
    }
    choice_store::with_mut(|c| c.source = Some(font.clone()));
    refresh_active();
    // Derive the sharp faces off the render thread (a fraction of a second)
    // so choosing the engine font, or starting with it, never stalls a frame
    // (re894: the Classic pixel look too, each on its own thread; re908:
    // the traced look is also the outline font's fallback).
    if !cfg!(test) {
        for look in [sharp::Look::Clean, sharp::Look::Smooth] {
            let font = font.clone();
            let _ = std::thread::Builder::new()
                .name("sharp-font".into())
                .spawn(move || drop(sharp::of_look(&font, look)));
        }
        let _ = std::thread::Builder::new()
            .name("outline-font".into())
            .spawn(|| {
                outline::fonts();
            });
    }
}

/// re868: draw owned faces with the engine font (`true`) or with the owned
/// game font (`false`, the default). re908: `true` is the traced font
/// ([`TextMode::Smoothed`]); [`use_text_mode`] chooses any mode.
pub fn use_engine_font(engine: bool) {
    use_text_mode(if engine {
        TextMode::Smoothed
    } else {
        TextMode::Game
    });
}

/// re908: the mode a capture tool's `FFXI_UI_FONT_CHOICE` names: `engine`
/// (or `outline`) the outline font, `traced` re872's traced font, anything
/// else (or unset; re913: `smoothed` too, as the settings read it) the game
/// font.
pub fn text_mode_named(name: Option<&str>) -> TextMode {
    match name {
        Some("engine" | "outline") => TextMode::Outline,
        Some("traced") => TextMode::Smoothed,
        _ => TextMode::Game,
    }
}

/// re908: draw owned faces in `mode`.
pub fn use_text_mode(mode: TextMode) {
    choice_store::with_mut(|c| c.mode = mode);
    refresh_active();
}

/// re908: the mode owned faces draw in now ([`TextMode::Game`] until a
/// source is registered).
pub fn text_mode() -> TextMode {
    if cfg!(test) {
        choice_store::with(Choice::drawn)
    } else {
        TextMode::from_code(DRAWN.load(Ordering::Acquire))
    }
}

/// re868: whether owned faces draw with the engine font now (re908: the
/// outline or the traced font, either of which also draws the HUD's sprite
/// text as text).
pub fn engine_font_active() -> bool {
    text_mode() != TextMode::Game
}

/// re868: moves whenever the drawn font changes; painters that keep a
/// canvas put it in their repaint keys.
pub fn generation() -> u64 {
    #[cfg(test)]
    return TEST_GENERATION.with(std::cell::Cell::get);
    #[cfg(not(test))]
    GENERATION.load(Ordering::Acquire)
}

/// re868: the engine font as a face while it is chosen, for painters that
/// draw owned sprite text (the field HUD's `fontshp` sheet). re872: the
/// owned Name face (the same `fontshp` glyphs), which draws sharp while
/// chosen; re868's font file without the owned cache.
pub fn engine_text_face() -> Option<Face> {
    if !engine_font_active() {
        return None;
    }
    choice_store::with(|c| {
        c.source
            .clone()
            .map(|f| Face::Owned(f, Style::Name))
            .or_else(|| c.font.clone().map(Face::Vector))
    })
}

/// re894: the owned Name face (the field HUD's `fontshp` glyphs) whatever
/// font is chosen, for painters that draw that sprite text at another size
/// than 1:1 (in the game font it draws in its sharp pixel look there).
pub fn owned_text_face() -> Option<Face> {
    choice_store::with(|c| c.source.clone().map(|f| Face::Owned(f, Style::Name)))
}

/// re892: `text` in `face` at `size` on a transparent image just large
/// enough to hold its ink: straight RGBA, each pixel the glyph's own ink
/// ([`Ink::on`] white) times `tint` (1.0 = as drawn) with `alpha`. For
/// painters that place a whole line as one image (the floating damage
/// numbers); `None` when nothing is drawn.
pub fn raster_line(
    face: &Face,
    text: &str,
    size: f32,
    tint: [f32; 3],
    alpha: f32,
) -> Option<((u32, u32), Vec<u8>)> {
    let s = face.scaled(size);
    let baseline = s.ascent().round();
    let mut ink = Vec::new();
    let mut pen = 0.;
    let mut prev = None;
    for c in text.chars() {
        pen += s.kern(prev, c);
        s.draw(c, pen, baseline, |x, y, cov, i| ink.push((x, y, cov, i)));
        pen += s.advance(c);
        prev = Some(c);
    }
    let (x0, y0) = ink
        .iter()
        .fold((i32::MAX, i32::MAX), |(a, b), p| (a.min(p.0), b.min(p.1)));
    let (x1, y1) = ink
        .iter()
        .fold((i32::MIN, i32::MIN), |(a, b), p| (a.max(p.0), b.max(p.1)));
    if x0 > x1 || (x1 - x0) > 4096 || (y1 - y0) > 4096 {
        return None;
    }
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let mut out = vec![0u8; w * h * 4];
    let alpha = alpha.clamp(0., 1.);
    for (x, y, cov, i) in ink {
        let o = ((y - y0) as usize * w + (x - x0) as usize) * 4;
        let rgb = i.on([255; 3]);
        let src: [f32; 3] = std::array::from_fn(|k| (f32::from(rgb[k]) * tint[k]).min(255.));
        let a = cov.clamp(0., 1.) * alpha;
        let p = &mut out[o..o + 4];
        let da = f32::from(p[3]) / 255.;
        let oa = a + da * (1. - a);
        if oa <= 0. {
            continue;
        }
        for k in 0..3 {
            p[k] = ((src[k] * a + f32::from(p[k]) * da * (1. - a)) / oa).round() as u8;
        }
        p[3] = (oa * 255.).round() as u8;
    }
    Some(((w as u32, h as u32), out))
}

/// A face at one size.
pub struct Scaled<'a> {
    face: Cow<'a, Face>,
    size: f32,
    /// re872: how an owned face is rebuilt sharp (none for a font file).
    look: Option<sharp::Look>,
    /// The rebuilt owned font, derived on first need (re908: the outline
    /// font only needs it for characters it lacks).
    sharp: std::cell::OnceCell<Option<(Arc<sharp::SharpFont>, Style)>>,
    /// re908: the style drawn from the outline font.
    outline: Option<Style>,
}

impl Scaled<'_> {
    /// re872: the rebuilt owned font and style.
    fn sharp_font(&self) -> Option<&(Arc<sharp::SharpFont>, Style)> {
        self.sharp
            .get_or_init(|| match (&*self.face, self.look) {
                (Face::Owned(f, s), Some(look)) => Some((sharp::of_look(f, look), *s)),
                _ => None,
            })
            .as_ref()
    }
    /// re872: the sharp glyph for `c`, its face and scale.
    fn sharp(&self, c: char) -> Option<(&sharp::SharpFace, &sharp::SharpGlyph, f32)> {
        let (f, s) = self.sharp_font()?;
        f.resolve(*s, c, self.size)
    }
    /// The owned face's line scale for a rebuilt look (the outline font
    /// keeps the traced font's: [`sharp::crisp_scale`]).
    fn line_scale(&self) -> Option<(&BitmapFace, f32)> {
        let (f, s) = self.owned()?;
        let face = f.face(s);
        let k = match self.look? {
            sharp::Look::Smooth => sharp::crisp_scale(self.size, face.em, face.snap),
            sharp::Look::Clean => sharp::clean_scale(self.size, face.em, face.snap),
            sharp::Look::Pixel => {
                let s = if self.size.is_finite() && face.em > 0. {
                    self.size.max(0.) / face.em
                } else {
                    0.
                };
                if face.snap && s >= 0.75 {
                    s.round_ties_even().max(1.)
                } else {
                    s
                }
            }
        };
        Some((face, k))
    }
    /// re908: the outline font's cut and size, when it draws this face.
    fn outline_size(&self) -> Option<(outline::Cut, outline::Size)> {
        let style = self.outline?;
        let (face, k) = self.line_scale()?;
        Some((outline::Cut::of(style), outline::size(style, face.em, k)))
    }
    /// re908: the outline cut and size when the outline font draws `c`.
    fn outline_for(&self, c: char) -> Option<(outline::Cut, outline::Size)> {
        let (cut, size) = self.outline_size()?;
        outline::fonts().has(cut, c).then_some((cut, size))
    }
    fn owned(&self) -> Option<(&OwnedFont, Style)> {
        match &*self.face {
            Face::Owned(f, s) => Some((f, *s)),
            Face::Vector(_) => None,
        }
    }
    /// re924: the factor that brings this face's coverage to opaque where
    /// it covers: in the Classic (game) font, 1 / [`BitmapFace::opacity`]
    /// (about 2 for the Name face, whose texels carry the client's D3D
    /// alpha, 0x80 = opaque); 1 in the engine and traced fonts and for font
    /// files, which draw opaque. Dividing the coverage by the face's own
    /// alpha leaves the geometric coverage, so anti-aliased edges keep
    /// their ramp.
    pub fn ink_gain(&self) -> f32 {
        match (&*self.face, self.look) {
            (Face::Owned(f, s), Some(sharp::Look::Clean | sharp::Look::Pixel)) => {
                let op = f.face(*s).opacity();
                if op >= 0.1 {
                    1. / op
                } else {
                    1.
                }
            }
            _ => 1.,
        }
    }
    /// Baseline below the line top.
    pub fn ascent(&self) -> f32 {
        if let Some((face, k)) = self.line_scale() {
            return face.ascent * k;
        }
        match &*self.face {
            Face::Vector(f) => f.as_scaled(self.size).ascent(),
            Face::Owned(f, s) => {
                let face = f.face(*s);
                face.ascent * face.scale(self.size)
            }
        }
    }
    /// Below the baseline (negative).
    pub fn descent(&self) -> f32 {
        if let Some((face, k)) = self.line_scale() {
            return -(face.em - face.ascent) * k;
        }
        match &*self.face {
            Face::Vector(f) => f.as_scaled(self.size).descent(),
            Face::Owned(f, s) => {
                let face = f.face(*s);
                -(face.em - face.ascent) * face.scale(self.size)
            }
        }
    }
    /// The stand-in text for a gaiji this face cannot draw itself.
    fn stand_in(&self, c: char) -> Option<(&'static str, Option<[u8; 3]>)> {
        if !is_gaiji(c) {
            return None;
        }
        match &*self.face {
            Face::Owned(f, s) if f.has(*s, c) => None,
            _ => gaiji_stand_in(c),
        }
    }
    /// The advance of `c` (colour codes have none; a gaiji the face lacks
    /// advances as its stand-in text).
    pub fn advance(&self, c: char) -> f32 {
        if is_colour_code(c) {
            return 0.;
        }
        if let Some((text, _)) = self.stand_in(c) {
            return text.chars().map(|c| self.advance(c)).sum();
        }
        if let Some((cut, size)) = self.outline_for(c) {
            return outline::advance(cut, c, size).unwrap_or(0.);
        }
        match &*self.face {
            Face::Vector(f) => {
                let f = f.as_scaled(self.size);
                f.h_advance(f.glyph_id(c))
            }
            Face::Owned(..) => self.sharp(c).map_or(0., |(_, g, k)| g.advance * k),
        }
    }
    /// Kerning between `prev` and `c` (the owned faces have none; re910:
    /// the outline font's own pairs while it draws them).
    pub fn kern(&self, prev: Option<char>, c: char) -> f32 {
        if let Some(p) = prev.filter(|p| !is_code(*p) && !is_code(c)) {
            if let (Some((cut, size)), Some(_)) = (self.outline_for(p), self.outline_for(c)) {
                return outline::kern(cut, p, c, size);
            }
        }
        match (&*self.face, prev) {
            (Face::Vector(f), Some(p)) if !is_code(p) && !is_code(c) => {
                let f = f.as_scaled(self.size);
                f.kern(f.glyph_id(p), f.glyph_id(c))
            }
            _ => 0.,
        }
    }
    /// The advance of a whole string including kerning.
    pub fn width(&self, text: &str) -> f32 {
        let mut prev = None;
        let mut w = 0.;
        for c in text.chars() {
            w += self.kern(prev, c) + self.advance(c);
            prev = Some(c);
        }
        w
    }
    /// Rasterise `c` with its pen at `x` and baseline `baseline`; `put`
    /// receives (pixel x, pixel y, coverage 0..1, ink). The caller draws
    /// [`Ink::on`] its colour. Colour codes draw nothing; a gaiji the face
    /// lacks draws its stand-in text (the brackets in their own colours).
    pub fn draw(&self, c: char, x: f32, baseline: f32, mut put: impl FnMut(i32, i32, f32, Ink)) {
        if is_colour_code(c) {
            return;
        }
        if let Some((text, own)) = self.stand_in(c) {
            let mut pen = x;
            for ch in text.chars() {
                self.draw_one(ch, pen, baseline, &mut |px, py, cov, ink| {
                    put(px, py, cov, own.map_or(ink, Ink::Rgb))
                });
                pen += self.advance(ch);
            }
            return;
        }
        self.draw_one(c, x, baseline, &mut put);
    }
    fn draw_one(&self, c: char, x: f32, baseline: f32, put: &mut impl FnMut(i32, i32, f32, Ink)) {
        if let Some((cut, size)) = self.outline_for(c) {
            outline::draw(cut, c, size, x, baseline, put);
            return;
        }
        match &*self.face {
            Face::Vector(f) => {
                let id = f.glyph_id(c);
                if let Some(g) =
                    f.outline_glyph(id.with_scale_and_position(self.size, point(x, baseline)))
                {
                    let b = g.px_bounds();
                    g.draw(|gx, gy, cov| {
                        put(
                            b.min.x as i32 + gx as i32,
                            b.min.y as i32 + gy as i32,
                            cov,
                            Ink::Lum(1.),
                        )
                    });
                }
            }
            Face::Owned(..) => {
                let Some((face, g, k)) = self.sharp(c) else {
                    return;
                };
                if face.look == sharp::Look::Smooth {
                    sharp::draw(face, g, k, x, baseline, put);
                    return;
                }
                // re913: Classic magnified (screen pixels larger than the
                // glyph's texels): rebuilt clean at the exact size and pen.
                let texel_px = k / g.per_px[0].max(g.per_px[1]);
                if texel_px > 1. + 1e-3 {
                    sharp::draw(face, g, k, x, baseline, put);
                    return;
                }
                let (Face::Owned(font, s), true) = (&*self.face, k > 1.) else {
                    // re894: Classic at 1:1 or smaller: the owned bitmap
                    // itself (area-sampled below 1:1), at the same scale.
                    let (f, s) = self.owned().unwrap();
                    if let Some((face, g, _)) = f.resolve(s, c, self.size) {
                        owned_glyph(face, g, k, x, baseline, put);
                    }
                    return;
                };
                // re894 (kept by re913): a glyph whose texels are finer than
                // the screen's pixels above 1:1 (the Name face up to twice
                // its line: the name plates) in the pixel look as before.
                if let Some((face, g, k)) =
                    sharp::of_look(font, sharp::Look::Pixel).resolve(*s, c, self.size)
                {
                    sharp::draw(face, g, k, x, baseline, put);
                }
            }
        }
    }
}

/// The owned bitmap glyph `g` of `face` at scale `k` (area-sampled; whole
/// scales on whole pixels).
fn owned_glyph(
    face: &BitmapFace,
    g: &Glyph,
    k: f32,
    x: f32,
    baseline: f32,
    put: &mut impl FnMut(i32, i32, f32, Ink),
) {
    let mut left = x + g.x * k;
    let mut top = baseline - face.ascent * k + g.y * k;
    if k.fract() == 0. {
        left = left.round();
        top = top.round();
    }
    raster(g, left, top, g.w * k, g.h * k, put);
}

/// Whether `c` is any text-code character (colour code or gaiji).
fn is_code(c: char) -> bool {
    is_colour_code(c) || is_gaiji(c)
}

/// Area-sample `g`'s texels over the box (left, top, w, h) in pixels.
fn raster(
    g: &Glyph,
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    put: &mut impl FnMut(i32, i32, f32, Ink),
) {
    if g.tw == 0 || g.th == 0 || !(w > 0. && h > 0.) || !left.is_finite() || !top.is_finite() {
        return;
    }
    let (tw, th) = (f32::from(g.tw), f32::from(g.th));
    let step = if g.color { 4 } else { 2 };
    // Texels per pixel.
    let (ku, kv) = (tw / w, th / h);
    let (x0, x1) = (left.floor() as i32, (left + w).ceil() as i32);
    let (y0, y1) = (top.floor() as i32, (top + h).ceil() as i32);
    let area = ku * kv;
    for py in y0..y1 {
        let v0 = ((py as f32 - top) * kv).clamp(0., th);
        let v1 = ((py as f32 + 1. - top) * kv).clamp(0., th);
        if v1 <= v0 {
            continue;
        }
        for px in x0..x1 {
            let u0 = ((px as f32 - left) * ku).clamp(0., tw);
            let u1 = ((px as f32 + 1. - left) * ku).clamp(0., tw);
            if u1 <= u0 {
                continue;
            }
            let mut a = 0f32;
            let mut sum = [0f32; 3];
            let mut ty = v0.floor();
            while ty < v1 {
                let wy = (v1.min(ty + 1.) - v0.max(ty)).max(0.);
                let mut tx = u0.floor();
                while tx < u1 {
                    let wx = (u1.min(tx + 1.) - u0.max(tx)).max(0.);
                    let i = ((ty as usize) * usize::from(g.tw) + tx as usize) * step;
                    let alpha = f32::from(g.texels[i + step - 1]) / 255. * wx * wy;
                    a += alpha;
                    for (k, s) in sum.iter_mut().enumerate().take(step - 1) {
                        *s += alpha * f32::from(g.texels[i + k]) / 255.;
                    }
                    tx += 1.;
                }
                ty += 1.;
            }
            if a > 0. {
                let ink = if g.color {
                    Ink::Rgb(sum.map(|s| (s / a * 255.).round().clamp(0., 255.) as u8))
                } else {
                    Ink::Lum(sum[0] / a)
                };
                put(px, py, (a / area).min(1.), ink);
            }
        }
    }
}

/// re841: the client's text-font advances for printable ASCII (0x20..0x7E),
/// numbers from its width table (the same values the owned cache carries);
/// spec data for layout tests, no glyph images.
pub const CLIENT_ASCII_ADVANCES: [u8; 95] = [
    7, 7, 7, 10, 8, 13, 11, 5, 8, 8, 9, 9, 5, 8, 5, 7, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 5, 5, 9, 9, 9,
    9, 11, 11, 11, 10, 10, 10, 9, 11, 10, 6, 9, 11, 10, 12, 10, 11, 10, 12, 11, 10, 10, 10, 11, 14,
    11, 11, 11, 8, 8, 8, 9, 9, 7, 9, 9, 9, 9, 9, 7, 9, 9, 5, 6, 9, 5, 12, 9, 10, 9, 9, 6, 8, 7, 9,
    9, 11, 9, 9, 8, 7, 6, 7, 12,
];

/// re841: a metrics-only stand-in for the owned font cache: the Text face
/// with the client's ASCII advances, 16 px cells and baseline 14, the
/// element icons 16 px and the brackets 8 px wide, and a Name face of the
/// same advances; every glyph blank. Layout tests measure strings with it
/// exactly as with the owned font, without owned data.
pub fn metrics_fixture() -> OwnedFont {
    let blank = |advance: f32, color: bool| Glyph {
        advance,
        x: 0.,
        y: 0.,
        w: advance,
        h: 16.,
        tw: 0,
        th: 0,
        texels: Vec::new(),
        color,
    };
    let ascii = || {
        (' '..='~')
            .zip(CLIENT_ASCII_ADVANCES)
            .map(|(c, w)| (c, blank(f32::from(w), false)))
    };
    let mut text: HashMap<char, Glyph> = ascii().collect();
    for i in 0..10u32 {
        let c = char::from_u32(0xE01F + i).unwrap();
        text.insert(c, blank(if i < 8 { 16. } else { 8. }, true));
    }
    OwnedFont {
        sources: [1, 1],
        text: BitmapFace {
            em: 16.,
            ascent: 14.,
            snap: true,
            glyphs: text,
        },
        name: BitmapFace {
            em: 14.,
            ascent: 11.,
            snap: false,
            glyphs: ascii().collect(),
        },
    }
}

/// `rgb` darkened by a glyph's luminance.
pub fn shade(rgb: [u8; 3], lum: f32) -> [u8; 3] {
    let l = lum.clamp(0., 1.);
    rgb.map(|v| (f32::from(v) * l).round() as u8)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn cell(advance: f32, on: &[(u16, u16)], lum: u8) -> Glyph {
        let mut texels = vec![0; 16 * 16 * 2];
        for (x, y) in on {
            let i = (usize::from(*y) * 16 + usize::from(*x)) * 2;
            texels[i] = lum;
            texels[i + 1] = 255;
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
    }

    /// A small synthetic cache (no owned data): Text has space, '?', 'A'
    /// (one white texel at (2, 10) and a dark one at (3, 10)); Name has 'B'
    /// at two texels per pixel.
    pub(crate) fn synthetic() -> OwnedFont {
        let mut text = HashMap::new();
        text.insert(' ', cell(7., &[], 0));
        text.insert('?', cell(9., &[(1, 4)], 255));
        let mut a = cell(11., &[(2, 10)], 255);
        a.texels[(10 * 16 + 3) * 2 + 1] = 255;
        text.insert('A', a);
        let mut name = HashMap::new();
        name.insert(
            'B',
            Glyph {
                advance: 8.,
                x: 0.,
                y: 0.,
                w: 9.,
                h: 11.,
                tw: 18,
                th: 22,
                texels: vec![255; 18 * 22 * 2],
                color: false,
            },
        );
        OwnedFont {
            sources: [1, 2],
            text: BitmapFace {
                em: 16.,
                ascent: 14.,
                snap: true,
                glyphs: text,
            },
            name: BitmapFace {
                em: 14.,
                ascent: 11.,
                snap: false,
                glyphs: name,
            },
        }
    }

    /// re892: a whole line as one image (the floating damage numbers):
    /// cropped to its ink, tinted, with the requested alpha; nothing for
    /// blank text.
    #[test]
    fn raster_line_crops_to_the_ink_and_tints_it() {
        let face = Face::from_bytes(synthetic().encode().unwrap()).unwrap();
        let name = face.styled(Style::Name);
        let ((w, h), px) = raster_line(&name, "BB", 14., [1., 0.5, 0.], 1.).unwrap();
        assert_eq!(px.len(), (w * h * 4) as usize);
        assert!((17..=20).contains(&w) && (11..=13).contains(&h), "{w}x{h}");
        let mid = ((h / 2 * w + 4) * 4) as usize;
        assert_eq!(&px[mid..mid + 4], &[255, 128, 0, 255]);
        let ((_, _), half) = raster_line(&name, "B", 14., [1.; 3], 0.5).unwrap();
        assert!(half.as_chunks::<4>().0.iter().all(|p| p[3] <= 128));
        assert!(raster_line(&face, "  ", 16., [1.; 3], 1.).is_none());
    }

    #[test]
    fn cache_round_trips_strictly_and_rejects_damage() {
        let font = synthetic();
        let bytes = font.encode().unwrap();
        assert_eq!(OwnedFont::decode(&bytes).unwrap(), font);
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(OwnedFont::decode(&bad).is_err());
        assert!(OwnedFont::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Face::from_bytes(b"not a font".to_vec()).is_err());
        assert!(Face::from_bytes(bytes).unwrap().is_owned());
    }

    #[test]
    fn text_face_snaps_to_whole_cells_and_shades_the_edge() {
        let face = Face::Owned(Arc::new(synthetic()), Style::Text);
        // 15 px asks for about one cell: drawn 1:1, baseline 14 down.
        let s = face.scaled(15.);
        assert_eq!((s.ascent(), s.advance('A')), (14., 11.));
        let mut hits = vec![];
        s.draw('A', 10.4, 30., |x, y, c, l| hits.push((x, y, c, l)));
        assert_eq!(
            hits,
            vec![(12, 26, 1., Ink::Lum(1.)), (13, 26, 1., Ink::Lum(0.))]
        );
        // re913: 30 px is drawn at 30 px (1.875 cells; re894 rounded it up
        // to two), its advance scaled exactly.
        assert_eq!(face.scaled(30.).advance('A'), 11. * 1.875);
        // 32 px is two cells, rebuilt clean: the lone white texel keeps its
        // 2x2 square (a one-texel dot is not shrunk), inside an even dark
        // edge one design pixel (2 px) wide, nothing stretched or blurred
        // beyond a one-pixel ramp.
        let s = face.scaled(32.);
        assert_eq!(s.advance('A'), 22.);
        let mut hits = vec![];
        s.draw('A', 0., 28., |x, y, c, l| hits.push((x, y, c, l)));
        let solid = |lum: fn(f32) -> bool| {
            let mut v: Vec<_> = hits
                .iter()
                .filter(|(_, _, c, l)| *c > 0.99 && matches!(l, Ink::Lum(l) if lum(*l)))
                .map(|(x, y, _, _)| (*x, *y))
                .collect();
            v.sort();
            v
        };
        assert_eq!(
            solid(|l| l > 0.75),
            vec![(4, 20), (4, 21), (5, 20), (5, 21)]
        );
        let dark = solid(|l| l < 0.01);
        for p in [(6, 20), (6, 21), (3, 20), (3, 21), (4, 19), (5, 22)] {
            assert!(dark.contains(&p), "{p:?} in {dark:?}");
        }
        assert!(hits
            .iter()
            .all(|(x, y, _, _)| (1..9).contains(x) && (17..25).contains(y)));
        // Unknown characters draw '?'; typographic dashes a stand-in or '?'.
        assert_eq!(face.scaled(16.).advance('Z'), 9.);
        assert_eq!(shade([200, 100, 50], 0.5), [100, 50, 25]);
    }

    #[test]
    fn name_face_area_samples_and_falls_back_to_text() {
        let face = Face::Owned(Arc::new(synthetic()), Style::Name);
        let s = face.scaled(14.);
        assert_eq!(s.advance('B'), 8.);
        let mut sum = 0.;
        s.draw('B', 0., 11., |_, _, c, _| sum += c);
        assert!((sum - 99.).abs() < 1e-3, "{sum}");
        // 'A' comes from the Text face at the Name line's size.
        assert_eq!(s.advance('A'), 11.);
    }

    /// A synthetic cache with every printable ASCII character in both
    /// faces (no owned data): strokes and a grey edge in a pattern of the
    /// character's code, so text of any length draws ink (benchmarks and
    /// cache tests of the Modern interface).
    pub(crate) fn full_ascii() -> OwnedFont {
        let mut font = synthetic();
        for c in '!'..='~' {
            let code = c as usize;
            let glyph = |tw: usize, th: usize, advance: f32, w: f32, h: f32| {
                let mut texels = vec![0u8; tw * th * 2];
                for y in 2..th - 2 {
                    for x in 2..tw - 4 {
                        let stroke =
                            (x + code).is_multiple_of(5) || (y * 3 + code).is_multiple_of(7);
                        let edge = (x + code) % 5 == 1 || (y * 3 + code) % 7 == 1;
                        if stroke || edge {
                            let i = (y * tw + x) * 2;
                            texels[i] = if stroke { 0xF8 } else { 0x30 };
                            texels[i + 1] = if (x + y) % 2 == 0 { 0x78 } else { 0x88 };
                        }
                    }
                }
                Glyph {
                    advance,
                    x: 0.,
                    y: 0.,
                    w,
                    h,
                    tw: tw as u16,
                    th: th as u16,
                    texels,
                    color: false,
                }
            };
            let text = glyph(16, 16, 9., 16., 16.);
            let name = glyph(18, 22, 9., 9., 11.);
            font.text.glyphs.insert(c, text);
            font.name.glyphs.insert(c, name);
        }
        font.name.glyphs.insert(' ', cell(5., &[], 0));
        font
    }

    /// re924: the synthetic cache with a Name 'H' in the client's D3D alpha
    /// (0x80 = opaque, dithered 0x78 / 0x88): white stroke columns on a
    /// grey edge.
    pub(crate) fn d3d_name() -> OwnedFont {
        let mut font = synthetic();
        let (tw, th) = (18usize, 22usize);
        let mut texels = vec![0u8; tw * th * 2];
        for y in 2..20 {
            for x in 2..16 {
                let stroke = (4..7).contains(&x) || (11..14).contains(&x) || (9..12).contains(&y);
                let edge = (3..8).contains(&x) || (10..15).contains(&x) || (8..13).contains(&y);
                if stroke || edge {
                    let i = (y * tw + x) * 2;
                    texels[i] = if stroke { 0xF8 } else { 0x30 };
                    texels[i + 1] = if (x + y) % 2 == 0 { 0x78 } else { 0x88 };
                }
            }
        }
        font.name.glyphs.insert(
            'H',
            Glyph {
                advance: 9.,
                x: 0.,
                y: 0.,
                w: 9.,
                h: 11.,
                tw: tw as u16,
                th: th as u16,
                texels,
                color: false,
            },
        );
        font
    }

    /// re924: the game font's Name face draws opaque where it covers (its
    /// D3D alpha read as 0x80 = opaque) and the Text face as it is; the
    /// engine font is not touched.
    #[test]
    fn game_font_faces_are_brought_to_opaque() {
        let font = d3d_name();
        assert!(
            (font.name.opacity() - 0.5).abs() < 0.02,
            "{}",
            font.name.opacity()
        );
        assert_eq!(font.text.opacity(), 1.);
        let owned = Face::from_bytes(font.encode().unwrap()).unwrap();
        let name = owned.styled(Style::Name);
        use_text_mode(TextMode::Game);
        let gain = name.scaled(14.).ink_gain();
        assert!((gain - 2.).abs() < 0.1, "{gain}");
        assert_eq!(owned.scaled(16.).ink_gain(), 1.);
        // At 1:1 a stroke texel pair covers half a pixel's alpha; with the
        // gain it is whole.
        let s = name.scaled(11.);
        let mut most = 0f32;
        s.draw('H', 0., 11., |_, _, c, _| most = most.max(c));
        assert!(most < 0.6 && most * s.ink_gain() > 0.95, "{most}");
        use_text_mode(TextMode::Outline);
        assert_eq!(name.scaled(14.).ink_gain(), 1.);
        use_text_mode(TextMode::Game);
    }

    /// The synthetic cache plus a colour fire icon (U+E01F): an 8 px box of
    /// 2x2 texels, its top-left texel red.
    fn with_gaiji() -> OwnedFont {
        let mut font = synthetic();
        let mut texels = vec![0u8; 2 * 2 * 4];
        texels[..4].copy_from_slice(&[200, 40, 10, 255]);
        font.text.glyphs.insert(
            '\u{E01F}',
            Glyph {
                advance: 8.,
                x: 0.,
                y: 0.,
                w: 8.,
                h: 16.,
                tw: 2,
                th: 2,
                texels,
                color: true,
            },
        );
        font
    }

    #[test]
    fn colour_glyphs_round_trip_and_version_one_still_reads() {
        let font = with_gaiji();
        let bytes = font.encode().unwrap();
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        assert_eq!(OwnedFont::decode(&bytes).unwrap(), font);
        assert!(font.encode_version(1).is_err(), "v1 has no colour glyphs");
        let plain = synthetic();
        let v1 = plain.encode_version(1).unwrap();
        assert_eq!(&v1[8..12], &1u32.to_le_bytes());
        assert_eq!(OwnedFont::decode(&v1).unwrap(), plain);
        assert_eq!(
            v1.len() + plain.text.glyphs.len() + plain.name.glyphs.len(),
            plain.encode().unwrap().len()
        );
    }

    #[test]
    fn gaiji_draw_in_their_colours_or_as_stand_ins_and_codes_have_no_width() {
        let face = Face::Owned(Arc::new(with_gaiji()), Style::Text);
        let s = face.scaled(16.);
        assert_eq!(s.advance('\u{E01F}'), 8.);
        let mut red = 0;
        s.draw('\u{E01F}', 0., 14., |x, y, _, ink| {
            if (x, y) == (0, 0) {
                assert_eq!(ink, Ink::Rgb([200, 40, 10]));
                red += 1;
            }
        });
        assert_eq!(red, 1);
        // The ice icon is missing: its name stands in ('?' x 3 here); the
        // auto-translate bracket is a green '{' (here '?').
        assert_eq!(s.advance('\u{E020}'), 27.);
        let mut inks = vec![];
        s.draw('\u{E027}', 0., 14., |_, _, _, ink| inks.push(ink));
        assert!(!inks.is_empty() && inks.iter().all(|i| *i == Ink::Rgb(TRANSLATE_GREEN)));
        // A version-1 face (no gaiji) and a font file spell them too.
        let plain = Face::Owned(Arc::new(synthetic()), Style::Text);
        assert_eq!(plain.scaled(16.).advance('\u{E01F}'), 36.);
        // Colour codes: no width, nothing drawn.
        assert_eq!(s.advance('\u{E102}'), 0.);
        assert_eq!(s.width("A\u{E102}A\u{E101}"), 22.);
        s.draw('\u{E102}', 0., 14., |_, _, _, _| {
            panic!("a code draws nothing")
        });
        assert_eq!(spell_gaiji("\u{E01F}+5 \u{E027}Hi\u{E028}"), "Fire+5 {Hi}");
    }

    #[test]
    fn colour_codes_take_the_clients_colours() {
        assert_eq!(code_colour('A'), None);
        assert_eq!(code_colour('\u{E101}'), Some(None), "1E 01: the text's own");
        assert_eq!(code_colour('\u{E102}'), Some(Some([128, 255, 0])));
        assert_eq!(code_colour('\u{E103}'), Some(Some([128, 128, 255])));
        assert_eq!(code_colour('\u{E108}'), Some(Some([255, 128, 64])));
        assert_eq!(code_colour('\u{E109}'), Some(None));
        // 1E n past the table and 1F n go through the colour ids.
        assert_eq!(code_colour('\u{E14F}'), Some(Some([0, 255, 0])));
        assert_eq!(code_colour('\u{E203}'), Some(Some([255, 192, 160])));
        assert_eq!(code_colour('\u{E2D5}'), Some(Some([0, 255, 0])));
        assert_eq!(code_colour('\u{E2D7}'), Some(Some([255, 64, 192])));
        assert_eq!(code_colour('\u{E2FF}'), Some(Some([255, 255, 255])));
        assert_eq!(code_tint('\u{E103}'), Some(Some([0.5, 0.5, 1.25, 1.])));
        assert!(is_colour_code('\u{E200}') && !is_colour_code('\u{E01F}'));
    }

    /// re868 / re872: choosing the engine font makes every owned face (Text
    /// and Name) draw sharp, live, and moves the generation; the metrics stay
    /// the owned font's at 1:1, the authored ASCII cells stay off, the HUD
    /// sprite text gets the owned Name face; the owned font comes back
    /// unchanged; the cache is refused as an engine font file.
    #[test]
    fn outline_mode_draws_the_bundled_font_on_the_owned_line() {
        let owned = Face::from_bytes(with_gaiji().encode().unwrap()).unwrap();
        let name = owned.styled(Style::Name);
        let figure = owned.styled(Style::Figure);
        let before = generation();
        use_text_mode(TextMode::Outline);
        assert!(generation() > before);
        assert_eq!(text_mode(), TextMode::Outline);
        assert!(engine_font_active() && !owned.takes_cell_art());
        // The owned line (16 px cell, baseline 14; Name 14 / 11) at the
        // traced font's scale: layouts measure as before.
        let s = owned.scaled(24.);
        assert_eq!((s.ascent(), s.descent()), (21., -3.));
        assert_eq!(name.scaled(14.).ascent(), 11.);
        // ASCII from the outline font (advances are not the owned cells'),
        // digits tabular, the bold cut wider than the regular.
        let s = owned.scaled(16.);
        let a = s.advance('A');
        assert!(a > 0. && a != 11., "{a}");
        let digits: Vec<f32> = ('0'..='9').map(|c| s.advance(c)).collect();
        assert!(digits.iter().all(|d| *d == digits[0]), "{digits:?}");
        assert!(figure.scaled(16.).width("1226") >= s.width("1226"));
        // A glyph draws lit fill inside a dark outline, whole pixels.
        let mut lit = 0;
        let mut dark = 0;
        s.draw('H', 3.4, 20.6, |x, y, cov, ink| {
            assert!((0..40).contains(&x) && (0..40).contains(&y));
            match ink {
                Ink::Lum(l) if l > 0.95 && cov > 0.99 => lit += 1,
                Ink::Lum(l) if l < 0.05 && cov > 0.5 => dark += 1,
                _ => {}
            }
        });
        assert!(lit > 10 && dark > 10, "{lit} {dark}");
        // A gaiji the outline font lacks falls back to the owned glyph (its
        // own colours).
        let mut colours = 0;
        s.draw('\u{E01F}', 0., 14., |_, _, _, ink| {
            colours += usize::from(matches!(ink, Ink::Rgb(_)))
        });
        assert!(colours > 0);
        // The other modes stay as they were.
        use_text_mode(TextMode::Game);
        assert_eq!(owned.scaled(16.).advance('A'), 11.);
        use_engine_font(true);
        assert_eq!(text_mode(), TextMode::Smoothed);
        assert_eq!(owned.scaled(16.).advance('A'), 11.);
        assert_eq!(text_mode_named(Some("engine")), TextMode::Outline);
        assert_eq!(text_mode_named(Some("smoothed")), TextMode::Game);
        assert_eq!(text_mode_named(Some("traced")), TextMode::Smoothed);
        assert_eq!(text_mode_named(None), TextMode::Game);
        use_text_mode(TextMode::Game);
    }

    #[test]
    fn the_engine_font_choice_switches_owned_faces_live() {
        // A font file alone (no owned cache): the choice only drops the cells.
        let file = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok());
        use_engine_font(true);
        assert!(!engine_font_active() && !engine_font_available());
        assert!(set_engine_font(synthetic().encode().unwrap()).is_err());
        if let Some(file) = file {
            let vector = Face::from_bytes(file.clone()).unwrap();
            set_engine_font(file).unwrap();
            assert!(engine_font_active() && !vector.takes_cell_art());
            assert!(matches!(engine_text_face(), Some(Face::Vector(_))));
            use_engine_font(false);
            assert!(vector.takes_cell_art());
        }
        use_engine_font(false);
        // The owned cache registers itself as the sharp source.
        let owned = Face::from_bytes(synthetic().encode().unwrap()).unwrap();
        assert!(engine_font_available() && !engine_font_active());
        let name = owned.styled(Style::Name);
        let classic = |size| owned.scaled(size).advance('A');
        // re913: the game font at the traced font's sizes (150 % at 1.5x).
        assert_eq!((classic(16.), classic(24.)), (11., 16.5));
        let mut classic_px = 0;
        owned
            .scaled(32.)
            .draw('A', 0., 28., |_, _, _, _| classic_px += 1);
        let before = generation();
        use_engine_font(true);
        assert!(generation() > before);
        assert!(engine_font_active() && owned.is_owned() && !owned.takes_cell_art());
        // The source is the first owned font registered on this thread, or
        // the fixture's when the font file came first.
        assert!(matches!(
            engine_text_face(),
            Some(Face::Owned(_, Style::Name)) | Some(Face::Vector(_))
        ));
        // 1:1 metrics; 150 % drawn at 1.5x, not rounded up to 2x.
        let s = owned.scaled(16.);
        assert_eq!((s.ascent(), s.descent(), s.advance('A')), (14., -2., 11.));
        assert_eq!(owned.scaled(24.).advance('A'), 16.5);
        assert_eq!(owned.scaled(24.).ascent(), 21.);
        assert_eq!(name.scaled(14.).advance('B'), 8.);
        // The single white texel of 'A' draws as a sharp dot in a dark edge
        // (re913: as Classic's clean rebuild does too, with its own shape).
        let mut inks = vec![];
        owned
            .scaled(32.)
            .draw('A', 0., 28., |x, y, c, i| inks.push((x, y, c, i)));
        assert_ne!(inks.len(), classic_px);
        assert!(inks
            .iter()
            .any(|(_, _, c, i)| *c > 0.5 && matches!(i, Ink::Lum(l) if *l > 0.5)));
        assert!(inks
            .iter()
            .any(|(_, _, c, i)| *c > 0.99 && matches!(i, Ink::Lum(l) if *l < 0.05)));
        // Back to the game font.
        let before = generation();
        use_engine_font(false);
        assert!(generation() > before);
        assert!(owned.is_owned() && engine_text_face().is_none());
        assert_eq!(classic(24.), 16.5);
    }
}
