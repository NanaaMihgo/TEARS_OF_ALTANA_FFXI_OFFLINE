//! IMGINFOA1 and observed IMGINFO81 BC textures, re-derived from installed bytes.
//! See docs/research/provenance.md. Only the observed 1TXD/3TXD variants
//! are accepted; 81 skips its bounded indexed prefix and uses the stored BC copy.
//! BC1/BC2 decoding follows Microsoft's public Block Compression
//! documentation; no client or third-party implementation code is consulted.

use crate::{io, rom, FormatError, FormatResult};

pub mod indexed;

const HEADER_SIZE: usize = 69;
const MAX_PIXELS: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    Bc1,
    Bc2,
}

impl Compression {
    fn block_bytes(self) -> usize {
        match self {
            Self::Bc1 => 8,
            Self::Bc2 => 16,
        }
    }
}

/// Borrowed top-level texture image. Record alignment padding is excluded.
/// The name is the complete 16-byte identifier, including space padding.
#[derive(Debug)]
pub struct Texture<'a> {
    pub name: [u8; 16],
    pub width: u32,
    pub height: u32,
    pub compression: Compression,
    data: &'a [u8],
}

fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidTexture(reason)
}

/// Decode the observed A1/81 BC headers. Unrecognised encodings are explicit errors.
/// Dimensions are nonzero and bounded to 16 million pixels before allocation.
pub fn parse(payload: &[u8]) -> FormatResult<Texture<'_>> {
    if payload.len() < HEADER_SIZE {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: HEADER_SIZE,
            had: payload.len(),
        });
    }
    if !matches!(payload[0], 0xa1 | 0x81) || io::u32_at(payload, 17)? != 40 {
        return Err(invalid("expected A1/81 with a 40-byte image descriptor"));
    }
    let width = io::u32_at(payload, 21)?;
    let height = io::u32_at(payload, 25)?;
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || pixels > MAX_PIXELS as u64 {
        return Err(invalid("zero or oversized image dimensions"));
    }
    let bc_header = if payload[0] == 0x81 {
        // [OBS] ROM/0/107,116,118: descriptor, 256 four-byte colors,
        // width*height index bytes, then the same 12-byte BC descriptor as A1.
        // No palette alpha normalization or retail indexed layout is assumed.
        if io::u16_at(payload, 29)? != 1
            || io::u16_at(payload, 31)? != 8
            || io::u32_at(payload, 33)? != 0
            || io::u32_at(payload, 49)? != 0
            || io::u32_at(payload, 53)? != 32
            || width % 4 != 0
            || height % 4 != 0
        {
            return Err(invalid("unsupported 81 indexed-prefix descriptor"));
        }
        57 + 256 * 4 + pixels as usize
    } else {
        57
    };
    let data_at = bc_header + 12;
    if payload.len() < data_at {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: data_at,
            had: payload.len(),
        });
    }
    let compression = match &payload[bc_header..bc_header + 4] {
        b"1TXD" => Compression::Bc1,
        b"3TXD" => Compression::Bc2,
        _ => return Err(invalid("unsupported BC compression tag")),
    };
    let blocks_x = (width as usize).div_ceil(4);
    let blocks_y = (height as usize).div_ceil(4);
    let pitch = blocks_x * compression.block_bytes();
    let size = pitch * blocks_y;
    if io::u32_at(payload, bc_header + 4)? as usize != size
        || io::u32_at(payload, bc_header + 8)? as usize != pitch
    {
        return Err(invalid("compressed size or block-row pitch mismatch"));
    }
    let data = payload
        .get(data_at..data_at + size)
        .ok_or(FormatError::Truncated {
            offset: data_at as u64,
            wanted: size,
            had: payload.len() - data_at,
        })?;
    Ok(Texture {
        name: payload[1..17].try_into().unwrap(),
        width,
        height,
        compression,
        data,
    })
}

/// Find A1/81 BC textures using container record boundaries, never a byte signature
/// search. Malformed recognized images fail. Type-5 animation records can also
/// start with 0x81, so that variant requires the observed image record type0x20.
///
/// [OBS] 27O: the `ston` rigs (ROM/130/119-126) also carry type-5 records
/// (`rp*`/`rpk*`, float payloads) whose first byte is 0xa1 but whose word at
/// 17 is not the 40-byte image descriptor. A non-image record starting with
/// 0xa1 is therefore an image only when it carries that descriptor. Every
/// input this function accepted before still yields exactly the same images:
/// such a record used to fail the whole walk, so no accepted input had one.
pub fn textures(bytes: &[u8]) -> FormatResult<Vec<Texture<'_>>> {
    let mut result = Vec::new();
    for record in rom::walk_chunks(bytes)? {
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        let image_record = record.declared & 0x7f == 0x20;
        if (payload.first() == Some(&0xa1) && (image_record || has_image_descriptor(payload)))
            || (image_record && payload.first() == Some(&0x81))
        {
            result.push(parse(payload)?);
        }
    }
    Ok(result)
}

/// The A1 image descriptor-size word (40) at payload offset 17.
fn has_image_descriptor(payload: &[u8]) -> bool {
    io::u32_at(payload, 17).is_ok_and(|size| size == 40)
}

impl Texture<'_> {
    pub fn compressed_data(&self) -> &[u8] {
        self.data
    }

    /// Row-major RGBA8, preserving alpha and stored row orientation. No gamma
    /// conversion, premultiplication, normal-map interpretation, or mipmaps.
    pub fn decode_rgba(&self) -> Vec<u8> {
        let width = self.width as usize;
        let height = self.height as usize;
        let mut rgba = vec![0; width * height * 4];
        let blocks_x = width.div_ceil(4);
        for (index, block) in self
            .data
            .chunks_exact(self.compression.block_bytes())
            .enumerate()
        {
            let color = if self.compression == Compression::Bc2 {
                &block[8..]
            } else {
                block
            };
            let c0 = u16::from_le_bytes(color[0..2].try_into().unwrap());
            let c1 = u16::from_le_bytes(color[2..4].try_into().unwrap());
            let mut palette = [rgb565(c0), rgb565(c1), [0; 4], [0; 4]];
            if self.compression == Compression::Bc2 || c0 > c1 {
                palette[2] = interpolate(palette[0], palette[1], 2, 1);
                palette[3] = interpolate(palette[0], palette[1], 1, 2);
            } else {
                palette[2] = interpolate(palette[0], palette[1], 1, 1);
                // BC1 index 3 is transparent black in three-color mode.
            }
            let selectors = u32::from_le_bytes(color[4..8].try_into().unwrap());
            let alpha = if self.compression == Compression::Bc2 {
                u64::from_le_bytes(block[..8].try_into().unwrap())
            } else {
                0
            };
            for pixel in 0..16 {
                let x = (index % blocks_x) * 4 + pixel % 4;
                let y = (index / blocks_x) * 4 + pixel / 4;
                if x >= width || y >= height {
                    continue;
                }
                let mut texel = palette[((selectors >> (pixel * 2)) & 3) as usize];
                if self.compression == Compression::Bc2 {
                    texel[3] = ((alpha >> (pixel * 4)) & 15) as u8 * 17;
                }
                let at = (y * width + x) * 4;
                rgba[at..at + 4].copy_from_slice(&texel);
            }
        }
        rgba
    }
}

fn rgb565(value: u16) -> [u8; 4] {
    let r = ((value >> 11) & 31) as u8;
    let g = ((value >> 5) & 63) as u8;
    let b = (value & 31) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
        255,
    ]
}

fn interpolate(a: [u8; 4], b: [u8; 4], wa: u16, wb: u16) -> [u8; 4] {
    let mut out = [0, 0, 0, 255];
    for i in 0..3 {
        out[i] = ((u16::from(a[i]) * wa + u16::from(b[i]) * wb) / (wa + wb)) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut p = vec![0; HEADER_SIZE];
        p[0] = 0xa1;
        for (at, value) in [
            (17, 40),
            (21, width),
            (25, height),
            (61, data.len() as u32),
            (65, width.div_ceil(4) * if tag == b"1TXD" { 8 } else { 16 }),
        ] {
            p[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        p[57..61].copy_from_slice(tag);
        p.extend_from_slice(data);
        p
    }

    #[test]
    fn bc1_modes_and_selectors() {
        let p = image(4, 4, b"1TXD", &[0, 248, 224, 7, 0xe4, 0xe4, 0xe4, 0xe4]);
        let rgba = parse(&p).unwrap().decode_rgba();
        assert_eq!(
            &rgba[..16],
            &[255, 0, 0, 255, 0, 255, 0, 255, 170, 85, 0, 255, 85, 170, 0, 255]
        );
        let p = image(4, 4, b"1TXD", &[0, 0, 255, 255, 0xe4, 0xe4, 0xe4, 0xe4]);
        assert_eq!(
            &parse(&p).unwrap().decode_rgba()[8..16],
            &[127, 127, 127, 255, 0, 0, 0, 0]
        );
    }

    #[test]
    fn bc2_explicit_alpha_and_four_color_mode() {
        let mut block = vec![0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe];
        block.extend_from_slice(&[0, 0, 255, 255, 255, 255, 255, 255]);
        let p = image(4, 4, b"3TXD", &block);
        let rgba = parse(&p).unwrap().decode_rgba();
        for (i, texel) in rgba.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(texel, &[170, 170, 170, i as u8 * 17]);
        }
    }

    #[test]
    fn partial_blocks_and_block_rows() {
        let block = [0, 248, 0, 0, 0, 0, 0, 0];
        let p = image(5, 3, b"1TXD", &block.repeat(2));
        let rgba = parse(&p).unwrap().decode_rgba();
        assert_eq!(rgba.len(), 5 * 3 * 4);
        assert!(rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 0, 0, 255]));
        let mut blocks = block.to_vec();
        blocks.extend_from_slice(&[224, 7, 0, 0, 0, 0, 0, 0]);
        let p = image(4, 5, b"1TXD", &blocks);
        assert_eq!(&parse(&p).unwrap().decode_rgba()[64..68], &[0, 255, 0, 255]);
    }

    #[test]
    fn rejects_bad_headers_sizes_and_truncation() {
        let p = image(4, 4, b"1TXD", &[0; 8]);
        for end in 0..p.len() {
            assert!(parse(&p[..end]).is_err());
        }
        for (at, value) in [
            (0, 0),
            (17, 0),
            (21, 0),
            (25, u32::MAX),
            (61, 9),
            (65, 9),
            (57, 0),
        ] {
            let mut bad = p.clone();
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(parse(&bad).is_err(), "offset {at}");
        }
    }

    #[test]
    fn indexed_prefix_uses_checked_bc_copy_not_palette_or_tail_guessing() {
        let mut payload = vec![0; 57 + 1024 + 16 + 12 + 16];
        payload[0] = 0x81;
        payload[1..17].copy_from_slice(b"model   fixture ");
        for (at, value) in [(17, 40u32), (21, 4), (25, 4), (53, 32)] {
            payload[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        payload[29..31].copy_from_slice(&1u16.to_le_bytes());
        payload[31..33].copy_from_slice(&8u16.to_le_bytes());
        let at = 57 + 1024 + 16;
        payload[at..at + 4].copy_from_slice(b"3TXD");
        payload[at + 4..at + 8].copy_from_slice(&16u32.to_le_bytes());
        payload[at + 8..at + 12].copy_from_slice(&16u32.to_le_bytes());
        payload[at + 12..at + 20].fill(255);
        payload[at + 20..at + 22].copy_from_slice(&0xf800u16.to_le_bytes());
        let image = parse(&payload).unwrap();
        assert_eq!(image.decode_rgba(), [255, 0, 0, 255].repeat(16));
        assert_eq!(image.compressed_data().len(), 16);
        for end in [57, 100, at, at + 11, payload.len() - 1] {
            assert!(parse(&payload[..end]).is_err());
        }
        for (offset, value) in [
            (21, u32::MAX),
            (25, 0),
            (31, 4),
            (49, 1),
            (53, 0),
            (at, 0),
            (at + 4, 15),
            (at + 8, 8),
        ] {
            let mut bad = payload.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(parse(&bad).is_err(), "offset {offset}");
        }
    }
    #[test]
    fn indexed_image_record_type_is_distinct_from_animation_prefix() {
        fn container(kind: u32) -> Vec<u8> {
            let mut bytes = vec![0; 32 + 96];
            bytes[32..36].copy_from_slice(b"test");
            bytes[36..40].copy_from_slice(&((96u32 << 3) | kind).to_le_bytes());
            bytes[48] = 0x81;
            bytes
        }
        assert!(textures(&container(5)).unwrap().is_empty());
        assert!(textures(&container(0x20)).is_err());
    }
    /// A container of one `kind` record whose payload is `payload`.
    fn record(kind: u32, tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let region = (16 + payload.len()).next_multiple_of(16);
        let mut bytes = vec![0; 32];
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&(((region as u32) << 3) | kind).to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(payload);
        bytes.resize(32 + region, 0);
        bytes
    }

    #[test]
    fn non_image_a1_records_without_the_descriptor_are_not_images() {
        // [OBS] ROM/130/119-126 type-5 `rp*`/`rpk*` records begin 0xa1 0x01
        // with 0x0440 or 0 after it and float words; their word at 17 is
        // never 40. Shape only (no owned bytes): the old walk failed here.
        let mut effect = vec![0u8; 304 - 16];
        effect[..4].copy_from_slice(&[0xa1, 0x01, 0x40, 0x04]);
        effect[16..20].copy_from_slice(&1f32.to_le_bytes());
        effect[20..24].copy_from_slice(&1f32.to_le_bytes());
        for kind in [5, 7, 0x2b] {
            assert!(textures(&record(kind, b"rp32", &effect))
                .unwrap()
                .is_empty());
        }
        // A short non-image record starting 0xa1 is not an image either.
        assert!(textures(&record(5, b"rpk1", &[0xa1, 1]))
            .unwrap()
            .is_empty());
        // The same bytes in an image record (type 0x20) still fail.
        assert!(textures(&record(0x20, b"rp32", &effect)).is_err());
        // A non-image record carrying the 40-byte descriptor is still read
        // as an image, exactly as before, and a malformed one still fails.
        let image = image(4, 4, b"1TXD", &[0, 248, 224, 7, 0xe4, 0xe4, 0xe4, 0xe4]);
        let container = record(5, b"pk  ", &image);
        let found = textures(&container).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].decode_rgba(), parse(&image).unwrap().decode_rgba());
        let mut bad = image.clone();
        bad[57..61].copy_from_slice(b"9TXD");
        assert!(textures(&record(5, b"pk  ", &bad)).is_err());
        // Image records and the 0x81 rule are unchanged.
        assert_eq!(textures(&record(0x20, b"pk  ", &image)).unwrap().len(), 1);
        let mut animation = vec![0u8; 80];
        animation[0] = 0x81;
        assert!(textures(&record(5, b"anim", &animation))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn installed_stone_statue_rigs_decode_their_bc2_images() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        for (file, statue) in [
            ("ROM/130/119.DAT", &b"tim     orkstone"[..]),
            ("ROM/130/121.DAT", b"tim     kameston"),
            ("ROM/130/123.DAT", b"tim     yagston "),
            ("ROM/130/125.DAT", b"tim     gobst   "),
        ] {
            let bytes = std::fs::read(root.join(file)).unwrap();
            // The type-5 records that used to stop the walk are present.
            let skipped = rom::walk_chunks(&bytes)
                .unwrap()
                .iter()
                .filter(|r| {
                    r.declared & 0x7f != 0x20
                        && bytes.get(r.payload_at()) == Some(&0xa1)
                        && !has_image_descriptor(&bytes[r.payload_at()..r.offset + r.region()])
                })
                .count();
            assert_eq!(skipped, 6, "{file}");
            let images = textures(&bytes).unwrap();
            assert_eq!(images.len(), 5, "{file}");
            assert_eq!(&images[0].name[..], statue);
            for image in images {
                assert_eq!(image.compression, Compression::Bc2);
                let rgba = image.decode_rgba();
                assert_eq!(rgba.len(), image.width as usize * image.height as usize * 4);
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]));
            }
        }
    }

    #[test]
    fn installed_indexed_prefix_bc_copies_are_bounded_and_nonempty() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        for (file, count) in [("ROM/0/116.DAT", 8), ("ROM/0/118.DAT", 16)] {
            let bytes = std::fs::read(std::path::Path::new(&root).join(file)).unwrap();
            let images = textures(&bytes).unwrap();
            assert_eq!(images.len(), count);
            for image in images {
                assert_eq!(image.compression, Compression::Bc2);
                let rgba = image.decode_rgba();
                assert_eq!(rgba.len(), image.width as usize * image.height as usize * 4);
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]));
            }
        }
    }
    #[test]
    fn installed_zone_and_separate_texture() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        for (file, count, compression) in [
            ("ROM/0/126.DAT", 40, Compression::Bc2),
            ("ROM/92/0.DAT", 1, Compression::Bc1),
        ] {
            let bytes = std::fs::read(root.join(file)).unwrap();
            let images = textures(&bytes).unwrap();
            assert_eq!(images.len(), count);
            for texture in images {
                assert_eq!(texture.compression, compression);
                let rgba = texture.decode_rgba();
                assert_eq!(
                    rgba.len(),
                    texture.width as usize * texture.height as usize * 4
                );
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[..3] != [0, 0, 0]));
            }
        }
    }
}
