//! Lightbringer's bounded enemy special timers. Shared WAR behavior; host
//! admission and actual damage use the host; publication remains content-gated.
use super::super::{Mission, Progress, GUARDIAN, NIOS};
use crate::special_abilities::{Ability, Actor};
pub const RECORD_SIZE: usize = 64;
pub const GUARDIAN_FORMATION: u32 = 11;
pub const NIO_FORMATION: u32 = 12;
fn identity_with_policy(policy: &[u8]) -> u64 {
    let mut bytes = policy.to_vec();
    bytes.extend(crate::special_abilities::identity().to_le_bytes());
    for id in [GUARDIAN, NIOS[0], NIOS[1]] {
        bytes.extend(
            crate::enemies::builtin()
                .expect("catalog")
                .actor(id)
                .expect("Lightbringer actor")
                .reference
                .encode(),
        );
    }
    crate::area::fingerprint(&bytes)
}
fn identity() -> u64 {
    identity_with_policy(b"lightbringer-dolls-v4:guardian-and-both-nios-warrior-mighty:half-hp-once:retry120:host60:no-refill")
}
fn previous_v3_identity() -> u64 {
    identity_with_policy(b"lightbringer-dolls-v3:nio-a-warrior-mighty:nio-hum-warrior-mighty:half-hp-once:retry120:host60:no-refill")
}
fn previous_v2_identity() -> u64 {
    identity_with_policy(b"lightbringer-dolls-v2:nio-a-mighty:nio-hum-hundred-fists:half-hp-once:retry120:host60:no-refill")
}
fn legacy_identity() -> u64 {
    identity_with_policy(
        b"lightbringer-dolls-v1:shared-mighty-half-hp-once:retry120:host60:no-refill",
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dolls {
    enabled: bool,
    kind: u8,
    used: u8,
    specials: [Actor; 2],
    retry: [u16; 2],
}
impl Dolls {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    /// Trusted migration only; the caller has verified the complete pack.
    /// Repeated adoption cannot reset a live attempt or its paid timers.
    pub fn adopt(&mut self, progress: Progress, complete: bool) -> Result<bool, String> {
        self.validate()?;
        if !complete || !progress.enabled() {
            return Err("Complete Lightbringer content and finale adoption required".into());
        }
        if self.enabled {
            return Ok(false);
        }
        self.enabled = true;
        Ok(true)
    }

    pub fn active(self) -> bool {
        self.kind != 0
    }
    pub fn formation(self) -> Option<u32> {
        match self.kind {
            1 => Some(GUARDIAN_FORMATION),
            2 => Some(NIO_FORMATION),
            _ => None,
        }
    }
    pub fn begin(&mut self, p: Progress, scene: u64) -> bool {
        if !self.enabled
            || self.active()
            || scene != super::TEMPLE
            || p.active() != Some(Mission::Lightbringer)
        {
            return false;
        }
        let kind = match p.stage() {
            3 => 1,
            8 => 2,
            _ => return false,
        };
        *self = Self {
            enabled: true,
            kind,
            ..Self::default()
        };
        true
    }
    pub fn retire(&mut self) {
        *self = Self {
            enabled: self.enabled,
            ..Self::default()
        };
    }
    pub fn melee(self, id: u32, damage: u16) -> u16 {
        if self.kind == 1 && id == GUARDIAN {
            return self.specials[0].melee(damage);
        }
        if self.kind == 2 {
            if let Some(i) = NIOS.iter().position(|n| *n == id) {
                return self.specials[i].melee(damage);
            }
        }
        damage
    }
    pub fn cycle(self, id: u32, cycle: u16) -> u16 {
        if self.kind == 2 {
            if let Some(i) = NIOS.iter().position(|n| *n == id) {
                return self.specials[i].cycle(cycle);
            }
        }
        cycle
    }
    pub fn needs_roll(self, i: usize, hp: u16) -> bool {
        self.kind == 2
            && i < 2
            && self.used & (1 << i) == 0
            && self.retry[i] <= 1
            && hp > 0
            && hp <= maximum(NIOS[i]) / 2
    }
    pub fn needs_guardian_roll(self, hp: u16) -> bool {
        self.kind == 1
            && self.used & 1 == 0
            && self.retry[0] <= 1
            && hp > 0
            && hp <= maximum(GUARDIAN) / 2
    }
    pub fn tick_guardian(&mut self, hp: u16, asleep: bool, paralyzed: bool) -> Vec<(u32, Ability)> {
        if self.kind != 1 {
            return vec![];
        }
        self.specials[0].tick();
        self.retry[0] = self.retry[0].saturating_sub(1);
        if hp == 0 {
            self.specials[0].clear_effect();
            return vec![];
        }
        if !self.needs_guardian_roll(hp) || asleep {
            return vec![];
        }
        if paralyzed {
            self.retry[0] = crate::friendly_afflictions::RETRY_TICKS;
            return vec![];
        }
        if self.specials[0].begin(Ability::MightyStrikes, crate::jobs::Job::Warrior, true) {
            self.used |= 1;
            vec![(GUARDIAN, Ability::MightyStrikes)]
        } else {
            vec![]
        }
    }
    /// Caller supplies actual live HP and shared action-lock decisions. Return
    /// only newly activated actors, for the battle feed; no damage is applied here.
    pub fn tick(
        &mut self,
        hp: [u16; 2],
        asleep: [bool; 2],
        paralyzed: [bool; 2],
    ) -> Vec<(u32, Ability)> {
        if self.kind != 2 {
            return vec![];
        }
        let mut events = Vec::new();
        for i in 0..2 {
            self.specials[i].tick();
            self.retry[i] = self.retry[i].saturating_sub(1);
            if hp[i] == 0 {
                self.specials[i].clear_effect();
                continue;
            }
            if self.used & (1 << i) != 0
                || self.retry[i] != 0
                || hp[i] > maximum(NIOS[i]) / 2
                || asleep[i]
            {
                continue;
            }
            if paralyzed[i] {
                self.retry[i] = crate::friendly_afflictions::RETRY_TICKS;
                continue;
            }
            let ability = Ability::MightyStrikes;
            let job = crate::jobs::Job::Warrior;
            if self.specials[i].begin(ability, job, true) {
                self.used |= 1 << i;
                events.push((NIOS[i], ability));
            }
        }
        events
    }
    pub fn validate_context(
        self,
        p: Progress,
        scene: u64,
        group: crate::battle_group::Group,
        primary: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        self.validate()?;
        let expected = if p.active() == Some(Mission::Lightbringer) {
            match p.stage() {
                3 => 1,
                8 => 2,
                _ => 0,
            }
        } else {
            0
        };
        let rounds = group
            .rounds(primary)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        if self.enabled && !p.enabled()
            || p.requires_later_content() && !self.enabled
            || expected != self.kind
            || self.active() && (scene != super::TEMPLE || group.formation_id() != self.formation())
            || expected == 0
                && (matches!(
                    group.formation_id(),
                    Some(GUARDIAN_FORMATION | NIO_FORMATION)
                ) || rounds.iter().any(|r| {
                    r.active() && [GUARDIAN, NIOS[0], NIOS[1]].contains(&r.opponent.npc_id())
                }))
        {
            return Err(
                "Lightbringer combat lacks its mission admission/controller; preserve save".into(),
            );
        }
        if self.active() {
            p.validate_battle(159, &rounds)?;
            for r in rounds {
                if r.enemy_reference()
                    != Some(
                        crate::enemies::builtin()?
                            .actor(r.opponent.npc_id())?
                            .reference,
                    )
                {
                    return Err("Lightbringer enemy revision differs; preserve save".into());
                }
            }
        }
        Ok(())
    }
    fn validate(self) -> Result<(), String> {
        for a in self.specials {
            a.encode()?;
        }
        if !self.enabled && self != Self::default()
            || self.kind > 2
            || self.used & !3 != 0
            || self.kind == 0
                && self
                    != (Self {
                        enabled: self.enabled,
                        ..Self::default()
                    })
            || self.kind == 1 && (self.used & !1 != 0 || self.retry[1] != 0)
            || (0..2).any(|i| {
                self.retry[i] > crate::friendly_afflictions::RETRY_TICKS
                    || self.used & (1 << i) == 0 && self.specials[i] != Actor::default()
                    || self.used & (1 << i) != 0
                        && self.specials[i].last() != Some(Ability::MightyStrikes)
                        && !(self.kind == 2
                            && i == 1
                            && self.specials[i].last() == Some(Ability::HundredFists))
            })
        {
            return Err("Malformed Lightbringer special state; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"LBD2");
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.kind;
        b[17] = self.used;
        for i in 0..2 {
            b[20 + i * 2..22 + i * 2].copy_from_slice(&self.retry[i].to_le_bytes());
            b[24 + i * 12..36 + i * 12].copy_from_slice(&self.specials[i].encode()?);
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown Lightbringer special extent; preserve save".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let legacy = &b[..4] == b"LBD1"
            && b[4..8] == 1u32.to_le_bytes()
            && b[8..16] == legacy_identity().to_le_bytes();
        let current = &b[..4] == b"LBD2"
            && b[4..8] == 2u32.to_le_bytes()
            && b[8..16] == identity().to_le_bytes();
        let previous_v3 = &b[..4] == b"LBD2"
            && b[4..8] == 2u32.to_le_bytes()
            && b[8..16] == previous_v3_identity().to_le_bytes();
        let previous_v2 = &b[..4] == b"LBD2"
            && b[4..8] == 2u32.to_le_bytes()
            && b[8..16] == previous_v2_identity().to_le_bytes();
        if !legacy && !current && !previous_v3 && !previous_v2
            || b[18..20].iter().chain(b[48..].iter()).any(|n| *n != 0)
        {
            return Err("Unknown Lightbringer special revision; preserve save".into());
        }
        let s = Self {
            enabled: true,
            kind: b[16],
            used: b[17],
            retry: [
                u16::from_le_bytes(b[20..22].try_into().unwrap()),
                u16::from_le_bytes(b[22..24].try_into().unwrap()),
            ],
            specials: [Actor::decode(&b[24..36])?, Actor::decode(&b[36..48])?],
        };
        s.validate()?;
        Ok(s)
    }
}
fn maximum(id: u32) -> u16 {
    crate::enemies::builtin()
        .expect("catalog")
        .actor(id)
        .expect("doll")
        .hp
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> Dolls {
        Dolls {
            enabled: true,
            kind: 2,
            ..Default::default()
        }
    }
    #[test]
    fn admission_and_restore_require_matching_mission_scene_and_real_rounds() {
        use crate::{
            battle_group::{builtin, Group},
            jobs::{Career, Job},
            practice::{Opponent, Round},
        };
        let mut p = Progress {
            enabled: true,
            completed: 1,
            active: Some(Mission::Lightbringer),
            stage: 8,
            ceremony: true,
            keys: super::super::super::DOWSER
                | super::super::super::GUARDIAN_PASS
                | super::super::super::PRELATE_PASS
                | super::super::super::BROKEN,
            ..Default::default()
        };
        p.validate().unwrap();
        let mut d = Dolls::default();
        assert!(!d.begin(p, super::super::TEMPLE));
        assert!(d.adopt(p, false).is_err());
        assert!(d.adopt(p, true).unwrap());
        assert!(!d.adopt(p, true).unwrap());
        assert!(!d.begin(p, super::super::YHOATOR));
        assert!(d.begin(p, super::super::TEMPLE));
        assert!(!d.begin(p, super::super::TEMPLE));
        let c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let f = builtin().unwrap().current(NIO_FORMATION).unwrap();
        let primary = Round::for_career(Opponent::Area(NIOS[0]), 100, c).unwrap();
        let g = Group::begin(f, primary, c).unwrap();
        d.validate_context(p, super::super::TEMPLE, g, Some(primary))
            .unwrap();
        assert!(d
            .validate_context(p, super::super::YHOATOR, g, Some(primary))
            .is_err());
        assert!(d
            .validate_context(p, super::super::TEMPLE, Group::default(), Some(primary))
            .is_err());
        assert!(Dolls::default()
            .validate_context(p, super::super::TEMPLE, g, Some(primary))
            .is_err());
        assert!(p.fail_battle());
        assert!(d
            .validate_context(p, super::super::TEMPLE, g, Some(primary))
            .is_err());
        d.retire();
        d.validate_context(p, super::super::TEMPLE, Group::default(), None)
            .unwrap();
    }
    #[test]
    fn both_warrior_dolls_use_mighty_strikes_and_keep_independent_paid_timers() {
        let mut d = pair();
        assert_eq!(
            d.tick([3250, 6500], [false; 2], [false; 2]),
            vec![(NIOS[0], Ability::MightyStrikes)]
        );
        assert_eq!(d.melee(NIOS[0], 100), 150);
        assert_eq!(d.melee(NIOS[1], 100), 100);
        assert_eq!(d.cycle(NIOS[1], 240), 240);
        let mut restored = Dolls::decode(&d.encode().unwrap()).unwrap();
        for _ in 0..Ability::MightyStrikes.duration() {
            assert!(d.tick([3200, 6500], [false; 2], [false; 2]).is_empty());
            restored.tick([3200, 6500], [false; 2], [false; 2]);
        }
        assert_eq!(d, restored);
        assert_eq!(d.melee(NIOS[0], 100), 100);
        assert_eq!(
            d.tick([3200, 3250], [false; 2], [false; 2]),
            vec![(NIOS[1], Ability::MightyStrikes)]
        );
        assert_eq!(d.melee(NIOS[1], 100), 150);
        assert_eq!(d.cycle(NIOS[1], 240), 240);
        restored = Dolls::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(restored.melee(NIOS[1], 100), 150);
        for _ in 0..Ability::MightyStrikes.duration() {
            d.tick([3200, 3250], [false; 2], [false; 2]);
        }
        assert_eq!(d.cycle(NIOS[1], 240), 240);
        d.tick([0, 0], [false; 2], [false; 2]);
        assert_eq!(d.melee(NIOS[1], 100), 100);
        d.retire();
        assert!(d.enabled());
        assert!(!d.active());
        assert_eq!(Dolls::decode(&d.encode().unwrap()).unwrap(), d);
        assert_eq!(Dolls::default().encode().unwrap(), [0; RECORD_SIZE]);
    }
    #[test]
    fn legacy_lbd1_mighty_timer_loads_and_is_reencoded_without_losing_time() {
        let mut old = pair();
        old.used = 2;
        assert!(old.specials[1].begin(Ability::MightyStrikes, crate::jobs::Job::Warrior, true));
        let mut bytes = old.encode().unwrap();
        bytes[..4].copy_from_slice(b"LBD1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        let decoded = Dolls::decode(&bytes).unwrap();
        assert_eq!(decoded, old);
        assert_eq!(decoded.melee(NIOS[1], 100), 150);
        assert_eq!(decoded.cycle(NIOS[1], 240), 240);
        let migrated = decoded.encode().unwrap();
        assert_eq!(&migrated[..4], b"LBD2");
        assert_eq!(Dolls::decode(&migrated).unwrap(), decoded);
    }
    #[test]
    fn previous_private_lbd2_hundred_fists_timer_preserves_its_paid_effect() {
        let mut previous = pair();
        previous.used = 2;
        assert!(previous.specials[1].begin(Ability::HundredFists, crate::jobs::Job::Monk, true));
        let mut bytes = previous.encode().unwrap();
        bytes[8..16].copy_from_slice(&previous_v2_identity().to_le_bytes());
        let restored = Dolls::decode(&bytes).unwrap();
        assert_eq!(restored, previous);
        assert_eq!(restored.cycle(NIOS[1], 240), 60);
        let migrated = restored.encode().unwrap();
        assert_eq!(&migrated[..4], b"LBD2");
        assert_ne!(&migrated[8..16], &bytes[8..16]);
        assert_eq!(Dolls::decode(&migrated).unwrap(), restored);
    }
    #[test]
    fn previous_corrected_lbd2_mighty_timer_migrates_to_guardian_policy() {
        let mut previous = pair();
        previous.used = 2;
        assert!(previous.specials[1].begin(
            Ability::MightyStrikes,
            crate::jobs::Job::Warrior,
            true
        ));
        let mut bytes = previous.encode().unwrap();
        bytes[8..16].copy_from_slice(&previous_v3_identity().to_le_bytes());
        let restored = Dolls::decode(&bytes).unwrap();
        assert_eq!(restored, previous);
        assert_eq!(restored.melee(NIOS[1], 100), 150);
        let migrated = restored.encode().unwrap();
        assert_ne!(&migrated[8..16], &bytes[8..16]);
        assert_eq!(Dolls::decode(&migrated).unwrap(), restored);
    }
    #[test]
    fn guardian_warrior_mighty_strikes_is_saved_paid_once_and_control_aware() {
        let mut guardian = Dolls {
            enabled: true,
            kind: 1,
            ..Default::default()
        };
        assert!(guardian.needs_guardian_roll(maximum(GUARDIAN) / 2));
        assert!(guardian
            .tick_guardian(maximum(GUARDIAN) / 2, true, false)
            .is_empty());
        assert!(guardian
            .tick_guardian(maximum(GUARDIAN) / 2, false, true)
            .is_empty());
        assert!(!guardian.needs_guardian_roll(maximum(GUARDIAN) / 2));
        for _ in 0..crate::friendly_afflictions::RETRY_TICKS - 2 {
            guardian.tick_guardian(maximum(GUARDIAN) / 2, false, false);
        }
        assert_eq!(
            guardian.tick_guardian(maximum(GUARDIAN) / 2, false, false),
            vec![(GUARDIAN, Ability::MightyStrikes)]
        );
        assert_eq!(guardian.melee(GUARDIAN, 100), 150);
        let restored = Dolls::decode(&guardian.encode().unwrap()).unwrap();
        assert_eq!(restored, guardian);
        assert_eq!(restored.melee(GUARDIAN, 100), 150);
        for _ in 0..Ability::MightyStrikes.duration() {
            guardian.tick_guardian(maximum(GUARDIAN) / 2, false, false);
        }
        assert_eq!(guardian.melee(GUARDIAN, 100), 100);
        assert!(guardian.tick_guardian(0, false, false).is_empty());
        guardian.retire();
        assert_eq!(
            Dolls::decode(&guardian.encode().unwrap()).unwrap(),
            guardian
        );
    }
    #[test]
    fn lock_retry_and_corrupt_records_cannot_spend_or_repeat_specials() {
        let mut d = pair();
        assert!(d
            .tick([3200, 3200], [true, false], [false, true])
            .is_empty());
        assert_eq!(d.used, 0);
        let b = d.encode().unwrap();
        assert_eq!(Dolls::decode(&b).unwrap(), d);
        for index in [0, 4, 8, 18, 48, 63] {
            let mut bad = b;
            bad[index] ^= 1;
            assert!(Dolls::decode(&bad).is_err());
        }
        let mut bad = b;
        bad[17] = 1;
        assert!(Dolls::decode(&bad).is_err());
        for _ in 0..119 {
            assert!(d.tick([3200, 3200], [true, false], [false; 2]).is_empty());
        }
        assert_eq!(
            d.tick([3200, 3200], [true, false], [false; 2]),
            vec![(NIOS[1], Ability::MightyStrikes)]
        );
        assert_eq!(
            d.tick([3200, 3200], [false; 2], [false; 2]),
            vec![(NIOS[0], Ability::MightyStrikes)]
        );
    }
}
