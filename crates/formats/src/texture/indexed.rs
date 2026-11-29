//! Bounded B1 indexed images and the indexed prefix of observed 81 images.
//! Raw palette bytes and index order are retained. Rendering conventions can be
//! calibrated against the 81 BC copy without changing the existing BC reader.
use crate::{io, FormatError, FormatResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedImage<'a> {
    pub name: [u8; 16],
    pub width: u32,
    pub height: u32,
    /// B1's extra word, observed as 1/2; its meaning is unassigned.
    pub extra_word: Option<u32>,
    palette: &'a [u8],
    indices: &'a [u8],
}

fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidTexture(reason)
}

fn prefix(payload: &[u8], subtype: u8, palette_at: usize) -> FormatResult<IndexedImage<'_>> {
    if payload.len() < palette_at {
        return Err(FormatError::Truncated {
            offset: 0,
            wanted: palette_at,
            had: payload.len(),
        });
    }
    if payload[0] != subtype
        || io::u32_at(payload, 17)? != 40
        || io::u16_at(payload, 29)? != 1
        || io::u16_at(payload, 31)? != 8
        || io::u32_at(payload, 33)? != 0
        || io::u32_at(payload, 49)? != 0
        || io::u32_at(payload, 53)? != 32
    {
        return Err(invalid("unsupported indexed image descriptor"));
    }
    let width = io::u32_at(payload, 21)?;
    let height = io::u32_at(payload, 25)?;
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || pixels > super::MAX_PIXELS as u64 || width % 4 != 0 {
        return Err(invalid("zero, oversized or unsupported indexed row pitch"));
    }
    let indices_at = palette_at + 1024;
    let end = indices_at + pixels as usize;
    if payload.len() < end {
        return Err(FormatError::Truncated {
            offset: palette_at as u64,
            wanted: end - palette_at,
            had: payload.len() - palette_at,
        });
    }
    Ok(IndexedImage {
        name: payload[1..17].try_into().unwrap(),
        width,
        height,
        extra_word: (subtype == 0xb1).then(|| io::u32_at(payload, 57).unwrap()),
        palette: &payload[palette_at..indices_at],
        indices: &payload[indices_at..end],
    })
}

/// Observed B1 layout: descriptor, opaque extra word, 256 four-byte colors,
/// width*height indices, then only zero record-alignment padding. Widths with
/// uncalibrated row padding are rejected. No pixel allocation occurs here.
pub fn parse_b1(payload: &[u8]) -> FormatResult<IndexedImage<'_>> {
    let image = prefix(payload, 0xb1, 61)?;
    if !matches!(image.extra_word, Some(1 | 2)) {
        return Err(invalid("unsupported B1 extra word"));
    }
    let end = 61 + 1024 + image.indices.len();
    if payload.len() != end.next_multiple_of(16) || payload[end..].iter().any(|b| *b != 0) {
        return Err(invalid("invalid B1 record padding or trailing data"));
    }
    Ok(image)
}

/// Borrow the indexed prefix of an 81 image only after the existing BC parser
/// validates its complete descriptor/copy. BC decoding still uses that copy.
pub fn parse_81_prefix(payload: &[u8]) -> FormatResult<IndexedImage<'_>> {
    super::parse(payload)?;
    prefix(payload, 0x81, 57)
}

/// Retain B1 record identity and source order. These are separate from the
/// legacy BC-only collection so differing group-local names are not flattened.
pub fn collect_b1(bytes: &[u8]) -> FormatResult<Vec<(usize, [u8; 4], IndexedImage<'_>)>> {
    let mut images = Vec::new();
    for record in crate::rom::walk_chunks(bytes)? {
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        if record.declared & 0x7f == 0x20 && payload.first() == Some(&0xb1) {
            images.push((record.offset, record.tag, parse_b1(payload)?));
        }
    }
    Ok(images)
}

impl IndexedImage<'_> {
    pub fn palette(&self) -> &[[u8; 4]] {
        self.palette.as_chunks::<4>().0
    }

    pub fn indices(&self) -> &[u8] {
        self.indices
    }

    /// Explicit BGRA/bottom-up conversion, preserving stored alpha bytes.
    /// This policy fits the observed 81 RGB/BC pairs; use with B1 remains a
    /// declared same-family interpretation, not a retail opacity/UV claim.
    pub fn decode_bgra_bottom_up(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.indices.len() * 4);
        for row in self.indices.chunks_exact(self.width as usize).rev() {
            for index in row {
                let [b, g, r, a] = self.palette()[*index as usize];
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; (61usize + 1024 + 8).next_multiple_of(16)];
        bytes[0] = 0xb1;
        bytes[1..17].copy_from_slice(b"own     fixture ");
        for (offset, value) in [(17, 40u32), (21, 4), (25, 2), (53, 32), (57, 2)] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[29..31].copy_from_slice(&1u16.to_le_bytes());
        bytes[31..33].copy_from_slice(&8u16.to_le_bytes());
        bytes[61..65].copy_from_slice(&[10, 20, 30, 128]);
        bytes[65..69].copy_from_slice(&[40, 50, 60, 255]);
        bytes[1085..1093].copy_from_slice(&[0, 0, 1, 1, 1, 1, 0, 0]);
        bytes
    }

    #[test]
    fn retains_raw_identity_palette_indices_and_explicit_conversion() {
        let bytes = fixture();
        let image = parse_b1(&bytes).unwrap();
        assert_eq!(image.name, *b"own     fixture ");
        assert_eq!(image.extra_word, Some(2));
        assert_eq!(image.palette()[0], [10, 20, 30, 128]);
        assert_eq!(image.indices(), &[0, 0, 1, 1, 1, 1, 0, 0]);
        assert_eq!(
            image.decode_bgra_bottom_up(),
            [
                [60, 50, 40, 255],
                [60, 50, 40, 255],
                [30, 20, 10, 128],
                [30, 20, 10, 128],
                [30, 20, 10, 128],
                [30, 20, 10, 128],
                [60, 50, 40, 255],
                [60, 50, 40, 255],
            ]
            .concat()
        );
    }

    #[test]
    fn rejects_truncation_unknown_layout_dimensions_and_nonzero_or_extra_tail() {
        let bytes = fixture();
        for end in 0..bytes.len() {
            assert!(parse_b1(&bytes[..end]).is_err(), "end={end}");
        }
        for (offset, value) in [
            (0, 0u32),
            (17, 0),
            (21, 0),
            (21, 3),
            (21, u32::MAX),
            (25, 0),
            (25, u32::MAX),
            (29, 2),
            (31, 4),
            (33, 1),
            (49, 1),
            (53, 0),
            (57, 3),
        ] {
            let mut bad = bytes.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(parse_b1(&bad).is_err(), "offset={offset} value={value}");
        }
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() = 1;
        assert!(parse_b1(&bad).is_err());
        let mut bad = bytes;
        bad.extend_from_slice(&[0; 16]);
        assert!(parse_b1(&bad).is_err());
    }

    #[test]
    fn collection_requires_image_record_identity_and_rejects_recognized_bad_images() {
        let image = fixture();
        let mut bytes = vec![0; 48];
        bytes[32..36].copy_from_slice(b"test");
        bytes.extend_from_slice(&image);
        let region = image.len() + 16;
        let declared = |kind| ((region as u32) << 3) | kind;
        bytes[36..40].copy_from_slice(&declared(5u32).to_le_bytes());
        assert!(collect_b1(&bytes).unwrap().is_empty());
        bytes[36..40].copy_from_slice(&declared(32).to_le_bytes());
        let images = collect_b1(&bytes).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!((images[0].0, images[0].1), (32, *b"test"));
        bytes[48 + 57..48 + 61].copy_from_slice(&3u32.to_le_bytes());
        assert!(collect_b1(&bytes).is_err());
    }

    #[test]
    fn owned_b1_layouts_and_81_rgb_orientation_calibration() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        for (source, expected) in [(75, 9), (125, 10), (126, 7)] {
            let bytes = std::fs::read(root.join(format!("ROM/0/{source}.DAT"))).unwrap();
            let images = collect_b1(&bytes).unwrap();
            assert_eq!(images.len(), expected);
            for (_, _, image) in images {
                assert_eq!(image.palette().len(), 256);
                assert_eq!(image.indices().len(), (image.width * image.height) as usize);
                assert_eq!(
                    image.decode_bgra_bottom_up().len(),
                    image.indices().len() * 4
                );
            }
        }
        let mut rgb_errors = [0u64; 4]; // RGBA/raw, BGRA/raw, RGBA/reversed, BGRA/reversed.
        let mut alpha_errors = [0u64; 2]; // Preserved/reversed, doubled/reversed.
        let (mut pairs, mut pixels) = (0, 0u64);
        for source in [107, 116, 118] {
            let bytes = std::fs::read(root.join(format!("ROM/0/{source}.DAT"))).unwrap();
            for record in crate::rom::walk_chunks(&bytes).unwrap() {
                let p = &bytes[record.payload_at()..record.offset + record.region()];
                if record.declared & 0x7f != 0x20 || p.first() != Some(&0x81) {
                    continue;
                }
                let indexed = parse_81_prefix(p).unwrap();
                let bc = super::super::parse(p).unwrap().decode_rgba();
                let width = indexed.width as usize;
                let height = indexed.height as usize;
                let converted = indexed.decode_bgra_bottom_up();
                for y in 0..height {
                    for x in 0..width {
                        let i = y * width + x;
                        let raw = indexed.palette()[indexed.indices()[i] as usize];
                        for (flip, row) in [y, height - 1 - y].into_iter().enumerate() {
                            let target = &bc[(row * width + x) * 4..][..4];
                            for swap in 0..2 {
                                for channel in 0..3 {
                                    rgb_errors[flip * 2 + swap] += u64::from(
                                        raw[if swap == 0 { channel } else { 2 - channel }]
                                            .abs_diff(target[channel]),
                                    );
                                }
                            }
                        }
                        let expected_alpha = bc[i * 4 + 3];
                        alpha_errors[0] += u64::from(converted[i * 4 + 3].abs_diff(expected_alpha));
                        alpha_errors[1] += u64::from(
                            converted[i * 4 + 3]
                                .saturating_mul(2)
                                .abs_diff(expected_alpha),
                        );
                    }
                }
                pairs += 1;
                pixels += indexed.indices().len() as u64;
            }
        }
        assert_eq!(pairs, 25);
        assert_eq!(pixels, 2_879_488);
        assert!(rgb_errors[..3]
            .iter()
            .all(|error| *error > rgb_errors[3] * 3));
        assert!(alpha_errors[1] > alpha_errors[0]);
        println!(
            "owned 81 pairs={pairs} pixels={pixels} RGB_MAE={:?} reversed_alpha_MAE={:?}",
            rgb_errors.map(|error| error as f64 / (pixels * 3) as f64),
            alpha_errors.map(|error| error as f64 / pixels as f64)
        );
    }
}
