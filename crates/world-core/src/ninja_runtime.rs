//! Ninjutsu cast runtime primitive: per-spell paid recasts and one pending
//! player cast, plus one elemental-resistance-down rider. Pure and persisted;
//! the gated `CastNinjutsu` command drives it and Ninja stays gated. Casting/recast ticks are authored offline policy supplied by
//! the caller's quote, not decoded retail values.

use crate::ninja_catalog::{self, NINJUTSU};

pub const RECORD_SIZE: usize = 16 + NINJUTSU.len() * 2 + 8 + 8 + 8 + 8 + 8 + 8;
/// Authored Yonin/Innin duration (300 s) and shared recast (180 s), ticks.
pub const STANCE_DURATION: u16 = 300 * 60;
pub const STANCE_RECAST: u16 = 180 * 60;

/// The Ninja stances; one at a time, sharing one recast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Yonin,
    Innin,
}
impl Stance {
    fn code(self) -> u8 {
        match self {
            Self::Yonin => 1,
            Self::Innin => 2,
        }
    }
    pub fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Yonin),
            2 => Some(Self::Innin),
            _ => None,
        }
    }
    /// Authored offline modifiers: (evasion delta, critical-hit bonus).
    pub fn modifiers(self) -> (i16, u8) {
        match self {
            Self::Yonin => (20, 0),
            Self::Innin => (-10, 10),
        }
    }
}
/// Authored Mijin Gakure recast: the shared two-hour special (ticks).
pub const MIJIN_RECAST: u32 = 2 * 60 * 60 * 60;
const KNOWN_MASK: u64 = (1 << NINJUTSU.len()) - 1;
/// Authored offline rider lifetime (60 seconds), not a certified value.
pub const RIDER_DURATION: u16 = 60 * 60;
const MAGIC: &[u8; 8] = b"FFXININ1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub native: u16,
    pub casting: u16,
    pub recast: u16,
}
impl Quote {
    pub fn validate(self) -> Result<(), String> {
        if ninja_catalog::by_native(self.native).is_none()
            || self.casting == 0
            || self.recast < self.casting
        {
            return Err("Invalid ninjutsu quote".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub quote: Quote,
    pub remaining: u16,
}

/// The caster's single outstanding elemental-resistance-down rider: the
/// weakened element (catalog `Element` index 0..6) on one enemy body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rider {
    pub target: u32,
    pub element: u8,
    pub bonus: u8,
    pub remaining: u16,
}
impl Rider {
    fn validate(self) -> Result<(), String> {
        if self.target == 0
            || self.element > 5
            || !matches!(self.bonus, 5 | 10 | 15)
            || self.remaining == 0
            || self.remaining > RIDER_DURATION
        {
            return Err("Invalid ninjutsu rider".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runtime {
    recasts: [u16; NINJUTSU.len()],
    pending: Option<Pending>,
    rider: Option<Rider>,
    /// Learned ninjutsu, one bit per catalog row.
    known: u64,
    mijin: u32,
    stance: Option<(Stance, u16)>,
    stance_recast: u16,
    /// Claimed Ninja artifact pieces (bit = `Piece as u8`).
    artifacts: u8,
    /// Allocated Ninja merit ranks (`ninja_merits`).
    merits: crate::ninja_merits::Ranks,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            recasts: [0; NINJUTSU.len()],
            pending: None,
            rider: None,
            known: 0,
            mijin: 0,
            stance: None,
            stance_recast: 0,
            artifacts: 0,
            merits: Default::default(),
        }
    }
}
fn index(native: u16) -> Option<usize> {
    NINJUTSU.iter().position(|n| n.native == native)
}
impl Runtime {
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn pending(&self) -> Option<Pending> {
        self.pending
    }
    pub fn artifact_claimed(&self, piece: crate::artifact_chains::Piece) -> bool {
        self.artifacts & (1 << piece as u8) != 0
    }
    /// Record an earned piece; `false` if already claimed.
    pub fn claim_artifact(&mut self, piece: crate::artifact_chains::Piece) -> bool {
        if self.artifact_claimed(piece) {
            return false;
        }
        self.artifacts |= 1 << piece as u8;
        true
    }
    pub fn stance(&self) -> Option<Stance> {
        self.stance.map(|(s, _)| s)
    }
    pub fn stance_recast(&self) -> u16 {
        self.stance_recast
    }
    /// Enter a stance, replacing the other; `false` while recasting.
    pub fn enter_stance(&mut self, stance: Stance) -> bool {
        if self.stance_recast > 0 {
            return false;
        }
        self.stance = Some((stance, STANCE_DURATION));
        self.stance_recast = STANCE_RECAST;
        true
    }
    /// KO ends a stance; its paid recast stays.
    pub fn end_stance(&mut self) {
        self.stance = None;
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.mijin, MIJIN_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        crate::ability_wait::cut(&mut self.stance_recast, extra);
    }
    pub fn mijin_recast(&self) -> u32 {
        self.mijin
    }
    pub fn pay_mijin(&mut self) {
        self.mijin = MIJIN_RECAST;
    }
    pub fn knows(&self, native: u16) -> bool {
        index(native).is_some_and(|i| self.known & (1 << i) != 0)
    }
    /// Learn a catalog ninjutsu; `Ok(false)` if already known.
    pub fn learn(&mut self, native: u16) -> Result<bool, String> {
        let i = index(native).ok_or("Unknown ninjutsu")?;
        if self.known & (1 << i) != 0 {
            return Ok(false);
        }
        self.known |= 1 << i;
        Ok(true)
    }
    pub fn rider(&self) -> Option<Rider> {
        self.rider
    }
    /// A newer landed rider replaces the old one.
    pub fn set_rider(&mut self, rider: Rider) -> Result<(), String> {
        rider.validate()?;
        self.rider = Some(rider);
        Ok(())
    }
    pub fn clear_rider(&mut self) {
        self.rider = None;
    }
    pub fn recast(&self, native: u16) -> u16 {
        index(native).map_or(0, |i| self.recasts[i])
    }
    /// Pay the recast and start casting. `Ok(false)` while busy or recasting.
    pub fn begin(&mut self, quote: Quote) -> Result<bool, String> {
        quote.validate()?;
        let i = index(quote.native).expect("validated quote");
        if self.pending.is_some() || self.recasts[i] > 0 {
            return Ok(false);
        }
        self.recasts[i] = quote.recast;
        self.pending = Some(Pending {
            quote,
            remaining: quote.casting,
        });
        Ok(true)
    }
    /// Fast Cast: the ninjutsu just begun starts as many ticks on as the
    /// percent takes off, so its clocks stay those of its quote.
    pub fn hurry(&mut self, percent: u32) {
        if let Some(p) = &mut self.pending {
            let ahead = crate::real_magic::ahead(p.remaining, percent);
            if let Some(recast) = index(p.quote.native).map(|i| &mut self.recasts[i]) {
                if p.remaining > ahead && *recast > ahead {
                    p.remaining -= ahead;
                    *recast -= ahead;
                }
            }
        }
    }
    /// Interruption cancels the cast and gives its recast back; the tool stays
    /// spent.
    pub fn interrupt(&mut self) -> bool {
        let Some(pending) = self.pending.take() else {
            return false;
        };
        if let Some(i) = index(pending.quote.native) {
            self.recasts[i] = 0;
        }
        true
    }
    /// Take a completed cast for release.
    pub fn take_ready(&mut self) -> Option<Pending> {
        if self.pending.is_some_and(|p| p.remaining == 0) {
            self.pending.take()
        } else {
            None
        }
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        let casting = self.pending.and_then(|p| index(p.quote.native));
        for (i, r) in self.recasts.iter_mut().enumerate() {
            if casting != Some(i) {
                crate::ability_wait::cut(r, extra);
            }
        }
    }
    pub fn tick(&mut self) {
        for r in &mut self.recasts {
            *r = r.saturating_sub(1);
        }
        if let Some(p) = &mut self.pending {
            p.remaining = p.remaining.saturating_sub(1);
        }
        self.mijin = self.mijin.saturating_sub(1);
        self.stance_recast = self.stance_recast.saturating_sub(1);
        if let Some((_, remaining)) = &mut self.stance {
            *remaining -= 1;
            if *remaining == 0 {
                self.stance = None;
            }
        }
        if let Some(r) = &mut self.rider {
            r.remaining -= 1;
            if r.remaining == 0 {
                self.rider = None;
            }
        }
    }
    pub fn merits(&self) -> crate::ninja_merits::Ranks {
        self.merits
    }
    /// One more rank of `m`; the caller pays the shared pool.
    pub fn add_merit(&mut self, m: crate::ninja_merits::Merit) -> bool {
        if !self.merits.admits(m) {
            return false;
        }
        self.merits.0[m.index()] += 1;
        true
    }
    /// re794: the retail merit ranks drive this row once retail merits are
    /// active (`authority::retail_merit_actions::project`).
    pub fn set_merit_rank(&mut self, m: crate::ninja_merits::Merit, rank: u8) {
        self.merits.0[m.index()] = rank.min(5);
    }
    /// Clear every rank; returns how many were held.
    pub fn clear_merits(&mut self) -> u8 {
        let n = self.merits.spent();
        self.merits = Default::default();
        n
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.known & !KNOWN_MASK != 0
            || self.mijin > MIJIN_RECAST
            || self.stance_recast > STANCE_RECAST
            || self.artifacts & !0b0111_1110 != 0
            || self.merits.validate().is_err()
            || self
                .stance
                .is_some_and(|(_, r)| r == 0 || r > STANCE_DURATION)
        {
            return Err("Invalid learned ninjutsu".into());
        }
        if let Some(r) = self.rider {
            r.validate()?;
        }
        if let Some(p) = self.pending {
            p.quote.validate()?;
            let i = index(p.quote.native).expect("validated quote");
            let elapsed = p.quote.casting - p.remaining.min(p.quote.casting);
            if p.remaining > p.quote.casting
                || self.recasts[i] != p.quote.recast.saturating_sub(elapsed)
            {
                return Err("Ninjutsu pending recast proof differs".into());
            }
        }
        Ok(())
    }
    /// All zero while unused.
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        b[8] = 1;
        for (i, r) in self.recasts.iter().enumerate() {
            b[16 + i * 2..18 + i * 2].copy_from_slice(&r.to_le_bytes());
        }
        let at = 16 + NINJUTSU.len() * 2;
        if let Some(p) = self.pending {
            b[at..at + 2].copy_from_slice(&p.quote.native.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&p.quote.casting.to_le_bytes());
            b[at + 4..at + 6].copy_from_slice(&p.quote.recast.to_le_bytes());
            b[at + 6..at + 8].copy_from_slice(&p.remaining.to_le_bytes());
        }
        if let Some(r) = self.rider {
            b[at + 8..at + 12].copy_from_slice(&r.target.to_le_bytes());
            b[at + 12] = r.element;
            b[at + 13] = r.bonus;
            b[at + 14..at + 16].copy_from_slice(&r.remaining.to_le_bytes());
        }
        b[at + 16..at + 24].copy_from_slice(&self.known.to_le_bytes());
        b[at + 24..at + 28].copy_from_slice(&self.mijin.to_le_bytes());
        b[at + 28] = self.artifacts;
        if let Some((stance, remaining)) = self.stance {
            b[at + 32] = stance.code();
            b[at + 34..at + 36].copy_from_slice(&remaining.to_le_bytes());
        }
        b[at + 36..at + 38].copy_from_slice(&self.stance_recast.to_le_bytes());
        b[at + 40..at + 48].copy_from_slice(&self.merits.0);
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid ninjutsu runtime extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC || b[8] != 1 {
            return Err("Invalid ninjutsu runtime header".into());
        }
        let n = |at: usize| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let at = 16 + NINJUTSU.len() * 2;
        let out = Self {
            recasts: std::array::from_fn(|i| n(16 + i * 2)),
            pending: if n(at) == 0 {
                None
            } else {
                Some(Pending {
                    quote: Quote {
                        native: n(at),
                        casting: n(at + 2),
                        recast: n(at + 4),
                    },
                    remaining: n(at + 6),
                })
            },
            rider: match u32::from_le_bytes(b[at + 8..at + 12].try_into().unwrap()) {
                0 => None,
                target => Some(Rider {
                    target,
                    element: b[at + 12],
                    bonus: b[at + 13],
                    remaining: n(at + 14),
                }),
            },
            known: u64::from_le_bytes(b[at + 16..at + 24].try_into().unwrap()),
            mijin: u32::from_le_bytes(b[at + 24..at + 28].try_into().unwrap()),
            stance: match b[at + 32] {
                0 => None,
                code => Some((
                    Stance::decode(code).ok_or("Unknown Ninja stance")?,
                    n(at + 34),
                )),
            },
            stance_recast: n(at + 36),
            artifacts: b[at + 28],
            merits: crate::ninja_merits::Ranks(b[at + 40..at + 48].try_into().unwrap()),
        };
        if out.encode()? != b {
            return Err("Noncanonical ninjutsu runtime".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const KATON: Quote = Quote {
        native: 320,
        casting: 240,
        recast: 1800,
    };
    #[test]
    fn ninjutsu_runtime_pays_recast_casts_releases_and_interrupts_without_refund() {
        let mut rt = Runtime::default();
        assert_eq!(rt.encode().unwrap(), [0; RECORD_SIZE]);
        assert!(rt.begin(KATON).unwrap());
        assert_eq!(rt.recast(320), 1800);
        assert!(!rt.begin(KATON).unwrap(), "busy");
        for _ in 0..239 {
            rt.tick();
        }
        assert!(rt.take_ready().is_none());
        let bytes = rt.encode().unwrap();
        assert_eq!(Runtime::decode(&bytes).unwrap(), rt);
        rt.tick();
        let p = rt.take_ready().unwrap();
        assert_eq!(p.quote, KATON);
        assert_eq!(rt.recast(320), 1800 - 240);
        assert!(!rt.begin(KATON).unwrap(), "recasting");
        let hyoton = Quote {
            native: 323,
            ..KATON
        };
        assert!(rt.begin(hyoton).unwrap());
        assert!(rt.interrupt());
        assert_eq!(rt.recast(323), 0, "the recast returns");
        assert!(Runtime::decode(&rt.encode().unwrap()).is_ok());
    }
    #[test]
    fn fast_cast_starts_a_ninjutsu_further_on() {
        let mut rt = Runtime::default();
        assert!(rt.begin(KATON).unwrap());
        rt.hurry(25);
        assert_eq!(rt.pending().unwrap().remaining, 180);
        assert_eq!(rt.recast(320), 1740);
        assert_eq!(Runtime::decode(&rt.encode().unwrap()).unwrap(), rt);
        for _ in 0..180 {
            assert!(rt.take_ready().is_none());
            rt.tick();
        }
        assert!(rt.take_ready().is_some());
    }
    #[test]
    fn learned_ninjutsu_persist_and_refuse_unknown_bits() {
        let mut rt = Runtime::default();
        assert!(!rt.knows(320));
        assert!(rt.learn(320).unwrap());
        assert!(!rt.learn(320).unwrap(), "already known");
        assert!(rt.learn(999).is_err());
        assert!(rt.knows(320) && rt.used());
        let good = rt.encode().unwrap();
        assert_eq!(Runtime::decode(&good).unwrap(), rt);
        let mut bad = good;
        bad[16 + NINJUTSU.len() * 2 + 23] = 0x80;
        assert!(Runtime::decode(&bad).is_err());
    }
    #[test]
    fn ninja_stances_share_one_recast_expire_and_persist() {
        let mut rt = Runtime::default();
        assert!(rt.enter_stance(Stance::Yonin));
        assert!(!rt.enter_stance(Stance::Innin), "shared recast");
        assert_eq!(Runtime::decode(&rt.encode().unwrap()).unwrap(), rt);
        for _ in 0..STANCE_RECAST {
            rt.tick();
        }
        assert_eq!(rt.stance(), Some(Stance::Yonin));
        assert!(rt.enter_stance(Stance::Innin), "replaces Yonin");
        for _ in 0..STANCE_DURATION {
            rt.tick();
        }
        assert_eq!(rt.stance(), None);
        let mut bad = rt.encode().unwrap();
        bad[16 + NINJUTSU.len() * 2 + 32] = 3;
        assert!(Runtime::decode(&bad).is_err());
    }
    #[test]
    fn ninjutsu_rider_persists_expires_and_refuses_forgery() {
        let mut rt = Runtime::default();
        let rider = Rider {
            target: 0x0100_0001,
            element: 5,
            bonus: 5,
            remaining: 2,
        };
        rt.set_rider(rider).unwrap();
        assert!(rt.used());
        let good = rt.encode().unwrap();
        assert_eq!(Runtime::decode(&good).unwrap(), rt);
        let at = 16 + NINJUTSU.len() * 2;
        for (i, v) in [(at + 12, 6), (at + 13, 7), (at + 14, 0)] {
            let mut bad = good;
            bad[i] = v;
            assert!(Runtime::decode(&bad).is_err(), "byte {i}");
        }
        rt.tick();
        assert_eq!(rt.rider().unwrap().remaining, 1);
        rt.tick();
        assert_eq!(rt, Runtime::default());
        assert!(rt
            .set_rider(Rider {
                remaining: RIDER_DURATION + 1,
                ..rider
            })
            .is_err());
    }
    #[test]
    fn ninjutsu_runtime_refuses_unknown_and_forged_records() {
        let mut rt = Runtime::default();
        assert!(rt
            .begin(Quote {
                native: 340,
                ..KATON
            })
            .is_err());
        rt.begin(KATON).unwrap();
        let good = rt.encode().unwrap();
        let mut bad = good;
        // Katon's recast proof differs from its pending cast.
        bad[16 + index(320).unwrap() * 2] ^= 1;
        assert!(Runtime::decode(&bad).is_err());
        let mut bad = good;
        bad[9] = 1;
        assert!(Runtime::decode(&bad).is_err());
    }
}
