//! Gated independent Puppetmaster trial domain contracts.
//!
//! The source-only integration persists proof and witness records. Arena admission
//! and combat remain gated; a domain receipt does not establish a playable trial.
//! The eventual authority must publish resource, solo-context, instance and domain
//! changes in one durable transaction; never call these primitives from polling.
pub mod acquisition;
pub mod boss;
pub mod progress;
#[cfg(test)]
mod tests;

use crate::{inventory::Bag, jobs::Career, limit_break::stars, storage::Storage};
pub const RECORD_SIZE: usize = 2048;
pub const ARENA_AREA: u16 = 139;
pub const ARENA_SCENE: u64 = 0x252b522bafc04686;
/// Authored virtual encounter identity, never a native Maat/Shamarhaan actor.
pub const MENTOR_ACTOR: u32 = 0xff00e189;
const MAGIC: &[u8; 8] = b"FFXIPPQ1";
const PROOF: std::ops::Range<usize> = 64..192;
const PROGRESS: std::ops::Range<usize> = 192..320;
const BOSS: std::ops::Range<usize> = 320..832;

pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            acquisition::SOURCE.as_bytes(),
            b"PPQ1:2048:header64:proof128:progress128:boss512:tail1216:revision1",
            &MENTOR_ACTOR.to_le_bytes(),
            &ARENA_AREA.to_le_bytes(),
            &ARENA_SCENE.to_le_bytes(),
            &(RECORD_SIZE as u64).to_le_bytes(),
            &progress::identity().to_le_bytes(),
            &boss::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

pub fn validate_definition() -> Result<(), String> {
    acquisition::validate_definition()?;
    progress::validate_definition()?;
    boss::validate_definition()?;
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub proof: acquisition::Proof,
    pub progress: progress::Progress,
    pub boss: boss::Boss,
    last_admitted_cycle: u32,
}

impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn last_admitted_cycle(self) -> u32 {
        self.last_admitted_cycle
    }
    pub fn validate(self) -> Result<(), String> {
        self.proof.validate()?;
        self.progress.validate()?;
        self.boss.validate()?;
        if self.proof.used() != self.progress.accepted()
            || (self.progress.attempts() == 0) != (self.last_admitted_cycle == 0)
            || self.progress.attempts() > self.last_admitted_cycle
            || self.last_admitted_cycle > self.proof.cycle()
            || matches!(
                self.proof.stage(),
                acquisition::Stage::Accepted
                    | acquisition::Stage::Ready
                    | acquisition::Stage::Issued
            ) && self.proof.cycle() <= self.last_admitted_cycle
            || self.progress.inside()
                && (self.proof.stage() != acquisition::Stage::Spent
                    || self.last_admitted_cycle != self.proof.cycle()
                    || self.boss.attempt() != self.progress.attempt())
            || !self.progress.inside() && self.boss.used()
            || self.progress.phase() == progress::Phase::Invited
                && self.proof.stage() != acquisition::Stage::Issued
            || self.proof.stage() == acquisition::Stage::Spent
                && self.last_admitted_cycle != self.proof.cycle()
        {
            return Err("Independent PUP proof, paid attempt and controller disagree".into());
        }
        Ok(())
    }

    /// Domain-only acceptance. The future authority additionally checks the
    /// actual source NPC, quiet lifecycle and complete content dependencies.
    pub fn accept_proof(
        &mut self,
        career: Career,
        three_af: bool,
        bag: Bag,
        storage: Storage,
    ) -> Result<bool, String> {
        self.validate()?;
        if self.progress.inside()
            || self.progress.phase() == progress::Phase::Invited
            || self.progress.phase() == progress::Phase::Won
        {
            return Ok(false);
        }
        let mut next = *self;
        if !next.proof.accept(career, three_af, bag, storage)? {
            return Ok(false);
        }
        next.progress.accept(true);
        next.validate()?;
        *self = next;
        Ok(true)
    }

    pub fn invite(&mut self, eligible: bool) -> Result<bool, String> {
        self.validate()?;
        let mut next = *self;
        if next.proof.stage() != acquisition::Stage::Issued || !next.progress.invite(eligible) {
            return Ok(false);
        }
        next.validate()?;
        *self = next;
        Ok(true)
    }

    /// Stage a single paid domain admission. This does not move the character,
    /// set solo mode, heal, restore recasts, spawn a PET or publish a save.
    pub fn admit_attempt(
        &mut self,
        stamp: progress::Attempt,
        bag: &mut Bag,
        storage: Storage,
    ) -> Result<bool, String> {
        self.validate()?;
        self.validate_inventory(*bag, storage)?;
        if self.progress.phase() != progress::Phase::Invited {
            return Ok(false);
        }
        if self.proof.cycle() <= self.last_admitted_cycle
            || storage.count(acquisition::TESTIMONY) != 0
        {
            return Err(
                "Independent PUP admission requires a fresh, uniquely carried proof".into(),
            );
        }
        let mut next = *self;
        let mut items = *bag;
        if !next.progress.admit(stamp)? {
            return Ok(false);
        }
        if !next.proof.consume(&mut items)? || !next.boss.start(stamp)? {
            return Err("Independent PUP admission requires a fresh paid proof/controller".into());
        }
        next.last_admitted_cycle = next.proof.cycle();
        next.validate()?;
        *self = next;
        *bag = items;
        Ok(true)
    }

    /// Additional cross-record ownership guard for future host/authority use.
    /// Zero PPQ never claims or erases a historical testimony item.
    pub fn validate_inventory(self, bag: Bag, storage: Storage) -> Result<(), String> {
        self.validate()?;
        if !self.used() {
            return Ok(());
        }
        let count = u32::from(bag.count(acquisition::TESTIMONY))
            + u32::from(storage.count(acquisition::TESTIMONY));
        if count > 1 || self.progress.inside() && count != 0 {
            return Err("Independent PUP testimony ownership disagrees across bag/storage".into());
        }
        Ok(())
    }

    /// Only a checked terminal exit may call this; routing and actual PET
    /// retirement remain obligations of the future authority/host transaction.
    pub fn leave_attempt(&mut self) -> Result<bool, String> {
        self.validate()?;
        let mut next = *self;
        if !next.progress.leave() {
            return Ok(false);
        }
        next.boss.retire();
        next.validate()?;
        *self = next;
        Ok(true)
    }

    /// Full contextual authentication before constructing the sealed Stars
    /// adapter token. Absent PPQ preserves legacy validation without inference.
    pub fn validated_stars_context(
        self,
        career: Career,
        stars: stars::Progress,
        rewards: crate::puppetmaster_rewards::Book,
        toolkit: crate::puppetmaster_toolkit::Field,
    ) -> Result<Option<stars::IndependentContext>, String> {
        self.validate()?;
        if !self.used() {
            return Ok(None);
        }
        rewards.validate()?;
        toolkit.validate()?;
        stars.encode()?;
        let cap = crate::job_content::rules_for(career)?.level_cap();
        if !crate::campaign::nation_play(career.campaign())
            || !matches!(cap, 70..=99)
            || career.solo_trial() != (stars.inside() || self.progress.inside())
            || !rewards.three_artifact_quests_complete()
            || !toolkit.adopted()
            || (cap >= 75) != (stars.completed() || self.progress.completed())
            || self.progress.inside()
                && (stars.inside()
                    || !career.solo_trial()
                    || career.main() != Some(crate::jobs::Job::Puppetmaster)
                    || crate::melee_skills::career_level(career) < 66
                    || !matches!(cap, 70..=99))
        {
            return Err(
                "Independent PUP trial dependencies or earned cap/solo context disagree".into(),
            );
        }
        Ok(Some(
            stars::IndependentContext::from_validated_puppetmaster(
                self.progress.completed(),
                self.progress.inside(),
            ),
        ))
    }

    /// Stage the earned cap and independent completion together. The future
    /// authority must additionally authenticate the actual return NPC/lifecycle.
    /// This never sets a Maat win or changes the frozen Stars progress record.
    pub fn report(
        &mut self,
        career: &mut Career,
        stars: stars::Progress,
        rewards: crate::puppetmaster_rewards::Book,
        toolkit: crate::puppetmaster_toolkit::Field,
    ) -> Result<bool, String> {
        self.validate()?;
        stars.encode()?;
        if self.progress.phase() != progress::Phase::Won
            || self.progress.inside()
            || career.solo_trial()
            || stars.inside()
            || career.main() != Some(crate::jobs::Job::Puppetmaster)
            || crate::melee_skills::career_level(*career) < 66
        {
            return Ok(false);
        }
        self.validated_stars_context(*career, stars, rewards, toolkit)?;
        let cap = crate::job_content::rules_for(*career)?.level_cap();
        if !crate::campaign::nation_play(career.campaign())
            || !(cap == 70 && !self.progress.completed()
                || cap >= 75 && (self.progress.completed() || stars.completed()))
        {
            return Err("Independent PUP report and earned campaign cap disagree".into());
        }
        let mut next = *self;
        let mut character = *career;
        if cap == 70 {
            character.unlock_stars()?;
        }
        if !next.progress.report() {
            return Ok(false);
        }
        next.validate()?;
        *self = next;
        *career = character;
        Ok(true)
    }

    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..20].copy_from_slice(&identity().to_le_bytes());
        bytes[20..24].copy_from_slice(&self.last_admitted_cycle.to_le_bytes());
        bytes[PROOF].copy_from_slice(&self.proof.encode());
        bytes[PROGRESS].copy_from_slice(&self.progress.encode()?);
        bytes[BOSS].copy_from_slice(&self.boss.encode()?);
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong independent PUP trial record length".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..8] != MAGIC
            || u32::from_le_bytes(bytes[8..12].try_into().unwrap()) != 1
            || u64::from_le_bytes(bytes[12..20].try_into().unwrap()) != identity()
            || bytes[24..64].iter().chain(&bytes[832..]).any(|b| *b != 0)
        {
            return Err("Unknown/noncanonical independent PUP trial record; preserve it".into());
        }
        let value = Self {
            proof: acquisition::Proof::decode(&bytes[PROOF])?,
            progress: progress::Progress::decode(&bytes[PROGRESS])?,
            boss: boss::Boss::decode(&bytes[BOSS])?,
            last_admitted_cycle: u32::from_le_bytes(bytes[20..24].try_into().unwrap()),
        };
        value.validate()?;
        if !value.used() {
            return Err("Default independent PUP record must be all zero".into());
        }
        Ok(value)
    }
}
