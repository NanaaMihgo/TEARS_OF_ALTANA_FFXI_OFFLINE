//! Composite cold codec for used mixed-native history. It chains the thirteen
//! verified component codecs in one fixed order with their actual legacy
//! contexts. Owners decode first so later components authenticate against the
//! complete owner union. This is a component of the conditional save/journal
//! envelope, not Host persistence admission: callers still perform full
//! loaded-area validation (`validate_native_owners`) before publication.
use super::*;

/// V2 adds CRX1 captured recovery as the thirteenth component. V1 was only
/// ever produced inside the uncommitted 21T-22D development series and never
/// shipped in a package or ordinary profile, so no V1 decoder is retained.
const MAGIC: &[u8; 8] = b"MIXNATV2";
const VERSION: u32 = 2;
const COMPONENTS: u32 = 13;
const HEADER: usize = 16;
/// Generous structural bound; every component also checks its own extent.
const MAX_COMPONENT: usize = 1 << 20;
/// Every component has a fixed record extent, so the envelope is exact.
pub const ENVELOPE_SIZE: usize = HEADER
    + COMPONENTS as usize * 4
    + crate::native_owners::RECORD_SIZE
    + crate::control_magic::expanded::RECORD_SIZE
    + crate::bard_effects::expanded::RECORD_SIZE
    + crate::enmity::expanded::RECORD_SIZE
    + crate::field_magic::expanded::RECORD_SIZE
    + crate::pets::expanded::RECORD_SIZE
    + crate::puppetmaster_feedback::expanded::RECORD_SIZE
    + crate::puppetmaster_circuits::expanded::RECORD_SIZE
    + crate::puppetmaster_toolkit::expanded::RECORD_SIZE
    + crate::weapon_skill_effects::expanded::RECORD_SIZE
    + crate::complete_magic::expanded::RECORD_SIZE
    + crate::native_tp::RECORD_SIZE
    + crate::captured_recovery::RECORD_SIZE;
/// Host read limits use the exact extent.
pub const MAX_ENVELOPE: usize = ENVELOPE_SIZE;

fn push(out: &mut Vec<u8>, component: Vec<u8>) -> Result<(), String> {
    if component.len() > MAX_COMPONENT {
        return Err("Mixed-native component exceeds its structural bound".into());
    }
    out.extend_from_slice(&(component.len() as u32).to_le_bytes());
    out.extend_from_slice(&component);
    Ok(())
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn next(&mut self) -> Result<&'a [u8], String> {
        let len = self
            .bytes
            .get(self.at..self.at + 4)
            .ok_or("Truncated mixed-native component length")?;
        let len = u32::from_le_bytes(len.try_into().unwrap()) as usize;
        if len > MAX_COMPONENT {
            return Err("Mixed-native component exceeds its structural bound".into());
        }
        let start = self.at + 4;
        let body = self
            .bytes
            .get(start..start + len)
            .ok_or("Truncated mixed-native component")?;
        self.at = start + len;
        Ok(body)
    }
}

impl Checkpoint {
    /// Encode used mixed-native history. `scene` is the actual loaded scene
    /// that the Host binds alongside `area_identity`. Unused history has no
    /// envelope and is refused rather than written as an empty record.
    pub fn encode_mixed(&self, scene: u64) -> Result<Vec<u8>, String> {
        if !self.mixed.used() {
            return Err("Unused mixed-native history has no envelope".into());
        }
        let m = &self.mixed;
        let rounds = self.try_combat_rounds()?;
        let pfd = self.puppetmaster_feedback.expanded(&m.feedback);
        let mut out = Vec::with_capacity(HEADER);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&COMPONENTS.to_le_bytes());
        push(&mut out, m.owners.encode()?.to_vec())?;
        push(
            &mut out,
            m.control.encode(
                &self.battle_group.controls,
                self.real_magic.control_enabled(),
                &rounds,
            )?,
        )?;
        push(&mut out, m.bard.encode(&self.bard_effects)?)?;
        push(&mut out, m.enmity.encode(&self.enmity)?)?;
        push(
            &mut out,
            m.casters.encode(
                &self.field_magic,
                scene,
                &rounds,
                self.real_magic.control_enabled() && self.afflictions.enabled(),
            )?,
        )?;
        push(&mut out, m.pets.encode(&self.pets)?)?;
        push(&mut out, m.feedback.encode(&self.puppetmaster_feedback)?)?;
        push(
            &mut out,
            m.circuits.encode(&self.puppetmaster_circuits, &pfd)?,
        )?;
        push(
            &mut out,
            m.toolkit.encode(&self.puppetmaster_toolkit, &pfd)?,
        )?;
        push(
            &mut out,
            m.weapon_skills.encode(&self.weapon_skill_effects)?,
        )?;
        push(
            &mut out,
            m.complete_magic
                .encode(&self.real_magic.additional.effects)?,
        )?;
        push(
            &mut out,
            m.tp.encode(crate::native_tp::Context {
                world: (scene, self.area_identity),
                owners: &rounds,
            })?,
        )?;
        push(&mut out, m.captured.encode()?)?;
        if out.len() != ENVELOPE_SIZE {
            return Err("Mixed-native envelope differs from its exact extent".into());
        }
        Ok(out)
    }

    /// Decode a used envelope against this checkpoint's already decoded legacy
    /// records. Atomic: any structural, contextual or canonical failure leaves
    /// the checkpoint unchanged.
    pub fn decode_mixed(&mut self, bytes: &[u8], scene: u64) -> Result<(), String> {
        if bytes.len() != ENVELOPE_SIZE
            || &bytes[..8] != MAGIC
            || bytes[8..12] != VERSION.to_le_bytes()
            || bytes[12..16] != COMPONENTS.to_le_bytes()
        {
            return Err("Invalid mixed-native envelope header".into());
        }
        let mut r = Reader { bytes, at: HEADER };
        let mut next = self.clone();
        let career = next.career;
        {
            let d = next.data_mut();
            d.mixed = Default::default();
            d.mixed.owners = crate::native_owners::Owners::decode(r.next()?, career)?;
        }
        let rounds = next.try_combat_rounds()?;
        let control_enabled = next.real_magic.control_enabled();
        let ready = control_enabled && next.afflictions.enabled();
        let d = next.data_mut();
        use crate::{
            bard_effects, complete_magic, control_magic, enmity, field_magic, pets,
            puppetmaster_circuits, puppetmaster_feedback, puppetmaster_toolkit,
            weapon_skill_effects,
        };
        d.mixed.control = control_magic::expanded::Overflow::decode(
            r.next()?,
            &d.battle_group.controls,
            control_enabled,
            &rounds,
        )?;
        d.mixed.bard = bard_effects::expanded::Overflow::decode(r.next()?, &d.bard_effects)?;
        d.mixed.enmity = enmity::expanded::Overflow::decode(r.next()?, &d.enmity)?;
        d.mixed.casters = field_magic::expanded::Overflow::decode(
            r.next()?,
            &d.field_magic,
            scene,
            &rounds,
            ready,
        )?;
        d.mixed.pets = pets::expanded::Overflow::decode(r.next()?, &d.pets)?;
        d.mixed.feedback =
            puppetmaster_feedback::expanded::Overflow::decode(r.next()?, &d.puppetmaster_feedback)?;
        let pfd = d.puppetmaster_feedback.expanded(&d.mixed.feedback);
        d.mixed.circuits = puppetmaster_circuits::expanded::Overflow::decode(
            r.next()?,
            &d.puppetmaster_circuits,
            &pfd,
        )?;
        d.mixed.toolkit = puppetmaster_toolkit::expanded::Overflow::decode(
            r.next()?,
            &d.puppetmaster_toolkit,
            &pfd,
        )?;
        d.mixed.weapon_skills =
            weapon_skill_effects::expanded::Overflow::decode(r.next()?, &d.weapon_skill_effects)?;
        d.mixed.complete_magic = complete_magic::expanded::Overflow::decode(
            r.next()?,
            &d.real_magic.additional.effects,
        )?;
        d.mixed.tp = crate::native_tp::Book::decode(
            r.next()?,
            crate::native_tp::Context {
                world: (scene, d.area_identity),
                owners: &rounds,
            },
        )?;
        d.mixed.captured = crate::captured_recovery::Book::decode(r.next()?)?;
        if r.at != bytes.len() {
            return Err("Trailing bytes after mixed-native envelope".into());
        }
        if !next.mixed.used() {
            return Err("Mixed-native envelope carries no used history".into());
        }
        // Reject noncanonical but parseable input; this also re-runs every
        // component's own contextual validation through its encoder.
        if next.encode_mixed(scene)? != bytes {
            return Err("Noncanonical mixed-native envelope".into());
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests;
