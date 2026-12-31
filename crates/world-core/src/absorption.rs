//! Character-global damage absorption. This kernel supplies no spell, item,
//! potency formula or free shield. Trusted paid action resolution must apply it.
use crate::{jobs::Career, party::Party};
pub const SOURCE: &str = include_str!("../content/campaign/friendly-absorption.txt");
pub const RECORD_SIZE: usize = 96;
pub const MAX_CAPACITY: u16 = 350;
pub const MAX_TICKS: u16 = 18_000;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Barrier {
    pub capacity: u16,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    enabled: bool,
    actors: [Barrier; 7],
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_FRIENDLY_ABSORPTION 1",
            "record SKN1 revision1 fixed96 seven-actors stable-player-and-companion-identities",
            "policy shared-damage-barrier after-defense-and-shell before-hp-clamp-and-interruption",
            "policy physical-spell-special-and-poison no-hp-cost-or-falling-reduction",
            "policy capacity1-through350 ticks1-through18000 no-overwrite-active-no-refill",
            "policy expiry-death-dismiss-and-job-change-clear travel-retain pause-freeze",
            "policy permanent-adoption no-client-grant spell-acquisition-and-potency-separate",
        ])
    {
        return Err("Unknown friendly absorption rules; preserve save".into());
    }
    Ok(())
}
fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
impl Field {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn at(self, actor: u8) -> Barrier {
        self.actors
            .get(usize::from(actor))
            .copied()
            .unwrap_or_default()
    }
    pub fn adopt(&mut self, career: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(career.campaign()) {
            return Err("Absorption requires the complete campaign policy".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    /// Trusted completed effect only. There is deliberately no client grant.
    pub fn apply(&mut self, actor: u8, capacity: u16, ticks: u16) -> bool {
        if !self.enabled
            || actor > 6
            || !(1..=MAX_CAPACITY).contains(&capacity)
            || !(1..=MAX_TICKS).contains(&ticks)
            || self.at(actor).capacity > 0
        {
            return false;
        }
        self.actors[usize::from(actor)] = Barrier {
            capacity,
            remaining: ticks,
        };
        true
    }
    /// Return damage remaining after absorption, without clamping to current HP.
    pub fn absorb(&mut self, actor: u8, damage: u16) -> u16 {
        let Some(b) = self.actors.get_mut(usize::from(actor)) else {
            return damage;
        };
        let paid = b.capacity.min(damage);
        b.capacity -= paid;
        if b.capacity == 0 {
            *b = Barrier::default();
        }
        damage - paid
    }
    pub fn clear(&mut self, actor: u8) {
        if let Some(b) = self.actors.get_mut(usize::from(actor)) {
            *b = Barrier::default();
        }
    }
    pub fn clear_all(&mut self) {
        self.actors = [Barrier::default(); 7];
    }
    /// `more` ticks on top of the player's Stoneskin of `full`
    /// (`crate::ability_wait::held`).
    pub(crate) fn lengthen(&mut self, full: u16, more: u32, now: u64) {
        let b = &mut self.actors[0];
        if b.capacity > 0 {
            crate::ability_wait::hold(&mut b.remaining, full.into(), more, now);
        }
    }
    pub fn tick(&mut self) {
        for b in &mut self.actors {
            b.remaining = b.remaining.saturating_sub(1);
            if b.remaining == 0 {
                *b = Barrier::default();
            }
        }
    }
    pub fn reconcile(&mut self, alive: bool, party: Party, actors: crate::party_battle::State) {
        if !alive {
            self.clear(0);
        }
        for m in crate::party::Member::ALL {
            if !party.is_active(m) || !actors.used() || actors.actor(m).hp == 0 {
                self.clear(m as u8);
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled && self != Self::default()
            || self.actors.iter().any(|b| {
                b.capacity > MAX_CAPACITY
                    || b.remaining > MAX_TICKS
                    || (b.capacity == 0) != (b.remaining == 0)
            })
        {
            return Err("Invalid absorption state; preserve save".into());
        }
        Ok(())
    }
    pub fn validate_context(
        self,
        career: Career,
        alive: bool,
        actors: crate::party_battle::State,
        additional: bool,
    ) -> Result<(), String> {
        self.validate()?;
        if self.enabled && (!additional || !crate::campaign::nation_play(career.campaign())) {
            return Err("Absorption lacks its campaign magic context".into());
        }
        let mut expected = self;
        expected.reconcile(alive, career.party(), actors);
        if expected != self {
            return Err("Absorption belongs to an absent or defeated actor".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"SKN1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, a) in self.actors.iter().enumerate() {
            let p = 32 + i * 8;
            b[p..p + 2].copy_from_slice(&a.capacity.to_le_bytes());
            b[p + 2..p + 4].copy_from_slice(&a.remaining.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid absorption extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SKN1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16..32].iter().chain(&b[88..]).any(|v| *v != 0)
        {
            return Err("Unknown absorption revision/padding; preserve save".into());
        }
        let mut result = Self {
            enabled: true,
            ..Self::default()
        };
        for (i, a) in result.actors.iter_mut().enumerate() {
            let p = 32 + i * 8;
            if b[p + 4..p + 8] != [0; 4] {
                return Err("Nonzero absorption row padding".into());
            }
            a.capacity = u16::from_le_bytes(b[p..p + 2].try_into().unwrap());
            a.remaining = u16::from_le_bytes(b[p + 2..p + 4].try_into().unwrap());
        }
        result.validate()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absorption_is_finite_independent_nonrefreshing_and_strictly_encoded() {
        let mut f = Field {
            enabled: true,
            ..Field::default()
        };
        assert!(!f.apply(7, 100, 600));
        assert!(!f.apply(0, 351, 600));
        assert!(f.apply(0, 350, 600));
        assert!(f.apply(1, 80, 99));
        assert!(!f.apply(0, 350, 600));
        assert_eq!(f.absorb(0, 100), 0);
        assert_eq!(f.at(0).capacity, 250);
        assert_eq!(f.at(1).capacity, 80);
        let bytes = f.encode().unwrap();
        assert_eq!(Field::decode(&bytes).unwrap(), f);
        for at in [0, 4, 8, 16, 31, 36, 39, 88, 95] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Field::decode(&bad).is_err(), "{at}");
        }
        let mut bad = bytes;
        bad[32..34].copy_from_slice(&351u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        let mut bad = bytes;
        bad[34..36].fill(0);
        assert!(Field::decode(&bad).is_err());
        assert_eq!(f.absorb(0, 300), 50);
        assert_eq!(f.at(0), Barrier::default());
        for _ in 0..99 {
            f.tick();
        }
        assert_eq!(f.at(1), Barrier::default());
        assert!(f.enabled());
        assert_ne!(f.encode().unwrap(), [0; RECORD_SIZE]);
    }
}
