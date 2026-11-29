//! BRW1: earned Bard artifact claims. Unused is all zero, so predecessor
//! saves never carry it. A claim is permanent earned progress.
use crate::artifact_chains::Piece;

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 8] = b"FFXIBRW1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    claimed: u8,
}

impl Book {
    pub fn used(self) -> bool {
        self.claimed != 0
    }
    pub fn claimed(self, piece: Piece) -> bool {
        self.claimed & (1 << (piece as u8 - 1)) != 0
    }
    /// Returns false when already claimed.
    pub fn claim(&mut self, piece: Piece) -> bool {
        if self.claimed(piece) {
            return false;
        }
        self.claimed |= 1 << (piece as u8 - 1);
        true
    }
    pub fn validate(self) -> Result<(), String> {
        if self.claimed >> Piece::EVERY.len() != 0 {
            return Err("Invalid Bard artifact claim bits".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.used() {
            b[..8].copy_from_slice(MAGIC);
            b[8] = 1;
            b[9] = self.claimed;
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Bard artifact record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let book = Self { claimed: b[9] };
        if &b[..8] != MAGIC || b[8] != 1 || !book.used() || book.encode() != b {
            return Err("Noncanonical Bard artifact record".into());
        }
        book.validate()?;
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bard_rewards_claim_once_and_canonical_codec() {
        let mut book = Book::default();
        assert_eq!(book.encode(), [0; RECORD_SIZE]);
        assert!(book.claim(Piece::Weapon));
        assert!(!book.claim(Piece::Weapon));
        assert!(book.claim(Piece::Feet));
        let bytes = book.encode();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        let mut bad = bytes;
        bad[9] = 0xff;
        assert!(Book::decode(&bad).is_err());
        let mut pad = bytes;
        pad[15] = 1;
        assert!(Book::decode(&pad).is_err());
    }
}
