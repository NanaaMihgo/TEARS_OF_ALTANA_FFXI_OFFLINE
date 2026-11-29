//! Little-endian read helpers shared by all format modules. FFXI client
//! data is x86-era little-endian throughout.

use crate::error::{FormatError, FormatResult};

#[inline]
pub fn u16_at(buf: &[u8], offset: usize) -> FormatResult<u16> {
    let b: [u8; 2] = buf
        .get(offset..offset + 2)
        .ok_or(FormatError::Truncated {
            offset: offset as u64,
            wanted: 2,
            had: buf.len().saturating_sub(offset),
        })?
        .try_into()
        .unwrap();
    Ok(u16::from_le_bytes(b))
}

#[inline]
pub fn u32_at(buf: &[u8], offset: usize) -> FormatResult<u32> {
    let b: [u8; 4] = buf
        .get(offset..offset + 4)
        .ok_or(FormatError::Truncated {
            offset: offset as u64,
            wanted: 4,
            had: buf.len().saturating_sub(offset),
        })?
        .try_into()
        .unwrap();
    Ok(u32::from_le_bytes(b))
}

#[inline]
pub fn f32_at(buf: &[u8], offset: usize) -> FormatResult<f32> {
    Ok(f32::from_bits(u32_at(buf, offset)?))
}

#[inline]
pub fn ascii_at(buf: &[u8], offset: usize, len: usize) -> FormatResult<String> {
    let bytes = buf
        .get(offset..offset + len)
        .ok_or(FormatError::Truncated {
            offset: offset as u64,
            wanted: len,
            had: buf.len().saturating_sub(offset),
        })?;
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_endian_reads() {
        let buf = [0x78, 0x56, 0x34, 0x12];
        assert_eq!(u16_at(&buf, 2).unwrap(), 0x1234);
        assert_eq!(u32_at(&buf, 0).unwrap(), 0x1234_5678);
        assert_eq!(f32_at(&buf, 0).unwrap().to_bits(), 0x1234_5678);
    }

    #[test]
    fn truncated_error() {
        let buf = [0x01u8; 3];
        assert!(u32_at(&buf, 0).is_err());
    }
}
