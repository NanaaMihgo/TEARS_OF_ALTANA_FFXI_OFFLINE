//! Character-owned offline companion roster and persistent healer resources.
//! Retail Trust formulas and the remaining companion combat roles are still
//! authored campaign behavior, not implemented retail mechanics.

use crate::campaign::Campaign;

pub const MAX_MEMBERS: usize = 5;
pub const RECORD_SIZE: usize = 16;
pub const HEALER_MP_CAP: u16 = 24;

/// Stable campaign companion identity. Names/presentation are content bindings,
/// so saves do not depend on localized names or a particular NPC rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Member {
    SanDoriaVanguard = 1,
    SanDoriaGuardian = 2,
    SanDoriaHealer = 3,
    SanDoriaMage = 4,
    SanDoriaRanger = 5,
    SanDoriaSupport = 6,
}
impl Member {
    pub const ALL: [Self; 6] = [
        Self::SanDoriaVanguard,
        Self::SanDoriaGuardian,
        Self::SanDoriaHealer,
        Self::SanDoriaMage,
        Self::SanDoriaRanger,
        Self::SanDoriaSupport,
    ];

    pub fn decode(id: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|member| *member as u8 == id)
            .ok_or_else(|| {
                "Unknown companion identity; retain the save and install compatible content.".into()
            })
    }
    fn bit(self) -> u8 {
        1 << (self as u8 - 1)
    }
}

/// Campaign-owned party selection, bounded to the player plus five companions.
/// Recruitments persist across areas; dismissed members remain unlocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Party {
    recruited: u8,
    members: [u8; MAX_MEMBERS],
    count: u8,
    healer_mp: u16,
    healer_cure_recast: u16,
}
impl Default for Party {
    fn default() -> Self {
        Self {
            recruited: 0,
            members: [0; MAX_MEMBERS],
            count: 0,
            healer_mp: HEALER_MP_CAP,
            healer_cure_recast: 0,
        }
    }
}
impl Party {
    /// Combat-only view. Recruitment and paid resources remain available for
    /// validation, while the stored roster is retained by Career::saved_party.
    pub(crate) fn suspended(mut self) -> Self {
        self.members = [0; MAX_MEMBERS];
        self.count = 0;
        self
    }
    pub fn is_empty(self) -> bool {
        self.recruited == 0 && self.count == 0
    }
    pub fn is_recruited(self, member: Member) -> bool {
        self.recruited & member.bit() != 0
    }
    pub fn is_active(self, member: Member) -> bool {
        self.members().any(|active| active == member)
    }
    pub fn members(self) -> impl Iterator<Item = Member> {
        self.members
            .into_iter()
            .take(usize::from(self.count))
            .map(|id| Member::decode(id).expect("validated companion roster"))
    }
    pub fn healer_mp(self) -> u16 {
        self.healer_mp
    }
    pub fn healer_cure_recast(self) -> u16 {
        self.healer_cure_recast
    }
    pub fn healer_cure_ready(self) -> bool {
        self.healer_mp >= crate::spellbook::Spell::Cure.definition().mp
            && self.healer_cure_recast == 0
    }
    pub fn begin_healer_cure(&mut self) -> bool {
        if !self.is_active(Member::SanDoriaHealer) || !self.healer_cure_ready() {
            return false;
        }
        let cure = crate::spellbook::Spell::Cure.definition();
        self.healer_mp -= cure.mp;
        self.healer_cure_recast = cure.recast_ticks;
        true
    }
    pub fn tick_resources(&mut self) {
        self.healer_cure_recast = self.healer_cure_recast.saturating_sub(1);
    }
    /// Rest restores one companion MP on each 120-tick player recovery pulse.
    pub fn recover_healer_mp_on_rest(&mut self) -> bool {
        if !self.is_active(Member::SanDoriaHealer) || self.healer_mp >= HEALER_MP_CAP {
            return false;
        }
        self.healer_mp = self.healer_mp.saturating_add(1).min(HEALER_MP_CAP);
        true
    }
    pub fn restore_healer_resources(&mut self, mp: u16, cure_recast: u16) -> Result<(), String> {
        let mut restored = *self;
        restored.healer_mp = mp;
        restored.healer_cure_recast = cure_recast;
        restored.validate()?;
        *self = restored;
        Ok(())
    }
    pub fn recruit(&mut self, member: Member) -> bool {
        let changed = self.recruited & member.bit() == 0;
        self.recruited |= member.bit();
        changed
    }
    /// re823: drop a seat's recruitment (an alter ego's borrowed seat). An
    /// active member keeps it; the healer's resources return to their rest
    /// values as for a never-recruited healer.
    pub fn unrecruit(&mut self, member: Member) -> bool {
        if self.is_active(member) || !self.is_recruited(member) {
            return false;
        }
        self.recruited &= !member.bit();
        if member == Member::SanDoriaHealer {
            self.healer_mp = HEALER_MP_CAP;
            self.healer_cure_recast = 0;
        }
        true
    }
    pub fn invite(&mut self, member: Member) -> Result<bool, String> {
        self.validate()?;
        if !self.is_recruited(member) {
            return Err("Companion must be recruited before joining the party.".into());
        }
        if self.members().any(|active| active == member) {
            return Ok(false);
        }
        if usize::from(self.count) == MAX_MEMBERS {
            return Err("Party already has five companions.".into());
        }
        self.members[usize::from(self.count)] = member as u8;
        self.count += 1;
        self.validate()?;
        Ok(true)
    }
    pub fn dismiss(&mut self, member: Member) -> Result<bool, String> {
        self.validate()?;
        let Some(index) = self.members[..usize::from(self.count)]
            .iter()
            .position(|id| *id == member as u8)
        else {
            return Ok(false);
        };
        let used = usize::from(self.count);
        self.members.copy_within(index + 1..used, index);
        self.count -= 1;
        self.members[usize::from(self.count)] = 0;
        self.validate()?;
        Ok(true)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.recruited & !((1 << Member::ALL.len()) - 1) != 0
            || usize::from(self.count) > MAX_MEMBERS
            || self.members[..usize::from(self.count)]
                .iter()
                .any(|id| *id == 0 || Member::decode(*id).is_err())
            || self.members[usize::from(self.count)..]
                .iter()
                .any(|id| *id != 0)
            || self.healer_mp > HEALER_MP_CAP
            || self.healer_cure_recast > crate::spellbook::Spell::Cure.definition().recast_ticks
            || (!self.is_recruited(Member::SanDoriaHealer)
                && (self.healer_mp != HEALER_MP_CAP || self.healer_cure_recast != 0))
        {
            return Err("Invalid companion recruitment or party slots.".into());
        }
        let active = &self.members[..usize::from(self.count)];
        if active
            .iter()
            .enumerate()
            .any(|(i, id)| active[..i].contains(id))
            || active
                .iter()
                .any(|id| self.recruited & (1 << (id - 1)) == 0)
        {
            return Err("Party contains a duplicate or unrecruited companion.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if self.is_empty() {
            return Ok(bytes);
        }
        bytes[0] = 2;
        bytes[1] = self.count;
        bytes[2..2 + MAX_MEMBERS].copy_from_slice(&self.members);
        bytes[7] = self.recruited;
        bytes[8..10].copy_from_slice(&self.healer_mp.to_le_bytes());
        bytes[10..12].copy_from_slice(&self.healer_cure_recast.to_le_bytes());
        Ok(bytes)
    }
    pub fn encode_legacy(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.is_empty() {
            bytes[0] = 1;
            bytes[1] = self.count;
            bytes[2..2 + MAX_MEMBERS].copy_from_slice(&self.members);
            bytes[7] = self.recruited;
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid companion roster record size.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if !matches!(bytes[0], 1 | 2)
            || (bytes[0] == 1 && bytes[8..].iter().any(|byte| *byte != 0))
            || (bytes[0] == 2 && bytes[12..].iter().any(|byte| *byte != 0))
        {
            return Err("Invalid companion roster schema/reserved bytes.".into());
        }
        let mut roster = Self {
            count: bytes[1],
            members: bytes[2..2 + MAX_MEMBERS].try_into().unwrap(),
            recruited: bytes[7],
            ..Self::default()
        };
        if bytes[0] == 2 {
            roster.healer_mp = u16::from_le_bytes(bytes[8..10].try_into().unwrap());
            roster.healer_cure_recast = u16::from_le_bytes(bytes[10..12].try_into().unwrap());
        }
        roster.validate()?;
        Ok(roster)
    }
    pub fn validate_campaign(self, campaign: Option<Campaign>) -> Result<(), String> {
        self.validate()?;
        if !self.is_empty() && !crate::campaign::nation_play(campaign) {
            return Err("Companions require a San d'Oria campaign character.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recruitment_and_five_member_party_roundtrip() {
        let mut party = Party::default();
        for member in Member::ALL {
            assert!(party.recruit(member));
            assert!(!party.recruit(member));
        }
        for member in Member::ALL[..MAX_MEMBERS].iter().copied() {
            assert!(party.invite(member).unwrap());
            assert!(!party.invite(member).unwrap());
        }
        assert!(party.invite(Member::SanDoriaSupport).is_err());
        let encoded = party.encode().unwrap();
        assert_eq!(Party::decode(&encoded).unwrap(), party);
        assert_eq!(party.members().count(), MAX_MEMBERS);
        assert!(party.dismiss(Member::SanDoriaMage).unwrap());
        assert!(!party.dismiss(Member::SanDoriaMage).unwrap());
        assert!(party.invite(Member::SanDoriaSupport).unwrap());
        party.validate_campaign(Some(Campaign::SanDoria)).unwrap();
        assert!(party.validate_campaign(None).is_err());
    }

    #[test]
    fn malformed_rosters_and_unrecruited_invites_are_rejected() {
        let mut party = Party::default();
        assert!(party.invite(Member::SanDoriaVanguard).is_err());
        let mut bad = [0; RECORD_SIZE];
        bad[0] = 1;
        bad[1] = 1;
        bad[2] = Member::SanDoriaVanguard as u8;
        assert!(Party::decode(&bad).is_err());
        let mut reserved = Party::default().encode().unwrap();
        reserved[8] = 1;
        assert!(Party::decode(&reserved).is_err());
    }

    #[test]
    fn roster_is_campaign_owned_and_bounded() {
        let mut career =
            crate::jobs::Career::start_campaign(crate::jobs::Job::Warrior, Campaign::SanDoria)
                .unwrap();
        assert!(career.recruit_companion(Member::SanDoriaHealer).unwrap());
        assert!(career.invite_companion(Member::SanDoriaHealer).unwrap());
        assert!(!career.invite_companion(Member::SanDoriaHealer).unwrap());
        assert_eq!(
            career.party().members().collect::<Vec<_>>(),
            [Member::SanDoriaHealer]
        );
        assert!(career.dismiss_companion(Member::SanDoriaHealer).unwrap());
        assert!(career.party().is_recruited(Member::SanDoriaHealer));
        assert!(!career.party().is_empty());
    }

    #[test]
    fn healer_mp_and_recast_are_character_state_with_legacy_roster_migration() {
        let mut career =
            crate::jobs::Career::start_campaign(crate::jobs::Job::Warrior, Campaign::SanDoria)
                .unwrap();
        let healer = Member::SanDoriaHealer;
        career.recruit_companion(healer).unwrap();
        career.invite_companion(healer).unwrap();
        assert_eq!(career.healer_companion_mp(), HEALER_MP_CAP);
        assert!(career.begin_healer_companion_cure());
        assert_eq!(career.healer_companion_mp(), 16);
        assert_eq!(career.healer_companion_cure_recast(), 300);
        for _ in 0..149 {
            career.tick_abilities();
        }
        assert_eq!(career.healer_companion_cure_recast(), 151);

        let encoded = career.party().encode().unwrap();
        assert_eq!(encoded[0], 2);
        let restored = Party::decode(&encoded).unwrap();
        assert_eq!(restored.healer_mp(), 16);
        assert_eq!(restored.healer_cure_recast(), 151);

        let legacy = career.party().encode_legacy().unwrap();
        assert_eq!(Party::decode(&legacy).unwrap().healer_mp(), HEALER_MP_CAP);
        assert_eq!(Party::decode(&legacy).unwrap().healer_cure_recast(), 0);

        career.dismiss_companion(healer).unwrap();
        assert!(!career.recover_healer_companion_mp_on_rest());
        career.invite_companion(healer).unwrap();
        assert!(career.recover_healer_companion_mp_on_rest());
        assert_eq!(career.healer_companion_mp(), 17);
    }
}
