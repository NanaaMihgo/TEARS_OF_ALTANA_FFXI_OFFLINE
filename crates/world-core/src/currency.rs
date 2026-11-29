//! Authored character gil, bounded and independent of retail economy claims.
use crate::area::fingerprint;
pub const RECORD_SIZE: usize = 24;
pub const MAX_GIL: u32 = 99_999_999;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wallet {
    enabled: bool,
    gil: u32,
}
impl Wallet {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn gil(self) -> u32 {
        self.gil
    }
    /// Legacy activation grants no starting money.
    pub fn prepare(self) -> Self {
        Self {
            enabled: true,
            ..self
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.gil > MAX_GIL || (!self.enabled && self.gil != 0) {
            return Err("Invalid gil balance.".into());
        }
        Ok(())
    }
    pub(crate) fn debit(&mut self, amount: u32) -> bool {
        if !self.enabled || amount == 0 {
            return false;
        }
        let Some(next) = self.gil.checked_sub(amount) else {
            return false;
        };
        self.gil = next;
        true
    }
    pub(crate) fn credit(&mut self, amount: u32) -> bool {
        if !self.enabled || amount == 0 {
            return false;
        }
        let Some(next) = self.gil.checked_add(amount).filter(|n| *n <= MAX_GIL) else {
            return false;
        };
        self.gil = next;
        true
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"GIL1");
            b[8..16].copy_from_slice(&rules_identity().to_le_bytes());
            b[16..20].copy_from_slice(&self.gil.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid gil record extent.".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"GIL1"
            || b[4..8] != [0; 4]
            || b[20..24] != [0; 4]
            || u64::from_le_bytes(b[8..16].try_into().unwrap()) != rules_identity()
        {
            return Err("Invalid gil rules/header/padding.".into());
        }
        let value = Self {
            enabled: true,
            gil: u32::from_le_bytes(b[16..20].try_into().unwrap()),
        };
        value.validate()?;
        Ok(value)
    }
}
pub fn rules_identity() -> u64 {
    fingerprint(
        b"own-gil-v1:cap99999999:no-starting-grant:checked-whole-transactions:character-global",
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries_identity_and_zero_activation() {
        let mut w = Wallet::default();
        assert!(!w.credit(1));
        w = w.prepare();
        assert_eq!(w.gil(), 0);
        assert!(w.credit(MAX_GIL));
        let full = w;
        assert!(!w.credit(1));
        assert_eq!(w, full);
        assert!(!w.debit(MAX_GIL + 1));
        assert_eq!(Wallet::decode(&w.encode()).unwrap(), w);
        assert!(w.debit(MAX_GIL));
        assert!(w.enabled());
        assert!(!w.debit(1));
        let mut b = w.encode();
        b[20] = 1;
        assert!(Wallet::decode(&b).is_err());
        b = w.encode();
        b[8] ^= 1;
        assert!(Wallet::decode(&b).is_err());
        assert_eq!(Wallet::decode(&[0; 24]).unwrap(), Wallet::default());
    }
}
