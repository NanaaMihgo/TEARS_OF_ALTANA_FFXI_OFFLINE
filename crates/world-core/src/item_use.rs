//! Timed item intent and durable completion nonce. The world host commits the
//! actual item payment and destination together; this record never grants items.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
};
pub const SOURCE: &str = include_str!("../content/campaign/item-use.txt");
pub const RECORD_SIZE: usize = 64;
pub const WARP_TICKS: u16 = 600;
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/item-use-supply.txt");
pub const SUPPLIER: u32 = 17727504;
pub const WARP_PRICE: u32 = 100;
pub fn validate_supply(shop: &crate::area_shop::Definition) -> Result<(), String> {
    if !SUPPLY_SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .eq([
            "FFXI_ITEM_SUPPLY 1",
            "source 1 item.instant-warp.fontoumant 232 17727504 4181 gil 100 no-resale",
        ])
        || shop.actor() != SUPPLIER
        || shop
            .offer(Item::InstantWarp)
            .is_none_or(|o| o.buy != WARP_PRICE || o.sell != 0)
    {
        return Err("Missing/incompatible offline Instant Warp supplier".into());
    }
    Ok(())
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<(), String> {
    validate_supply(
        shops
            .iter()
            .copied()
            .find(|s| s.actor() == SUPPLIER)
            .ok_or("Timed items require Fontoumant's offline supplies")?,
    )
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .eq([
            "FFXI_ITEM_USE 1",
            "item 4181 1 item.instant-warp 600 home-point",
            "policy host60 pause-freeze save-channel reserve-carried-item pay-on-committed-arrival",
            "policy movement-death-sleep-cancel no-damage-interruption no-refill retain-paid-costs",
        ])
    {
        return Err("Unknown timed item policy; preserve save".into());
    }
    Ok(())
}
fn identity() -> u64 {
    crate::area::fingerprint(
        SOURCE
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
            .as_bytes(),
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle,
    Charging,
    Ready,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    enabled: bool,
    phase: Phase,
    nonce: u32,
    remaining: u16,
}
impl Book {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn busy(self) -> bool {
        self.phase != Phase::Idle
    }
    pub fn remaining(self) -> u16 {
        self.remaining
    }
    pub fn ready(self) -> Option<u32> {
        (self.phase == Phase::Ready).then_some(self.nonce)
    }
    pub fn adopt(&mut self, career: Career, stars: bool) -> Result<bool, String> {
        if !stars || !crate::campaign::nation_play(career.campaign()) {
            return Err("Timed items require the Stars campaign checkpoint".into());
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unknown timed item state; preserve save".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn begin(&mut self, bag: Bag) -> bool {
        if !self.enabled || self.busy() || bag.count(Item::InstantWarp) != 1 {
            return false;
        }
        let Some(nonce) = self.nonce.checked_add(1) else {
            return false;
        };
        self.nonce = nonce;
        self.phase = Phase::Charging;
        self.remaining = WARP_TICKS;
        true
    }
    pub fn tick(&mut self, cancel: bool) {
        if cancel {
            self.cancel();
            return;
        }
        if self.phase == Phase::Charging {
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                self.phase = Phase::Ready;
            }
        }
    }
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
        self.remaining = 0;
    }
    /// Staged snapshot only: the host must publish this alongside arrival.
    pub fn pay(&mut self, bag: &mut Bag, nonce: u32) -> bool {
        if self.ready() != Some(nonce) {
            return false;
        }
        let mut next = *bag;
        if !next.remove(Item::InstantWarp, 1) {
            return false;
        }
        self.cancel();
        *bag = next;
        true
    }
    pub fn validate(
        self,
        career: Career,
        stars: bool,
        bag: Bag,
        alive: bool,
    ) -> Result<(), String> {
        self.record_valid()?;
        if self.enabled && (!stars || !crate::campaign::nation_play(career.campaign())) {
            return Err("Timed item record lacks its campaign prerequisite".into());
        }
        if self.busy() && (!alive || bag.count(Item::InstantWarp) != 1) {
            return Err("Saved item activation lacks a living owner or reserved item".into());
        }
        Ok(())
    }
    fn record_valid(self) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled timed item contains state".into())
            };
        }
        if self.phase == Phase::Idle && self.remaining != 0
            || self.phase == Phase::Charging && !(1..=WARP_TICKS).contains(&self.remaining)
            || self.phase == Phase::Ready && self.remaining != 0
            || self.busy() && self.nonce == 0
        {
            return Err("Invalid timed item phase/clock/nonce".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.record_valid()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..8].copy_from_slice(b"FFXIUSE1");
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12] = 1;
        b[13] = self.phase as u8;
        b[16..24].copy_from_slice(&identity().to_le_bytes());
        b[24..28].copy_from_slice(&self.nonce.to_le_bytes());
        if self.busy() {
            b[28..32].copy_from_slice(&(Item::InstantWarp as u32).to_le_bytes());
        }
        b[32..34].copy_from_slice(&self.remaining.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid timed item extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != b"FFXIUSE1"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12] != 1
            || b[14..16] != [0; 2]
            || b[34..].iter().any(|n| *n != 0)
            || u64::from_le_bytes(b[16..24].try_into().unwrap()) != identity()
        {
            return Err(
                "Unknown timed item revision/identity/reserved bytes; preserve save".into(),
            );
        }
        let phase = match b[13] {
            0 => Phase::Idle,
            1 => Phase::Charging,
            2 => Phase::Ready,
            _ => return Err("Unknown timed item phase".into()),
        };
        let item = u32::from_le_bytes(b[28..32].try_into().unwrap());
        if item
            != if phase == Phase::Idle {
                0
            } else {
                Item::InstantWarp as u32
            }
        {
            return Err("Unknown reserved use item".into());
        }
        let s = Self {
            enabled: true,
            phase,
            nonce: u32::from_le_bytes(b[24..28].try_into().unwrap()),
            remaining: u16::from_le_bytes(b[32..34].try_into().unwrap()),
        };
        s.record_valid()?;
        Ok(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timed_use_restart_and_failed_payment_never_grant_or_spend_an_item() {
        let career = Career::start_campaign_encounters(
            crate::jobs::Job::Thief,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut s = Book::default();
        s.adopt(career, true).unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::InstantWarp, 1));
        assert!(s.begin(bag));
        for _ in 0..239 {
            s.tick(false);
        }
        assert_eq!(s.remaining(), 361);
        assert_eq!(bag.count(Item::InstantWarp), 1);
        let mut restored = Book::decode(&s.encode().unwrap()).unwrap();
        assert_eq!(restored, s);
        restored.tick(true);
        assert!(!restored.busy());
        assert!(restored.begin(bag));
        for _ in 0..600 {
            restored.tick(false);
        }
        let nonce = restored.ready().unwrap();
        let before = restored;
        assert!(!restored.pay(&mut bag, nonce - 1));
        assert_eq!(restored, before);
        let mut empty = Bag::default();
        assert!(!restored.pay(&mut empty, nonce));
        assert_eq!(restored, before);
        assert!(restored.pay(&mut bag, nonce));
        assert_eq!(bag.count(Item::InstantWarp), 0);
        assert!(!restored.pay(&mut bag, nonce));
        assert!(!restored.begin(bag));
        let bytes = before.encode().unwrap();
        for at in [8, 12, 14, 16, 28, 34, 63] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Book::decode(&bad).is_err());
        }
    }
}
