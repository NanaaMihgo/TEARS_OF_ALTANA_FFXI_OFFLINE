//! CRX1 captured recovery: the extra recast an Elegy captured at the moment a
//! native caster paid it. The legacy recast keeps its exact authored value and
//! bounds; the captured extra counts down only after that recast reaches zero,
//! and survives the Elegy's expiry, dispel or replacement. See
//! `docs/BARD_ELEGY_CONTRACT.md`.

pub const CAPACITY: usize = 16;
pub const RECORD_SIZE: usize = HEADER + CAPACITY * ROW;
const HEADER: usize = 16;
const ROW: usize = 8;
const MAGIC: &[u8; 8] = b"FFXICRX1";
/// Elegy's largest captured extension is 50% of a base recast.
pub const MAX_PERCENT: u32 = 50;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub actor: u32,
    pub slot: u8,
    pub extra: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    used: bool,
    rows: Vec<Row>,
}

impl Book {
    pub fn used(&self) -> bool {
        self.used
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn extra(&self, actor: u32, slot: u8) -> u16 {
        self.rows
            .iter()
            .find(|r| r.actor == actor && r.slot == slot)
            .map_or(0, |r| r.extra)
    }
    /// A new payment replaces any earlier captured extra for the same slot.
    pub fn capture(&mut self, actor: u32, slot: u8, extra: u16) -> Result<(), String> {
        if actor == 0 {
            return Err("Captured recovery requires an actual native caster".into());
        }
        self.rows.retain(|r| !(r.actor == actor && r.slot == slot));
        if extra == 0 {
            return Ok(());
        }
        if self.rows.len() == CAPACITY {
            return Err("Captured recovery capacity exhausted".into());
        }
        self.used = true;
        self.rows.push(Row { actor, slot, extra });
        self.rows.sort_by_key(|r| (r.actor, r.slot));
        Ok(())
    }
    /// Count down rows whose legacy recast has already reached zero.
    pub fn tick(&mut self, legacy_ready: impl Fn(u32, u8) -> bool) {
        for row in &mut self.rows {
            if legacy_ready(row.actor, row.slot) {
                row.extra = row.extra.saturating_sub(1);
            }
        }
        self.rows.retain(|r| r.extra > 0);
    }
    /// Life retirement removes its rows with no refund; history stays used.
    pub fn retire(&mut self, actor: u32) {
        self.rows.retain(|r| r.actor != actor);
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.used && !self.rows.is_empty() {
            return Err("Captured recovery rows lack provenance".into());
        }
        if self.rows.len() > CAPACITY
            || self.rows.iter().any(|r| r.actor == 0 || r.extra == 0)
            || self
                .rows
                .windows(2)
                .any(|w| (w[0].actor, w[0].slot) >= (w[1].actor, w[1].slot))
        {
            return Err("Noncanonical captured recovery rows".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = vec![0; RECORD_SIZE];
        if !self.used {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        b[8] = 1;
        b[9] = self.rows.len() as u8;
        for (row, out) in self
            .rows
            .iter()
            .zip(b[HEADER..].as_chunks_mut::<ROW>().0.iter_mut())
        {
            out[..4].copy_from_slice(&row.actor.to_le_bytes());
            out[4] = row.slot;
            out[6..8].copy_from_slice(&row.extra.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid captured recovery extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC || b[8] != 1 || b[9] as usize > CAPACITY {
            return Err("Invalid captured recovery header".into());
        }
        let rows = b[HEADER..]
            .as_chunks::<ROW>()
            .0
            .iter()
            .take(b[9] as usize)
            .map(|r| Row {
                actor: u32::from_le_bytes(r[..4].try_into().unwrap()),
                slot: r[4],
                extra: u16::from_le_bytes(r[6..8].try_into().unwrap()),
            })
            .collect();
        let out = Self { used: true, rows };
        if out.encode()? != b {
            return Err("Noncanonical captured recovery record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captured_recovery_capture_tick_retire_and_canonical_codec() {
        let mut book = Book::default();
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        book.capture(7, 0, 3).unwrap();
        book.capture(5, 1, 2).unwrap();
        assert_eq!(book.extra(7, 0), 3);
        // Legacy recast still running: nothing counts down.
        book.tick(|_, _| false);
        assert_eq!(book.extra(7, 0), 3);
        book.tick(|_, _| true);
        assert_eq!((book.extra(7, 0), book.extra(5, 1)), (2, 1));
        let bytes = book.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        book.retire(7);
        assert_eq!(book.extra(7, 0), 0);
        book.tick(|_, _| true);
        assert!(book.is_empty() && book.used(), "history stays used");
        let mut bad = bytes.clone();
        bad[HEADER + 6] = 0; // zero extra is noncanonical
        bad[HEADER + 7] = 0;
        assert!(Book::decode(&bad).is_err());
    }
}
