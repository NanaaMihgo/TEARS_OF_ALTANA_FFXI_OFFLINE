//! DMB model headers of the character-creation preview models: textures,
//! shader (material) objects, the name table and the shape → material map.
//! Geometry, skeleton and skins live in the paired DMP file (file ID + 1,
//! see [`crate::dmp`]).
//!
//! A DMB is a memory image of the model object in which every pointer was
//! written as the placeholder word [`PLACEHOLDER`] (`BA DD BE EF`).
//! Sections follow each other in order, aligned to 16 with 0xAD padding:
//!
//! * `DMB\0` + 12 loader-owned bytes;
//! * at 0x10 a 0xAC-byte model header holding `(count, capacity)` pairs;
//! * from 0xC0 the pointer/flag arrays, each `max(count, capacity)` words:
//!   textures ×2, shaders ×2, updaters ×2, shapes ×3, aux ×2, tags ×3
//!   (pointers, types, indices), files ×3 (pointers, types, indices),
//!   shader index per shape, shape index per shape, scene indices;
//! * texture objects, then shader objects, then per-shape matrices;
//! * the name strings (tag names then file paths), NUL-terminated and
//!   padded to 4 bytes, running to the end of the file.
//!
//! Names are located with the robust rule "the names are the last
//! `tagCount + fileCount` strings of the file" rather than by walking the
//! object region, because one object size in the shader/aux region is not
//! known for every model: on the Galka body the forward walk lands 4 bytes
//! short of the strings. [`Dmb::name_walk_delta`] reports that difference
//! for diagnostics; nothing depends on it.

use crate::error::{FormatError, FormatResult};
use crate::sqle::Reader;

/// The pointer placeholder word.
pub const PLACEHOLDER: u32 = 0xEFBE_DDBA;
/// "No value" word used by optional texture fields.
pub const NONE_WORD: u32 = 0xFFFF_FFFF;
/// Model header file offset.
pub const MODEL_HEADER: usize = 0x10;
/// Model header size.
pub const MODEL_HEADER_SIZE: usize = 0xAC;
/// Texture object header word 0.
pub const TEXTURE_TAG: u32 = 0x0007_0004;
/// Texture image descriptor word 0.
pub const IMAGE_TAG: u32 = 0x0018_0001;
/// A trailing 8-bit palette: 256 entries of R, G, B, A.
pub const PALETTE_BYTES: usize = 256 * 4;

const MAX_OBJECTS: usize = 1 << 16;
const MAX_DIM: usize = 4096;

fn bad(msg: &'static str) -> FormatError {
    FormatError::InvalidDancer(msg)
}

fn align16(x: usize) -> FormatResult<usize> {
    x.checked_next_multiple_of(16).ok_or(bad("offset overflow"))
}

/// Where a texture's pixels come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TexturePixels {
    /// The texture stores no image.
    None,
    /// Own pixel bytes, `width × height × bpp`.
    Owned(Vec<u8>),
    /// Reuses the pixels of texture `k`.
    Borrowed(usize),
}

/// One texture object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub offset: usize,
    pub width: usize,
    pub height: usize,
    /// Bytes per pixel: 4 = RGBA8 (R, G, B, A), 3 = RGB8, 1 = intensity.
    pub bpp: usize,
    pub pixels: TexturePixels,
    /// The optional second block (descriptor words 12 × 13 bytes, present
    /// when word 14 is not −1). On every 1-byte creation-head texture it is
    /// a 256-entry R, G, B, A palette.
    pub extra_block: Option<Vec<u8>>,
    /// Descriptor words 12 and 13 (`(4, 256)` for a palette).
    pub extra_dims: (u32, u32),
}

impl Texture {
    /// The 256-entry RGBA palette of an 8-bit indexed texture.
    pub fn palette(&self) -> Option<&[u8]> {
        let p = self.extra_block.as_deref()?;
        (self.bpp == 1 && self.extra_dims == (4, 256) && p.len() == PALETTE_BYTES).then_some(p)
    }
}

/// One shader (material) object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shader {
    pub offset: usize,
    /// Type word; it also fixes the object size.
    pub type_word: u32,
    /// The whole object as words (parameters other than the texture slots
    /// are not decoded).
    pub words: Vec<u32>,
    /// `(word index, texture index)` for every slot of this type; `None`
    /// when the slot is empty.
    pub texture_slots: Vec<(usize, Option<usize>)>,
    /// The base-colour texture.
    pub base_texture: Option<usize>,
}

/// Known shader types: `(type, size in words, slot word indices, base slot)`.
const SHADER_TYPES: &[(u32, usize, &[usize], usize)] = &[
    (
        0x000F_0001,
        0x60,
        &[0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x2B, 0x2C],
        0x13,
    ),
    (0x000F_0002, 0x5B, &[0x14, 0x15], 0x14),
    (0x000F_0005, 0x1B, &[0x18, 0x19], 0x18),
];

/// Category of a named object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Texture,
    Shader,
    Updater,
    Shape,
    Other(u32),
}

impl TagKind {
    fn from_word(w: u32) -> Self {
        match w {
            0 => Self::Texture,
            1 => Self::Shader,
            2 => Self::Updater,
            3 => Self::Shape,
            o => Self::Other(o),
        }
    }
}

/// A named object (`…MT` material, `Jhip` updater, `…Shape` shape, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub kind: TagKind,
    /// Index within the category's array.
    pub index: usize,
}

/// A source file reference (e.g. `RThumBSTex/RThumBS1A.rgb`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName {
    pub path: String,
    pub kind: TagKind,
    pub index: usize,
}

/// `(count, capacity)` pairs of the model header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub textures: usize,
    pub shaders: usize,
    pub updaters: usize,
    pub shapes: usize,
    pub aux: usize,
    pub tags: usize,
    pub files: usize,
    pub scenes: usize,
}

/// A decoded DMB.
#[derive(Debug, Clone, PartialEq)]
pub struct Dmb {
    pub counts: Counts,
    pub flags: u32,
    pub textures: Vec<Texture>,
    pub shaders: Vec<Shader>,
    pub tags: Vec<Tag>,
    pub files: Vec<FileName>,
    /// Material (shader index) of each shape.
    pub shader_indices: Vec<usize>,
    /// Per-shape shape index array (stored; normally the identity).
    pub shape_indices: Vec<u32>,
    /// Offset of the first name string found from the end of the file
    /// minus the offset the forward walk predicts. Zero for the Hume
    /// models; the Galka body is the known non-zero case.
    pub name_walk_delta: i64,
}

/// Read `n` strings backwards from the end of the file. Each string is
/// printable ASCII, NUL-terminated, followed by 0xAD/NUL padding, and
/// starts on a 4-byte boundary.
fn tail_strings(bytes: &[u8], n: usize) -> FormatResult<(usize, Vec<String>)> {
    let mut out = Vec::with_capacity(n);
    let mut end = bytes.len();
    let mut start = end;
    for _ in 0..n {
        while end > 0 && matches!(bytes[end - 1], 0xAD | 0) {
            end -= 1;
        }
        // `end` is now one past the last character.
        let mut s = end;
        while s > 0 && (0x20..0x7F).contains(&bytes[s - 1]) {
            s -= 1;
        }
        if s == end {
            return Err(bad("name table: expected a string"));
        }
        // The first string may be preceded by printable object bytes; the
        // 4-byte alignment of string starts trims them.
        let s4 = s.next_multiple_of(4);
        if s4 >= end {
            return Err(bad("name table: misaligned string"));
        }
        if bytes.get(end) != Some(&0) {
            return Err(bad("name table: string not NUL-terminated"));
        }
        out.push(bytes[s4..end].iter().map(|&b| b as char).collect());
        start = s4;
        end = s4;
    }
    out.reverse();
    Ok((start, out))
}

impl Dmb {
    /// Name of a category object (first tag of that kind and index).
    pub fn tag_name(&self, kind: TagKind, index: usize) -> Option<&str> {
        self.tags
            .iter()
            .find(|t| t.kind == kind && t.index == index)
            .map(|t| t.name.as_str())
    }

    pub fn shader_name(&self, shader: usize) -> Option<&str> {
        self.tag_name(TagKind::Shader, shader)
    }

    pub fn shader_by_name(&self, name: &str) -> Option<usize> {
        self.tags
            .iter()
            .find(|t| t.kind == TagKind::Shader && t.name == name)
            .map(|t| t.index)
    }

    /// Material of each shape for hair/face variant `variant` (1-based
    /// digit, i.e. the hair choice + 1). A shape whose material name ends
    /// in `CHG<d>MT` is rebound to the material with `d` replaced by the
    /// variant when such a material exists; others keep their material.
    pub fn shader_indices_for_variant(&self, variant: u32) -> Vec<usize> {
        self.shader_indices
            .iter()
            .map(|&cur| {
                self.shader_name(cur)
                    .and_then(|n| chg_variant_name(n, variant))
                    .and_then(|n| self.shader_by_name(&n))
                    .unwrap_or(cur)
            })
            .collect()
    }

    /// Resolve a texture's own pixel bytes (following one borrow).
    pub fn texture_bytes(&self, index: usize) -> Option<&[u8]> {
        let t = self.textures.get(index)?;
        let src = match &t.pixels {
            TexturePixels::Owned(p) => p,
            TexturePixels::Borrowed(k) => match &self.textures.get(*k)?.pixels {
                TexturePixels::Owned(p) => p,
                _ => return None,
            },
            TexturePixels::None => return None,
        };
        (src.len() == t.width * t.height * t.bpp).then_some(src.as_slice())
    }

    /// RGBA8 pixels of texture `index`. Stored rows are bottom-up (V = 0
    /// at the first stored row, as in the SGI `.rgb` sources); pass
    /// `top_down = true` to flip them into the usual image order.
    /// RGB8 gets alpha 255; an 8-bit texture with a palette (its own, or
    /// that of the texture whose pixels it borrows) expands through it;
    /// other 8-bit intensity becomes `(v, v, v, v)`.
    pub fn texture_rgba8(&self, index: usize, top_down: bool) -> Option<Vec<u8>> {
        let t = self.textures.get(index)?;
        let src = self.texture_bytes(index)?;
        let palette = t.palette().or_else(|| match t.pixels {
            TexturePixels::Borrowed(k) => self.textures.get(k)?.palette(),
            _ => None,
        });
        let mut out = Vec::with_capacity(t.width * t.height * 4);
        match t.bpp {
            4 => out.extend_from_slice(src),
            3 => src
                .as_chunks::<3>()
                .0
                .iter()
                .for_each(|p| out.extend_from_slice(&[p[0], p[1], p[2], 255])),
            1 => match palette {
                Some(p) => src.iter().for_each(|&v| {
                    let i = v as usize * 4;
                    out.extend_from_slice(&p[i..i + 4]);
                }),
                None => src
                    .iter()
                    .for_each(|&v| out.extend_from_slice(&[v, v, v, v])),
            },
            _ => return None,
        }
        if top_down {
            let row = t.width * 4;
            let flipped = out.chunks_exact(row).rev().flatten().copied().collect();
            out = flipped;
        }
        Some(out)
    }
}

/// `…CHG<d>MT` → the same name with `d` replaced by `variant`.
pub fn chg_variant_name(name: &str, variant: u32) -> Option<String> {
    let stem = name.strip_suffix("MT")?;
    stem.chars().last().filter(char::is_ascii_digit)?;
    let prefix = &stem[..stem.len() - 1];
    if !prefix.ends_with("CHG") || variant > 9 {
        return None;
    }
    Some(format!("{prefix}{variant}MT"))
}

/// Parse a DMB file.
pub fn parse(bytes: &[u8]) -> FormatResult<Dmb> {
    if bytes.len() < 4 || &bytes[..4] != b"DMB\0" {
        return Err(FormatError::BadMagic {
            expected: "DMB\\0".into(),
            found: format!("{:02x?}", bytes.get(..4).unwrap_or(bytes)),
        });
    }
    let word = |off: usize| Reader::new(bytes, MODEL_HEADER + off).u32();
    let pair = |off: usize| -> FormatResult<(usize, usize)> {
        let (c, cap) = (word(off)? as usize, word(off + 4)? as usize);
        if c > MAX_OBJECTS || cap > MAX_OBJECTS {
            return Err(bad("model header count out of range"));
        }
        Ok((c, cap.max(c)))
    };
    let (tex, tex_n) = pair(0x24)?;
    let (shd, shd_n) = pair(0x34)?;
    let (upd, upd_n) = pair(0x44)?;
    let (shp, shp_n) = pair(0x58)?;
    let (aux, aux_n) = pair(0x68)?;
    let (tag, tag_n) = pair(0x7C)?;
    let (fil, fil_n) = pair(0x90)?;
    let scenes = word(0xA4)? as usize;
    if scenes > MAX_OBJECTS {
        return Err(bad("scene count out of range"));
    }
    let flags = word(0xA8)?;
    let counts = Counts {
        textures: tex,
        shaders: shd,
        updaters: upd,
        shapes: shp,
        aux,
        tags: tag,
        files: fil,
        scenes,
    };

    let mut r = Reader::new(bytes, align16(MODEL_HEADER + MODEL_HEADER_SIZE)?);
    r.take(4 * (2 * tex_n + 2 * shd_n + 2 * upd_n))?;
    let _shape_ptrs = r.u32s(shp_n)?;
    let shape_matrix_ptrs = r.u32s(shp_n)?;
    r.take(4 * (shp_n + 2 * aux_n + tag_n))?;
    let tag_types = r.u32s(tag_n)?;
    let tag_indices = r.u32s(tag_n)?;
    r.take(4 * fil_n)?;
    let file_types = r.u32s(fil_n)?;
    let file_indices = r.u32s(fil_n)?;
    let shader_index_words = r.u32s(shp_n)?;
    let shape_index_words = r.u32s(shp_n)?;
    r.take(4 * shp_n.max(scenes))?;

    // Texture objects.
    let mut p = align16(r.pos())?;
    let mut textures = Vec::with_capacity(tex);
    for i in 0..tex {
        let t0 = p;
        let mut r = Reader::new(bytes, t0);
        let h = r.u32s(9)?;
        if h[0] != TEXTURE_TAG {
            return Err(bad("texture object tag mismatch"));
        }
        if h[7] == NONE_WORD {
            textures.push(Texture {
                offset: t0,
                width: 0,
                height: 0,
                bpp: 0,
                pixels: TexturePixels::None,
                extra_block: None,
                extra_dims: (0, 0),
            });
            p = r.pos();
            continue;
        }
        let d = r.u32s(15)?;
        if d[0] != IMAGE_TAG {
            return Err(bad("texture image descriptor tag mismatch"));
        }
        let (w, hgt, bpp) = (d[7] as usize, d[8] as usize, d[9] as usize);
        if !(1..=MAX_DIM).contains(&w) || !(1..=MAX_DIM).contains(&hgt) || !(1..=4).contains(&bpp) {
            return Err(bad("texture dimensions out of range"));
        }
        let mut r = Reader::new(bytes, t0 + 0x60);
        let pixels = match d[10] {
            PLACEHOLDER => {
                r = Reader::new(bytes, align16(r.pos())?);
                TexturePixels::Owned(r.take(w * hgt * bpp)?.to_vec())
            }
            NONE_WORD => TexturePixels::None,
            k if (k as usize) < tex && k as usize != i => TexturePixels::Borrowed(k as usize),
            _ => return Err(bad("texture borrow index out of range")),
        };
        let extra_block = if d[14] != NONE_WORD {
            let n = (d[12] as usize)
                .checked_mul(d[13] as usize)
                .filter(|&n| n <= MAX_DIM * MAX_DIM * 4)
                .ok_or(bad("texture extra block too large"))?;
            r = Reader::new(bytes, align16(r.pos())?);
            Some(r.take(n)?.to_vec())
        } else {
            None
        };
        p = r.pos();
        textures.push(Texture {
            offset: t0,
            width: w,
            height: hgt,
            bpp,
            pixels,
            extra_block,
            extra_dims: (d[12], d[13]),
        });
    }

    // Shader objects.
    p = align16(p)?;
    let mut shaders = Vec::with_capacity(shd);
    let slot = |w: u32| -> FormatResult<Option<usize>> {
        match w {
            PLACEHOLDER | NONE_WORD => Ok(None),
            k if (k as usize) < tex => Ok(Some(k as usize)),
            _ => Err(bad("shader texture slot out of range")),
        }
    };
    for _ in 0..shd {
        let type_word = Reader::new(bytes, p).u32()?;
        let &(_, size, slots, base) = SHADER_TYPES
            .iter()
            .find(|s| s.0 == type_word)
            .ok_or(bad("unknown shader type"))?;
        let mut r = Reader::new(bytes, p);
        let words = r.u32s(size)?;
        let texture_slots = slots
            .iter()
            .map(|&k| Ok((k, slot(words[k])?)))
            .collect::<FormatResult<Vec<_>>>()?;
        shaders.push(Shader {
            offset: p,
            type_word,
            base_texture: slot(words[base])?,
            words,
            texture_slots,
        });
        p = r.pos();
    }
    let matrices = shape_matrix_ptrs[..shp]
        .iter()
        .filter(|&&w| w == PLACEHOLDER)
        .count();
    let walk_end = p + 64 * matrices;

    // Names.
    let (names_start, mut names) = tail_strings(bytes, tag + fil)?;
    let file_paths = names.split_off(tag);
    let category_len = |k: TagKind| match k {
        TagKind::Texture => Some(tex),
        TagKind::Shader => Some(shd),
        TagKind::Updater => Some(upd),
        TagKind::Shape => Some(shp),
        TagKind::Other(_) => None,
    };
    let check = |kind: TagKind, index: u32| -> FormatResult<usize> {
        let index = index as usize;
        match category_len(kind) {
            Some(n) if index >= n => Err(bad("name index out of range for its category")),
            _ => Ok(index),
        }
    };
    let tags = names
        .into_iter()
        .zip(tag_types.iter().zip(&tag_indices))
        .map(|(name, (&t, &i))| {
            let kind = TagKind::from_word(t);
            Ok(Tag {
                name,
                kind,
                index: check(kind, i)?,
            })
        })
        .collect::<FormatResult<Vec<_>>>()?;
    let files = file_paths
        .into_iter()
        .zip(file_types.iter().zip(&file_indices))
        .map(|(path, (&t, &i))| {
            let kind = TagKind::from_word(t);
            Ok(FileName {
                path,
                kind,
                index: check(kind, i)?,
            })
        })
        .collect::<FormatResult<Vec<_>>>()?;
    let shader_indices = shader_index_words[..shp]
        .iter()
        .map(|&w| {
            let w = w as usize;
            (w < shd)
                .then_some(w)
                .ok_or(bad("shape material out of range"))
        })
        .collect::<FormatResult<Vec<_>>>()?;
    Ok(Dmb {
        counts,
        flags,
        textures,
        shaders,
        tags,
        files,
        shader_indices,
        shape_indices: shape_index_words[..shp].to_vec(),
        name_walk_delta: names_start as i64 - walk_end as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push(b: &mut Vec<u8>, w: impl IntoIterator<Item = u32>) {
        for v in w {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    fn pad16(b: &mut Vec<u8>) {
        while !b.len().is_multiple_of(16) {
            b.push(0xAD);
        }
    }

    /// 2 textures (2×2 RGBA owned, one borrowing it), 2 shaders of type
    /// 0xF0005, 2 shapes, tags for the two materials, one file.
    fn fixture() -> Vec<u8> {
        let mut b = b"DMB\0".to_vec();
        b.extend_from_slice(&[0; 12]);
        let mut h = vec![PLACEHOLDER; MODEL_HEADER_SIZE / 4];
        let set = |h: &mut Vec<u32>, off: usize, c: u32, cap: u32| {
            h[off / 4] = c;
            h[off / 4 + 1] = cap;
        };
        set(&mut h, 0x24, 2, 2);
        set(&mut h, 0x34, 2, 2);
        set(&mut h, 0x44, 0, 0);
        set(&mut h, 0x58, 2, 2);
        set(&mut h, 0x68, 0, 0);
        set(&mut h, 0x7C, 2, 2);
        set(&mut h, 0x90, 1, 1);
        h[0xA4 / 4] = 0;
        h[0xA8 / 4] = 1;
        push(&mut b, h);
        pad16(&mut b);
        push(&mut b, [PLACEHOLDER; 4]); // textures ×2
        push(&mut b, [PLACEHOLDER; 4]); // shaders ×2
        push(&mut b, [PLACEHOLDER; 6]); // shapes ×3
        push(&mut b, [PLACEHOLDER; 2]); // tag pointers
        push(&mut b, [1, 1, 0, 1]); // tag types, indices
        push(&mut b, [PLACEHOLDER, 0, 1]); // file ptr, type, index
        push(&mut b, [0, 0]); // shaderIndices
        push(&mut b, [0, 1]); // shapeIndices
        push(&mut b, [0, 0]); // sceneIndices (max(shapes, scenes))
        pad16(&mut b);
        for (i, borrow) in [PLACEHOLDER, 0].into_iter().enumerate() {
            let t0 = b.len();
            let mut th = vec![0u32; 9];
            th[0] = TEXTURE_TAG;
            push(&mut b, th);
            let mut d = vec![0u32; 15];
            d[0] = IMAGE_TAG;
            d[7] = 2;
            d[8] = 2;
            d[9] = 4;
            d[10] = borrow;
            d[14] = NONE_WORD;
            push(&mut b, d);
            assert_eq!(b.len(), t0 + 0x60);
            if i == 0 {
                pad16(&mut b);
                b.extend((0..16).map(|v| v as u8));
            }
        }
        pad16(&mut b);
        for base in [0u32, PLACEHOLDER] {
            let mut s = vec![0u32; 0x1B];
            s[0] = 0x000F_0005;
            s[0x18] = base;
            s[0x19] = 1;
            push(&mut b, s);
        }
        push(&mut b, [0; 32]); // two identity-ish matrices (contents unused)
        for name in ["hairCHG1MT", "hairCHG2MT", "RTxTex/a.rgb"] {
            b.extend_from_slice(name.as_bytes());
            b.push(0);
            while !b.len().is_multiple_of(4) {
                b.push(0xAD);
            }
        }
        b
    }

    #[test]
    fn parses_textures_shaders_and_names() {
        let b = fixture();
        let d = parse(&b).unwrap();
        assert_eq!(d.textures.len(), 2);
        assert_eq!(d.textures[1].pixels, TexturePixels::Borrowed(0));
        assert_eq!(d.texture_bytes(1).unwrap().len(), 16);
        assert_eq!(d.shaders[0].base_texture, Some(0));
        assert_eq!(d.shaders[1].base_texture, None);
        assert_eq!(
            d.shaders[1].texture_slots,
            vec![(0x18, None), (0x19, Some(1))]
        );
        assert_eq!(d.shader_name(1), Some("hairCHG2MT"));
        assert_eq!(d.files[0].path, "RTxTex/a.rgb");
        assert_eq!(d.files[0].kind, TagKind::Texture);
        assert_eq!(d.shader_indices, vec![0, 0]);
        assert_eq!(d.name_walk_delta, 0);
        assert_eq!(d.shader_indices_for_variant(2), vec![1, 1]);
        assert_eq!(d.shader_indices_for_variant(3), vec![0, 0]);
    }

    #[test]
    fn rgba_conversion_flips_bottom_up_rows() {
        let d = parse(&fixture()).unwrap();
        let raw = d.texture_rgba8(0, false).unwrap();
        assert_eq!(raw, (0..16).collect::<Vec<u8>>());
        let top = d.texture_rgba8(0, true).unwrap();
        assert_eq!(&top[..8], &[8, 9, 10, 11, 12, 13, 14, 15]);
    }

    #[test]
    fn indexed_textures_expand_through_their_palette() {
        let mut palette = vec![0u8; PALETTE_BYTES];
        palette[7 * 4..8 * 4].copy_from_slice(&[25, 14, 10, 255]);
        palette[182 * 4..183 * 4].copy_from_slice(&[87, 54, 44, 255]);
        let tex = |extra: Option<Vec<u8>>, dims| Texture {
            offset: 0,
            width: 2,
            height: 1,
            bpp: 1,
            pixels: TexturePixels::Owned(vec![7, 182]),
            extra_block: extra,
            extra_dims: dims,
        };
        let mut d = parse(&fixture()).unwrap();
        d.textures = vec![
            tex(Some(palette.clone()), (4, 256)),
            tex(None, (0, 0)),
            tex(Some(palette[..512].to_vec()), (4, 128)),
        ];
        assert_eq!(
            d.texture_rgba8(0, false).unwrap(),
            [25, 14, 10, 255, 87, 54, 44, 255]
        );
        assert_eq!(
            d.texture_rgba8(1, false).unwrap(),
            [7, 7, 7, 7, 182, 182, 182, 182]
        );
        assert!(d.textures[2].palette().is_none());
        d.textures[1].pixels = TexturePixels::Borrowed(0);
        assert_eq!(d.texture_rgba8(1, false).unwrap()[..4], [25, 14, 10, 255]);
    }

    #[test]
    fn chg_names_swap_digit() {
        assert_eq!(
            chg_variant_name("faceCHG1MT", 2).as_deref(),
            Some("faceCHG2MT")
        );
        assert_eq!(chg_variant_name("faceMT", 2), None);
        assert_eq!(chg_variant_name("faceCHGxMT", 2), None);
        assert_eq!(chg_variant_name("face1MT", 2), None);
    }

    #[test]
    fn rejects_corruption_and_truncation() {
        let b = fixture();
        for n in 0..b.len() - 3 {
            assert!(parse(&b[..n]).is_err(), "prefix {n}");
        }
        let mut c = b.clone();
        c[0] = b'X';
        assert!(parse(&c).is_err());
        // Texture count enormous.
        let mut c = b.clone();
        c[0x10 + 0x24..0x10 + 0x28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&c).is_err());
        // Shader index out of range.
        let at = 0xC0 + 4 * (4 + 4 + 6 + 2 + 4 + 3);
        let mut c = b.clone();
        c[at..at + 4].copy_from_slice(&7u32.to_le_bytes());
        assert!(parse(&c).is_err());
        // Tag index out of range.
        let at = 0xC0 + 4 * (4 + 4 + 6 + 2 + 2);
        let mut c = b;
        c[at..at + 4].copy_from_slice(&5u32.to_le_bytes());
        assert!(parse(&c).is_err());
    }
}
