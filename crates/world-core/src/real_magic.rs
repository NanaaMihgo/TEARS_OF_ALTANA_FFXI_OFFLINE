//! Real starter cast state. MP is owned by the caller, never duplicated here.
//! Own integration policy: charge MP/start that spell's recast at acceptance;
//! an interruption gives both back. Host resolves pending impact after incoming damage.
//! Full retail effect/stat formulas and support magic remain unfinished.
use crate::{
    jobs::Career,
    practice::Opponent,
    spellbook::{Cooldowns, Spell},
};
pub const RECORD_SIZE: usize = 32;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Event {
    #[default]
    Idle = 0,
    Casting = 1,
    Pending = 2,
    Healed = 3,
    Hit = 4,
    Fizzled = 5,
    Interrupted = 6,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub spell: Spell,
    pub target: Option<Opponent>,
    pub friend: Option<crate::party::Member>,
    pub elapsed: u16,
    pub free: bool,
}
impl Cast {
    /// New Dispel admissions are hostile. A retained untargeted Dispel is the
    /// exact old friendly orientation, including an optional saved companion;
    /// presenting or completing that paid cast must never invent a new target.
    pub fn friendly(self) -> bool {
        cast_friendly(self.spell, self.target)
    }
}
/// The ticks a cast takes at `percent` of its casting time.
pub fn shortened(casting_ticks: u16, percent: u16) -> u16 {
    (u32::from(casting_ticks) * u32::from(percent.clamp(1, 100)) / 100).max(1) as u16
}
/// The ticks `percent` (at most 90) takes off a cast of `ticks`: how far on
/// the clocks of the other magics start (`hurry`).
pub(crate) fn ahead(ticks: u16, percent: u32) -> u16 {
    (u32::from(ticks) * percent.min(90) / 100) as u16
}
fn cast_friendly(spell: Spell, target: Option<Opponent>) -> bool {
    spell.friendly() || spell == Spell::Dispel && target.is_none()
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub cooldowns: Cooldowns,
    expanded: bool,
    party: bool,
    friend: Option<crate::party::Member>,
    learned: u128,
    pub(crate) additional: crate::additional_magic::Book,
    /// re801: the expansion spells' knowledge and recasts (save162 record).
    pub(crate) expansion: crate::expansion_magic::Book,
    /// re801: the trained Geomancy and Handbell skills (save162 record).
    pub geomancy_skills: crate::expansion_gear::Skills,
    support: bool,
    control: bool,
    pub effects: crate::support_magic::Effects,
    spell: Option<Spell>,
    target: Option<Opponent>,
    elapsed: Option<u16>,
    free: bool,
    event: Event,
    /// What the cast in progress paid, and what interrupted casts are owed
    /// (`crate::mp_refund`).
    paid: crate::mp_refund::Amount,
    owed: crate::mp_refund::Amount,
}
impl State {
    pub fn validate_complete_merits(self, merits: crate::merits::Book) -> Result<(), String> {
        for row in crate::merits::Group2::EVERY {
            if let Some(s) = row.spell().filter(|s| crate::complete_magic::merit(*s)) {
                if self.learned_merit_spell(s) != merits.allocated(row) {
                    return Err(
                        "Saved spell knowledge disagrees with earned merit allocation".into(),
                    );
                }
            }
        }
        Ok(())
    }
    pub fn travel_anchor_registered(self, index: usize) -> bool {
        index < 10 && self.additional.anchors & (1 << index) != 0
    }
    pub fn revival_weakness(self) -> u16 {
        self.additional.weakness
    }
    pub fn complete_effects(self) -> crate::complete_magic::Effects {
        self.additional.effects
    }
    pub fn spell_travel(self) -> Option<Spell> {
        self.additional.travel
    }
    pub fn clear_enemy_magic_effects(&mut self) {
        self.additional.effects.clear_enemies();
    }
    pub fn clear_spell_travel(&mut self) {
        self.additional.travel = None;
    }

    pub fn additional_enabled(self) -> bool {
        self.additional.enabled()
    }
    pub fn adopt_additional(&mut self, career: Career, ready: bool) -> Result<bool, String> {
        self.validate()?;
        career.validate(crate::job_content::rules_for(career)?)?;
        if !ready || !self.control || !crate::campaign::nation_play(career.campaign()) {
            return Err(
                "Additional magic requires its complete source pack and control rules".into(),
            );
        }
        let changed = self.additional.adopt();
        self.validate()?;
        Ok(changed)
    }
    pub fn remaining(self, spell: Spell) -> u16 {
        if spell.expansion() {
            self.expansion.remaining(spell)
        } else if spell.additional() {
            self.additional.remaining(spell)
        } else {
            self.cooldowns.remaining(spell)
        }
    }
    /// An adopted master-tempo receipt has matured. Keep the frozen pending
    /// proof exact and mutate only the matching completed cooldown.
    pub(crate) fn tempo_clear_recast(
        &mut self,
        spell: Spell,
        expected: u16,
    ) -> Result<bool, String> {
        self.validate()?;
        if self.remaining(spell) != expected || self.cast().is_some() {
            return Ok(false);
        }
        let mut next = *self;
        next.set_recast(spell, 0);
        next.validate()?;
        *self = next;
        Ok(true)
    }
    fn set_recast(&mut self, spell: Spell, ticks: u16) {
        if spell.expansion() {
            self.expansion.set_recast(spell, ticks);
        } else if spell.additional() {
            self.additional.set_recast(spell, ticks);
        } else {
            self.cooldowns.remaining[spell.index()] = ticks;
        }
    }
    fn legacy_projection(mut self) -> Self {
        if self.additional.enabled() {
            self.additional = Default::default();
            self.expansion = Default::default();
            self.effects.set_overlay_rows(Default::default());
            self.spell = None;
            self.elapsed = None;
            self.target = None;
            self.friend = None;
            self.free = false;
            self.event = Event::Idle;
        }
        self
    }
    pub fn encode_additional(self) -> Result<[u8; crate::additional_magic::RECORD_SIZE], String> {
        self.validate()?;
        let mut b = self.additional.encode()?;
        if !self.additional.enabled() || self.spell.is_some_and(Spell::expansion) {
            // re801: an expansion spell's cast is saved in its own record.
            return Ok(b);
        }
        b[18] = self.event as u8;
        b[19] = u8::from(self.free);
        b[20..22].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[22..24].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[24..26].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[26] = self.friend.map_or(0, |m| m as u8);
        b[28..32].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        Ok(b)
    }
    pub fn decode_additional(mut prefix: Self, b: &[u8]) -> Result<Self, String> {
        let book = crate::additional_magic::Book::decode(b)?;
        if !book.enabled() {
            return Ok(prefix);
        }
        if !prefix.control
            || prefix.additional.enabled()
            || prefix.spell.is_some()
            || prefix.elapsed.is_some()
            || prefix.target.is_some()
            || prefix.friend.is_some()
            || prefix.free
            || prefix.event != Event::Idle
            || b[19] > 1
            || b[27] != 0
        {
            return Err("Conflicting additional cast owner; preserve save".into());
        }
        let word = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        prefix.additional = book;
        prefix.event = match b[18] {
            0 => Event::Idle,
            1 => Event::Casting,
            2 => Event::Pending,
            3 => Event::Healed,
            4 => Event::Hit,
            5 => Event::Fizzled,
            6 => Event::Interrupted,
            _ => return Err("Unknown additional cast event; preserve save".into()),
        };
        prefix.free = b[19] != 0;
        prefix.spell = match word(20) {
            0 => None,
            n => Some(Spell::decode(n)?),
        };
        prefix.elapsed = match word(22) {
            u16::MAX => None,
            n => Some(n),
        };
        prefix.friend = if b[26] == 0 {
            None
        } else {
            Some(crate::party::Member::decode(b[26])?)
        };
        let id = u32::from_le_bytes(b[28..32].try_into().unwrap());
        prefix.target = match word(24) {
            0 if id == 0 => None,
            n @ 1..=3 => Some(Opponent::decode_target(n - 1, id, true)?),
            _ => return Err("Unknown additional spell target; preserve save".into()),
        };
        prefix.validate()?;
        Ok(prefix)
    }
    pub fn support_enabled(self) -> bool {
        self.support
    }
    pub fn adopt_support(&mut self, career: Career) -> Result<bool, String> {
        self.validate()?;
        if !self.party || !crate::campaign::nation_play(career.campaign()) {
            return Err("Upgrade party magic before support rules".into());
        }
        if self.support {
            return Ok(false);
        }
        self.support = true;
        self.validate()?;
        Ok(true)
    }
    pub fn encode_support(self) -> Result<[u8; crate::support_magic::BOOK_SIZE], String> {
        self.validate()?;
        let mut b = [0; crate::support_magic::BOOK_SIZE];
        if !self.support || self.control {
            return Ok(b);
        }
        let aquaveil_revision = self.learned & (1 << Spell::Aquaveil.index()) != 0
            || self.cooldowns.remaining(Spell::Aquaveil) != 0
            || self.spell == Some(Spell::Aquaveil);
        let blink_revision = self.learned & (1 << Spell::Blink.index()) != 0
            || self.cooldowns.remaining(Spell::Blink) != 0
            || self.spell == Some(Spell::Blink);
        let stun_revision = self.learned & (1 << Spell::Stun.index()) != 0
            || self.cooldowns.remaining(Spell::Stun) != 0
            || self.spell == Some(Spell::Stun);
        let enspell_ii_revision = Spell::ENSPELL_NEW[6..].iter().any(|spell| {
            self.learned & (1 << spell.index()) != 0
                || self.cooldowns.remaining(*spell) != 0
                || self.spell == Some(*spell)
        });
        b[..4].copy_from_slice(if enspell_ii_revision {
            b"SPM4"
        } else if stun_revision {
            b"COB5"
        } else if aquaveil_revision {
            b"SPM3"
        } else if blink_revision {
            b"SPM2"
        } else {
            b"SPM1"
        });
        b[4..8].copy_from_slice(
            &(if enspell_ii_revision {
                4u32
            } else if stun_revision {
                5u32
            } else if aquaveil_revision {
                3u32
            } else if blink_revision {
                2u32
            } else {
                1u32
            })
            .to_le_bytes(),
        );
        b[8..16].copy_from_slice(
            &(if enspell_ii_revision {
                crate::support_magic::enspell_book_identity()
            } else if aquaveil_revision {
                crate::support_magic::aquaveil_identity()
            } else if blink_revision {
                crate::support_magic::blink_identity()
            } else {
                crate::support_magic::identity()
            })
            .to_le_bytes(),
        );
        b[18] = self.event as u8;
        b[19] = u8::from(self.free);
        b[20..22].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[22..24].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[24..26].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[26] = self.friend.map_or(0, |m| m as u8);
        b[28..32].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        let mut sorted = Spell::COMPLETE;
        sorted.sort_unstable_by_key(|s| *s as u16);
        let mut count = 0;
        for s in sorted {
            let learned = self.learned & (1 << s.index()) != 0;
            let timer = self.cooldowns.remaining(s);
            if !learned && timer == 0 {
                continue;
            }
            let at = 64 + count * 8;
            b[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&u16::from(learned).to_le_bytes());
            b[at + 4..at + 6].copy_from_slice(&timer.to_le_bytes());
            count += 1;
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        Ok(b)
    }
    pub fn decode_support(prefix: Self, b: &[u8]) -> Result<Self, String> {
        if b.len() != crate::support_magic::BOOK_SIZE {
            return Err("Invalid support spell extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(prefix);
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        let aquaveil_revision = &b[..4] == b"SPM3" && b[4..8] == 3u32.to_le_bytes();
        let blink_revision = &b[..4] == b"SPM2" && b[4..8] == 2u32.to_le_bytes();
        let current_revision = &b[..4] == b"SPM1" && b[4..8] == 1u32.to_le_bytes();
        let enspell_ii_revision = &b[..4] == b"SPM4" && b[4..8] == 4u32.to_le_bytes();
        if prefix != Self::default()
            || (!current_revision && !blink_revision && !aquaveil_revision && !enspell_ii_revision)
            || (if enspell_ii_revision {
                b[8..16] != crate::support_magic::enspell_book_identity().to_le_bytes()
            } else if aquaveil_revision {
                b[8..16] != crate::support_magic::aquaveil_identity().to_le_bytes()
            } else if blink_revision {
                b[8..16] != crate::support_magic::blink_identity().to_le_bytes()
            } else {
                b[8..16] != crate::support_magic::identity().to_le_bytes()
                    && b[8..16] != crate::support_magic::previous_identity().to_le_bytes()
                    && b[8..16] != crate::support_magic::older_identity().to_le_bytes()
                    && b[8..16] != crate::support_magic::legacy_identity().to_le_bytes()
            })
            || count
                > if blink_revision
                    || aquaveil_revision
                    || enspell_ii_revision
                    || b[8..16] == crate::support_magic::identity().to_le_bytes()
                {
                    Spell::COMPLETE.len()
                } else {
                    47
                }
            || b[19] > 1
            || b[27] != 0
            || b[32..64].iter().any(|v| *v != 0)
            || b[64 + count * 8..].iter().any(|v| *v != 0)
        {
            return Err("Unknown support spell revision or conflicting prefix".into());
        }
        let word = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let tag = word(24);
        let id = u32::from_le_bytes(b[28..32].try_into().unwrap());
        let mut state = Self {
            expanded: true,
            party: true,
            support: true,
            event: match b[18] {
                0 => Event::Idle,
                1 => Event::Casting,
                2 => Event::Pending,
                3 => Event::Healed,
                4 => Event::Hit,
                5 => Event::Fizzled,
                6 => Event::Interrupted,
                _ => return Err("Invalid support cast event".into()),
            },
            spell: match word(20) {
                0 => None,
                n => Some(Spell::decode(n)?),
            },
            elapsed: match word(22) {
                u16::MAX => None,
                n => Some(n),
            },
            free: b[19] != 0,
            friend: if b[26] == 0 {
                None
            } else {
                Some(crate::party::Member::decode(b[26])?)
            },
            target: match tag {
                0 if id == 0 => None,
                1..=3 => Some(Opponent::decode_target(tag - 1, id, true)?),
                _ => return Err("Invalid support cast opponent".into()),
            },
            ..Default::default()
        };
        let mut prior = 0;
        for i in 0..count {
            let at = 64 + i * 8;
            let id = word(at);
            let s = Spell::decode(id)?;
            let learned = word(at + 2);
            let timer = word(at + 4);
            if !Spell::COMPLETE.contains(&s)
                || (!blink_revision
                    && !enspell_ii_revision
                    && b[8..16] != crate::support_magic::identity().to_le_bytes()
                    && s == Spell::Haste)
                || (!blink_revision
                    && !aquaveil_revision
                    && !enspell_ii_revision
                    && s == Spell::Blink)
                || (!aquaveil_revision && !enspell_ii_revision && s == Spell::Aquaveil)
                || (!enspell_ii_revision && Spell::ENSPELL_NEW[6..].contains(&s))
                || id <= prior
                || learned > 1
                || (learned == 0 && timer == 0)
                || b[at + 6..at + 8] != [0; 2]
                || learned != 0 && s.legacy()
            {
                return Err("Malformed support spell entries".into());
            }
            prior = id;
            if learned != 0 {
                state.learned |= 1u128 << s.index();
            }
            state.cooldowns.remaining[s.index()] = timer;
        }
        state.validate()?;
        Ok(state)
    }

    pub fn control_enabled(self) -> bool {
        self.control
    }
    pub fn adopt_control(&mut self, c: Career, abilities: bool) -> Result<bool, String> {
        self.validate()?;
        if !self.support || !abilities || !crate::campaign::nation_play(c.campaign()) {
            return Err("Control magic requires the job ability checkpoint".into());
        }
        if self.control {
            return Ok(false);
        }
        self.control = true;
        self.validate()?;
        Ok(true)
    }
    pub fn encode_control(self) -> Result<[u8; crate::control_magic::BOOK_SIZE], String> {
        if self.additional.enabled() {
            self.validate()?;
            return self.legacy_projection().encode_control();
        }
        self.validate()?;
        let mut b = [0; crate::control_magic::BOOK_SIZE];
        if !self.control {
            return Ok(b);
        }
        let aquaveil_revision = self.learned & (1 << Spell::Aquaveil.index()) != 0
            || self.cooldowns.remaining(Spell::Aquaveil) != 0
            || self.spell == Some(Spell::Aquaveil);
        let blink_revision = self.learned & (1 << Spell::Blink.index()) != 0
            || self.cooldowns.remaining(Spell::Blink) != 0
            || self.spell == Some(Spell::Blink);
        let stun_revision = self.learned & (1 << Spell::Stun.index()) != 0
            || self.cooldowns.remaining(Spell::Stun) != 0
            || self.spell == Some(Spell::Stun);
        let flash_revision = self.learned & (1 << Spell::Flash.index()) != 0
            || self.cooldowns.remaining(Spell::Flash) != 0
            || self.spell == Some(Spell::Flash);
        let slowii_revision = self.learned_merit_spell(Spell::SlowII)
            || self.cooldowns.remaining(Spell::SlowII) != 0
            || self.spell == Some(Spell::SlowII);
        let paralyzeii_revision = self.learned_merit_spell(Spell::ParalyzeII)
            || self.cooldowns.remaining(Spell::ParalyzeII) != 0
            || self.spell == Some(Spell::ParalyzeII);
        let enspell_ii_revision = Spell::ENSPELL_NEW[6..].iter().any(|spell| {
            self.learned & (1 << spell.index()) != 0
                || self.cooldowns.remaining(*spell) != 0
                || self.spell == Some(*spell)
        });
        b[..4].copy_from_slice(if paralyzeii_revision {
            b"COB9"
        } else if slowii_revision {
            b"COB8"
        } else if enspell_ii_revision {
            b"COB7"
        } else if flash_revision {
            b"COB6"
        } else if stun_revision {
            b"COB5"
        } else if aquaveil_revision {
            b"COB4"
        } else if blink_revision {
            b"COB3"
        } else {
            b"COB2"
        });
        b[4..8].copy_from_slice(
            &(if paralyzeii_revision {
                9u32
            } else if slowii_revision {
                8u32
            } else if enspell_ii_revision {
                7u32
            } else if flash_revision {
                6u32
            } else if stun_revision {
                5u32
            } else if aquaveil_revision {
                4u32
            } else if blink_revision {
                3u32
            } else {
                2u32
            })
            .to_le_bytes(),
        );
        b[8..16].copy_from_slice(
            &(if paralyzeii_revision {
                crate::control_magic::paralyzeii_identity()
            } else if slowii_revision {
                crate::control_magic::slowii_identity()
            } else if enspell_ii_revision {
                crate::control_magic::enspell_ii_identity()
            } else if flash_revision {
                crate::control_magic::flash_identity()
            } else if stun_revision {
                crate::control_magic::stun_identity()
            } else if aquaveil_revision {
                crate::control_magic::aquaveil_identity()
            } else if blink_revision {
                crate::control_magic::blink_identity()
            } else {
                crate::control_magic::identity()
            })
            .to_le_bytes(),
        );
        b[18] = self.event as u8;
        b[19] = u8::from(self.free);
        b[20..22].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[22..24].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[24..26].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[26] = self.friend.map_or(0, |m| m as u8);
        b[28..32].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        let mut sorted = Spell::CONTROL_COMPLETE;
        sorted.sort_unstable_by_key(|s| *s as u16);
        let mut count = 0;
        for s in sorted {
            // Cura uses reserved COB1 header metadata so the frozen 64-entry
            // control payload never grows.
            if matches!(
                s,
                Spell::Cura | Spell::RaiseII | Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII
            ) {
                continue;
            }
            let learned = self.learned & (1 << s.index()) != 0;
            let timer = self.cooldowns.remaining(s);
            if !learned && timer == 0 {
                continue;
            }
            let at = 64 + count * 6;
            b[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
            b[at + 2] = u8::from(learned);
            b[at + 3..at + 5].copy_from_slice(&timer.to_le_bytes());
            count += 1;
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        b[32] = u8::from(self.learned & (1 << Spell::Cura.index()) != 0);
        b[33] = u8::from(self.learned & (1 << Spell::RaiseII.index()) != 0);
        b[34..36].copy_from_slice(&self.cooldowns.remaining[Spell::Cura.index()].to_le_bytes());
        b[36..38].copy_from_slice(&self.cooldowns.remaining[Spell::RaiseII.index()].to_le_bytes());
        b[38] = u8::from(self.learned_merit_spell(Spell::DiaIII));
        b[40..42].copy_from_slice(&self.cooldowns.remaining[Spell::DiaIII.index()].to_le_bytes());
        b[39] = u8::from(self.learned_merit_spell(Spell::SlowII));
        b[42..44].copy_from_slice(&self.cooldowns.remaining[Spell::SlowII.index()].to_le_bytes());
        b[44] = u8::from(self.learned_merit_spell(Spell::ParalyzeII));
        b[46..48]
            .copy_from_slice(&self.cooldowns.remaining[Spell::ParalyzeII.index()].to_le_bytes());
        Ok(b)
    }
    pub fn decode_control(prefix: Self, b: &[u8]) -> Result<Self, String> {
        if b.len() != crate::control_magic::BOOK_SIZE {
            return Err("Invalid support spell extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(prefix);
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        let legacy = &b[..4] == b"COB1" && b[4..8] == 1u32.to_le_bytes();
        let compact = &b[..4] == b"COB2" && b[4..8] == 2u32.to_le_bytes();
        let blink_revision = &b[..4] == b"COB3" && b[4..8] == 3u32.to_le_bytes();
        let aquaveil_revision = &b[..4] == b"COB4" && b[4..8] == 4u32.to_le_bytes();
        let stun_revision = &b[..4] == b"COB5" && b[4..8] == 5u32.to_le_bytes();
        let flash_revision = &b[..4] == b"COB6" && b[4..8] == 6u32.to_le_bytes();
        let enspell_ii_revision = &b[..4] == b"COB7" && b[4..8] == 7u32.to_le_bytes();
        let slowii_revision = &b[..4] == b"COB8" && b[4..8] == 8u32.to_le_bytes();
        let paralyzeii_revision = &b[..4] == b"COB9" && b[4..8] == 9u32.to_le_bytes();
        let slowii_fields_revision = slowii_revision || paralyzeii_revision;
        let row_size = if legacy { 8 } else { 6 };
        let current_identity = crate::control_magic::identity().to_le_bytes();
        let blink_identity = crate::control_magic::blink_identity().to_le_bytes();
        let aquaveil_identity = crate::control_magic::aquaveil_identity().to_le_bytes();
        let stun_identity = crate::control_magic::stun_identity().to_le_bytes();
        let flash_identity = crate::control_magic::flash_identity().to_le_bytes();
        let identity_ok = if paralyzeii_revision {
            b[8..16] == crate::control_magic::paralyzeii_identity().to_le_bytes()
        } else if slowii_revision {
            b[8..16] == crate::control_magic::slowii_identity().to_le_bytes()
        } else if enspell_ii_revision {
            b[8..16] == crate::control_magic::enspell_ii_identity().to_le_bytes()
        } else if flash_revision {
            b[8..16] == flash_identity
        } else if stun_revision {
            b[8..16] == stun_identity
        } else if aquaveil_revision {
            b[8..16] == crate::control_magic::aquaveil_identity().to_le_bytes()
        } else if blink_revision {
            b[8..16] == crate::control_magic::blink_identity().to_le_bytes()
        } else if legacy {
            [
                crate::control_magic::identity(),
                crate::control_magic::previous_identity(),
                crate::control_magic::previous_cura_identity(),
                crate::control_magic::older_cura_identity(),
                crate::control_magic::legacy_identity(),
                crate::control_magic::prior_diaiii_identity(),
                crate::control_magic::previous_poisonga_identity(),
            ]
            .iter()
            .any(|identity| b[8..16] == identity.to_le_bytes())
        } else {
            [
                crate::control_magic::identity(),
                crate::control_magic::previous_field_identity(),
                crate::control_magic::previous_poisonga_identity(),
                crate::control_magic::previous_identity(),
                crate::control_magic::previous_cura_identity(),
                crate::control_magic::older_cura_identity(),
                crate::control_magic::legacy_identity(),
                crate::control_magic::prior_diaiii_identity(),
            ]
            .iter()
            .any(|identity| b[8..16] == identity.to_le_bytes())
        };
        if prefix != Self::default()
            || (!legacy
                && !compact
                && !blink_revision
                && !aquaveil_revision
                && !stun_revision
                && !flash_revision
                && !enspell_ii_revision
                && !slowii_fields_revision)
            || !identity_ok
            || count
                > if legacy {
                    64
                } else {
                    Spell::CONTROL_COMPLETE.len() - 3
                }
            || b[19] > 1
            || b[27] != 0
            || b[32] > 1
            || b[33] > 1
            || b[38] > 1
            || b[39] > 1
            || b[44] > 1
            || (!slowii_fields_revision && (b[39] != 0 || b[42..44].iter().any(|v| *v != 0)))
            || (!paralyzeii_revision && (b[44] != 0 || b[46..48].iter().any(|v| *v != 0)))
            || b[45] != 0
            || b[48..64].iter().any(|v| *v != 0)
            || (b[8..16] != current_identity
                && b[8..16] != crate::control_magic::identity().to_le_bytes()
                && b[8..16] != blink_identity
                && b[8..16] != aquaveil_identity
                && b[8..16] != stun_identity
                && b[8..16] != flash_identity
                && b[8..16] != crate::control_magic::enspell_ii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::slowii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::paralyzeii_identity().to_le_bytes()
                && b[32..36].iter().any(|v| *v != 0)
                && b[8..16] != crate::control_magic::previous_cura_identity().to_le_bytes())
            || (b[8..16] == crate::control_magic::previous_cura_identity().to_le_bytes()
                && (b[33] != 0 || b[36..38].iter().any(|v| *v != 0)))
            || (b[8..16] != current_identity
                && b[8..16] != crate::control_magic::identity().to_le_bytes()
                && b[8..16] != blink_identity
                && b[8..16] != aquaveil_identity
                && b[8..16] != stun_identity
                && b[8..16] != flash_identity
                && b[8..16] != crate::control_magic::enspell_ii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::slowii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::paralyzeii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::previous_cura_identity().to_le_bytes()
                && b[32..64].iter().any(|v| *v != 0))
            || (b[8..16] != current_identity
                && b[8..16] != crate::control_magic::identity().to_le_bytes()
                && b[8..16] != blink_identity
                && b[8..16] != aquaveil_identity
                && b[8..16] != stun_identity
                && b[8..16] != flash_identity
                && b[8..16] != crate::control_magic::enspell_ii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::slowii_identity().to_le_bytes()
                && b[8..16] != crate::control_magic::paralyzeii_identity().to_le_bytes()
                && b[38..42].iter().any(|v| *v != 0))
            || b[64 + count * row_size..].iter().any(|v| *v != 0)
        {
            return Err("Unknown support spell revision or conflicting prefix".into());
        }
        let word = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let tag = word(24);
        let id = u32::from_le_bytes(b[28..32].try_into().unwrap());
        let mut state = Self {
            expanded: true,
            party: true,
            support: true,
            control: true,
            event: match b[18] {
                0 => Event::Idle,
                1 => Event::Casting,
                2 => Event::Pending,
                3 => Event::Healed,
                4 => Event::Hit,
                5 => Event::Fizzled,
                6 => Event::Interrupted,
                _ => return Err("Invalid support cast event".into()),
            },
            spell: match word(20) {
                0 => None,
                n => Some(Spell::decode(n)?),
            },
            elapsed: match word(22) {
                u16::MAX => None,
                n => Some(n),
            },
            free: b[19] != 0,
            friend: if b[26] == 0 {
                None
            } else {
                Some(crate::party::Member::decode(b[26])?)
            },
            target: match tag {
                0 if id == 0 => None,
                1..=3 => Some(Opponent::decode_target(tag - 1, id, true)?),
                _ => return Err("Invalid support cast opponent".into()),
            },
            ..Default::default()
        };
        let mut prior = 0;
        for i in 0..count {
            let at = 64 + i * row_size;
            let id = word(at);
            let s = Spell::decode(id)?;
            let learned = if legacy {
                word(at + 2)
            } else {
                u16::from(b[at + 2])
            };
            let timer_at = at + if legacy { 4 } else { 3 };
            let timer = word(timer_at);
            if !Spell::CONTROL_COMPLETE.contains(&s)
                || (!slowii_fields_revision && s == Spell::SlowII)
                || (!(enspell_ii_revision || slowii_fields_revision)
                    && Spell::ENSPELL_NEW[6..].contains(&s))
                || matches!(s, Spell::Cura | Spell::RaiseII)
                || id <= prior
                || learned > 1
                || (learned == 0 && timer == 0)
                || (legacy && b[at + 6..at + 8] != [0; 2])
                || (!legacy && b[at + 5] != 0)
                || (legacy && s == Spell::Haste)
                || (legacy && s == Spell::Blink)
                || (!blink_revision
                    && !aquaveil_revision
                    && !stun_revision
                    && !flash_revision
                    && !enspell_ii_revision
                    && s == Spell::Blink)
                || (!aquaveil_revision
                    && !stun_revision
                    && !flash_revision
                    && !enspell_ii_revision
                    && s == Spell::Aquaveil)
                || (!stun_revision && !flash_revision && !enspell_ii_revision && s == Spell::Stun)
                || (!flash_revision && !enspell_ii_revision && s == Spell::Flash)
                || (!slowii_fields_revision && s == Spell::SlowII)
                || (!paralyzeii_revision && s == Spell::ParalyzeII)
                || learned != 0 && s.legacy()
            {
                return Err("Malformed support spell entries".into());
            }
            prior = id;
            if learned != 0 {
                state.learned |= 1u128 << s.index();
            }
            state.cooldowns.remaining[s.index()] = timer;
        }
        if b[8..16] == crate::control_magic::identity().to_le_bytes()
            || b[8..16] == crate::control_magic::blink_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::aquaveil_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::stun_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::flash_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::enspell_ii_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::slowii_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::paralyzeii_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::previous_cura_identity().to_le_bytes()
        {
            if b[32] != 0 {
                state.learned |= 1u128 << Spell::Cura.index();
            }
            state.cooldowns.remaining[Spell::Cura.index()] = u16::from_le_bytes([b[34], b[35]]);
        }
        if b[8..16] == crate::control_magic::identity().to_le_bytes()
            || b[8..16] == crate::control_magic::blink_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::aquaveil_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::stun_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::flash_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::enspell_ii_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::slowii_identity().to_le_bytes()
            || b[8..16] == crate::control_magic::paralyzeii_identity().to_le_bytes()
        {
            if b[33] != 0 {
                state.learned |= 1u128 << Spell::RaiseII.index();
            }
            state.cooldowns.remaining[Spell::RaiseII.index()] = u16::from_le_bytes([b[36], b[37]]);
            if b[38] != 0 {
                state.learned |= 1u128 << Spell::DiaIII.index();
            }
            state.cooldowns.remaining[Spell::DiaIII.index()] = word(40);
            if b[39] != 0 {
                state.learned |= 1u128 << Spell::SlowII.index();
            }
            state.cooldowns.remaining[Spell::SlowII.index()] = word(42);
            if paralyzeii_revision && b[44] != 0 {
                state.learned |= 1u128 << Spell::ParalyzeII.index();
            }
            if paralyzeii_revision {
                state.cooldowns.remaining[Spell::ParalyzeII.index()] = word(46);
            }
        }
        state.validate()?;
        Ok(state)
    }

    pub fn party_enabled(self) -> bool {
        self.party
    }
    pub fn friend(self) -> Option<crate::party::Member> {
        self.friend
    }
    pub fn potency(self, s: Spell) -> u16 {
        if s.expansion() {
            return crate::expansion_magic::entry(s).potency;
        }
        if crate::complete_magic::contains(s) {
            return crate::complete_magic::entry(s).potency;
        }
        if s.elemental_area() {
            crate::elemental_area_magic::entry(s).potency
        } else if s.additional() {
            if s == Spell::Holy {
                crate::additional_magic::holy_entry().potency
            } else if matches!(s, Spell::Banish | Spell::BanishII | Spell::BanishIII) {
                crate::additional_magic::banish_entry(s).potency
            } else {
                0
            }
        } else if self.control && s.control() {
            crate::control_magic::entry(s).potency
        } else if self.support && s.support() {
            crate::support_magic::entry(s).potency
        } else if self.party {
            crate::party_magic::potency(s)
        } else if self.expanded {
            crate::campaign_magic::entry(s).potency
        } else if s.healing() {
            crate::spellbook::CURE_STARTER_HP
        } else {
            crate::spellbook::STONE_STARTER_DAMAGE
        }
    }
    pub fn adopt_party(&mut self, career: Career) -> Result<bool, String> {
        self.validate()?;
        career.validate(crate::job_content::rules_for(career)?)?;
        if !self.expanded || !crate::campaign::nation_play(career.campaign()) {
            return Err("Upgrade campaign magic before party magic".into());
        }
        if self.party {
            return Ok(false);
        }
        self.party = true;
        self.validate()?;
        Ok(true)
    }
    pub fn encode_campaign_extension(
        self,
    ) -> Result<[u8; crate::campaign_magic::EXTENSION_SIZE], String> {
        if self.party {
            Ok([0; crate::campaign_magic::EXTENSION_SIZE])
        } else {
            self.encode_extension()
        }
    }
    pub fn encode_party(self) -> Result<[u8; crate::party_magic::RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; crate::party_magic::RECORD_SIZE];
        if !self.party || self.support {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"PGM1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::party_magic::identity().to_le_bytes());
        b[16..20].copy_from_slice(&(self.learned as u32).to_le_bytes());
        for (i, t) in self.cooldowns.remaining[..31].iter().enumerate() {
            b[20 + i * 2..22 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        for (i, s) in [Spell::CuragaII, Spell::CuragaIII, Spell::CuragaIV]
            .iter()
            .enumerate()
        {
            let at = 95 + i * 2;
            b[at..at + 2].copy_from_slice(&self.cooldowns.remaining[s.index()].to_le_bytes());
        }
        b[109..111].copy_from_slice(&self.cooldowns.remaining[Spell::Cura.index()].to_le_bytes());
        // PGM1's final reserved byte stores Raise II recast in 0.25-second
        // units; the 60-second cap fits without changing the fixed save extent.
        b[111] = self.cooldowns.remaining[Spell::RaiseII.index()].div_ceil(15) as u8;
        b[101..109].copy_from_slice(&((self.learned >> 32) as u64).to_le_bytes());
        b[82..84].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[84..86].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[86] = self.event as u8;
        b[87] = u8::from(self.free);
        b[88..90].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[90..94].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        b[94] = self.friend.map_or(0, |m| m as u8);
        Ok(b)
    }
    pub fn decode_party(prefix: Self, b: &[u8]) -> Result<Self, String> {
        if b.len() != crate::party_magic::RECORD_SIZE {
            return Err("Invalid party magic extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(prefix);
        }
        if prefix != Self::default()
            || &b[..4] != b"PGM1"
            || b[4..8] != 1u32.to_le_bytes()
            || (b[8..16] != crate::party_magic::identity().to_le_bytes()
                && b[8..16] != crate::party_magic::previous_identity().to_le_bytes()
                && b[8..16] != crate::party_magic::older_identity().to_le_bytes()
                && b[8..16] != crate::party_magic::legacy_identity().to_le_bytes())
            || b[87] > 1
            || ([
                crate::party_magic::older_identity(),
                crate::party_magic::legacy_identity(),
            ]
            .iter()
            .any(|identity| b[8..16] == identity.to_le_bytes() && b[109..].iter().any(|v| *v != 0)))
            || (b[8..16] == crate::party_magic::previous_identity().to_le_bytes() && b[111] != 0)
        {
            return Err("Unknown party magic revision or conflicting prefix".into());
        }
        let word = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let tag = word(88);
        let id = u32::from_le_bytes(b[90..94].try_into().unwrap());
        let target = match tag {
            0 if id == 0 => None,
            1..=3 => Some(Opponent::decode_target(tag - 1, id, true)?),
            _ => return Err("Invalid party spell opponent".into()),
        };
        let mut cooldowns = Cooldowns {
            remaining: std::array::from_fn(|i| if i < 31 { word(20 + i * 2) } else { 0 }),
        };
        let has_extended_party_layout =
            b[8..16] != crate::party_magic::legacy_identity().to_le_bytes();
        if has_extended_party_layout {
            for (i, s) in [Spell::CuragaII, Spell::CuragaIII, Spell::CuragaIV]
                .iter()
                .enumerate()
            {
                cooldowns.remaining[s.index()] = word(95 + i * 2);
            }
        }
        if b[8..16] == crate::party_magic::identity().to_le_bytes() {
            cooldowns.remaining[Spell::Cura.index()] = word(109);
            cooldowns.remaining[Spell::RaiseII.index()] = u16::from(b[111]) * 15;
        } else if b[8..16] == crate::party_magic::previous_identity().to_le_bytes() {
            cooldowns.remaining[Spell::Cura.index()] = word(109);
        }
        let learned = u128::from(u32::from_le_bytes(b[16..20].try_into().unwrap()))
            | if has_extended_party_layout {
                u128::from(u64::from_le_bytes(b[101..109].try_into().unwrap())) << 32
            } else {
                0
            };
        let state = Self {
            paid: Default::default(),
            owed: Default::default(),
            party: true,
            expanded: true,
            friend: if b[94] == 0 {
                None
            } else {
                Some(crate::party::Member::decode(b[94])?)
            },
            learned,
            support: false,
            control: false,
            additional: Default::default(),
            expansion: Default::default(),
            geomancy_skills: Default::default(),
            effects: Default::default(),
            cooldowns,
            spell: match word(82) {
                0 => None,
                id => Some(Spell::decode(id)?),
            },
            elapsed: match word(84) {
                u16::MAX => None,
                n => Some(n),
            },
            free: b[87] != 0,
            event: match b[86] {
                0 => Event::Idle,
                1 => Event::Casting,
                2 => Event::Pending,
                3 => Event::Healed,
                4 => Event::Hit,
                5 => Event::Fizzled,
                6 => Event::Interrupted,
                _ => return Err("Invalid party spell event".into()),
            },
            target,
        };
        state.validate()?;
        Ok(state)
    }
    pub fn begin_friendly(
        &mut self,
        spell: Spell,
        friend: Option<crate::party::Member>,
        career: Career,
        mana: &mut u16,
    ) -> Result<bool, String> {
        self.begin_friendly_costed(spell, friend, career, mana, 100)
    }
    /// Friendly cast whose paid MP is scaled by `cost_percent` (100 = full).
    pub fn begin_friendly_costed(
        &mut self,
        spell: Spell,
        friend: Option<crate::party::Member>,
        career: Career,
        mana: &mut u16,
        cost_percent: u16,
    ) -> Result<bool, String> {
        if !self.party || !spell.friendly() {
            return Ok(false);
        }
        self.begin_target(spell, None, friend, career, mana, cost_percent)
    }

    pub fn expanded(self) -> bool {
        self.expanded
    }
    pub fn spells(self) -> &'static [Spell] {
        if self.additional.enabled() {
            &Spell::SHARED
        } else if self.control {
            &Spell::CONTROL_COMPLETE
        } else if self.support {
            &Spell::COMPLETE
        } else if self.party {
            &Spell::PARTY_SUPPORTED
        } else if self.expanded {
            &Spell::SUPPORTED
        } else {
            &Spell::ALL
        }
    }
    pub fn definition(self, spell: Spell) -> &'static crate::spellbook::Definition {
        if spell.expansion() {
            crate::expansion_magic::definition(spell)
        } else if spell.additional() {
            crate::additional_magic::definition(spell)
        } else if self.control {
            crate::control_magic::definition(spell)
        } else if self.support {
            crate::support_magic::definition(spell)
        } else if self.party {
            crate::party_magic::definition(spell)
        } else if self.expanded {
            crate::campaign_magic::definition(spell)
        } else {
            spell.definition()
        }
    }
    pub fn knows(self, career: Career, spell: Spell) -> bool {
        if !self.spells().contains(&spell) {
            return false;
        }
        if spell.expansion() {
            self.additional.enabled() && self.expansion.knows(spell)
        } else if spell.additional() {
            self.additional.enabled() && self.additional.knows(spell)
        } else if self.expanded {
            crate::campaign_magic::knows(self.learned, career, spell)
        } else {
            spell.legacy() && career.knows(crate::jobs::SpellId::new(spell as u16).unwrap())
        }
    }
    pub fn learned_merit_spell(self, spell: Spell) -> bool {
        if crate::complete_magic::merit(spell) {
            return self.additional.knows(spell);
        }
        matches!(spell, Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII)
            && self.learned & (1u128 << spell.index()) != 0
    }
    /// Merit access is persisted in the ordinary learned-spell bitset, but this
    /// grant has no scroll path and is only possible for the earned RDM75 row.
    pub(crate) fn grant_merit_spell(
        &mut self,
        career: Career,
        spell: Spell,
    ) -> Result<bool, String> {
        if crate::complete_magic::merit(spell) {
            if !self.additional.enabled()
                || !crate::additional_magic::eligible(career, spell, false)
            {
                return Err("Merit spell requires its earned main-job allocation".into());
            }
            return Ok(self.additional.learn(spell));
        }
        if !matches!(spell, Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII)
            || !self.control
            || !crate::control_magic::eligible(career, spell, false)
        {
            return Err("Merit spell requires its earned main-job allocation".into());
        }
        let bit = 1u128 << spell.index();
        if self.learned & bit != 0 {
            return Ok(false);
        }
        self.learned |= bit;
        self.validate()?;
        Ok(true)
    }
    pub(crate) fn revoke_merit_spell(&mut self, spell: Spell) -> Result<bool, String> {
        if crate::complete_magic::merit(spell) {
            if self.cast().is_some_and(|c| c.spell == spell) {
                return Err("Cannot revoke a casting spell".into());
            }
            return Ok(self.additional.forget(spell));
        }
        if !matches!(spell, Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII)
            || self.cast().is_some_and(|cast| cast.spell == spell)
        {
            return Err("Cannot revoke an active or unknown merit spell".into());
        }
        let bit = 1u128 << spell.index();
        if self.learned & bit == 0 {
            return Ok(false);
        }
        self.learned &= !bit;
        self.cooldowns.remaining[spell.index()] = 0;
        self.validate()?;
        Ok(true)
    }
    pub fn can_cast(self, career: Career, spell: Spell) -> bool {
        if crate::complete_magic::merit(spell) {
            return self.knows(career, spell)
                && crate::additional_magic::eligible(career, spell, false);
        }
        self.knows(career, spell)
            && if spell.expansion() {
                crate::expansion_magic::eligible(career, spell, true)
            } else if spell.additional() {
                crate::additional_magic::eligible(career, spell, true)
            } else if self.control {
                crate::control_magic::eligible(career, spell, true)
            } else if self.support {
                crate::support_magic::eligible(career, spell, true)
            } else if self.party {
                crate::party_magic::eligible(career, spell, true)
            } else if self.expanded {
                crate::campaign_magic::eligible(career, spell, true)
            } else {
                career
                    .can_cast(
                        crate::jobs::SpellId::new(spell as u16).unwrap(),
                        crate::job_content::rules_for(career).expect("validated career"),
                    )
                    .unwrap_or(false)
            }
    }
    pub fn can_learn(self, career: Career, spell: Spell) -> bool {
        if crate::complete_magic::merit(spell) {
            return false;
        }
        if matches!(spell, Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII) {
            return false;
        }
        if !self.spells().contains(&spell) {
            return false;
        }
        !self.knows(career, spell)
            && if spell.expansion() {
                crate::expansion_magic::eligible(career, spell, false)
            } else if spell.additional() {
                crate::additional_magic::eligible(career, spell, false)
            } else if self.control {
                crate::control_magic::eligible(career, spell, false)
            } else if self.support {
                crate::support_magic::eligible(career, spell, false)
            } else if self.party {
                crate::party_magic::eligible(career, spell, false)
            } else if self.expanded {
                crate::campaign_magic::eligible(career, spell, false)
            } else {
                spell.legacy()
                    && career
                        .can_learn(
                            crate::jobs::SpellId::new(spell as u16).unwrap(),
                            crate::job_content::rules_for(career).expect("validated career"),
                        )
                        .unwrap_or(false)
            }
    }
    pub fn adopt(&mut self, career: Career) -> Result<bool, String> {
        self.validate()?;
        career.validate(crate::job_content::rules_for(career)?)?;
        if !crate::campaign::nation_play(career.campaign()) || !career.real_casts_enabled() {
            return Err("Magic expansion requires San d'Oria real-cast rules".into());
        }
        if self.expanded {
            return Ok(false);
        }
        if self.cast().is_some() {
            return Err("Finish or interrupt the saved spell before upgrading magic".into());
        }
        self.expanded = true;
        self.validate()?;
        Ok(true)
    }
    pub fn learn_scroll(
        &mut self,
        career: &mut Career,
        bag: &mut crate::inventory::Bag,
        scroll: crate::spellbook::Scroll,
        journey: crate::journey::Journey,
    ) -> Result<bool, String> {
        self.validate()?;
        bag.validate(journey)?;
        career.validate(crate::job_content::rules_for(*career)?)?;
        let spell = scroll.spell();
        if !self.can_learn(*career, spell) || bag.count(scroll.item()) == 0 {
            return Ok(false);
        }
        if spell.legacy() {
            return bag.learn_real_scroll(career, scroll, journey);
        }
        let mut next = *self;
        let mut next_bag = *bag;
        if spell.expansion() {
            if !next.expansion.learn(spell) {
                return Ok(false);
            }
        } else if spell.additional() {
            if !next.additional.learn(spell) {
                return Ok(false);
            }
        } else {
            next.learned |= 1u128 << spell.index();
        }
        if !next_bag.remove(scroll.item(), 1) {
            return Ok(false);
        }
        next.validate()?;
        next_bag.validate(journey)?;
        *self = next;
        *bag = next_bag;
        Ok(true)
    }
    /// Frozen prefix remains blank when the explicit extension owns magic state.
    pub fn encode_prefix(self) -> Result<[u8; RECORD_SIZE], String> {
        if self.expanded {
            Self::default().encode()
        } else {
            self.encode()
        }
    }
    /// re801: this state as the frozen records see it (no expansion book,
    /// skills or overlay; an expansion spell's cast left out).
    pub fn without_expansion(mut self) -> Self {
        self.expansion = Default::default();
        self.geomancy_skills = Default::default();
        self.effects.set_overlay_rows(Default::default());
        if self.spell.is_some_and(Spell::expansion) {
            self.spell = None;
            self.elapsed = None;
            self.target = None;
            self.friend = None;
            self.free = false;
            self.event = Event::Idle;
        }
        self
    }
    /// re801: the expansion spells' knowledge and recasts.
    pub fn expansion_book(self) -> crate::expansion_magic::Book {
        self.expansion
    }
    /// The spells the sidecar beside the save keeps
    /// (`expansion_magic::Book::more`).
    pub fn restore_more_spells(&mut self, more: &[(Spell, u16)]) -> Result<(), String> {
        let mut next = *self;
        next.expansion.restore_more(more)?;
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// re801: installs a trusted expansion book (fixtures and tools); the
    /// shared catalog's additional magic must be adopted.
    pub fn restore_expansion_book(
        &mut self,
        book: crate::expansion_magic::Book,
    ) -> Result<(), String> {
        let mut next = *self;
        next.expansion = book;
        next.validate()?;
        *self = next;
        Ok(())
    }
    /// re801: whether the expansion spell record is needed (save162).
    pub fn expansion_used(self) -> bool {
        self.expansion.used()
            || self.effects.overlay_used()
            || self
                .spell
                .is_some_and(|s| crate::expansion_magic::SPELLS.contains(&s))
    }
    /// re801: the expansion spell record (`expansion_magic::RECORD_SIZE`):
    /// knowledge, recasts, an expansion spell's cast fields (the additional
    /// record then holds an idle cast) and the party's effect overlay.
    pub fn encode_expansion(self) -> Result<[u8; crate::expansion_magic::RECORD_SIZE], String> {
        use crate::expansion_magic::{CAST_AT, EFFECTS_AT, OVERLAY_V1, RECORD_SIZE};
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.expansion_used() {
            return Ok(b);
        }
        let rows = self.effects.overlay_rows();
        let revision = crate::expansion_magic::revision_for(self.expansion, &rows);
        self.expansion.encode_into(&mut b, revision);
        if self
            .spell
            .is_some_and(|s| crate::expansion_magic::SPELLS.contains(&s))
        {
            b[CAST_AT] = self.event as u8;
            b[CAST_AT + 1] = u8::from(self.free);
            b[CAST_AT + 2..CAST_AT + 4]
                .copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
            b[CAST_AT + 4..CAST_AT + 6]
                .copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
            b[CAST_AT + 6..CAST_AT + 8]
                .copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
            b[CAST_AT + 8] = self.friend.map_or(0, |m| m as u8);
            b[CAST_AT + 12..CAST_AT + 16]
                .copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        }
        for (t, row) in rows.into_iter().enumerate() {
            for (slot, timer) in row.into_iter().enumerate() {
                if revision == 1 {
                    if slot < OVERLAY_V1 {
                        let at = EFFECTS_AT + (t * OVERLAY_V1 + slot) * 4;
                        b[at..at + 4].copy_from_slice(&timer.to_le_bytes());
                    }
                } else if let Some(at) = crate::expansion_magic::overlay_v2_at(t, slot) {
                    b[at..at + 3].copy_from_slice(&timer.to_le_bytes()[..3]);
                }
            }
        }
        Ok(b)
    }
    pub fn decode_expansion(mut prefix: Self, b: &[u8]) -> Result<Self, String> {
        use crate::expansion_magic::{
            Book, CAST_AT, EFFECTS_AT, EFFECTS_V1_END, EFFECTS_V2_END, OVERLAY, OVERLAY_V1,
            RECORD_SIZE,
        };
        if b.len() != RECORD_SIZE {
            return Err("Invalid expansion spell record length".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(prefix);
        }
        let revision = Book::revision(b)?;
        let book = Book::decode_from(b)?;
        let end = if revision == 1 {
            EFFECTS_V1_END
        } else {
            EFFECTS_V2_END
        };
        if !prefix.additional.enabled()
            || prefix.expansion.used()
            || prefix.effects.overlay_used()
            || b[CAST_AT + 9..CAST_AT + 12].iter().any(|v| *v != 0)
            || b[end..].iter().any(|v| *v != 0)
        {
            return Err("Conflicting expansion spell owner; preserve save".into());
        }
        prefix.expansion = book;
        let mut rows = [[0u32; OVERLAY]; 7];
        for (t, row) in rows.iter_mut().enumerate() {
            for (slot, timer) in row.iter_mut().enumerate() {
                if revision == 1 {
                    if slot < OVERLAY_V1 {
                        let at = EFFECTS_AT + (t * OVERLAY_V1 + slot) * 4;
                        *timer = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
                    }
                } else if let Some(at) = crate::expansion_magic::overlay_v2_at(t, slot) {
                    *timer = u32::from_le_bytes([b[at], b[at + 1], b[at + 2], 0]);
                }
            }
        }
        prefix.effects.set_overlay_rows(rows);
        let word = |at: usize| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        match word(CAST_AT + 2) {
            0 => {
                if b[CAST_AT..CAST_AT + 16].iter().any(|v| *v != 0) {
                    return Err("Expansion cast fields without a spell; preserve save".into());
                }
            }
            id => {
                let spell = Spell::decode(id)?;
                if !crate::expansion_magic::SPELLS.contains(&spell)
                    || prefix.spell.is_some()
                    || prefix.elapsed.is_some()
                    || prefix.target.is_some()
                    || prefix.friend.is_some()
                    || prefix.free
                    || prefix.event != Event::Idle
                    || b[CAST_AT + 1] > 1
                {
                    return Err("Conflicting expansion cast owner; preserve save".into());
                }
                prefix.spell = Some(spell);
                prefix.event = match b[CAST_AT] {
                    0 => Event::Idle,
                    1 => Event::Casting,
                    2 => Event::Pending,
                    3 => Event::Healed,
                    4 => Event::Hit,
                    5 => Event::Fizzled,
                    6 => Event::Interrupted,
                    _ => return Err("Unknown expansion cast event; preserve save".into()),
                };
                prefix.free = b[CAST_AT + 1] != 0;
                prefix.elapsed = match word(CAST_AT + 4) {
                    u16::MAX => None,
                    n => Some(n),
                };
                prefix.friend = if b[CAST_AT + 8] == 0 {
                    None
                } else {
                    Some(crate::party::Member::decode(b[CAST_AT + 8])?)
                };
                let area = u32::from_le_bytes(b[CAST_AT + 12..CAST_AT + 16].try_into().unwrap());
                prefix.target = match word(CAST_AT + 6) {
                    0 if area == 0 => None,
                    n @ 1..=3 => Some(Opponent::decode_target(n - 1, area, true)?),
                    _ => return Err("Unknown expansion spell target; preserve save".into()),
                };
            }
        }
        prefix.validate()?;
        Ok(prefix)
    }
    pub fn encode_extension(self) -> Result<[u8; crate::campaign_magic::EXTENSION_SIZE], String> {
        self.validate()?;
        assert!(!self.party, "Party magic requires save62");
        let mut b = [0; crate::campaign_magic::EXTENSION_SIZE];
        if !self.expanded {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"MGC1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::campaign_magic::identity().to_le_bytes());
        b[16..20].copy_from_slice(&(self.learned as u32).to_le_bytes());
        for (i, t) in self.cooldowns.remaining[..29].iter().enumerate() {
            b[20 + i * 2..22 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        b[78..80].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[80..82].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[82] = self.event as u8;
        b[83] = u8::from(self.free);
        b[84..86].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[86..90].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        Ok(b)
    }
    pub fn decode_extension(prefix: Self, b: &[u8]) -> Result<Self, String> {
        if b.len() != crate::campaign_magic::EXTENSION_SIZE {
            return Err("Invalid magic extension length".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(prefix);
        }
        if prefix != Self::default()
            || &b[..4] != b"MGC1"
            || b[4..8] != 1u32.to_le_bytes()
            || ![
                crate::campaign_magic::identity(),
                crate::campaign_magic::legacy_identity(),
            ]
            .contains(&u64::from_le_bytes(b[8..16].try_into().unwrap()))
            || b[83] > 1
            || b[90..].iter().any(|v| *v != 0)
        {
            return Err("Unknown magic extension revision or conflicting prefix".into());
        }
        let word = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let state = Self {
            paid: Default::default(),
            owed: Default::default(),
            expanded: true,
            party: false,
            friend: None,
            learned: u128::from(u32::from_le_bytes(b[16..20].try_into().unwrap())),
            support: false,
            control: false,
            additional: Default::default(),
            expansion: Default::default(),
            geomancy_skills: Default::default(),
            effects: Default::default(),
            cooldowns: Cooldowns {
                remaining: std::array::from_fn(|i| if i < 29 { word(20 + i * 2) } else { 0 }),
            },
            spell: match word(78) {
                0 => None,
                id => Some(Spell::decode(id)?),
            },
            elapsed: match word(80) {
                u16::MAX => None,
                e => Some(e),
            },
            event: match b[82] {
                0 => Event::Idle,
                1 => Event::Casting,
                2 => Event::Pending,
                3 => Event::Healed,
                4 => Event::Hit,
                5 => Event::Fizzled,
                6 => Event::Interrupted,
                _ => return Err("Unknown magic event".into()),
            },
            free: b[83] != 0,
            target: match word(84) {
                0 => {
                    if b[86..90] != [0; 4] {
                        return Err("Untargeted magic has area ID".into());
                    }
                    None
                }
                1 | 2 => {
                    if b[86..90] != [0; 4] {
                        return Err("Legacy target has area ID".into());
                    }
                    Some(if word(84) == 1 {
                        Opponent::Scout
                    } else {
                        Opponent::Rival
                    })
                }
                3 => Some(Opponent::decode_target(
                    2,
                    u32::from_le_bytes(b[86..90].try_into().unwrap()),
                    true,
                )?),
                _ => return Err("Unknown magic target".into()),
            },
        };
        state.validate()?;
        Ok(state)
    }

    pub fn event(self) -> Event {
        self.event
    }
    pub fn spell(self) -> Option<Spell> {
        self.spell
    }
    /// Last spell target, retained through impact for host-derived presentation.
    pub fn target(self) -> Option<Opponent> {
        self.target
    }
    pub fn cast(self) -> Option<Cast> {
        self.elapsed.map(|elapsed| Cast {
            spell: self.spell.expect("validated cast"),
            target: self.target,
            friend: self.friend,
            elapsed,
            free: self.free,
        })
    }
    pub fn validate(self) -> Result<(), String> {
        self.effects.validate()?;
        self.additional.validate()?;
        self.expansion.validate()?;
        self.geomancy_skills.validate()?;
        if !self.additional.enabled()
            && (self.expansion.used()
                || self.effects.overlay_used()
                || self.spell.is_some_and(Spell::expansion))
        {
            return Err("Expansion spells require additional magic; preserve save".into());
        }
        if self.additional.enabled() && !self.control {
            return Err("Additional magic requires shared control rules; preserve save".into());
        }
        if !self.support && self.effects != Default::default() {
            return Err("Effects require support magic".into());
        }
        if self.control && !self.support
            || self.support && !self.party
            || self.party && !self.expanded
            || !self.party && self.friend.is_some()
        {
            return Err("Invalid friendly magic policy".into());
        }
        if self.expanded {
            let known_slots = self
                .spells()
                .iter()
                .filter(|spell| !spell.additional() && !spell.expansion())
                .fold(0u128, |mask, spell| mask | (1u128 << spell.index()));
            if self.learned & !known_slots != 0 {
                return Err("Unknown campaign magic knowledge".into());
            }
            for spell in Spell::CONTROL_COMPLETE {
                if !self.spells().contains(&spell) {
                    if self.remaining(spell) != 0 {
                        return Err("Unknown spell cooldown for saved magic policy".into());
                    }
                    continue;
                }
                if self.remaining(spell) > self.definition(spell).recast_bound() {
                    return Err("Campaign spell recast exceeds bound".into());
                }
            }
        } else {
            if self.learned != 0
                || self.cooldowns.remaining[2..].iter().any(|v| *v != 0)
                || self.spell.is_some_and(|s| !s.legacy())
            {
                return Err("Expanded magic requires explicit adoption".into());
            }
            Cooldowns::decode(&self.cooldowns.encode())?;
        }
        let Some(spell) = self.spell else {
            if self.target.is_some()
                || self.friend.is_some()
                || self.elapsed.is_some()
                || self.free
                || self.event != Event::Idle
            {
                return Err("Empty real spell has cast fields.".into());
            }
            return Ok(());
        };
        let healing = cast_friendly(spell, self.target);
        if !self.spells().contains(&spell)
            || self.friend.is_some() && !healing
            || (matches!(spell, Spell::Raise | Spell::RaiseII | Spell::Arise)
                || crate::complete_magic::fallen_target(spell))
                && self.friend.is_none()
        {
            return Err("Invalid friendly spell identity/target".into());
        }
        if healing != self.target.is_none()
            || self.event == Event::Idle
            || (self.event == Event::Healed && !healing)
            || (matches!(self.event, Event::Hit | Event::Fizzled) && healing)
        {
            return Err("Real spell target/event mismatch.".into());
        }
        if let Some(elapsed) = self.elapsed {
            let definition = self.definition(spell);
            let duration = definition.paid_cast(elapsed, self.remaining(spell));
            if duration.is_none()
                || (self.event == Event::Casting && duration.is_some_and(|d| elapsed >= d))
                // Fast Cast lands before the full cast time.
                || (self.event == Event::Pending && elapsed == 0)
                || !matches!(self.event, Event::Casting | Event::Pending)
            {
                return Err("Invalid real cast phase or recast.".into());
            }
        } else if self.free || matches!(self.event, Event::Casting | Event::Pending) {
            return Err("Real cast flags without a cast.".into());
        }
        Ok(())
    }
    pub fn validate_context(
        self,
        career: Career,
        mana: u16,
        alive: bool,
        active_target: Option<Opponent>,
    ) -> Result<(), String> {
        self.validate()?;
        career.validate(crate::job_content::rules_for(career)?)?;
        if !career.real_spells_enabled() {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Real magic requires schema8 career.".into())
            };
        }
        if self.expanded {
            for spell in self
                .spells()
                .iter()
                .copied()
                .filter(|s| !s.legacy() && self.knows(career, *s))
            {
                let rules = crate::job_content::rules_for(career)?;
                if !crate::jobs::Job::ROSTER.into_iter().any(|j| {
                    career
                        .progress(j, rules)
                        .is_ok_and(|p| self.definition(spell).eligible(j, p.level))
                }) {
                    return Err("Learned campaign spell exceeds earned job levels".into());
                }
            }
        }
        if self.expanded && !crate::campaign::nation_play(career.campaign()) {
            return Err("Campaign magic requires San d'Oria career".into());
        }
        for spell in self.spells().iter().copied() {
            if self.remaining(spell) > 0 && !self.knows(career, spell) {
                return Err("Real recast belongs to an unlearned spell.".into());
            }
        }
        // The caller holds `mana` to the character's own maximum
        // (`Magic::validate_for_cap`), which merits, gear and a meal raise
        // above the career's.
        if mana > crate::resources::MAX_RESOURCE {
            return Err("Real caster MP exceeds cap.".into());
        }
        if let Some(spell) = self.spell {
            if !self.knows(career, spell) {
                return Err("Real spell history is not learned.".into());
            }
            if let Some(elapsed) = self.elapsed {
                if !alive
                    || !self.can_cast(career, spell)
                    || (self.target.is_some() && self.target != active_target)
                    || (self.free && !career.authorizes_free_cast(elapsed))
                {
                    return Err("Real cast lacks career/resource/target authorization.".into());
                }
            }
        }
        Ok(())
    }
    /// Caller additionally checks health, movement, LOS/range and lifecycle gates.
    /// False/errors leave state and MP unchanged. No duplicated mana balance.
    pub fn begin(
        &mut self,
        spell: Spell,
        target: Option<Opponent>,
        career: Career,
        mana: &mut u16,
    ) -> Result<bool, String> {
        self.begin_costed(spell, target, career, mana, 100)
    }
    /// Like `begin`, but `cost_percent` scales the paid MP (100 = full). Used by
    /// the earned Conserve MP trait; the stored cast phase and recast are
    /// unchanged.
    pub fn begin_costed(
        &mut self,
        spell: Spell,
        target: Option<Opponent>,
        career: Career,
        mana: &mut u16,
        cost_percent: u16,
    ) -> Result<bool, String> {
        self.begin_target(spell, target, None, career, mana, cost_percent)
    }
    fn begin_target(
        &mut self,
        spell: Spell,
        target: Option<Opponent>,
        friend: Option<crate::party::Member>,
        career: Career,
        mana: &mut u16,
        cost_percent: u16,
    ) -> Result<bool, String> {
        self.validate_context(career, *mana, true, self.target)?;
        if !career.real_spells_enabled()
            || !self.can_cast(career, spell)
            || self.elapsed.is_some()
            || self.remaining(spell) != 0
            || spell.friendly() != target.is_none()
            || friend.is_some() && (!self.party || !spell.friendly())
            || (matches!(spell, Spell::Raise | Spell::RaiseII | Spell::Arise)
                || crate::complete_magic::fallen_target(spell))
                && friend.is_none()
        {
            return Ok(false);
        }
        let free = career.manafont_remaining() > 0;
        let cost = if free {
            0
        } else {
            ((u32::from(self.definition(spell).mp) * u32::from(cost_percent.clamp(1, 200))) / 100)
                as u16
        };
        if *mana < cost {
            return Ok(false);
        }
        let mut candidate = *self;
        candidate.set_recast(spell, self.definition(spell).recast_ticks);
        candidate.spell = Some(spell);
        candidate.target = target;
        candidate.friend = friend;
        candidate.elapsed = Some(0);
        candidate.free = free;
        candidate.event = Event::Casting;
        candidate.validate()?;
        candidate.paid.set(cost);
        *mana -= cost;
        *self = candidate;
        Ok(true)
    }
    /// Pending impact must be resolved/interrupted before another simulation tick.
    /// Special-ability adapter only, after the normal cast transaction paid MP.
    /// The saved elapsed/recast pair remains valid under the original decoder;
    /// the new special record owns the rapid-cast policy and shared aftercast.
    pub(crate) fn quicken_paid_cast(&mut self) -> Result<(), String> {
        let cast = self.cast().ok_or("No paid cast to accelerate")?;
        if cast.elapsed != 0 || self.event != Event::Casting {
            return Err("Rapid cast must start at its paid acceptance".into());
        }
        let d = self.definition(cast.spell);
        let elapsed = d.casting_ticks.saturating_sub(1);
        self.elapsed = Some(elapsed);
        self.set_recast(cast.spell, d.recast_ticks.saturating_sub(elapsed));
        self.validate()
    }
    pub(crate) fn finish_quick_recast(&mut self, spell: Spell) -> Result<(), String> {
        if self.elapsed.is_some() || self.spell != Some(spell) {
            return Err(
                "Rapid-cast recast does not match its completed/interrupted payment".into(),
            );
        }
        self.set_recast(spell, 0);
        self.validate()
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten(&mut self, extra: u32) {
        let casting = self.elapsed.and(self.spell);
        for (i, n) in self.cooldowns.remaining.iter_mut().enumerate() {
            if casting.is_none_or(|s| s.expansion() || s.additional() || s.index() != i) {
                crate::ability_wait::cut(n, extra);
            }
        }
        self.additional.hasten(extra, casting);
        self.expansion.hasten(extra, casting);
    }
    pub(crate) fn advance_recasts(&mut self) {
        self.cooldowns.advance_tick();
        self.additional.tick();
        self.expansion.tick();
    }
    pub fn advance_tick(&mut self) -> Result<Option<Cast>, String> {
        self.advance_tick_hasted(100)
    }
    /// Like `advance_tick`, but `cast_percent` scales the completion threshold
    /// (100 = full). Used by the earned Fast Cast and Elemental Celerity traits;
    /// the stored elapsed/recast pair stays valid because a shorter cast only
    /// completes earlier.
    pub fn advance_tick_hasted(&mut self, cast_percent: u16) -> Result<Option<Cast>, String> {
        self.validate()?;
        if self.event == Event::Pending {
            return Err("Unresolved real spell impact.".into());
        }
        self.advance_recasts();
        let duration = self
            .spell
            .map(|s| shortened(self.definition(s).casting_ticks, cast_percent));
        if let Some(elapsed) = &mut self.elapsed {
            *elapsed += 1;
            // A cast saved under a longer cast time may be past it already.
            if duration.is_some_and(|d| *elapsed >= d) {
                self.event = Event::Pending;
                return Ok(self.cast());
            }
        }
        Ok(None)
    }
    /// Owe the cast in progress its MP back. One continued from a save has no
    /// recorded payment: its spell's own cost.
    pub(crate) fn return_payment(&mut self) {
        let paid = match self.paid.take() {
            0 if self.free => 0,
            0 => self.spell.map_or(0, |s| self.definition(s).mp),
            paid => paid,
        };
        self.owed.add(paid);
    }
    pub(crate) fn take_owed(&mut self) -> u16 {
        self.owed.take()
    }
    pub fn interrupt(&mut self) -> bool {
        if self.elapsed.is_none() {
            return false;
        }
        self.return_payment();
        if let Some(spell) = self.spell {
            self.return_recast(spell);
        }
        self.elapsed = None;
        self.free = false;
        self.event = Event::Interrupted;
        true
    }
    /// An interrupted cast's spell is ready again (`crate::mp_refund`).
    pub(crate) fn return_recast(&mut self, spell: Spell) {
        self.set_recast(spell, 0);
    }
    /// A finished cast's recast starts again.
    pub(crate) fn restart_recast(&mut self, spell: Spell) {
        self.set_recast(spell, self.definition(spell).recast_ticks);
    }
    /// Keep `percent` of a finished cast's recast.
    pub(crate) fn cut_recast(&mut self, spell: Spell, percent: u16) {
        let left = u32::from(self.remaining(spell)) * u32::from(percent) / 100;
        self.set_recast(spell, left as u16);
    }
    /// Records resolution only; host separately applies validated effect amounts.
    pub fn resolve(&mut self, hit: bool) -> Result<bool, String> {
        self.validate()?;
        if self.event != Event::Pending {
            return Ok(false);
        }
        self.event = if self.cast().expect("validated pending cast").friendly() {
            if !hit {
                Event::Interrupted
            } else {
                Event::Healed
            }
        } else if hit {
            Event::Hit
        } else {
            Event::Fizzled
        };
        self.elapsed = None;
        self.free = false;
        Ok(true)
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        assert!(!self.expanded, "Expanded magic needs save61");
        let mut b = [0; RECORD_SIZE];
        b[..16].copy_from_slice(&self.cooldowns.encode());
        b[16..20].copy_from_slice(b"SCM1");
        b[20..22].copy_from_slice(&self.spell.map_or(0, |s| s as u16).to_le_bytes());
        b[22..24].copy_from_slice(&self.elapsed.unwrap_or(u16::MAX).to_le_bytes());
        b[24] = self.event as u8;
        b[25] = u8::from(self.free);
        b[26..28].copy_from_slice(&self.target.map_or(0, |t| t.tag() + 1).to_le_bytes());
        b[28..32].copy_from_slice(&self.target.map_or(0, Opponent::area_id).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_with_area(b, false)
    }
    pub fn decode_with_area(b: &[u8], area: bool) -> Result<Self, String> {
        if b.len() != RECORD_SIZE
            || &b[16..20] != b"SCM1"
            || b[25] > 1
            || (!area && b[28..].iter().any(|&v| v != 0))
        {
            return Err("Invalid real magic record.".into());
        }
        let word = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let state = Self {
            paid: Default::default(),
            owed: Default::default(),
            expanded: false,
            party: false,
            friend: None,
            learned: 0,
            additional: Default::default(),
            expansion: Default::default(),
            geomancy_skills: Default::default(),
            support: false,
            control: false,
            effects: Default::default(),
            cooldowns: Cooldowns::decode(&b[..16])?,
            spell: match word(20) {
                0 => None,
                id => {
                    let spell = Spell::decode(id)?;
                    if !spell.legacy() {
                        return Err("Expanded spell in legacy magic record".into());
                    }
                    Some(spell)
                }
            },
            elapsed: match word(22) {
                u16::MAX => None,
                n => Some(n),
            },
            free: b[25] != 0,
            target: match word(26) {
                0 => None,
                1 => Some(Opponent::Scout),
                2 => Some(Opponent::Rival),
                3 if area => Some(Opponent::decode_target(
                    2,
                    u32::from_le_bytes(b[28..32].try_into().unwrap()),
                    true,
                )?),
                _ => return Err("Unknown real cast target.".into()),
            },
            event: match b[24] {
                0 => Event::Idle,
                1 => Event::Casting,
                2 => Event::Pending,
                3 => Event::Healed,
                4 => Event::Hit,
                5 => Event::Fizzled,
                6 => Event::Interrupted,
                _ => return Err("Unknown real cast event.".into()),
            },
        };
        if state.target.map_or(0, Opponent::area_id)
            != u32::from_le_bytes(b[28..32].try_into().unwrap())
        {
            return Err("Invalid real spell actor identity.".into());
        }
        state.validate()?;
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::{Job, SpellId};
    fn learned(job: Job) -> Career {
        let mut career = Career::start_real(job).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career.award(500, rules).unwrap();
        for spell in Spell::ALL {
            career
                .learn(SpellId::new(spell as u16).unwrap(), rules)
                .unwrap();
        }
        career
    }
    fn dispel_fixture() -> (State, Career, u16) {
        let mut career =
            Career::start_campaign(Job::RedMage, crate::campaign::Campaign::SanDoria).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(35)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let mut state = State::default();
        state.adopt(career).unwrap();
        state.adopt_party(career).unwrap();
        state.adopt_support(career).unwrap();
        state.adopt_control(career, true).unwrap();
        state.adopt_additional(career, true).unwrap();
        let mut bag = crate::inventory::Bag::default();
        assert!(bag.add(crate::spellbook::Scroll::Dispel.item(), 1));
        assert!(state
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::Dispel,
                crate::journey::Journey::default(),
            )
            .unwrap());
        assert_eq!(bag.count(crate::spellbook::Scroll::Dispel.item()), 0);
        (state, career, crate::resources::caps(career).mp)
    }
    fn dispel_round_trip(state: State, career: Career, mp: u16) -> State {
        let prefix_bytes = state.encode_control().unwrap();
        let cast_bytes = state.encode_additional().unwrap();
        let prefix = State::decode_control(State::default(), &prefix_bytes).unwrap();
        let resumed = State::decode_additional(prefix, &cast_bytes).unwrap();
        assert_eq!(resumed, state);
        assert_eq!(resumed.encode_control().unwrap(), prefix_bytes);
        assert_eq!(resumed.encode_additional().unwrap(), cast_bytes);
        resumed
            .validate_context(career, mp, true, state.target())
            .unwrap();
        resumed
    }
    #[test]
    fn bard_enfeebling_new_dispel_is_hostile_and_friendly_admission_is_atomic() {
        let (mut state, career, mut mp) = dispel_fixture();
        assert!(!Spell::Dispel.friendly());
        let before = (state, mp);
        assert!(!state.begin(Spell::Dispel, None, career, &mut mp).unwrap());
        assert_eq!((state, mp), before);
        for friend in [None, Some(crate::party::Member::SanDoriaHealer)] {
            assert!(!state
                .begin_friendly(Spell::Dispel, friend, career, &mut mp)
                .unwrap());
            assert_eq!((state, mp), before);
        }
        let target = Some(Opponent::Area(0x0107c006));
        assert!(state.begin(Spell::Dispel, target, career, &mut mp).unwrap());
        let definition = state.definition(Spell::Dispel);
        assert_eq!(mp, before.1 - definition.mp);
        assert_eq!(state.remaining(Spell::Dispel), definition.recast_ticks);
        assert!(!state.cast().unwrap().friendly());
        assert_eq!(state.cast().unwrap().target, target);
        let mut invalid_friend = state;
        invalid_friend.friend = Some(crate::party::Member::SanDoriaHealer);
        assert!(invalid_friend.validate().is_err());
        state = dispel_round_trip(state, career, mp);
        for _ in 0..definition.casting_ticks {
            state.advance_tick().unwrap();
        }
        assert_eq!(state.event(), Event::Pending);
        assert!(!state.cast().unwrap().friendly());
        state = dispel_round_trip(state, career, mp);
        let paid = state.remaining(Spell::Dispel);
        for hit in [false, true] {
            let mut resolved = state;
            assert!(resolved.resolve(hit).unwrap());
            assert_eq!(
                resolved.event(),
                if hit { Event::Hit } else { Event::Fizzled }
            );
            assert_eq!(resolved.target(), target);
            assert_eq!(resolved.remaining(Spell::Dispel), paid);
            dispel_round_trip(resolved, career, mp);
        }
        assert_eq!(mp, before.1 - definition.mp);
    }
    #[test]
    fn bard_enfeebling_old_paid_friendly_dispel_records_keep_exact_bytes_and_resolution() {
        for friend in [None, Some(crate::party::Member::SanDoriaHealer)] {
            let (mut paid, career, mut mp) = dispel_fixture();
            let full_mp = mp;
            assert!(paid
                .begin(
                    Spell::Dispel,
                    Some(Opponent::Area(0x0107c006)),
                    career,
                    &mut mp
                )
                .unwrap());
            let definition = paid.definition(Spell::Dispel);
            // Historical additional-record fixture: the former classifier
            // admitted the same payment with targetNone and optional friend.
            // Only these old orientation bytes differ; every frozen identity,
            // phase, price and recast remains the actual existing paid proof.
            let mut old_bytes = paid.encode_additional().unwrap();
            old_bytes[24..26].fill(0);
            old_bytes[26] = friend.map_or(0, |member| member as u8);
            old_bytes[28..32].fill(0);
            let prefix =
                State::decode_control(State::default(), &paid.encode_control().unwrap()).unwrap();
            let mut legacy = State::decode_additional(prefix, &old_bytes).unwrap();
            assert_eq!(legacy.encode_additional().unwrap(), old_bytes);
            assert_eq!(legacy.cast().unwrap().friend, friend);
            assert_eq!(legacy.target(), None);
            assert!(legacy.cast().unwrap().friendly());
            assert!(!legacy.cast().unwrap().spell.friendly());
            assert_eq!(mp, full_mp - definition.mp);
            legacy = dispel_round_trip(legacy, career, mp);
            for _ in 0..37 {
                legacy.advance_tick().unwrap();
            }
            assert_eq!(
                legacy.remaining(Spell::Dispel),
                definition.recast_ticks - 37
            );
            assert_eq!(legacy.cast().unwrap().elapsed, 37);
            legacy = dispel_round_trip(legacy, career, mp);
            let mut interrupted = legacy;
            assert!(interrupted.interrupt());
            assert_eq!(interrupted.event(), Event::Interrupted);
            assert_eq!(interrupted.target(), None);
            assert_eq!(interrupted.friend, friend);
            assert_eq!(interrupted.remaining(Spell::Dispel), 0);
            dispel_round_trip(interrupted, career, mp);
            for _ in 37..definition.casting_ticks {
                legacy.advance_tick().unwrap();
            }
            assert_eq!(legacy.event(), Event::Pending);
            assert!(legacy.cast().unwrap().friendly());
            legacy = dispel_round_trip(legacy, career, mp);
            let remaining = legacy.remaining(Spell::Dispel);
            for hit in [false, true] {
                let mut resolved = legacy;
                assert!(resolved.resolve(hit).unwrap());
                assert_eq!(
                    resolved.event(),
                    if hit {
                        Event::Healed
                    } else {
                        Event::Interrupted
                    }
                );
                assert_eq!(resolved.target(), None);
                assert_eq!(resolved.friend, friend);
                assert_eq!(resolved.remaining(Spell::Dispel), remaining);
                dispel_round_trip(resolved, career, mp);
            }
            let mut impossible = legacy;
            impossible.elapsed = None;
            impossible.event = Event::Hit;
            assert!(impossible.validate().is_err());
            assert_eq!(mp, full_mp - definition.mp);
        }
    }
    #[test]
    fn enspell_scrolls_are_earned_by_rdm_and_saved_in_appended_support_slots() {
        let mut career =
            Career::start_campaign_encounters(Job::RedMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let progression = crate::campaign::progression().unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(progression.threshold(24).unwrap(), rules)
            .unwrap();
        let mut magic = State::default();
        magic.adopt(career).unwrap();
        magic.adopt_party(career).unwrap();
        magic.adopt_support(career).unwrap();
        let mut bag = crate::inventory::Bag::default();
        let scroll = crate::spellbook::Scroll::Enfire;
        assert!(bag.add(scroll.item(), 1));
        assert!(magic
            .learn_scroll(
                &mut career,
                &mut bag,
                scroll,
                crate::journey::Journey::default()
            )
            .unwrap());
        assert_eq!(bag.count(scroll.item()), 0);
        assert!(magic.knows(career, Spell::Enfire));
        assert!(magic.can_cast(career, Spell::Enfire));
        let saved = magic.encode_support().unwrap();
        let resumed = State::decode_support(State::default(), &saved).unwrap();
        assert!(resumed.knows(career, Spell::Enfire));
        assert_eq!(resumed.remaining(Spell::Enfire), 0);
    }

    #[test]
    fn enspell_ii_requires_its_earned_rdm_level_and_spm4_preserves_learning() {
        let mut career =
            Career::start_campaign_encounters(Job::RedMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career.unlock_stars().unwrap();
        let progression = crate::campaign::progression().unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(progression.threshold(75).unwrap(), rules)
            .unwrap();
        let mut magic = State::default();
        magic.adopt(career).unwrap();
        magic.adopt_party(career).unwrap();
        magic.adopt_support(career).unwrap();
        let mut bag = crate::inventory::Bag::default();
        for scroll in [
            crate::spellbook::Scroll::EnfireII,
            crate::spellbook::Scroll::EnblizzardII,
            crate::spellbook::Scroll::EnaeroII,
            crate::spellbook::Scroll::EnstoneII,
            crate::spellbook::Scroll::EnthunderII,
            crate::spellbook::Scroll::EnwaterII,
        ] {
            assert_eq!(scroll.spell().definition().scroll, scroll);
            assert!(bag.add(scroll.item(), 1));
            let learned = magic
                .learn_scroll(
                    &mut career,
                    &mut bag,
                    scroll,
                    crate::journey::Journey::default(),
                )
                .unwrap();
            assert!(learned, "not eligible to learn {:?}", scroll.spell());
            assert_eq!(bag.count(scroll.item()), 0);
            assert!(magic.knows(career, scroll.spell()));
        }
        let saved = magic.encode_support().unwrap();
        assert_eq!(&saved[..4], b"SPM4");
        let resumed = State::decode_support(State::default(), &saved).unwrap();
        for spell in &Spell::ENSPELL_NEW[6..] {
            assert!(resumed.knows(career, *spell));
        }
        assert_eq!(resumed.encode_support().unwrap(), saved);
    }
    #[test]
    fn diaiii_is_merit_only_earned_rdm75_and_control_save_compatible() {
        let mut career =
            Career::start_campaign_encounters(Job::RedMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        let progression = crate::campaign::progression().unwrap();
        career
            .award(progression.threshold(15).unwrap(), rules)
            .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut career).unwrap();
        }
        let current = progression
            .threshold(crate::melee_skills::career_level(career))
            .unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(progression.threshold(75).unwrap() - current, rules)
            .unwrap();
        let mut magic = State::default();
        magic.adopt(career).unwrap();
        magic.adopt_party(career).unwrap();
        magic.adopt_support(career).unwrap();
        assert!(magic.grant_merit_spell(career, Spell::DiaIII).is_err());
        magic.adopt_control(career, true).unwrap();
        assert!(!magic.can_learn(career, Spell::DiaIII));
        assert!(!magic.knows(career, Spell::DiaIII));
        assert!(magic.grant_merit_spell(career, Spell::DiaIII).unwrap());
        let mut bag = crate::inventory::Bag::default();
        assert!(bag.add(crate::spellbook::Scroll::DiaIII.item(), 1));
        assert!(!magic
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::DiaIII,
                crate::journey::Journey::default(),
            )
            .unwrap());
        assert_eq!(bag.count(crate::spellbook::Scroll::DiaIII.item()), 1);
        assert!(magic.knows(career, Spell::DiaIII));
        assert!(magic.can_cast(career, Spell::DiaIII));
        assert_eq!(Spell::DiaIII.definition().mp, 45);
        assert_eq!(Spell::DiaIII.definition().casting_ticks, 120);
        magic.cooldowns.remaining[Spell::DiaIII.index()] = 100;
        let saved = magic.encode_control().unwrap();
        let resumed = State::decode_control(State::default(), &saved).unwrap();
        assert!(resumed.knows(career, Spell::DiaIII));
        assert_eq!(resumed.remaining(Spell::DiaIII), 100);
        assert!(!magic.can_learn(career, Spell::SlowII));
        assert!(magic.grant_merit_spell(career, Spell::SlowII).unwrap());
        assert!(magic.knows(career, Spell::SlowII));
        assert!(magic.can_cast(career, Spell::SlowII));
        assert_eq!(Spell::SlowII.definition().mp, 45);
        assert_eq!(Spell::SlowII.definition().casting_ticks, 180);
        magic.cooldowns.remaining[Spell::SlowII.index()] = 100;
        let saved = magic.encode_control().unwrap();
        assert_eq!(&saved[..4], b"COB8");
        let mut resumed = State::decode_control(State::default(), &saved).unwrap();
        assert!(resumed.knows(career, Spell::DiaIII));
        assert!(resumed.knows(career, Spell::SlowII));
        assert_eq!(resumed.remaining(Spell::SlowII), 100);
        assert!(!resumed.can_learn(career, Spell::ParalyzeII));
        assert!(resumed
            .grant_merit_spell(career, Spell::ParalyzeII)
            .unwrap());
        assert!(resumed.knows(career, Spell::ParalyzeII));
        assert!(resumed.can_cast(career, Spell::ParalyzeII));
        assert_eq!(Spell::ParalyzeII.definition().mp, 36);
        assert_eq!(Spell::ParalyzeII.definition().casting_ticks, 180);
        assert_eq!(Spell::ParalyzeII.definition().recast_ticks, 1200);
        resumed.cooldowns.remaining[Spell::ParalyzeII.index()] = 321;
        let paralyzeii_saved = resumed.encode_control().unwrap();
        assert_eq!(&paralyzeii_saved[..4], b"COB9");
        let mut resumed = State::decode_control(State::default(), &paralyzeii_saved).unwrap();
        assert!(resumed.knows(career, Spell::ParalyzeII));
        assert_eq!(resumed.remaining(Spell::ParalyzeII), 321);
        assert!(resumed.revoke_merit_spell(Spell::ParalyzeII).unwrap());
        assert!(!resumed.knows(career, Spell::ParalyzeII));
        assert_eq!(resumed.remaining(Spell::ParalyzeII), 0);
        assert!(resumed.revoke_merit_spell(Spell::SlowII).unwrap());
        assert!(!resumed.knows(career, Spell::SlowII));
        assert_eq!(resumed.remaining(Spell::SlowII), 0);
        assert!(resumed.revoke_merit_spell(Spell::DiaIII).unwrap());
        assert!(!resumed.knows(career, Spell::DiaIII));
        assert_eq!(resumed.remaining(Spell::DiaIII), 0);
    }
    #[test]
    fn party_spell_timer_extension_round_trips_and_old_party_magic_migrates() {
        let mut state = State {
            expanded: true,
            party: true,
            ..State::default()
        };
        state.cooldowns.remaining[Spell::CuragaII.index()] = 321;
        state.cooldowns.remaining[Spell::CuragaIII.index()] = 600;
        state.cooldowns.remaining[Spell::CuragaIV.index()] = 640;
        state.cooldowns.remaining[Spell::Curaga.index()] = 111;
        state.cooldowns.remaining[Spell::Cura.index()] = 1234;
        state.cooldowns.remaining[Spell::RaiseII.index()] = 3600;
        state.learned |= (1u128 << Spell::CuragaII.index())
            | (1u128 << Spell::CuragaIII.index())
            | (1u128 << Spell::CuragaIV.index())
            | (1u128 << Spell::Cura.index())
            | (1u128 << Spell::RaiseII.index());
        let bytes = state.encode_party().unwrap();
        let resumed = State::decode_party(Default::default(), &bytes).unwrap();
        assert_eq!(resumed.remaining(Spell::CuragaII), 321);
        assert_eq!(resumed.remaining(Spell::CuragaIII), 600);
        assert_eq!(resumed.remaining(Spell::CuragaIV), 640);
        assert_eq!(resumed.remaining(Spell::Curaga), 111);
        assert_eq!(resumed.remaining(Spell::Cura), 1234);
        assert_eq!(resumed.remaining(Spell::RaiseII), 3600);
        assert_eq!(resumed.learned, state.learned);

        let mut previous = bytes;
        previous[8..16].copy_from_slice(&crate::party_magic::previous_identity().to_le_bytes());
        previous[109..111].fill(0);
        previous[111] = 0;
        let previous_learned =
            state.learned & !(1u128 << Spell::Cura.index()) & !(1u128 << Spell::RaiseII.index());
        previous[101..109].copy_from_slice(&((previous_learned >> 32) as u64).to_le_bytes());
        let migrated_previous = State::decode_party(Default::default(), &previous).unwrap();
        assert_eq!(migrated_previous.remaining(Spell::CuragaIV), 640);
        assert_eq!(migrated_previous.remaining(Spell::Cura), 0);
        assert_eq!(migrated_previous.learned, previous_learned);

        let mut older = bytes;
        older[8..16].copy_from_slice(&crate::party_magic::older_identity().to_le_bytes());
        older[109..111].fill(0);
        older[111] = 0;
        let older_learned =
            state.learned & !(1u128 << Spell::Cura.index()) & !(1u128 << Spell::RaiseII.index());
        older[101..109].copy_from_slice(&((older_learned >> 32) as u64).to_le_bytes());
        let migrated_older = State::decode_party(Default::default(), &older).unwrap();
        assert_eq!(migrated_older.remaining(Spell::CuragaIV), 640);
        assert_eq!(migrated_older.remaining(Spell::Cura), 0);
        assert_eq!(migrated_older.remaining(Spell::RaiseII), 0);
        assert_eq!(migrated_older.learned, older_learned);

        let mut old = bytes;
        old[8..16].copy_from_slice(&crate::party_magic::legacy_identity().to_le_bytes());
        old[95..101].fill(0);
        old[109..111].fill(0);
        old[111] = 0;
        let migrated = State::decode_party(Default::default(), &old).unwrap();
        assert_eq!(migrated.remaining(Spell::Curaga), 111);
        assert_eq!(migrated.remaining(Spell::CuragaII), 0);
        assert_eq!(migrated.remaining(Spell::CuragaIII), 0);
        assert_eq!(migrated.remaining(Spell::CuragaIV), 0);
        assert_eq!(migrated.learned, 0);
    }

    #[test]
    fn control_book_compacts_full_catalog_and_keeps_predecessor_records_readable() {
        let mut state = State {
            expanded: true,
            party: true,
            support: true,
            control: true,
            ..State::default()
        };
        for spell in Spell::CONTROL_COMPLETE {
            if !spell.legacy()
                && !matches!(
                    spell,
                    Spell::Cura
                        | Spell::RaiseII
                        | Spell::DiaIII
                        | Spell::SlowII
                        | Spell::ParalyzeII
                )
            {
                state.learned |= 1u128 << spell.index();
            }
        }
        state.learned |= (1u128 << Spell::Cura.index()) | (1u128 << Spell::RaiseII.index());
        state.cooldowns.remaining[Spell::Cura.index()] = 777;
        state.cooldowns.remaining[Spell::RaiseII.index()] = 3600;
        let bytes = state.encode_control().unwrap();
        assert_eq!(&bytes[..4], b"COB7");
        assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 82);
        assert_eq!(bytes[32], 1);
        assert_eq!(bytes[33], 1);
        assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 777);
        assert_eq!(u16::from_le_bytes([bytes[36], bytes[37]]), 3600);
        let resumed = State::decode_control(Default::default(), &bytes).unwrap();
        assert_eq!(resumed.learned, state.learned);
        assert_eq!(resumed.remaining(Spell::Cura), 777);
        assert_eq!(resumed.remaining(Spell::RaiseII), 3600);

        let mut previous = [0; crate::control_magic::BOOK_SIZE];
        previous[..64].copy_from_slice(&bytes[..64]);
        previous[..4].copy_from_slice(b"COB1");
        previous[4..8].copy_from_slice(&1u32.to_le_bytes());
        previous[8..16]
            .copy_from_slice(&crate::control_magic::previous_cura_identity().to_le_bytes());
        previous[33] = 0;
        previous[36..38].fill(0);
        let mut count = 0usize;
        let mut ordered = Spell::CONTROL_COMPLETE;
        ordered.sort_unstable_by_key(|spell| *spell as u16);
        for spell in ordered {
            if matches!(
                spell,
                Spell::Cura
                    | Spell::RaiseII
                    | Spell::DiaIII
                    | Spell::Haste
                    | Spell::Poisonga
                    | Spell::Blink
                    | Spell::Aquaveil
                    | Spell::Stun
                    | Spell::Flash
                    | Spell::Enfire
                    | Spell::Enblizzard
                    | Spell::Enaero
                    | Spell::Enstone
                    | Spell::Enthunder
                    | Spell::Enwater
                    | Spell::EnfireII
                    | Spell::EnblizzardII
                    | Spell::EnaeroII
                    | Spell::EnstoneII
                    | Spell::EnthunderII
                    | Spell::EnwaterII
            ) {
                continue;
            }
            let learned = state.learned & (1u128 << spell.index()) != 0;
            let timer = state.cooldowns.remaining(spell);
            if !learned && timer == 0 {
                continue;
            }
            let at = 64 + count * 8;
            previous[at..at + 2].copy_from_slice(&(spell as u16).to_le_bytes());
            previous[at + 2..at + 4].copy_from_slice(&u16::from(learned).to_le_bytes());
            previous[at + 4..at + 6].copy_from_slice(&timer.to_le_bytes());
            count += 1;
        }
        previous[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        assert_eq!(count, 64);
        let migrated = State::decode_control(Default::default(), &previous).unwrap();
        assert_eq!(migrated.remaining(Spell::Cura), 777);
        assert_eq!(migrated.remaining(Spell::RaiseII), 0);
        assert_ne!(migrated.learned & (1u128 << Spell::Cura.index()), 0);
        assert_eq!(migrated.learned & (1u128 << Spell::RaiseII.index()), 0);
        assert_eq!(
            migrated.learned,
            state.learned
                & !(1u128 << Spell::Haste.index())
                & !(1u128 << Spell::RaiseII.index())
                & !(1u128 << Spell::Poisonga.index())
                & !(1u128 << Spell::Blink.index())
                & !(1u128 << Spell::Aquaveil.index())
                & !(1u128 << Spell::Stun.index())
                & !(1u128 << Spell::Flash.index())
                & !(1u128 << Spell::Enfire.index())
                & !(1u128 << Spell::Enblizzard.index())
                & !(1u128 << Spell::Enaero.index())
                & !(1u128 << Spell::Enstone.index())
                & !(1u128 << Spell::Enthunder.index())
                & !(1u128 << Spell::Enwater.index())
                & !(1u128 << Spell::EnfireII.index())
                & !(1u128 << Spell::EnblizzardII.index())
                & !(1u128 << Spell::EnaeroII.index())
                & !(1u128 << Spell::EnstoneII.index())
                & !(1u128 << Spell::EnthunderII.index())
                & !(1u128 << Spell::EnwaterII.index())
        );
    }

    #[test]
    fn stun_learning_and_recast_use_cob5_while_cob4_remains_readable() {
        let mut state = State {
            expanded: true,
            party: true,
            support: true,
            control: true,
            ..State::default()
        };
        state.learned |= 1u128 << Spell::Stun.index();
        state.cooldowns.remaining[Spell::Stun.index()] = 1_234;
        let encoded = state.encode_control().unwrap();
        assert_eq!(&encoded[..4], b"COB5");
        let resumed = State::decode_control(State::default(), &encoded).unwrap();
        assert_ne!(resumed.learned & (1u128 << Spell::Stun.index()), 0);
        assert_eq!(resumed.remaining(Spell::Stun), 1_234);

        let mut older = encoded;
        older[..4].copy_from_slice(b"COB4");
        older[4..8].copy_from_slice(&4u32.to_le_bytes());
        older[8..16].copy_from_slice(&crate::control_magic::aquaveil_identity().to_le_bytes());
        let mut count = usize::from(u16::from_le_bytes([older[16], older[17]]));
        let mut row = 64;
        while row < 64 + count * 6 {
            if u16::from_le_bytes([older[row], older[row + 1]]) == Spell::Stun as u16 {
                older.copy_within(row + 6..64 + count * 6, row);
                count -= 1;
                older[16..18].copy_from_slice(&(count as u16).to_le_bytes());
                older[64 + count * 6..64 + (count + 1) * 6].fill(0);
                break;
            }
            row += 6;
        }
        let resumed_older = State::decode_control(State::default(), &older).unwrap();
        assert_eq!(resumed_older.remaining(Spell::Stun), 0);
        assert_eq!(resumed_older.learned & (1u128 << Spell::Stun.index()), 0);
    }

    #[test]
    fn flash_learning_and_recast_use_cob6_and_cob5_flash_injection_is_rejected() {
        let mut state = State {
            expanded: true,
            party: true,
            support: true,
            control: true,
            ..State::default()
        };
        state.learned |= 1u128 << Spell::Flash.index();
        state.cooldowns.remaining[Spell::Flash.index()] = 2_321;
        let encoded = state.encode_control().unwrap();
        assert_eq!(&encoded[..4], b"COB6");
        let resumed = State::decode_control(State::default(), &encoded).unwrap();
        assert_ne!(resumed.learned & (1u128 << Spell::Flash.index()), 0);
        assert_eq!(resumed.remaining(Spell::Flash), 2_321);

        let mut forged_old = encoded;
        forged_old[..4].copy_from_slice(b"COB5");
        forged_old[4..8].copy_from_slice(&5u32.to_le_bytes());
        forged_old[8..16].copy_from_slice(&crate::control_magic::stun_identity().to_le_bytes());
        assert!(State::decode_control(State::default(), &forged_old).is_err());
    }

    #[test]
    fn repose_slot_cast_cooldown_and_control_book_round_trip() {
        assert_eq!(Spell::Repose.index(), 78);
        let mut career =
            Career::start_campaign(Job::WhiteMage, crate::campaign::Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career.award(1_000_000, rules).unwrap();
        let mut state = State {
            expanded: true,
            party: true,
            support: true,
            control: true,
            ..State::default()
        };
        state.learned |= 1u128 << Spell::Repose.index();
        state.validate().unwrap();
        let mut mp = 100;
        assert!(state
            .begin(Spell::Repose, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert_eq!(mp, 74);
        assert_eq!(state.remaining(Spell::Repose), 1800);

        let encoded = state.encode_control().unwrap();
        let resumed = State::decode_control(State::default(), &encoded).unwrap();
        assert_ne!(resumed.learned & (1u128 << Spell::Repose.index()), 0);
        assert_eq!(resumed.remaining(Spell::Repose), 1800);
        assert_eq!(resumed.cast().unwrap().spell, Spell::Repose);
    }
    #[test]
    fn campaign_magic_learning_costs_independent_recasts_and_exact_extension_restart() {
        use crate::{campaign::Campaign, inventory::Bag, journey::Journey};
        let mut career = Career::start_campaign(Job::RedMage, Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        let mut state = State::default();
        let mut bag = Bag::default();
        bag.add(crate::spellbook::Scroll::CureII.item(), 2);
        let old = (state, bag, career);
        assert!(!state
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::CureII,
                Journey::default()
            )
            .unwrap());
        assert_eq!((state, bag, career), old);
        state.adopt(career).unwrap();
        career.award(rules.thresholds()[13], rules).unwrap();
        assert!(state
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::CureII,
                Journey::default()
            )
            .unwrap());
        assert_eq!(bag.count(crate::spellbook::Scroll::CureII.item()), 1);
        assert!(!state
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::CureII,
                Journey::default()
            )
            .unwrap());
        bag.add(crate::spellbook::Scroll::Water.item(), 1);
        assert!(state
            .learn_scroll(
                &mut career,
                &mut bag,
                crate::spellbook::Scroll::Water,
                Journey::default()
            )
            .unwrap());
        let mut insufficient = 23;
        let before_failed = state;
        assert!(!state
            .begin(Spell::CureII, None, career, &mut insufficient)
            .unwrap());
        assert_eq!(state, before_failed);
        assert_eq!(insufficient, 23);
        let mut mp = crate::resources::caps(career).mp;
        let full = mp;
        assert!(state.begin(Spell::CureII, None, career, &mut mp).unwrap());
        assert_eq!(mp, full - 24);
        for _ in 0..37 {
            state.advance_tick().unwrap();
        }
        let mut resumed =
            State::decode_extension(State::default(), &state.encode_extension().unwrap()).unwrap();
        assert_eq!(resumed, state);
        let mut legacy_extension = state.encode_extension().unwrap();
        legacy_extension[8..16]
            .copy_from_slice(&crate::campaign_magic::legacy_identity().to_le_bytes());
        assert_eq!(
            State::decode_extension(State::default(), &legacy_extension).unwrap(),
            state
        );
        assert_eq!(
            u64::from_le_bytes(
                State::decode_extension(State::default(), &legacy_extension)
                    .unwrap()
                    .encode_extension()
                    .unwrap()[8..16]
                    .try_into()
                    .unwrap()
            ),
            crate::campaign_magic::identity()
        );
        assert!(resumed.interrupt());
        assert_eq!(resumed.cooldowns.remaining(Spell::CureII), 0);
        assert!(resumed
            .begin(Spell::Water, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert_eq!(mp, full - 24 - 5);
        for tick in 1..=30 {
            let impact = resumed.advance_tick().unwrap();
            assert_eq!(impact.is_some(), tick == 30);
        }
        assert!(resumed.resolve(true).unwrap());
        assert!(!resumed.resolve(true).unwrap());
        assert_eq!(resumed.cooldowns.remaining(Spell::Water), 144 - 30);
        resumed
            .validate_context(career, mp, true, Some(Opponent::Scout))
            .unwrap();
        assert!(std::panic::catch_unwind(|| resumed.encode()).is_err());
        let bytes = resumed.encode_extension().unwrap();
        for at in [0, 4, 8, 19, 95] {
            let mut b = bytes;
            b[at] ^= 128;
            assert!(
                State::decode_extension(State::default(), &b).is_err(),
                "offset {at}"
            );
        }
        let mut bad = bytes;
        bad[20..22].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode_extension(State::default(), &bad).is_err());
    }
    #[test]
    fn campaign_magic_adoption_preserves_known_legacy_spells_mp_and_numeric_cooldowns() {
        use crate::campaign::Campaign;
        let mut career = Career::start_campaign(Job::BlackMage, Campaign::SanDoria).unwrap();
        career
            .learn(
                SpellId::new(159).unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let mut state = State::default();
        let mut mp = crate::resources::caps(career).mp;
        let full = mp;
        state
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mp)
            .unwrap();
        assert_eq!(mp, full - 4);
        let old = state;
        assert!(state.adopt(career).is_err());
        assert_eq!(state, old);
        state.interrupt();
        assert!(state.adopt(career).unwrap());
        assert_eq!(state.cooldowns.remaining(Spell::Stone), 0);
        assert!(state.knows(career, Spell::Stone));
        assert_eq!(mp, full - 4);
        assert!(!state.adopt(career).unwrap());
        for _ in 0..120 {
            state.advance_tick().unwrap();
        }
        assert!(state
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert_eq!(mp, full - 4 - 4);
        assert_eq!(state.definition(Spell::Stone).casting_ticks, 30);
    }
    #[test]
    fn an_interrupted_cast_is_ready_again_and_the_next_one_resumes() {
        let career = learned(Job::RedMage);
        let mut mp = 40;
        let mut state = State::default();
        assert!(state.begin(Spell::Cure, None, career, &mut mp).unwrap());
        assert_eq!(mp, 32);
        for _ in 0..10 {
            assert!(state.advance_tick().unwrap().is_none());
        }
        assert!(state.interrupt());
        assert_eq!(state.cooldowns.remaining(Spell::Cure), 0);
        assert!(state
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert_eq!(mp, 28);
        let mut resumed = State::decode(&state.encode().unwrap()).unwrap();
        assert_eq!(resumed, state);
        for _ in 0..30 {
            assert_eq!(
                state.advance_tick().unwrap(),
                resumed.advance_tick().unwrap()
            );
        }
        assert_eq!(state.event(), Event::Pending);
        let pending = state;
        assert!(state.advance_tick().is_err());
        assert_eq!(state, pending);
        assert!(state.interrupt());
        assert!(!state.resolve(true).unwrap());
        assert!(resumed.resolve(true).unwrap());
        assert_eq!(resumed.event(), Event::Hit);
        assert!(!resumed.resolve(true).unwrap());
        assert_eq!(mp, 28);
    }
    #[test]
    fn costed_begin_and_hasted_tick_thread_earned_trait_modifiers() {
        let career = learned(Job::RedMage);
        let base_cost = Spell::Stone.definition().mp;
        let mut full = State::default();
        let mut mana = 40;
        assert!(full
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mana)
            .unwrap());
        assert_eq!(mana, 40 - base_cost);
        // Conserve MP pays half.
        let mut half = State::default();
        let mut mana = 40;
        assert!(half
            .begin_costed(Spell::Stone, Some(Opponent::Scout), career, &mut mana, 50)
            .unwrap());
        assert_eq!(mana, 40 - base_cost / 2);
        // Fast Cast completes in roughly half the base casting ticks.
        let base_ticks = Spell::Stone.definition().casting_ticks;
        let mut fast = State::default();
        let mut mana = 40;
        assert!(fast
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mana)
            .unwrap());
        let mut hasted = 0;
        for _ in 0..200 {
            hasted += 1;
            if fast.advance_tick_hasted(50).unwrap().is_some() {
                break;
            }
        }
        assert!(
            hasted <= base_ticks / 2 + 1,
            "hasted cast took {hasted} of {base_ticks}"
        );
        assert!(fast.resolve(true).unwrap(), "a shortened cast lands");
        assert_eq!(fast.event(), Event::Hit);
    }

    #[test]
    fn a_save_from_the_longer_elemental_timings_still_loads() {
        let older = crate::spell_power::older_cost(Spell::Stone as u16).unwrap();
        let recast = older.recast;
        assert_eq!((older.mp, older.cast, recast), (9, 90, 390));
        assert_eq!(crate::spell_power::older_cost(Spell::Cure as u16), None);
        let mut state = State {
            expanded: true,
            learned: 1u128 << Spell::Stone.index(),
            spell: Some(Spell::Stone),
            target: Some(Opponent::Scout),
            elapsed: Some(0),
            event: Event::Casting,
            ..State::default()
        };
        state.set_recast(Spell::Stone, 120);
        state.validate().unwrap();
        // Half cast, past the length it has now; it ends on the next tick.
        let mut old = state;
        old.elapsed = Some(45);
        old.set_recast(Spell::Stone, recast - 45);
        old.validate().unwrap();
        assert!(old.advance_tick().unwrap().is_some());
        assert!(old.resolve(true).unwrap());
        assert_eq!(old.remaining(Spell::Stone), recast - 46);
        old.validate().unwrap();
        // More than either timing allows is still refused.
        old.set_recast(Spell::Stone, recast + 1);
        assert!(old.validate().is_err());
        state.elapsed = Some(45);
        assert!(state.validate().is_err());
    }

    #[test]
    fn healing_resolution_is_once_and_does_not_block_another_spell() {
        let career = learned(Job::RedMage);
        let mut mana = 40;
        let mut state = State::default();
        assert!(state.begin(Spell::Cure, None, career, &mut mana).unwrap());
        for _ in 0..120 {
            state.advance_tick().unwrap();
        }
        assert!(state.resolve(true).unwrap());
        assert_eq!(state.event(), Event::Healed);
        assert!(!state.resolve(true).unwrap());
        assert_eq!(state.cooldowns.remaining(Spell::Cure), 180);
        assert!(state
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mana)
            .unwrap());
        assert_eq!(mana, 28);
        let mut unearned = State::default();
        unearned.cooldowns.start(Spell::Cure);
        assert!(unearned
            .validate_context(Career::start_real(Job::WhiteMage).unwrap(), 40, true, None)
            .is_err());
    }

    #[test]
    fn free_cast_resume_requires_saved_manafont_authorization() {
        let mut career = learned(Job::BlackMage);
        assert!(career.begin_manafont());
        for _ in 0..3599 {
            career.tick_abilities();
        }
        let mut state = State::default();
        let mut mp = 0;
        assert!(state
            .begin(Spell::Stone, Some(Opponent::Rival), career, &mut mp)
            .unwrap());
        for _ in 0..30 {
            career.tick_abilities();
            state.advance_tick().unwrap();
            state
                .validate_context(career, mp, true, Some(Opponent::Rival))
                .unwrap();
        }
        assert_eq!(career.manafont_remaining(), 0);
        assert_eq!(mp, 0);
        let resumed = State::decode(&state.encode().unwrap()).unwrap();
        assert_eq!(state, resumed);
        assert!(resumed
            .validate_context(career, mp, false, Some(Opponent::Rival))
            .is_err());
        assert!(resumed
            .validate_context(career, mp, true, Some(Opponent::Scout))
            .is_err());
        assert!(resumed
            .validate_context(learned(Job::BlackMage), mp, true, Some(Opponent::Rival))
            .is_err());
    }
    #[test]
    fn gates_are_atomic_and_codec_rejects_phase_and_namespace_corruption() {
        let career = learned(Job::RedMage);
        let mut state = State::default();
        let mut mp = 3;
        assert!(!state
            .begin(Spell::Stone, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert_eq!(state, State::default());
        assert_eq!(mp, 3);
        mp = 40;
        assert!(!state
            .begin(Spell::Cure, Some(Opponent::Scout), career, &mut mp)
            .unwrap());
        assert!(!state.begin(Spell::Stone, None, career, &mut mp).unwrap());
        assert!(!state
            .begin(
                Spell::Cure,
                None,
                Career::start_real(Job::WhiteMage).unwrap(),
                &mut mp
            )
            .unwrap());
        assert!(state.begin(Spell::Cure, None, career, &mut mp).unwrap());
        let bytes = state.encode().unwrap();
        for n in 0..bytes.len() {
            assert!(State::decode(&bytes[..n]).is_err());
        }
        for at in [0, 4, 16, 20, 22, 24, 25, 26, 28, 31] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(State::decode(&bad).is_err(), "offset {at}");
        }
        let mut legacy = bytes;
        legacy[20..22].copy_from_slice(&100u16.to_le_bytes());
        assert!(State::decode(&legacy).is_err());
        let mut oversized = bytes.to_vec();
        oversized.push(0);
        assert!(State::decode(&oversized).is_err());
        let before = state;
        assert!(state
            .validate_context(
                Career::start(Job::WhiteMage, crate::job_content::prototype().unwrap()),
                mp,
                true,
                None
            )
            .is_err());
        assert_eq!(before, state);
    }
}
