//! Original `info` fields retained independently of legacy character caches.
//! Observed against owned PC gear; unknown fields remain raw, not guessed.
use crate::{rom, FormatError, FormatResult};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquipmentInfo {
    pub record_offset: usize,
    pub raw: [u8; 16],
}
impl EquipmentInfo {
    pub fn weapon_animation(&self) -> Option<(u8, u8)> {
        (self.raw[3] != 255 && self.raw[4] != 255).then_some((self.raw[3], self.raw[4]))
    }
    pub fn grip_reference(&self) -> Option<u8> {
        (self.raw[6] != 255).then_some(self.raw[6])
    }
    pub fn waist_variant(&self) -> FormatResult<u8> {
        match self.raw[9] {
            0 | 255 => Ok(0),
            value @ (1 | 2) => Ok(value),
            _ => Err(FormatError::InvalidCharacterMesh("unknown waist variant")),
        }
    }
    pub fn ranged_type(&self) -> Option<u8> {
        (self.raw[14] != 255).then_some(self.raw[14])
    }
}

pub fn collect(bytes: &[u8]) -> FormatResult<Option<EquipmentInfo>> {
    let mut result = None;
    for record in rom::walk_chunks(bytes)? {
        if record.tag != *b"info" || record.declared & 127 != 0x45 {
            continue;
        }
        if result.is_some() || record.region() != 32 {
            return Err(FormatError::InvalidCharacterMesh(
                "ambiguous/unsupported gear info",
            ));
        }
        result = Some(EquipmentInfo {
            record_offset: record.offset,
            raw: bytes[record.payload_at()..record.payload_at() + 16]
                .try_into()
                .unwrap(),
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 64];
        bytes[..4].copy_from_slice(b"test");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        bytes[32..36].copy_from_slice(b"info");
        bytes[36..40].copy_from_slice(&0x145u32.to_le_bytes());
        bytes[48..64].fill(255);
        bytes
    }
    #[test]
    fn preserves_fields_and_rejects_truncation_duplicate_unknown_variant() {
        let mut b = fixture();
        b[51] = 10;
        b[52] = 0;
        b[54] = 112;
        b[57] = 2;
        b[62] = 3;
        let info = collect(&b).unwrap().unwrap();
        assert_eq!(info.record_offset, 32);
        assert_eq!(info.weapon_animation(), Some((10, 0)));
        assert_eq!(info.grip_reference(), Some(112));
        assert_eq!(info.waist_variant().unwrap(), 2);
        assert_eq!(info.ranged_type(), Some(3));
        for n in 0..b.len() {
            assert!(collect(&b[..n]).is_err() || n == 32);
        }
        b.extend_from_within(32..64);
        assert!(collect(&b).is_err());
        b.truncate(64);
        b[57] = 3;
        assert!(collect(&b).unwrap().unwrap().waist_variant().is_err());
        let missing = collect(&fixture()).unwrap().unwrap();
        assert_eq!(missing.grip_reference(), None);
        assert_eq!(missing.weapon_animation(), None);
        assert_eq!(missing.waist_variant().unwrap(), 0);
    }
}
