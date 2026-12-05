//! Bounded reader for owned FFXI menu-area maps.
//!
//! The supported bitmap layout is derived from the installed map DATs and the
//! public Windows bitmap header fields. It does not read or embed client code.

use crate::{FormatError, FormatResult};

const IMAGE_OFFSET: usize = 0x41;
const BITMAP_HEADER_SIZE: usize = 40;
const PIXEL_LIMIT: usize = 16 * 1024 * 1024;

/// Decoded row-major RGBA area map. Rows are top-to-bottom for UI presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaMap {
    pub name: [u8; 16],
    pub width: u32,
    pub height: u32,
    rgba: Vec<u8>,
}

impl AreaMap {
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// Parse a menu map DAT using the verified 8-bit indexed bitmap variant.
///
/// The accepted resource has the `menumap ` tag, a 40-byte bitmap descriptor,
/// one 256-entry BGRA palette and exactly enough bytes for its pixel indices.
/// Palette alpha is expanded from the observed 7-bit range to 8-bit.
pub fn parse(bytes: &[u8]) -> FormatResult<AreaMap> {
    let descriptor_end = IMAGE_OFFSET + BITMAP_HEADER_SIZE;
    let header_end = descriptor_end + 4;
    if bytes.len() < header_end {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: header_end,
            had: bytes.len(),
        });
    }
    if bytes[0x30] != 0xb1 || bytes[0x31..0x39] != *b"menumap " {
        return Err(FormatError::InvalidMap("missing menumap resource tag"));
    }
    let name: [u8; 16] = bytes[0x31..0x41].try_into().unwrap();
    let header = &bytes[IMAGE_OFFSET..header_end];
    let read_u16 =
        |offset: usize| u16::from_le_bytes(header[offset..offset + 2].try_into().unwrap());
    let read_u32 =
        |offset: usize| u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap());

    let width = read_u32(4);
    let height = read_u32(8);
    let pixel_count = u64::from(width) * u64::from(height);
    if read_u32(0) != BITMAP_HEADER_SIZE as u32
        || width == 0
        || height == 0
        || pixel_count > PIXEL_LIMIT as u64
        || read_u16(12) != 1
        || read_u16(14) != 8
        || read_u32(16) != 0
        || u32::from_le_bytes(bytes[descriptor_end..header_end].try_into().unwrap()) != 10
    {
        return Err(FormatError::InvalidMap("unsupported bitmap descriptor"));
    }

    let palette_start = header_end;
    let pixel_start = palette_start + 256 * 4;
    let end = pixel_start + pixel_count as usize;
    if bytes.len() < end {
        return Err(FormatError::Truncated {
            offset: pixel_start as u64,
            wanted: pixel_count as usize,
            had: bytes.len().saturating_sub(pixel_start),
        });
    }

    let mut rgba = vec![0; pixel_count as usize * 4];
    let row_bytes = width as usize;
    let row_stride = row_bytes * 4;
    for y in 0..height as usize {
        let source_row = height as usize - 1 - y;
        for x in 0..row_bytes {
            let palette_index = bytes[pixel_start + source_row * row_bytes + x] as usize;
            let palette_at = palette_start + palette_index * 4;
            let destination = y * row_stride + x * 4;
            let [blue, green, red, alpha] = bytes[palette_at..palette_at + 4] else {
                unreachable!("palette entries are fixed-width")
            };
            rgba[destination..destination + 4].copy_from_slice(&[
                red,
                green,
                blue,
                alpha.saturating_mul(2),
            ]);
        }
    }

    Ok(AreaMap {
        name,
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(width: u32, height: u32, indices: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; IMAGE_OFFSET + BITMAP_HEADER_SIZE + 4 + 256 * 4];
        bytes[0x30] = 0xb1;
        bytes[0x31..0x41].copy_from_slice(b"menumap m_102_00");
        let h = &mut bytes[IMAGE_OFFSET..IMAGE_OFFSET + BITMAP_HEADER_SIZE];
        h[0..4].copy_from_slice(&40u32.to_le_bytes());
        h[4..8].copy_from_slice(&width.to_le_bytes());
        h[8..12].copy_from_slice(&height.to_le_bytes());
        h[12..14].copy_from_slice(&1u16.to_le_bytes());
        h[14..16].copy_from_slice(&8u16.to_le_bytes());
        let type_at = IMAGE_OFFSET + BITMAP_HEADER_SIZE;
        bytes[type_at..type_at + 4].copy_from_slice(&10u32.to_le_bytes());
        let palette = type_at + 4;
        bytes[palette..palette + 4].copy_from_slice(&[10, 20, 30, 64]);
        bytes[palette + 4..palette + 8].copy_from_slice(&[40, 50, 60, 128]);
        bytes.extend_from_slice(indices);
        bytes
    }

    #[test]
    fn decodes_indexed_palette_and_flips_bottom_up_rows() {
        // Source rows are bottom-up: [bottom-left, bottom-right, top-left, top-right].
        let map = parse(&bitmap(2, 2, &[0, 1, 1, 0])).unwrap();
        assert_eq!(map.width, 2);
        assert_eq!(map.height, 2);
        assert_eq!(&map.rgba()[..8], &[60, 50, 40, 255, 30, 20, 10, 128]);
        assert_eq!(&map.rgba()[8..], &[30, 20, 10, 128, 60, 50, 40, 255]);
    }

    #[test]
    fn rejects_wrong_tag_unsupported_layout_and_truncated_pixels() {
        let mut bytes = bitmap(2, 2, &[0, 1, 1, 0]);
        bytes[0x31] = b'x';
        assert!(matches!(parse(&bytes), Err(FormatError::InvalidMap(_))));

        let mut bytes = bitmap(2, 2, &[0, 1, 1, 0]);
        bytes[0x30] = 0xa1;
        assert!(matches!(parse(&bytes), Err(FormatError::InvalidMap(_))));

        let mut bytes = bitmap(2, 2, &[0, 1, 1, 0]);
        bytes[IMAGE_OFFSET + 14..IMAGE_OFFSET + 16].copy_from_slice(&24u16.to_le_bytes());
        assert!(matches!(parse(&bytes), Err(FormatError::InvalidMap(_))));

        let bytes = bitmap(2, 2, &[0, 1]);
        assert!(matches!(parse(&bytes), Err(FormatError::Truncated { .. })));
    }

    #[test]
    fn rejects_empty_and_oversized_dimensions_before_allocation() {
        let mut bytes = bitmap(1, 1, &[0]);
        bytes[IMAGE_OFFSET + 4..IMAGE_OFFSET + 8].copy_from_slice(&0u32.to_le_bytes());
        assert!(matches!(parse(&bytes), Err(FormatError::InvalidMap(_))));

        let mut bytes = bitmap(1, 1, &[0]);
        bytes[IMAGE_OFFSET + 4..IMAGE_OFFSET + 8]
            .copy_from_slice(&((PIXEL_LIMIT as u32) + 1).to_le_bytes());
        bytes[IMAGE_OFFSET + 8..IMAGE_OFFSET + 12].copy_from_slice(&1u32.to_le_bytes());
        assert!(matches!(parse(&bytes), Err(FormatError::InvalidMap(_))));
    }

    #[test]
    fn owned_latheine_menu_map() {
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/17/26.DAT")).unwrap();
        let map = parse(&bytes).unwrap();
        assert_eq!(&map.name, b"menumap m_102_00");
        assert_eq!((map.width, map.height), (512, 512));
        assert_eq!(map.rgba().len(), 512 * 512 * 4);
        assert!(map
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 255));
    }
}
