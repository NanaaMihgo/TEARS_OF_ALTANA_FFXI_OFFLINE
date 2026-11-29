//! Owned status-effect icon records (front end S4f).
//!
//! Clean-room: the layout comes from the HUD study notes and from inspecting
//! the user's owned icon containers. A container is a flat array of 0x1800-byte
//! records, one per status id. Each record holds encoded text first; at +0x284
//! an image record starts:
//! - one type byte, 0x91 `[HIGH]` (uncompressed);
//! - the 16-byte name, `sts_icon` plus an 8-byte icon name;
//! - a 40-byte bitmap descriptor (width, height, one plane, 8 or 32 bits);
//! - for 8 bits, 256 four-byte BGRA palette entries, then one index per pixel;
//!   for 32 bits, BGRA pixels.
//!
//! Rows are stored bottom-up and alpha runs 0..0x80 (0x80 = opaque) on every
//! owned record `[HIGH]`; both are normalised here to top-down straight RGBA.
use crate::error::{FormatError, FormatResult};
use crate::io::{u16_at, u32_at};

/// Bytes per status record.
pub const RECORD: usize = 0x1800;
/// Offset of the image record inside a status record.
pub const IMAGE_AT: usize = 0x284;
const TYPE: u8 = 0x91;
const DESCRIPTOR: usize = 40;
const MAX_SIDE: u32 = 64;

fn bad(why: &'static str) -> FormatError {
    FormatError::InvalidTexture(why)
}

/// One decoded status icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    /// The 8-byte icon name after `sts_icon` (e.g. `st02_32 `).
    pub name: [u8; 8],
    pub width: u32,
    pub height: u32,
    /// Top-down straight RGBA, alpha 0..255.
    pub rgba: Vec<u8>,
}

/// Number of whole status records in a container.
pub fn count(container: &[u8]) -> usize {
    container.len() / RECORD
}

/// Decode the icon of status `id`.
pub fn icon(container: &[u8], id: u16) -> FormatResult<Icon> {
    let start = usize::from(id) * RECORD;
    let record = container
        .get(start..start + RECORD)
        .ok_or(FormatError::Truncated {
            offset: start as u64,
            wanted: RECORD,
            had: container.len().saturating_sub(start),
        })?;
    let p = &record[IMAGE_AT..];
    if p[0] != TYPE || &p[1..9] != b"sts_icon" {
        return Err(bad("status record has no sts_icon image"));
    }
    image(p)
}

/// Decode one uncompressed (type 0x91) image record starting at its type
/// byte: the 8-byte category (not checked here), the 8-byte name, the
/// bitmap descriptor and the pixels. Owned item records carry the same
/// image record (re732, `crate::item_record`).
pub fn image(p: &[u8]) -> FormatResult<Icon> {
    if p.len() < 17 || p[0] != TYPE {
        return Err(bad("not an uncompressed image record"));
    }
    let mut name = [0u8; 8];
    name.copy_from_slice(&p[9..17]);
    let h = 17;
    if u32_at(p, h)? as usize != DESCRIPTOR {
        return Err(bad("status icon descriptor is not 40 bytes"));
    }
    let width = u32_at(p, h + 4)?;
    let height = u32_at(p, h + 8)?;
    let planes = u16_at(p, h + 12)?;
    let bits = u16_at(p, h + 14)?;
    let compression = u32_at(p, h + 16)?;
    if !(1..=MAX_SIDE).contains(&width)
        || !(1..=MAX_SIDE).contains(&height)
        || planes != 1
        || compression != 0
    {
        return Err(bad("unsupported status icon descriptor"));
    }
    let pixels = (width * height) as usize;
    let data = h + DESCRIPTOR;
    let texel = |b: &[u8]| -> [u8; 4] {
        // BGRA with alpha 0x80 = opaque.
        [
            b[2],
            b[1],
            b[0],
            (u16::from(b[3]) * 255 / 128).min(255) as u8,
        ]
    };
    let stored: Vec<[u8; 4]> = match bits {
        32 => p
            .get(data..data + pixels * 4)
            .ok_or(bad("truncated 32-bit status icon"))?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| texel(b))
            .collect(),
        8 => {
            let palette = p
                .get(data..data + 1024)
                .ok_or(bad("truncated status icon palette"))?;
            p.get(data + 1024..data + 1024 + pixels)
                .ok_or(bad("truncated 8-bit status icon"))?
                .iter()
                .map(|&i| texel(&palette[usize::from(i) * 4..usize::from(i) * 4 + 4]))
                .collect()
        }
        _ => return Err(bad("status icon is neither 8 nor 32 bits")),
    };
    let mut rgba = Vec::with_capacity(pixels * 4);
    for row in (0..height as usize).rev() {
        for t in &stored[row * width as usize..(row + 1) * width as usize] {
            rgba.extend_from_slice(t);
        }
    }
    Ok(Icon {
        name,
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(bits: u16) -> Vec<u8> {
        let mut r = vec![0u8; RECORD];
        let p = &mut r[IMAGE_AT..];
        p[0] = TYPE;
        p[1..9].copy_from_slice(b"sts_icon");
        p[9..17].copy_from_slice(b"st00_32 ");
        let mut d = Vec::new();
        for v in [40u32, 2, 2] {
            d.extend(v.to_le_bytes());
        }
        d.extend(1u16.to_le_bytes());
        d.extend(bits.to_le_bytes());
        d.extend([0u8; 24]);
        p[17..57].copy_from_slice(&d);
        if bits == 32 {
            // Bottom row first: blue, green; then top row: red, half white.
            let px: [[u8; 4]; 4] = [
                [255, 0, 0, 0x80],
                [0, 255, 0, 0x80],
                [0, 0, 255, 0x80],
                [255, 255, 255, 0x40],
            ];
            for (i, t) in px.iter().enumerate() {
                p[57 + 4 * i..61 + 4 * i].copy_from_slice(t);
            }
        } else {
            p[57..61].copy_from_slice(&[0, 0, 255, 0x80]);
            p[61..65].copy_from_slice(&[255, 0, 0, 0]);
            p[57 + 1024..57 + 1028].copy_from_slice(&[1, 1, 0, 0]);
        }
        r
    }

    #[test]
    fn decodes_bottom_up_bgra_and_palettes() {
        let mut c = vec![0u8; RECORD];
        c.extend(record(32));
        assert_eq!(count(&c), 2);
        let i = icon(&c, 1).unwrap();
        assert_eq!(&i.name, b"st00_32 ");
        assert_eq!(
            &i.rgba[..4],
            &[255, 0, 0, 255],
            "top-left is the last stored row"
        );
        assert_eq!(&i.rgba[4..8], &[255, 255, 255, 127]);
        assert_eq!(&i.rgba[8..12], &[0, 0, 255, 255]);
        let p = icon(&record(8), 0).unwrap();
        assert_eq!(&p.rgba[..4], &[255, 0, 0, 255], "top row is index 0");
        assert_eq!(&p.rgba[8..12], &[0, 0, 255, 0], "bottom row is index 1");
        assert_eq!(&p.rgba[12..16], &[0, 0, 255, 0]);
    }

    #[test]
    fn rejects_bad_records() {
        assert!(icon(&record(32), 1).is_err(), "out of range");
        let mut r = record(32);
        r[IMAGE_AT] = 0x81;
        assert!(icon(&r, 0).is_err());
        let r = record(16);
        assert!(icon(&r, 0).is_err());
        assert!(icon(&record(32)[..RECORD - 1], 0).is_err());
    }
}
