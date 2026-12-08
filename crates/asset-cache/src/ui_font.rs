//! re840: the private owned font cache (`FFXIUIFN`, format in
//! [`ui::font`]), converted from two explicitly chosen owned files:
//! - the English in-game menu set `ROM/119/51.DAT`: the `font moji` texture
//!   (the client's general text font, 16 px cells in a 64-column grid), the
//!   `fontshp` sprite sheet and the `font font` texture it draws from (the
//!   HUD / name-plate font, letters and digits at two texels per pixel);
//! - the client binary `FFXiMain.dll`: the text font's width table, the
//!   1,088 signed bytes stored 0x200 bytes after the binary's own
//!   `font    moji    ` resource name (clean-room reading: a cell's advance
//!   is its table entry; cells past the table advance 14).
//!
//! Decoded client behaviour (re840 study of the owned binary, prose only):
//! a single byte 0x20.. draws cell `byte - 0x20`; a two-byte Shift-JIS code
//! is turned into its JIS row and column and packed into the cells after
//! the 96 single-byte ones, the gaps of the standard's sparse rows skipped
//! ([`jis_cell`]); the English client's own code page puts Windows-1252
//! 0x80..0xFF at cells 704.. ([`cp1252`]). The HUD font draws sprite
//! `byte - 0x20` of `fontshp` and advances by the sprite's width - 1.
//!
//! Engine-authored selection: printable ASCII, Windows-1252 0x80..0xFF and
//! the symbols in [`JIS_SYMBOLS`] for the text face (cells without pixels are
//! left out); ASCII and the ellipsis (sprite 108) for the name face; the
//! name face's line (14 px) and the text face's baseline (14 px down the
//! 16 px cell) are engine policy measured from the glyphs. re841: the name
//! face's baseline 11 is the client's own placement: its name-plate routine
//! has no baseline and hangs every `fontshp` sprite from the line top at the
//! sprite's own vertex offset (letters 0..11, descenders to 13), advancing
//! by the sprite's width - 1 (0x8E..0xA8 drawn at 0.8 and 0xAA at 0.5 of
//! their size, centred). The status icons of `fontshp` are not cached.
//!
//! re841: the text face also holds the `usgaiji` colour glyphs ([`gaiji`]):
//! the client's text routine draws Shift-JIS 0xEF1F..0xEF2F (its packed
//! cells 0x2115..0x2125) from that sheet, sprite `code - 0xEF1F`, and its
//! width routine measures them by the sprite's box.
//!
//! No owned bytes are embedded here.
use formats::menu_layout::{self, name_str};
use std::{collections::HashMap, fs::File, io::Read, path::Path};
use ui::font::{fnv, BitmapFace, Glyph, OwnedFont};

/// The text font texture.
pub const MOJI: &[u8; 16] = b"font    moji    ";
/// The HUD font sheet and its texture.
pub const SHEET: &str = "fontshp";
pub const SHEET_TEXTURE: &[u8; 16] = b"font    font    ";
/// re841: the gaiji sheet (colour images of the codes from 0xEF1F).
pub const GAIJI_SHEET: &str = "usgaiji";
/// The width table's distance from the resource name in the reference
/// client, and its length. Later clients move it a little (0x204 in one), so
/// [`width_table`] takes the first valid table within [`TABLE_WINDOW`].
pub const TABLE_OFFSET: usize = 0x200;
pub const TABLE_LEN: usize = 0x440;
/// How far past the resource name the width table is looked for.
pub const TABLE_WINDOW: usize = 0x400;
/// Advance of a cell past the table.
pub const WIDE: i8 = 14;
/// The first cell of the Windows-1252 upper half.
pub const CP1252_CELL: usize = 704;
/// Largest accepted source.
pub const MAX_SOURCE: usize = 16 * 1024 * 1024;
/// The `fontshp` ellipsis sprite.
pub const ELLIPSIS_SPRITE: usize = 108;

/// Symbols the text face takes from the standard's rows 1 and 2 (JIS X
/// 0208 codes; public standard, engine-authored selection).
pub const JIS_SYMBOLS: [(char, u16); 34] = [
    ('・', 0x2126),
    ('〜', 0x2141),
    ('「', 0x2156),
    ('」', 0x2157),
    ('『', 0x2158),
    ('』', 0x2159),
    ('【', 0x215a),
    ('】', 0x215b),
    ('≤', 0x2165),
    ('≥', 0x2166),
    ('∞', 0x2167),
    ('♂', 0x2169),
    ('♀', 0x216a),
    ('☆', 0x2179),
    ('★', 0x217a),
    ('○', 0x217b),
    ('●', 0x217c),
    ('◎', 0x217d),
    ('◇', 0x217e),
    ('◆', 0x2221),
    ('□', 0x2222),
    ('■', 0x2223),
    ('△', 0x2224),
    ('▲', 0x2225),
    ('▽', 0x2226),
    ('▼', 0x2227),
    ('※', 0x2228),
    ('→', 0x222a),
    ('←', 0x222b),
    ('↑', 0x222c),
    ('↓', 0x222d),
    ('♪', 0x2276),
    ('〒', 0x2229),
    ('～', 0x2141),
];

/// The text-font cell of a JIS X 0208 code in rows 1 and 2, packed as the
/// client packs them (row 1 whole from cell 96, row 2's unassigned runs
/// skipped).
pub fn jis_cell(code: u16) -> Option<usize> {
    let (row, col) = (usize::from(code >> 8), usize::from(code & 0xff));
    if !(0x21..=0x22).contains(&row) || !(0x21..=0x7e).contains(&col) {
        return None;
    }
    let base = 96 + (row - 0x21) * 94;
    Some(match code {
        ..=0x2239 => base + col - 0x21,
        0x223a..=0x2249 => base + col - 0x21 - 11,
        0x224a..=0x225b => base + col - 0x21 - 19,
        0x225c..=0x2271 => base + col - 0x21 - 30,
        0x2272..=0x227e => base + col - 0x21 - 37,
        _ => return None,
    })
}

/// Windows-1252's upper half (undefined codes `None`).
pub fn cp1252(b: u8) -> Option<char> {
    const LOW: [u16; 32] = [
        0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
        0x0152, 0, 0x017d, 0, 0, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc,
        0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
    ];
    match b {
        0x80..=0x9f => Some(LOW[usize::from(b - 0x80)])
            .filter(|c| *c != 0)
            .and_then(|c| char::from_u32(c.into())),
        0xa1..=0xff if b != 0xad => Some(char::from(b)),
        _ => None,
    }
}

/// Every text-face character and its cell.
pub fn text_cells() -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = (0x20u8..=0x7e)
        .map(|b| (char::from(b), usize::from(b) - 0x20))
        .collect();
    out.extend(
        (0x80u8..=0xff).filter_map(|b| cp1252(b).map(|c| (c, CP1252_CELL + usize::from(b) - 0x80))),
    );
    out.extend(
        JIS_SYMBOLS
            .iter()
            .filter_map(|(c, code)| jis_cell(*code).map(|i| (*c, i))),
    );
    out
}

/// The width table read from the owned client binary.
pub fn width_table(dll: &[u8]) -> Result<Vec<i8>, String> {
    let hits: Vec<usize> = dll
        .windows(16)
        .enumerate()
        .filter(|(_, w)| *w == MOJI)
        .map(|(i, _)| i)
        .collect();
    let [at] = hits[..] else {
        return Err(format!(
            "The client binary names the text font {} times, not once.",
            hits.len()
        ));
    };
    // Printable ASCII must advance 1..=16 and every cell 0..=16. The text
    // between the name and the table (its cell descriptions) never passes.
    let valid = |table: &[u8]| {
        table[..95].iter().all(|w| (1..=16).contains(w)) && table.iter().all(|w| *w <= 16)
    };
    (0..=TABLE_WINDOW)
        .filter_map(|distance| dll.get(at + distance..at + distance + TABLE_LEN))
        .find(|table| valid(table))
        .map(|table| table.iter().map(|b| *b as i8).collect())
        .ok_or_else(|| "The client binary's text font width table was not found.".into())
}

fn lum_alpha(rgba: &[u8], width: usize, rect: (usize, usize, usize, usize)) -> Vec<u8> {
    let (x0, y0, w, h) = rect;
    let mut out = Vec::with_capacity(w * h * 2);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let i = (y * width + x) * 4;
            let l = (u16::from(rgba[i]) + u16::from(rgba[i + 1]) + u16::from(rgba[i + 2])) / 3;
            out.push(l as u8);
            out.push(rgba[i + 3]);
        }
    }
    out
}

/// Convert the owned menu set and client binary.
pub fn convert(menu: &[u8], dll: &[u8]) -> Result<OwnedFont, String> {
    if menu.len() > MAX_SOURCE || dll.len() > MAX_SOURCE {
        return Err("An owned font source exceeds its size bound.".into());
    }
    let widths = width_table(dll)?;
    let textures = formats::texture::textures(menu).map_err(|e| e.to_string())?;
    let find = |name: &[u8; 16]| {
        textures
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                format!(
                    "The menu set has no texture {:?}.",
                    String::from_utf8_lossy(name)
                )
            })
    };
    let moji = find(MOJI)?;
    if moji.width != 1024 || moji.height != 2048 {
        return Err("The text font texture is not 1024x2048.".into());
    }
    let rgba = moji.decode_rgba();
    let mut text = HashMap::new();
    for (c, cell) in text_cells() {
        let (x, y) = ((cell % 64) * 16, (cell / 64) * 16);
        let texels = lum_alpha(&rgba, 1024, (x, y, 16, 16));
        if c != ' ' && texels.chunks(2).all(|p| p[1] == 0) {
            continue;
        }
        let advance = widths.get(cell).copied().unwrap_or(WIDE);
        text.insert(
            c,
            Glyph {
                advance: f32::from(advance),
                x: 0.,
                y: 0.,
                w: 16.,
                h: 16.,
                tw: 16,
                th: 16,
                texels,
                color: false,
            },
        );
    }
    let font_tex = find(SHEET_TEXTURE)?;
    let font_rgba = font_tex.decode_rgba();
    let mut sheet = None;
    for r in formats::rom::walk_chunks_raw_tags(menu).map_err(|e| e.to_string())? {
        let p = &menu[r.payload_at()..r.offset + r.region()];
        if r.declared & 0x7f == menu_layout::SHEET_TYPE {
            let s = menu_layout::parse_sheet(p).map_err(|e| e.to_string())?;
            if name_str(&s.name) == SHEET {
                sheet = Some(s);
                break;
            }
        }
    }
    let sheet = sheet.ok_or("The menu set has no fontshp sheet.")?;
    let mut name = HashMap::new();
    let picks = (0x20u8..=0x7e)
        .map(|b| (char::from(b), usize::from(b) - 0x20))
        .chain([('…', ELLIPSIS_SPRITE), ('\u{8c}', ELLIPSIS_SPRITE)]);
    for (c, i) in picks {
        let Some([q]) = sheet.sprites.get(i).map(Vec::as_slice) else {
            continue;
        };
        if !q.texture.eq_ignore_ascii_case(SHEET_TEXTURE) {
            continue;
        }
        let (x0, y0) = q.verts[0];
        let (x1, y1) = q.verts[3];
        let (u, v, tw, th) = (q.u, q.v, q.w, q.h);
        if x1 < x0 || y1 < y0 || u < 0 || v < 0 || tw < 0 || th < 0 || tw > 64 || th > 64 {
            return Err(format!("fontshp sprite {i} is out of range."));
        }
        let (u, v, tw, th) = (u as usize, v as usize, tw as usize, th as usize);
        if u + tw > font_tex.width as usize || v + th > font_tex.height as usize {
            return Err(format!("fontshp sprite {i} reads outside its texture."));
        }
        name.insert(
            c,
            Glyph {
                advance: f32::from((x1 - x0 - 1).max(0)),
                x: f32::from(x0),
                y: f32::from(y0),
                w: f32::from(x1 - x0),
                h: f32::from(y1 - y0),
                tw: tw as u16,
                th: th as u16,
                texels: lum_alpha(&font_rgba, font_tex.width as usize, (u, v, tw, th)),
                color: false,
            },
        );
    }
    for (c, g) in gaiji(menu, &textures)? {
        text.insert(c, g);
    }
    let font = OwnedFont {
        sources: [fnv(menu), fnv(dll)],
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
    };
    // Round-trip through the strict reader.
    OwnedFont::decode(&font.encode()?)
}

fn find_sheet(menu: &[u8], name: &str) -> Result<Option<menu_layout::SpriteSheet>, String> {
    for r in formats::rom::walk_chunks_raw_tags(menu).map_err(|e| e.to_string())? {
        let p = &menu[r.payload_at()..r.offset + r.region()];
        if r.declared & 0x7f == menu_layout::SHEET_TYPE {
            let s = menu_layout::parse_sheet(p).map_err(|e| e.to_string())?;
            if name_str(&s.name) == name {
                return Ok(Some(s));
            }
        }
    }
    Ok(None)
}

/// re841: the `usgaiji` sprites as colour glyphs of the text face, one per
/// gaiji code from 0xEF1F (characters per `formats::text_codes`). Each
/// sprite's quads are composited (nearest texel, the quad's vertex colour
/// with 0x80 = 1.0, source over; the quads' additive blend flags are not
/// modelled, engine policy) into a box spanning the quads' horizontal
/// extent and the 16 px cell; the advance is that extent, as the client's
/// width routine measures a gaiji by its sprite's box.
pub fn gaiji(
    menu: &[u8],
    textures: &[formats::texture::Texture<'_>],
) -> Result<Vec<(char, Glyph)>, String> {
    let Some(sheet) = find_sheet(menu, GAIJI_SHEET)? else {
        return Ok(Vec::new());
    };
    let mut decoded: HashMap<[u8; 16], (usize, usize, Vec<u8>)> = HashMap::new();
    let mut out = Vec::new();
    let last = usize::from(formats::text_codes::GAIJI_LAST - formats::text_codes::GAIJI_FIRST);
    for (i, quads) in sheet.sprites.iter().enumerate().take(last + 1) {
        let c = formats::text_codes::gaiji(formats::text_codes::GAIJI_FIRST + i as u16)
            .ok_or("gaiji character")?;
        let xs = quads
            .iter()
            .flat_map(|q| q.verts.iter().map(|v| i32::from(v.0)));
        let (x0, x1) = xs.fold((i32::MAX, i32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        if quads.is_empty() || x1 <= x0 || x1 - x0 > i32::from(ui::font::MAX_TEXELS) || x0 < -16 {
            continue;
        }
        let (w, h) = ((x1 - x0) as usize, 16usize);
        let mut rgba = vec![0f32; w * h * 4];
        for q in quads {
            let Some(tex) = textures
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(&q.texture))
            else {
                continue;
            };
            let (tw, th, pixels) = decoded
                .entry(q.texture)
                .or_insert_with(|| (tex.width as usize, tex.height as usize, tex.decode_rgba()));
            let (qx0, qy0, qx1, qy1) = q.bounds();
            let (qw, qh) = (i32::from(qx1 - qx0), i32::from(qy1 - qy0));
            if qw <= 0 || qh <= 0 || q.w <= 0 || q.h <= 0 || q.u < 0 || q.v < 0 {
                continue;
            }
            let tint = q.colors[0].map(|v| f32::from(v) / 128.);
            for dy in 0..qh {
                for dx in 0..qw {
                    let (px, py) = (i32::from(qx0) + dx - x0, i32::from(qy0) + dy);
                    if px < 0 || py < 0 || px as usize >= w || py as usize >= h {
                        continue;
                    }
                    let su = q.u as usize + (dx * i32::from(q.w) / qw) as usize;
                    let sv = q.v as usize + (dy * i32::from(q.h) / qh) as usize;
                    if su >= *tw || sv >= *th {
                        continue;
                    }
                    let s = &pixels[(sv * *tw + su) * 4..][..4];
                    let a = (f32::from(s[3]) / 255. * tint[3]).clamp(0., 1.);
                    if a <= 0. {
                        continue;
                    }
                    let d = &mut rgba[(py as usize * w + px as usize) * 4..][..4];
                    for k in 0..3 {
                        let src = (f32::from(s[k]) / 255. * tint[k]).clamp(0., 1.);
                        d[k] = src * a + d[k] * (1. - a);
                    }
                    d[3] = a + d[3] * (1. - a);
                }
            }
        }
        if rgba.chunks(4).all(|p| p[3] == 0.) {
            continue;
        }
        // The composite is premultiplied; the cache keeps straight colour.
        let texels = rgba
            .chunks(4)
            .flat_map(|p| {
                let a = p[3];
                let un = |v: f32| {
                    if a > 0. {
                        ((v / a).min(1.) * 255.).round() as u8
                    } else {
                        0
                    }
                };
                [un(p[0]), un(p[1]), un(p[2]), (a * 255.).round() as u8]
            })
            .collect();
        out.push((
            c,
            Glyph {
                advance: (x1 - x0) as f32,
                x: x0 as f32,
                y: 0.,
                w: w as f32,
                h: h as f32,
                tw: w as u16,
                th: h as u16,
                texels,
                color: true,
            },
        ));
    }
    Ok(out)
}

pub fn read(path: &Path) -> Result<OwnedFont, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open font cache: {e}"))?
        .take(ui::font::MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded font cache: {e}"))?;
    OwnedFont::decode(&b)
}

pub fn write(path: &Path, font: &OwnedFont) -> Result<(), String> {
    crate::area::write_payload(path, &font.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jis_rows_pack_as_the_client_packs_them() {
        // Row 1 starts after the 96 single-byte cells; row 2's arrows and
        // the music note land past its unassigned runs.
        assert_eq!(jis_cell(0x2121), Some(96));
        assert_eq!(jis_cell(0x2223), Some(192));
        assert_eq!(jis_cell(0x222a), Some(199));
        assert_eq!(jis_cell(0x2276), Some(96 + 94 + 0x55 - 37));
        assert_eq!(jis_cell(0x2321), None);
        assert_eq!(cp1252(0x85), Some('…'));
        assert_eq!(cp1252(0xe9), Some('é'));
        assert_eq!(cp1252(0x81), None);
        let cells = text_cells();
        assert!(cells.contains(&('A', 33)) && cells.contains(&('é', 704 + 0x69)));
    }

    #[test]
    fn width_table_is_found_once_beside_the_resource_name() {
        // The name, its cell descriptions (text), then the table: at the
        // reference distance and moved a little, as in a later client.
        let at = |distance: usize| {
            let mut dll = vec![b'C'; 0x900];
            dll[0x40..0x50].copy_from_slice(MOJI);
            let start = 0x40 + distance;
            for (i, b) in dll[start..start + TABLE_LEN].iter_mut().enumerate() {
                *b = if i < 95 { 9 } else { 14 };
            }
            dll
        };
        for distance in [TABLE_OFFSET, TABLE_OFFSET + 4] {
            let t = width_table(&at(distance)).unwrap();
            assert_eq!((t[0], t[100], t.len()), (9, 14, TABLE_LEN));
        }
        let mut twice = at(TABLE_OFFSET);
        twice[0x10..0x20].copy_from_slice(MOJI);
        assert!(width_table(&twice).is_err());
        // A cell past 16 or a blank printable cell is no table.
        let mut wide = at(TABLE_OFFSET);
        wide[0x40 + TABLE_OFFSET + 300] = 17;
        assert!(width_table(&wide).is_err());
        let mut text = vec![b'C'; 0x900];
        text[0x40..0x50].copy_from_slice(MOJI);
        assert!(width_table(&text).is_err());
    }

    /// With FFXI_DATA_DIR, the owned install converts: the cache holds the
    /// client's width for 'A' and 'i', a full ASCII name face and stays small.
    /// Contract: it converts with a full ASCII name face; reference: the
    /// widths and the gaiji.
    #[test]
    fn owned_install_converts_when_present() {
        let Some(dir) = owned_tests::install() else {
            return;
        };
        let dir = Path::new(&dir);
        let (Ok(menu), Ok(dll)) = (
            std::fs::read(dir.join("ROM/119/51.DAT")),
            std::fs::read(dir.join("FFXiMain.dll")),
        ) else {
            return;
        };
        let font = convert(&menu, &dll).unwrap();
        assert!((' '..='~').all(|c| font.name.glyphs.contains_key(&c)));
        // The exact widths and marks are the reference install's.
        if !owned_tests::is_reference() {
            return;
        }
        assert_eq!(font.text.glyphs[&'A'].advance, 11.);
        assert_eq!(font.text.glyphs[&'i'].advance, 5.);
        assert!((' '..='~').all(|c| font.name.glyphs.contains_key(&c)));
        assert!(font.text.glyphs.contains_key(&'é') && font.text.glyphs.contains_key(&'→'));
        // re841: the gaiji: eight 16 px element icons, the 8 px
        // auto-translate brackets (green, red), six on/off marks.
        let g = |code: u16| &font.text.glyphs[&formats::text_codes::gaiji(code).unwrap()];
        for code in 0xEF1F..=0xEF26 {
            assert!(g(code).color && g(code).advance == 16., "{code:x}");
        }
        let (open, close) = (g(0xEF27), g(0xEF28));
        assert_eq!((open.advance, close.advance), (8., 8.));
        let mean = |gl: &Glyph| {
            let mut s = [0u32; 3];
            for p in gl.texels.chunks(4).filter(|p| p[3] > 128) {
                for k in 0..3 {
                    s[k] += u32::from(p[k]);
                }
            }
            s
        };
        let (o, c) = (mean(open), mean(close));
        assert!(
            o[1] > o[0] && c[0] > c[1],
            "green open, red close: {o:?} {c:?}"
        );
        assert_eq!(
            (0xEF1F..=0xEF2F)
                .filter(|code| font
                    .text
                    .glyphs
                    .contains_key(&formats::text_codes::gaiji(*code).unwrap()))
                .count(),
            16
        );
        assert!(font.encode().unwrap().len() < 1024 * 1024);
    }

    /// re872: with FFXI_DATA_DIR, the owned font rebuilt sharp covers the
    /// game's text (printable ASCII, the Latin-1 letters and punctuation, the
    /// client's symbols and the gaiji: element icons, auto-translate
    /// brackets, on/off marks) with glyphs of its own, every one with ink
    /// but the space, and its stems stay sharp at 150 % and 200 %.
    #[test]
    fn owned_font_rebuilds_sharp_with_full_coverage() {
        use ui::font::sharp::{crisp_scale, Shape, SharpFont};
        use ui::font::{Face, Ink, Style};
        let Some(dir) = owned_tests::reference() else {
            return;
        };
        let dir = Path::new(&dir);
        let (Ok(menu), Ok(dll)) = (
            std::fs::read(dir.join("ROM/119/51.DAT")),
            std::fs::read(dir.join("FFXiMain.dll")),
        ) else {
            return;
        };
        let font = std::sync::Arc::new(convert(&menu, &dll).unwrap());
        let sharp = SharpFont::derive(&font);
        let symbols = "¡¢£¥§©«®°±²³´µ¶·¹º»¼½¾¿ÀÁÂÄÅÆÇÈÉÊËÍÎÏÑÒÓÔÖ×ØÙÚÛÜßàáâäåæçèéêëìíîïñòóôöøùúûüŒœ–—‘’“”•…‰€™←↑→↓∞≤≥■□▲△▼▽◆◇○◎●★☆♀♂♪「」『』【】・～※";
        let gaiji = (0xEF1F..=0xEF2E).map(|c| formats::text_codes::gaiji(c).unwrap());
        for c in (' '..='~').chain(symbols.chars()).chain(gaiji) {
            let g = sharp
                .text
                .glyphs
                .get(&c)
                .unwrap_or_else(|| panic!("{c:?} has no glyph of its own"));
            assert_eq!(g.advance, font.text.glyphs[&c].advance, "{c:?}");
            assert_eq!(g.shape == Shape::Blank, c == ' ', "{c:?}");
            if matches!(c as u32, 0xE01F..=0xE028) {
                assert!(matches!(g.shape, Shape::Colour(..)), "{c:?}");
            }
        }
        assert!((' '..='~').all(|c| sharp.has(Style::Name, c)));
        // 'l' is a stem: about k full white pixels at 150 % and 200 %,
        // its sides at most one partly covered pixel each.
        // Read as the viewer reads the cache (which registers the source).
        let face = Face::from_bytes(font.encode().unwrap()).unwrap();
        ui::font::use_engine_font(true);
        assert!(ui::font::engine_font_active());
        for size in [24., 32.] {
            let k = crisp_scale(size, 16., true);
            let s = face.scaled(size);
            let mut row = vec![];
            s.draw('l', 0., 14. * k, |x, y, c, ink| {
                if y == (9. * k) as i32 {
                    row.push((x, c, ink));
                }
            });
            let white = row
                .iter()
                .filter(|(_, c, i)| *c > 0.99 && matches!(i, Ink::Lum(l) if *l > 0.98))
                .count();
            let soft = row
                .iter()
                .filter(|(_, c, i)| matches!(i, Ink::Lum(l) if l * c > 0.05 && l * c < 0.95))
                .count();
            assert!(white as f32 >= k - 0.5 && soft <= 2, "{size}: {row:?}");
        }
        ui::font::use_engine_font(false);
    }
}
