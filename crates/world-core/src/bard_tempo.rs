//! Captured master spell/melee tempo, alongside unchanged producer clocks.
//! This book never advances or clears a clock. Authority authenticates payment,
//! observes actual producers and clears an unchanged matured clock atomically
//! with consuming its receipt. Party tempo has no pet or native-enemy channel.
use crate::{dark_magic, party::Member, spellbook::Spell, summoner::Summon};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/bard-tempo.txt");
pub const RECORD_SIZE: usize = 16384;
pub const CHANNEL_COUNT: usize = 534;
const HEADER_SIZE: usize = 64;
const RECEIPT_SIZE: usize = 16;
const USED_SIZE: usize = HEADER_SIZE + CHANNEL_COUNT * RECEIPT_SIZE;
const MAGIC: &[u8; 8] = b"FFXIBTM1";
const COMPANION_AT: usize = 208;
const COMPANION_SLOTS: usize = 48;
const DARK_AT: usize = 496;
const REPRISAL_AT: usize = 507;
const SUMMON_AT: usize = 508;
const PLAYER_MELEE_AT: usize = 527;
const COMPANION_MELEE_AT: usize = 528;
const POLICY: [&str; 19] = [
    "FFXI_BARD_TEMPO 1",
    "record BTM1 revision1 fixed16384 zero-absent explicit-adoption canonical-little-endian",
    "layout header64 receipts534x16 used8608 tail7776-zero",
    "header magic0-8 revision8-u32 adopted12-u8 zero13-16 identity16-u64 zero24-64",
    "receipt base0-u32 observed4-u32 subject8-u16 native10-u8 March11-u8 hands12-u8 companion-level13-u8 companion-native14-u8 companion-cycle-percent15-u8",
    "channels PlayerSpell0-208 CompanionSpell208-496 six48 Dark496-507 Reprisal507 Summon508-527 PlayerMelee527 CompanionMelee528-534",
    "subjects PlayerSpell-native CompanionSpell-paid-native Dark-definition-spell_id Reprisal0 Summon-enum melee0",
    "companion 0Cure 1Stone 2-28-supported2-28 29Raise 30RaiseII 31Cura 32Curaga 33CuragaII 34CuragaIII 35CuragaIV 36support-aliases 37Stoneskin 38Paralyna 39Silena 40Poisona 41Blindna 42Stona 43Viruna 44Cursna 45Esuna 46Erase 47Sacrifice",
    "policy capture-native0-43 March0-43 total-min43-native-plus-March no-live-recomputation",
    "policy spell-paid-max1-floor-base-times-100-minus-total-over100 combined-native-and-March once-only no-casting-speed-change",
    "policy melee-paid-max30-floor-base-times-100-plus-native-over-100-plus-total frozen-base-pipeline TP-hands-impact15-21-pose30-unchanged",
    "policy empty-allzero occupied-positive-base observed0-through-base valid-subject magic-hands0 melee-hands1-2 actual-reduction-only",
    "policy companion-melee-proof-only level1-75 effect-native0-43 capture-native-at-least-effect final-cycle-percent1-255 exact-historical-loadout-native-haste-multiplier-base-and-hands other-channels-zero-proof",
    "policy capture-empty-channel-only valid-no-reduction-false no-payment-no-receipt no-implicit-adoption",
    "policy observe-exact-subject unchanged-or-decreasing-actual-clock no-independent-tick no-query-mutation",
    "policy effective-raw-saturating-sub-base-minus-paid maturity-only-nonpending exact-unchanged-receipt-consumption",
    "policy pending-includes-ready-released-unsettled zero-observed-retained-while-pending guarded-legacy-clear-before-consume",
    "policy explicit-retire-reset-replacement depart-clears-only-PlayerMelee retains-spells-and-companion-melee",
    "scope pure-receipts-no-clock-clear-no-resource-stat-effect-source-job-admission actual-producer-context-and-capability-owned-by-authority",
];

/// Existing native Haste/Ward composition and the captured friendly March sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    pub native: u8,
    pub march: u8,
}
impl Capture {
    pub fn validate(self) -> Result<(), String> {
        if self.native > 43 || self.march > 43 {
            return Err("Bard tempo capture exceeds its haste bound".into());
        }
        Ok(())
    }
    pub fn total(self) -> u8 {
        (u16::from(self.native) + u16::from(self.march)).min(43) as u8
    }
    /// Explicit offline recast policy; it does not change casting speed.
    pub fn spell_paid(self, base_paid: u32) -> Result<u32, String> {
        self.validate()?;
        if base_paid == 0 {
            return Err("Bard tempo requires a positive paid base".into());
        }
        Ok((u64::from(base_paid) * u64::from(100 - self.total()) / 100).max(1) as u32)
    }
    /// Incremental March transform after the unchanged full base pipeline.
    pub fn melee_paid(self, base_paid: u32) -> Result<u32, String> {
        self.validate()?;
        if base_paid == 0 {
            return Err("Bard tempo requires a positive paid base".into());
        }
        Ok(
            (u64::from(base_paid) * (100 + u64::from(self.native))
                / (100 + u64::from(self.total())))
            .max(30) as u32,
        )
    }
    fn paid(self, channel: Channel, base_paid: u32) -> Result<u32, String> {
        if channel.is_melee() {
            self.melee_paid(base_paid)
        } else {
            self.spell_paid(base_paid)
        }
    }
}

/// Historical inputs of the actual companion base-cycle pipeline. The native
/// effect used by that pipeline can differ from Capture.native's Haste/Ward
/// maximum: the Ward bridge is already part of cycle_percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompanionMeleeProof {
    pub level: u8,
    pub native_effect: u8,
    pub cycle_percent: u8,
}
impl CompanionMeleeProof {
    pub fn validate(self) -> Result<(), String> {
        if !(1..=crate::post75::MAX_LEVEL).contains(&self.level)
            || self.native_effect > 43
            || self.cycle_percent == 0
        {
            return Err("Invalid historical companion melee tempo proof".into());
        }
        Ok(())
    }
}

/// Physical cooldown slots; aliases never allocate another receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    PlayerSpell(Spell),
    CompanionSpell { member: Member, slot: u8 },
    Dark(dark_magic::Spell),
    Reprisal,
    Summon(Summon),
    PlayerMelee,
    CompanionMelee(Member),
}
impl Channel {
    pub fn index(self) -> Option<usize> {
        match self {
            Self::PlayerSpell(spell) => Spell::EXTENDED.iter().position(|s| *s == spell),
            Self::CompanionSpell { member, slot } if usize::from(slot) < COMPANION_SLOTS => {
                Some(COMPANION_AT + (member as usize - 1) * COMPANION_SLOTS + usize::from(slot))
            }
            Self::CompanionSpell { .. } => None,
            Self::Dark(spell) => dark_magic::Spell::EVERY
                .iter()
                .position(|s| *s == spell)
                .map(|i| DARK_AT + i),
            Self::Reprisal => Some(REPRISAL_AT),
            Self::Summon(summon) => Summon::ALL
                .iter()
                .position(|s| *s == summon)
                .map(|i| SUMMON_AT + i),
            Self::PlayerMelee => Some(PLAYER_MELEE_AT),
            Self::CompanionMelee(member) => Some(COMPANION_MELEE_AT + member as usize - 1),
        }
    }
    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0..COMPANION_AT => Spell::EXTENDED.get(index).copied().map(Self::PlayerSpell),
            COMPANION_AT..DARK_AT => {
                let offset = index - COMPANION_AT;
                Some(Self::CompanionSpell {
                    member: *Member::ALL.get(offset / COMPANION_SLOTS)?,
                    slot: (offset % COMPANION_SLOTS) as u8,
                })
            }
            DARK_AT..REPRISAL_AT => dark_magic::Spell::EVERY
                .get(index - DARK_AT)
                .copied()
                .map(Self::Dark),
            REPRISAL_AT => Some(Self::Reprisal),
            SUMMON_AT..PLAYER_MELEE_AT => Summon::ALL
                .get(index - SUMMON_AT)
                .copied()
                .map(Self::Summon),
            PLAYER_MELEE_AT => Some(Self::PlayerMelee),
            COMPANION_MELEE_AT..CHANNEL_COUNT => Member::ALL
                .get(index - COMPANION_MELEE_AT)
                .copied()
                .map(Self::CompanionMelee),
            _ => None,
        }
    }
    pub fn is_melee(self) -> bool {
        matches!(self, Self::PlayerMelee | Self::CompanionMelee(_))
    }
    fn accepts_subject(self, subject: u16) -> bool {
        match self {
            Self::PlayerSpell(spell) => subject == spell as u16,
            Self::CompanionSpell { slot, .. } => {
                usize::from(slot) < COMPANION_SLOTS
                    && Spell::decode(subject)
                        .ok()
                        .and_then(crate::party_battle::companion_slot)
                        == Some(slot)
            }
            Self::Dark(spell) => subject == spell.definition().spell_id,
            Self::Reprisal | Self::PlayerMelee | Self::CompanionMelee(_) => subject == 0,
            Self::Summon(summon) => subject == summon as u16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub base_paid: u32,
    pub observed_remaining: u32,
    pub subject: u16,
    pub native: u8,
    pub march: u8,
    pub hands: u8,
    pub companion_level: u8,
    pub companion_native: u8,
    pub companion_cycle_percent: u8,
}
impl Receipt {
    pub fn companion_proof(self) -> CompanionMeleeProof {
        CompanionMeleeProof {
            level: self.companion_level,
            native_effect: self.companion_native,
            cycle_percent: self.companion_cycle_percent,
        }
    }
    pub fn capture(self) -> Capture {
        Capture {
            native: self.native,
            march: self.march,
        }
    }
    pub fn effective_paid(self, channel: Channel) -> Result<u32, String> {
        self.capture().paid(channel, self.base_paid)
    }
    fn validate_payment(self, channel: Channel) -> Result<(), String> {
        if channel.index().is_none()
            || !channel.accepts_subject(self.subject)
            || self.base_paid == 0
            || self.observed_remaining > self.base_paid
            || if channel.is_melee() {
                !matches!(self.hands, 1 | 2)
            } else {
                self.hands != 0
            }
        {
            return Err("Invalid Bard tempo channel, payment, subject or hands".into());
        }
        self.capture().validate()?;
        let proof = self.companion_proof();
        if let Channel::CompanionMelee(member) = channel {
            proof.validate()?;
            if self.native < proof.native_effect {
                return Err("Companion tempo Haste/Ward maximum is below its base effect".into());
            }
            let (base, hands) = crate::party_battle::tempo_melee_base(member, proof)
                .ok_or("Companion tempo lacks an actual historical melee loadout")?;
            if u32::from(base) != self.base_paid || hands != u16::from(self.hands) {
                return Err(
                    "Companion tempo base/hands differ from the historical pipeline".into(),
                );
            }
        } else if proof != CompanionMeleeProof::default() {
            return Err("Non-companion-melee tempo receipt contains a companion proof".into());
        }
        Ok(())
    }
    fn validate(self, channel: Channel) -> Result<(), String> {
        self.validate_payment(channel)?;
        if self.effective_paid(channel)? >= self.base_paid {
            return Err("Bard tempo receipt has no actual reduction".into());
        }
        Ok(())
    }
    fn effective_remaining(self, channel: Channel) -> u32 {
        let paid = self
            .effective_paid(channel)
            .expect("private validated Bard tempo receipt");
        self.observed_remaining
            .saturating_sub(self.base_paid - paid)
    }
}

/// Equality token for one observed row. It cannot clear a producer clock, and
/// callers must guard and clear that clock before consuming the unchanged row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Maturity {
    channel: Channel,
    receipt: Receipt,
}
impl Maturity {
    pub fn channel(self) -> Channel {
        self.channel
    }
    pub fn receipt(self) -> Receipt {
        self.receipt
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Book {
    adopted: bool,
    rows: [Option<Receipt>; CHANNEL_COUNT],
}
impl Default for Book {
    fn default() -> Self {
        Self {
            adopted: false,
            rows: [None; CHANNEL_COUNT],
        }
    }
}
impl Book {
    pub fn adopted(&self) -> bool {
        self.adopted
    }
    pub fn used(&self) -> bool {
        self.adopted || self.rows.iter().any(Option::is_some)
    }
    pub fn adopt(&mut self) -> bool {
        let changed = !self.adopted;
        self.adopted = true;
        changed
    }
    pub fn receipt(&self, channel: Channel) -> Option<Receipt> {
        channel.index().and_then(|i| self.rows[i])
    }
    pub fn receipts(&self) -> impl Iterator<Item = (Channel, Receipt)> + '_ {
        self.rows.iter().enumerate().filter_map(|(i, receipt)| {
            receipt.map(|receipt| {
                (
                    Channel::from_index(i).expect("fixed Bard tempo channel"),
                    receipt,
                )
            })
        })
    }
    pub fn capture(
        &mut self,
        channel: Channel,
        base_paid: u32,
        subject: u16,
        capture: Capture,
        hands: u8,
    ) -> Result<bool, String> {
        if matches!(channel, Channel::CompanionMelee(_)) {
            return Err("Companion melee tempo requires its historical pipeline proof".into());
        }
        self.capture_payment(
            channel,
            base_paid,
            subject,
            capture,
            hands,
            CompanionMeleeProof::default(),
        )
    }
    pub fn capture_companion_melee(
        &mut self,
        member: Member,
        base_paid: u32,
        capture: Capture,
        hands: u8,
        proof: CompanionMeleeProof,
    ) -> Result<bool, String> {
        self.capture_payment(
            Channel::CompanionMelee(member),
            base_paid,
            0,
            capture,
            hands,
            proof,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn capture_payment(
        &mut self,
        channel: Channel,
        base_paid: u32,
        subject: u16,
        capture: Capture,
        hands: u8,
        proof: CompanionMeleeProof,
    ) -> Result<bool, String> {
        if !self.adopted {
            return Err("Adopt Bard tempo before recording payment".into());
        }
        let i = channel.index().ok_or("Unknown Bard tempo channel")?;
        if self.rows[i].is_some() {
            return Err("Retire or consume the previous Bard tempo payment first".into());
        }
        let receipt = Receipt {
            base_paid,
            observed_remaining: base_paid,
            subject,
            native: capture.native,
            march: capture.march,
            hands,
            companion_level: proof.level,
            companion_native: proof.native_effect,
            companion_cycle_percent: proof.cycle_percent,
        };
        // Validate even a no-reduction request; it cannot hide a wrong subject,
        // hands, zero base or invalid capture by declining to create a row.
        receipt.validate_payment(channel)?;
        if receipt.effective_paid(channel)? >= base_paid {
            return Ok(false);
        }
        receipt.validate(channel)?;
        self.rows[i] = Some(receipt);
        Ok(true)
    }
    pub fn observe(
        &mut self,
        channel: Channel,
        subject: u16,
        actual_remaining: u32,
    ) -> Result<(), String> {
        if !self.adopted {
            return Err("Adopt Bard tempo before observing payment".into());
        }
        let i = channel.index().ok_or("Unknown Bard tempo channel")?;
        let mut receipt = self.rows[i].ok_or("No captured Bard tempo payment")?;
        if subject != receipt.subject || actual_remaining > receipt.observed_remaining {
            return Err("Bard tempo observation changes its subject or increases its clock".into());
        }
        receipt.observed_remaining = actual_remaining;
        self.rows[i] = Some(receipt);
        Ok(())
    }
    pub fn effective_remaining(&self, channel: Channel) -> Option<u32> {
        self.receipt(channel)
            .map(|receipt| receipt.effective_remaining(channel))
    }
    pub fn maturity(&self, channel: Channel, pending: bool) -> Option<Maturity> {
        if pending {
            return None;
        }
        let receipt = self.receipt(channel)?;
        (receipt.effective_remaining(channel) == 0).then_some(Maturity { channel, receipt })
    }
    pub fn consume_matured(&mut self, maturity: Maturity) -> Result<bool, String> {
        let i = maturity
            .channel
            .index()
            .ok_or("Unknown Bard tempo maturity channel")?;
        match self.rows[i] {
            None => Ok(false),
            Some(receipt) if receipt == maturity.receipt => {
                self.rows[i] = None;
                Ok(true)
            }
            Some(_) => {
                Err("Bard tempo maturity no longer matches its exact observed payment".into())
            }
        }
    }
    pub fn retire(&mut self, channel: Channel) -> bool {
        channel
            .index()
            .is_some_and(|i| self.rows[i].take().is_some())
    }
    pub fn depart_player(&mut self) {
        self.retire(Channel::PlayerMelee);
    }
    pub fn validate(&self) -> Result<(), String> {
        validate_definition()?;
        if !self.adopted && self.rows.iter().any(Option::is_some) {
            return Err("Unadopted Bard tempo contains payment receipts".into());
        }
        for (channel, receipt) in self.receipts() {
            receipt.validate(channel)?;
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.adopted {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12] = 1;
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        for (channel, receipt) in self.receipts() {
            let at = HEADER_SIZE + channel.index().expect("validated tempo channel") * RECEIPT_SIZE;
            bytes[at..at + 4].copy_from_slice(&receipt.base_paid.to_le_bytes());
            bytes[at + 4..at + 8].copy_from_slice(&receipt.observed_remaining.to_le_bytes());
            bytes[at + 8..at + 10].copy_from_slice(&receipt.subject.to_le_bytes());
            bytes[at + 10] = receipt.native;
            bytes[at + 11] = receipt.march;
            bytes[at + 12] = receipt.hands;
            bytes[at + 13] = receipt.companion_level;
            bytes[at + 14] = receipt.companion_native;
            bytes[at + 15] = receipt.companion_cycle_percent;
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid Bard tempo record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[12] != 1
            || bytes[13..16] != [0; 3]
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[24..HEADER_SIZE].iter().any(|b| *b != 0)
            || bytes[USED_SIZE..].iter().any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical Bard tempo header/tail".into());
        }
        let mut book = Self::default();
        book.adopt();
        for (i, slot) in book.rows.iter_mut().enumerate() {
            let at = HEADER_SIZE + i * RECEIPT_SIZE;
            let row = &bytes[at..at + RECEIPT_SIZE];
            if row.iter().all(|b| *b == 0) {
                continue;
            }
            let receipt = Receipt {
                base_paid: u32::from_le_bytes(row[..4].try_into().unwrap()),
                observed_remaining: u32::from_le_bytes(row[4..8].try_into().unwrap()),
                subject: u16::from_le_bytes(row[8..10].try_into().unwrap()),
                native: row[10],
                march: row[11],
                hands: row[12],
                companion_level: row[13],
                companion_native: row[14],
                companion_cycle_percent: row[15],
            };
            receipt.validate(Channel::from_index(i).expect("fixed tempo channel"))?;
            *slot = Some(receipt);
        }
        book.validate()?;
        Ok(book)
    }
}

/// Bind the exact ordered physical vocabulary, including support aliases.
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"bard-tempo-captured-maturity-v1\0".to_vec();
        bytes.extend_from_slice(SOURCE.as_bytes());
        for spell in Spell::EXTENDED {
            bytes.extend_from_slice(&(spell as u16).to_le_bytes());
            bytes.push(crate::party_battle::companion_slot(spell).unwrap_or(u8::MAX));
        }
        for member in Member::ALL {
            bytes.push(member as u8);
            // Bind the actual historical base loadouts without consulting a
            // live career, buff or mutable actor. Haste/multiplier arithmetic
            // is pinned by the exact policy above.
            for level in 1..=75 {
                let loadout = crate::party_battle::tempo_melee_base(
                    member,
                    CompanionMeleeProof {
                        level,
                        native_effect: 0,
                        cycle_percent: 100,
                    },
                );
                let (base, hands) = loadout.unwrap_or((0, 0));
                bytes.extend_from_slice(&base.to_le_bytes());
                bytes.extend_from_slice(&hands.to_le_bytes());
            }
        }
        for spell in dark_magic::Spell::EVERY {
            bytes.extend_from_slice(&spell.definition().spell_id.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes()); // Reprisal subject.
        for summon in Summon::ALL {
            bytes.extend_from_slice(&(summon as u16).to_le_bytes());
        }
        crate::area::fingerprint(&bytes)
    })
}
pub fn validate_definition() -> Result<(), String> {
    if SOURCE.lines().ne(POLICY)
        || Spell::EXTENDED.len() != COMPANION_AT
        || Member::ALL.len() * COMPANION_SLOTS != DARK_AT - COMPANION_AT
        || dark_magic::Spell::EVERY.len() != REPRISAL_AT - DARK_AT
        || Summon::ALL.len() != PLAYER_MELEE_AT - SUMMON_AT
        || COMPANION_MELEE_AT + Member::ALL.len() != CHANNEL_COUNT
        || USED_SIZE != 8608
        || RECORD_SIZE - USED_SIZE != 7776
    {
        return Err("Unknown Bard tempo policy or channel extent".into());
    }
    let mut covered = [false; COMPANION_SLOTS];
    for spell in Spell::EXTENDED {
        if let Some(slot) = crate::party_battle::companion_slot(spell) {
            let Some(value) = covered.get_mut(usize::from(slot)) else {
                return Err("Companion tempo channel exceeds its physical extent".into());
            };
            *value = true;
        }
    }
    if covered.iter().any(|v| !v)
        || Member::ALL
            .iter()
            .enumerate()
            .any(|(i, member)| *member as usize != i + 1)
    {
        return Err("Incomplete companion tempo vocabulary".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adopted() -> Book {
        let mut book = Book::default();
        assert!(book.adopt());
        book
    }
    fn subject(channel: Channel) -> u16 {
        match channel {
            Channel::PlayerSpell(spell) => spell as u16,
            Channel::CompanionSpell { slot, .. } => Spell::EXTENDED
                .into_iter()
                .find(|s| crate::party_battle::companion_slot(*s) == Some(slot))
                .expect("every physical companion slot has a subject")
                as u16,
            Channel::Dark(spell) => spell.definition().spell_id,
            Channel::Summon(summon) => summon as u16,
            _ => 0,
        }
    }
    fn payment(book: &mut Book, channel: Channel) {
        if let Channel::CompanionMelee(member) = channel {
            let proof = CompanionMeleeProof {
                level: 75,
                native_effect: 15,
                cycle_percent: 100,
            };
            if let Some((base, hands)) = crate::party_battle::tempo_melee_base(member, proof) {
                assert!(book
                    .capture_companion_melee(
                        member,
                        u32::from(base),
                        Capture {
                            native: 15,
                            march: 20
                        },
                        hands as u8,
                        proof,
                    )
                    .unwrap());
            } else {
                // The physical slot stays reserved for the non-melee healer;
                // a fixed channel dictionary cannot fabricate a paid weapon.
                assert!(book
                    .capture_companion_melee(
                        member,
                        3600,
                        Capture {
                            native: 15,
                            march: 20
                        },
                        1,
                        proof,
                    )
                    .is_err());
            }
            return;
        }
        assert!(book
            .capture(
                channel,
                3600,
                subject(channel),
                Capture {
                    native: 15,
                    march: 20
                },
                u8::from(channel.is_melee()),
            )
            .unwrap());
    }
    fn row_at(channel: Channel) -> usize {
        HEADER_SIZE + channel.index().unwrap() * RECEIPT_SIZE
    }

    #[test]
    fn tempo_formulas_are_bounded_combined_spells_and_incremental_melee() {
        for native in 0..=43 {
            for march in 0..=43 {
                let capture = Capture { native, march };
                let total = u32::from(native).saturating_add(u32::from(march)).min(43);
                for base in [1, 30, 60, 300, 10800, u32::MAX] {
                    assert_eq!(
                        capture.spell_paid(base).unwrap(),
                        ((u64::from(base) * u64::from(100 - total)) / 100).max(1) as u32,
                    );
                    assert_eq!(
                        capture.melee_paid(base).unwrap(),
                        ((u64::from(base) * u64::from(100 + u32::from(native)))
                            / u64::from(100 + total))
                        .max(30) as u32,
                    );
                }
            }
        }
        assert_eq!(
            Capture {
                native: 15,
                march: 20
            }
            .spell_paid(400)
            .unwrap(),
            260
        );
        assert_eq!(
            Capture {
                native: 15,
                march: 20
            }
            .melee_paid(400)
            .unwrap(),
            340
        );
        assert_eq!(
            Capture {
                native: 15,
                march: 0
            }
            .melee_paid(400)
            .unwrap(),
            400
        );
        assert_eq!(
            Capture {
                native: 43,
                march: 43
            }
            .spell_paid(300)
            .unwrap(),
            171
        );
        assert!(Capture {
            native: 44,
            march: 0
        }
        .spell_paid(300)
        .is_err());
        assert!(Capture {
            native: 0,
            march: 44
        }
        .melee_paid(300)
        .is_err());
        assert!(Capture::default().spell_paid(0).is_err());
    }

    #[test]
    fn tempo_canonical_channels_pin_all_534_physical_slots_and_subject_kinds() {
        validate_definition().unwrap();
        assert_eq!(Channel::PlayerSpell(Spell::EXTENDED[0]).index(), Some(0));
        assert_eq!(
            Channel::PlayerSpell(Spell::EXTENDED[207]).index(),
            Some(207)
        );
        assert_eq!(
            Channel::CompanionSpell {
                member: Member::ALL[0],
                slot: 0
            }
            .index(),
            Some(208)
        );
        assert_eq!(
            Channel::CompanionSpell {
                member: Member::ALL[5],
                slot: 47
            }
            .index(),
            Some(495)
        );
        assert_eq!(
            Channel::Dark(dark_magic::Spell::EVERY[0]).index(),
            Some(496)
        );
        assert_eq!(Channel::Reprisal.index(), Some(507));
        assert_eq!(Channel::Summon(Summon::ALL[0]).index(), Some(508));
        assert_eq!(Channel::Summon(Summon::ALL[18]).index(), Some(526));
        assert_eq!(Channel::PlayerMelee.index(), Some(527));
        assert_eq!(Channel::CompanionMelee(Member::ALL[5]).index(), Some(533));
        let invalid = Channel::CompanionSpell {
            member: Member::ALL[0],
            slot: 48,
        };
        assert_eq!(invalid.index(), None);
        assert_eq!(Channel::from_index(534), None);
        let mut book = adopted();
        for i in 0..CHANNEL_COUNT {
            let channel = Channel::from_index(i).unwrap();
            assert_eq!(channel.index(), Some(i));
            payment(&mut book, channel);
        }
        let expected = (0..CHANNEL_COUNT).filter(|i| {
            !matches!(
                Channel::from_index(*i),
                Some(Channel::CompanionMelee(Member::SanDoriaHealer))
            )
        });
        assert!(book
            .receipts()
            .map(|(c, _)| c.index().unwrap())
            .eq(expected));
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        assert!(book
            .capture(
                invalid,
                300,
                1,
                Capture {
                    native: 0,
                    march: 15
                },
                0
            )
            .is_err());
        assert_eq!(book.receipt(invalid), None);
    }

    #[test]
    fn tempo_no_reduction_refusal_and_alias_admission_are_atomic() {
        let spell = Channel::PlayerSpell(Spell::Cure);
        let mut book = Book::default();
        assert!(book
            .capture(spell, 300, Spell::Cure as u16, Capture::default(), 0)
            .is_err());
        assert!(!book.used());
        assert!(book.adopt());
        assert!(!book.adopt());
        let empty = book;
        assert!(!book
            .capture(spell, 300, Spell::Cure as u16, Capture::default(), 0)
            .unwrap());
        assert!(!book
            .capture(
                Channel::PlayerMelee,
                30,
                0,
                Capture {
                    native: 0,
                    march: 43
                },
                2
            )
            .unwrap());
        assert!(!book
            .capture(
                Channel::PlayerMelee,
                400,
                0,
                Capture {
                    native: 43,
                    march: 43
                },
                1
            )
            .unwrap());
        assert_eq!(book, empty);
        // Native Haste was absent from frozen spell recasts. Explicit tempo
        // adoption captures it once even without an accompanying March.
        assert!(book
            .capture(
                spell,
                300,
                Spell::Cure as u16,
                Capture {
                    native: 15,
                    march: 0,
                },
                0,
            )
            .unwrap());
        assert_eq!(book.effective_remaining(spell), Some(255));
        assert!(book.retire(spell));
        // The minimum one-tick spell cannot create a fictitious reduction.
        assert!(!book
            .capture(
                spell,
                1,
                Spell::Cure as u16,
                Capture {
                    native: 43,
                    march: 43,
                },
                0,
            )
            .unwrap());
        assert_eq!(book, empty);
        assert_eq!(Book::decode(&empty.encode().unwrap()).unwrap(), empty);
        for (channel, base, paid_subject, capture, hands) in [
            (spell, 300, Spell::Stone as u16, Capture::default(), 0),
            (spell, 0, Spell::Cure as u16, Capture::default(), 0),
            (spell, 300, Spell::Cure as u16, Capture::default(), 1),
            (Channel::PlayerMelee, 300, 0, Capture::default(), 0),
            (
                spell,
                300,
                Spell::Cure as u16,
                Capture {
                    native: 0,
                    march: 44,
                },
                0,
            ),
        ] {
            assert!(book
                .capture(channel, base, paid_subject, capture, hands)
                .is_err());
            assert_eq!(book, empty);
        }
        let support = Channel::CompanionSpell {
            member: Member::ALL[2],
            slot: 36,
        };
        assert!(support.accepts_subject(Spell::Protect as u16));
        assert!(support.accepts_subject(Spell::Protectra as u16));
        assert!(support.accepts_subject(Spell::Shellra as u16));
        assert!(!support.accepts_subject(Spell::Cure as u16));
        payment(&mut book, support);
        let paid = book;
        assert!(book
            .capture(
                support,
                300,
                Spell::Shellra as u16,
                Capture {
                    native: 15,
                    march: 10
                },
                0
            )
            .is_err());
        assert_eq!(book, paid);
        assert!(book.retire(support));
        assert!(!book.retire(support));
    }

    #[test]
    fn tempo_observation_and_exact_maturity_require_no_independent_clock() {
        let channel = Channel::PlayerSpell(Spell::Cure);
        let mut book = adopted();
        assert!(book
            .capture(
                channel,
                300,
                Spell::Cure as u16,
                Capture {
                    native: 0,
                    march: 43
                },
                0
            )
            .unwrap());
        let paid = book;
        assert_eq!(book.effective_remaining(channel), Some(171));
        assert_eq!(book.maturity(channel, false), None);
        assert_eq!(book, paid); // All queries are read-only.
        assert!(book.observe(channel, Spell::Stone as u16, 299).is_err());
        assert!(book.observe(channel, Spell::Cure as u16, 301).is_err());
        assert_eq!(book, paid);
        book.observe(channel, Spell::Cure as u16, 130).unwrap();
        book.observe(channel, Spell::Cure as u16, 130).unwrap();
        assert_eq!(book.effective_remaining(channel), Some(1));
        assert_eq!(book.maturity(channel, false), None);
        let before = book;
        assert!(book.observe(channel, Spell::Cure as u16, 131).is_err());
        assert_eq!(book, before);
        book.observe(channel, Spell::Cure as u16, 129).unwrap();
        assert_eq!(book.effective_remaining(channel), Some(0));
        assert_eq!(book.maturity(channel, true), None);
        let old = book.maturity(channel, false).unwrap();
        assert_eq!(old.channel(), channel);
        assert_eq!(old.receipt().observed_remaining, 129);
        book.observe(channel, Spell::Cure as u16, 128).unwrap();
        let before = book;
        assert!(book.consume_matured(old).is_err());
        assert_eq!(book, before);
        let current = book.maturity(channel, false).unwrap();
        assert!(book.consume_matured(current).unwrap());
        assert!(!book.consume_matured(current).unwrap());
        assert_eq!(book.effective_remaining(channel), None);
    }

    #[test]
    fn tempo_zero_remaining_pending_and_departure_preserve_other_paid_channels() {
        let summon = Channel::Summon(Summon::Carbuncle);
        let mut book = adopted();
        assert!(book
            .capture(
                summon,
                300,
                Summon::Carbuncle as u16,
                Capture {
                    native: 0,
                    march: 43
                },
                0
            )
            .unwrap());
        book.observe(summon, Summon::Carbuncle as u16, 0).unwrap();
        assert!(book.receipt(summon).is_some());
        assert_eq!(book.maturity(summon, true), None);
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        payment(&mut book, Channel::PlayerMelee);
        for member in Member::ALL {
            payment(&mut book, Channel::CompanionMelee(member));
        }
        let before = book;
        book.depart_player();
        assert_eq!(book.receipt(Channel::PlayerMelee), None);
        for (channel, receipt) in before
            .receipts()
            .filter(|(c, _)| *c != Channel::PlayerMelee)
        {
            assert_eq!(book.receipt(channel), Some(receipt));
        }
        let maturity = book.maturity(summon, false).unwrap();
        assert!(book.consume_matured(maturity).unwrap());
        assert_eq!(book.receipts().count(), 5);
    }

    #[test]
    fn tempo_companion_melee_requires_exact_historical_pipeline_and_typed_proof() {
        let member = Member::SanDoriaGuardian;
        let channel = Channel::CompanionMelee(member);
        let proof = CompanionMeleeProof {
            level: 40,
            native_effect: 0,
            cycle_percent: 115,
        };
        let (base, hands) = crate::party_battle::tempo_melee_base(member, proof).unwrap();
        let capture = Capture {
            native: 15,
            march: 20,
        };
        let mut book = adopted();
        let empty = book;
        assert!(book
            .capture(channel, u32::from(base), 0, capture, hands as u8)
            .is_err());
        assert!(book
            .capture_companion_melee(member, u32::from(base) + 1, capture, hands as u8, proof)
            .is_err());
        let wrong_hands = if hands == 1 { 2 } else { 1 };
        assert!(book
            .capture_companion_melee(member, u32::from(base), capture, wrong_hands, proof)
            .is_err());
        for invalid in [
            CompanionMeleeProof { level: 0, ..proof },
            CompanionMeleeProof {
                level: 100,
                ..proof
            },
            CompanionMeleeProof {
                native_effect: 44,
                ..proof
            },
            CompanionMeleeProof {
                cycle_percent: 0,
                ..proof
            },
        ] {
            assert!(book
                .capture_companion_melee(member, u32::from(base), capture, hands as u8, invalid)
                .is_err());
            assert_eq!(book, empty);
        }
        let native_proof = CompanionMeleeProof {
            native_effect: 15,
            ..proof
        };
        let (native_base, native_hands) =
            crate::party_battle::tempo_melee_base(member, native_proof).unwrap();
        assert!(book
            .capture_companion_melee(
                member,
                u32::from(native_base),
                Capture {
                    native: 0,
                    march: 20
                },
                native_hands as u8,
                native_proof,
            )
            .is_err());
        assert_eq!(book, empty);
        assert!(book
            .capture_companion_melee(member, u32::from(base), capture, hands as u8, proof)
            .unwrap());
        let receipt = book.receipt(channel).unwrap();
        assert_eq!(receipt.companion_proof(), proof);
        // Haste/Ward maximum is distinct from the effect term already used by
        // the historical base pipeline; do not conflate the two native values.
        assert_eq!(receipt.native, 15);
        assert_eq!(receipt.companion_native, 0);
        book.observe(channel, 0, u32::from(base) - 30).unwrap();
        assert_eq!(book.receipt(channel).unwrap().companion_proof(), proof);
        let bytes = book.encode().unwrap();
        let at = row_at(channel);
        assert_eq!(&bytes[at + 13..at + 16], &[40, 0, 115]);
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        for (offset, value) in [(13, 0), (13, 100), (14, 44), (15, 0), (15, 255)] {
            let mut changed = bytes;
            changed[at + offset] = value;
            assert!(Book::decode(&changed).is_err());
        }
        // The same bytes have no meaning on player melee or spell channels.
        let mut player = adopted();
        payment(&mut player, Channel::PlayerMelee);
        let player_bytes = player.encode().unwrap();
        for offset in 13..16 {
            let mut changed = player_bytes;
            changed[row_at(Channel::PlayerMelee) + offset] = 1;
            assert!(Book::decode(&changed).is_err());
        }
        assert!(book.retire(channel));
        assert!(book
            .capture_companion_melee(
                member,
                u32::from(base),
                Capture::default(),
                hands as u8,
                proof
            )
            .is_ok_and(|changed| !changed));
        assert_eq!(book, empty);
    }

    #[test]
    fn tempo_codec_pins_header_row_offsets_absence_and_all_reserved_bytes() {
        assert_eq!(Book::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Book::decode(&[0; RECORD_SIZE]).unwrap(), Book::default());
        let mut book = adopted();
        let spell = Channel::PlayerSpell(Spell::Cure);
        assert!(book
            .capture(
                spell,
                300,
                Spell::Cure as u16,
                Capture {
                    native: 15,
                    march: 20
                },
                0
            )
            .unwrap());
        book.observe(spell, Spell::Cure as u16, 123).unwrap();
        let last = Channel::CompanionMelee(Member::ALL[5]);
        payment(&mut book, last);
        let bytes = book.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIBTM1");
        assert_eq!(&bytes[8..12], &1u32.to_le_bytes());
        assert_eq!(bytes[12], 1);
        assert_eq!(&bytes[16..24], &identity().to_le_bytes());
        assert_eq!(USED_SIZE, 8608);
        let at = row_at(spell);
        assert_eq!(&bytes[at..at + 4], &300u32.to_le_bytes());
        assert_eq!(&bytes[at + 4..at + 8], &123u32.to_le_bytes());
        assert_eq!(&bytes[at + 8..at + 10], &(Spell::Cure as u16).to_le_bytes());
        assert_eq!(&bytes[at + 10..at + 16], &[15, 20, 0, 0, 0, 0]);
        assert_eq!(row_at(last) + RECEIPT_SIZE, USED_SIZE);
        assert!(bytes[USED_SIZE..].iter().all(|v| *v == 0));
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        for at in [
            0,
            8,
            12,
            13,
            15,
            16,
            23,
            24,
            63,
            row_at(spell) + 13,
            row_at(last) + 15,
            USED_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut changed = bytes;
            changed[at] ^= 0x80;
            assert!(Book::decode(&changed).is_err(), "offset {at}");
        }
        assert!(Book::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        let mut enlarged = bytes.to_vec();
        enlarged.push(0);
        assert!(Book::decode(&enlarged).is_err());
    }

    #[test]
    fn tempo_codec_rejects_unknown_subjects_fake_empty_rows_and_no_reduction() {
        let mut book = adopted();
        for channel in [
            Channel::PlayerSpell(Spell::Cure),
            Channel::CompanionSpell {
                member: Member::ALL[0],
                slot: 36,
            },
            Channel::Dark(dark_magic::Spell::EVERY[0]),
            Channel::Reprisal,
            Channel::Summon(Summon::Carbuncle),
            Channel::PlayerMelee,
        ] {
            payment(&mut book, channel);
        }
        let original = book.encode().unwrap();
        for (channel, _) in book.receipts() {
            let mut changed = original;
            let at = row_at(channel);
            changed[at + 8..at + 10].copy_from_slice(&u16::MAX.to_le_bytes());
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at..at + 4].fill(0);
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at + 4..at + 8].copy_from_slice(&3601u32.to_le_bytes());
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at + 10] = 44;
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at + 11] = 44;
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at + 10..at + 12].fill(0);
            assert!(Book::decode(&changed).is_err());
            let mut changed = original;
            changed[at + 12] = if channel.is_melee() { 0 } else { 2 };
            assert!(Book::decode(&changed).is_err());
        }
        let mut unadopted = original;
        unadopted[..HEADER_SIZE].fill(0);
        assert!(Book::decode(&unadopted).is_err());
    }
}
