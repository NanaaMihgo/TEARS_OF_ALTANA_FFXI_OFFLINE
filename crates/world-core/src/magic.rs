//! Authored timed spells and bounded mana, not retail magic rules.
use crate::practice::Opponent;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Event {
    Ready = 0,
    Casting = 1,
    Restored = 2,
    Interrupted = 3,
    Struck = 4,
    Fizzled = 5,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum Spell {
    #[default]
    Restore = 0,
    Spark = 1,
    Mend = 100,
    Ember = 101,
}
impl Spell {
    pub fn healing(self) -> bool {
        matches!(self, Self::Restore | Self::Mend)
    }
    pub fn career_key(self) -> Option<crate::jobs::SpellId> {
        match self {
            Self::Mend => Some(crate::job_content::StarterScroll::Healing.spell()),
            Self::Ember => Some(crate::job_content::StarterScroll::Elemental.spell()),
            _ => None,
        }
    }
    pub fn from_scroll(scroll: crate::job_content::StarterScroll) -> Self {
        match scroll {
            crate::job_content::StarterScroll::Healing => Self::Mend,
            crate::job_content::StarterScroll::Elemental => Self::Ember,
        }
    }

    pub fn duration(self) -> u16 {
        match self {
            Self::Restore => 45,
            Self::Spark => 60,
            Self::Mend => 60,
            Self::Ember => 90,
        }
    }
    pub fn cost(self) -> u16 {
        match self {
            Self::Restore => 10,
            Self::Spark => 15,
            Self::Mend => 8,
            Self::Ember => 12,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Restore => "Restore",
            Self::Spark => "Spark",
            Self::Mend => "Mend",
            Self::Ember => "Ember",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Magic {
    pub mana: u16,
    pub casting: Option<u16>,
    pub cooldown: u16,
    regen: u16,
    free_cast: bool,
    pub event: Event,
    pub spell: Spell,
    pub target: Option<Opponent>,
    /// What the last cast paid, and what interrupted casts are owed
    /// (`crate::mp_refund`).
    paid: crate::mp_refund::Amount,
    owed: crate::mp_refund::Amount,
}
impl Default for Magic {
    fn default() -> Self {
        Self {
            mana: 40,
            casting: None,
            cooldown: 0,
            regen: 0,
            free_cast: false,
            event: Event::Ready,
            spell: Spell::Restore,
            target: None,
            paid: Default::default(),
            owed: Default::default(),
        }
    }
}
impl Magic {
    pub fn validate(self) -> Result<(), String> {
        self.validate_for_cap(40)
    }
    pub fn validate_for_cap(self, cap: u16) -> Result<(), String> {
        if cap > crate::resources::MAX_RESOURCE
            || self.mana > cap
            || self.cooldown > 180
            || self.regen >= 120
            || self.spell.healing() != self.target.is_none()
            || (self.event == Event::Restored && !self.spell.healing())
            || (matches!(self.event, Event::Struck | Event::Fizzled) && self.spell.healing())
            || self.casting.is_some_and(|n| {
                n >= self.spell.duration()
                    || self.cooldown != 180 - n
                    || (!self.free_cast && self.mana.saturating_add(self.spell.cost()) > cap)
                    || self.regen != 0
                    || self.event != Event::Casting
            })
            || (self.casting.is_none() && (self.event == Event::Casting || self.free_cast))
            || (self.free_cast && self.spell.career_key().is_none())
        {
            return Err("Invalid saved mana/cast/timing.".into());
        }
        Ok(())
    }
    pub fn validate_context(
        self,
        role: crate::roles::Role,
        health: crate::health::Health,
        round: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        if self.spell.career_key().is_some() || self.free_cast {
            return Err("Job spell requires career validation.".into());
        }
        self.validate_cast_context(
            role.can_restore(),
            health,
            round,
            crate::resources::Caps::LEGACY,
        )
    }
    pub fn validate_career_context(
        self,
        role: crate::roles::Role,
        career: crate::jobs::Career,
        health: crate::health::Health,
        round: Option<crate::practice::Round>,
        caps: crate::resources::Caps,
    ) -> Result<(), String> {
        career.validate(crate::job_content::rules_for(career)?)?;
        if self.free_cast && !career.authorizes_free_cast(self.casting.unwrap_or(0)) {
            return Err("Saved free cast lacks Manafont authorization.".into());
        }
        let authorized = if let Some(key) = self.spell.career_key() {
            if career.main().is_none() || !career.knows(key) {
                return Err("Saved job spell is not learned by this career.".into());
            }
            career.can_cast(key, crate::job_content::rules_for(career)?)?
        } else {
            role.can_restore() && career.training_actions_allowed()
        };
        self.validate_cast_context(authorized, health, round, caps)
    }
    fn validate_cast_context(
        self,
        authorized: bool,
        health: crate::health::Health,
        round: Option<crate::practice::Round>,
        caps: crate::resources::Caps,
    ) -> Result<(), String> {
        self.validate_for_cap(caps.mp)?;
        if self.casting.is_some()
            && (!authorized
                || health.hp == 0
                || round.is_some_and(|r| r.player_swing.is_some())
                || (self.spell.healing() && health.hp == caps.hp)
                || (!self.spell.healing()
                    && round.is_none_or(|r| !r.active() || Some(r.opponent) != self.target)))
        {
            return Err("Saved cast has incompatible health/role/target/swing.".into());
        }
        Ok(())
    }
    pub fn begin(&mut self) -> bool {
        self.begin_spell(Spell::Restore, None)
    }
    pub fn begin_spell(&mut self, spell: Spell, target: Option<Opponent>) -> bool {
        self.begin_with_cost(spell, target, false)
    }
    pub(crate) fn begin_with_cost(
        &mut self,
        spell: Spell,
        target: Option<Opponent>,
        free: bool,
    ) -> bool {
        if (free && spell.career_key().is_none())
            || (!free && self.mana < spell.cost())
            || self.cooldown != 0
            || self.casting.is_some()
            || spell.healing() != target.is_none()
        {
            return false;
        }
        self.paid.set(if free { 0 } else { spell.cost() });
        self.mana -= self.paid.get();
        self.free_cast = free;
        self.casting = Some(0);
        self.cooldown = 180;
        self.regen = 0;
        self.event = Event::Casting;
        self.spell = spell;
        self.target = target;
        true
    }
    /// The MP set aside for the cast in progress (`crate::mp_refund`).
    pub(crate) fn set_aside(&self) -> u16 {
        match (self.casting, self.paid.get()) {
            (None, _) => 0,
            // A cast continued from a save knows its spell, not its price.
            (_, 0) if !self.free_cast => self.spell.cost(),
            (_, paid) => paid,
        }
    }
    /// MP to give back at the next settlement (an interrupted cast's).
    pub(crate) fn owe(&mut self, mp: u16) {
        self.owed.add(mp);
    }
    pub(crate) fn take_owed(&mut self) -> u16 {
        self.owed.take()
    }
    /// Give back what the last cast paid (once): its interruption.
    pub(crate) fn return_payment(&mut self) {
        let paid = self.paid.take();
        self.owed.add(paid);
    }
    pub fn interrupt(&mut self) {
        if self.casting.take().is_some() {
            // A cast continued from a save knows its spell, not its price.
            if self.paid.get() == 0 && !self.free_cast {
                self.paid.set(self.spell.cost());
            }
            self.return_payment();
            self.event = Event::Interrupted;
            self.free_cast = false;
            self.regen = 0;
        }
    }
    /// Returns completion; host resolves the bound spell after incoming combat damage.
    pub fn tick(&mut self, fighting: bool) -> bool {
        self.tick_with_rest(fighting, false)
    }
    /// Safe content adoption clears prototype spell history, preserving resources/timers.
    pub(crate) fn clear_prototype_history(&mut self) {
        self.casting = None;
        self.free_cast = false;
        self.event = Event::Ready;
        self.spell = Spell::Restore;
        self.target = None;
    }
    /// Preserve spell event/cooldown; safe job changes happen outside casting.
    pub fn clamp_to_cap(&mut self, cap: u16) {
        self.mana = self.mana.min(cap);
        if self.mana == cap {
            self.regen = 0;
        }
    }
    pub fn recover_rest(&mut self) {
        self.recover_rest_for_cap(40);
    }
    pub fn recover_rest_for_cap(&mut self, cap: u16) {
        self.recover_rest_amount(crate::health::REST_FIRST_PULSE, cap);
    }
    /// One rest pulse's MP (it climbs with the HP pulse).
    pub fn recover_rest_amount(&mut self, amount: u16, cap: u16) {
        self.mana = self.mana.saturating_add(amount).min(cap);
        self.regen = 0;
    }
    pub fn tick_with_rest(&mut self, fighting: bool, resting: bool) -> bool {
        self.tick_for_cap(fighting, resting, 40)
    }
    pub fn tick_for_cap(&mut self, fighting: bool, resting: bool, cap: u16) -> bool {
        self.cooldown = self.cooldown.saturating_sub(1);
        if let Some(n) = &mut self.casting {
            *n += 1;
            if *n == self.spell.duration() {
                self.casting = None;
                self.free_cast = false;
                return true;
            }
            return false;
        }
        if fighting || resting {
            self.regen = 0;
        } else if self.mana < cap {
            self.regen += 1;
            if self.regen == 120 {
                self.mana += 1;
                self.regen = 0;
            }
        } else {
            self.regen = 0;
        }
        false
    }
    pub fn label(self) -> String {
        self.label_actions(false)
    }
    pub fn label_actions(self, learned: bool) -> String {
        self.label_for_cap(learned, 40)
    }
    pub fn label_for_cap(self, learned: bool, cap: u16) -> String {
        if let Some(n) = self.casting {
            format!(
                "MP {}/{cap} | {} casting {:.2}/{:.2}s",
                self.mana,
                self.spell.label(),
                f32::from(n) / 60.,
                f32::from(self.spell.duration()) / 60.
            )
        } else {
            format!(
                "MP {}/{cap} | {} | CD {:.1}s | {}",
                self.mana,
                if learned {
                    "2 Mend | 4 Ember"
                } else {
                    "2 Restore | 4 Spark"
                },
                f32::from(self.cooldown) / 60.,
                match self.event {
                    Event::Ready => "Ready",
                    Event::Casting => "Casting",
                    Event::Restored => "Restored HP",
                    Event::Interrupted => "Interrupted",
                    Event::Struck =>
                        if self.spell == Spell::Spark {
                            "Spark hit"
                        } else {
                            "Ember hit"
                        },
                    Event::Fizzled =>
                        if self.spell == Spell::Spark {
                            "Spark missed"
                        } else {
                            "Ember missed"
                        },
                }
            )
        }
    }
    pub fn encode(self) -> [u8; 16] {
        let mut b = [0; 16];
        for (i, v) in [
            self.mana,
            self.casting.unwrap_or(u16::MAX),
            self.cooldown,
            self.regen,
            self.event as u16,
            self.spell as u16,
            self.target.map_or(0, |t| t.tag() + 1),
            u16::from(self.free_cast),
        ]
        .into_iter()
        .enumerate()
        {
            b[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
    pub fn decode_legacy(b: &[u8]) -> Result<Self, String> {
        if b.len() != 16
            || b[10..] != [0; 6]
            || u16::from_le_bytes(b[8..10].try_into().unwrap()) > 3
        {
            return Err("Legacy magic contains future spell fields.".into());
        }
        Self::decode(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_for_cap(b, 40)
    }
    pub fn decode_for_cap(b: &[u8], cap: u16) -> Result<Self, String> {
        Self::decode_with_area(b, cap, 0)
    }
    pub fn decode_with_area(b: &[u8], cap: u16, id: u32) -> Result<Self, String> {
        if b.len() != 16 || u16::from_le_bytes(b[14..16].try_into().unwrap()) > 1 {
            return Err("Invalid magic record size/reserved bytes.".into());
        }
        let v = |i: usize| u16::from_le_bytes(b[i * 2..i * 2 + 2].try_into().unwrap());
        let m = Self {
            paid: Default::default(),
            owed: Default::default(),
            mana: v(0),
            free_cast: v(7) == 1,
            casting: if v(1) == u16::MAX { None } else { Some(v(1)) },
            cooldown: v(2),
            regen: v(3),
            event: match v(4) {
                0 => Event::Ready,
                1 => Event::Casting,
                2 => Event::Restored,
                3 => Event::Interrupted,
                4 => Event::Struck,
                5 => Event::Fizzled,
                _ => return Err("Unknown magic event.".into()),
            },
            spell: match v(5) {
                0 => Spell::Restore,
                1 => Spell::Spark,
                100 => Spell::Mend,
                101 => Spell::Ember,
                _ => return Err("Unknown saved spell.".into()),
            },
            target: match v(6) {
                0 => None,
                1 => Some(Opponent::Scout),
                2 => Some(Opponent::Rival),
                3 if id > 3 => Some(Opponent::Area(id)),
                _ => return Err("Unknown saved spell target.".into()),
            },
        };
        if m.target.map_or(0, Opponent::area_id) != id {
            return Err("Invalid saved spell actor identity.".into());
        }
        m.validate_for_cap(cap)?;
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mana_bounds_cooldown_and_regeneration_are_canonical() {
        let mut m = Magic::default();
        assert!(m.begin());
        assert!(!m.begin());
        for _ in 0..44 {
            assert!(!m.tick(true));
            assert_eq!(Magic::decode(&m.encode()).unwrap(), m);
        }
        assert!(m.tick(true));
        m.event = Event::Restored;
        assert_eq!(m.mana, 30);
        for _ in 0..120 {
            m.tick(false);
        }
        assert_eq!(m.mana, 31);
        for _ in 0..15 {
            m.tick(true);
        }
        assert!(m.begin());
        m.interrupt();
        assert_eq!(m.mana, 21);
        m.mana = 9;
        m.cooldown = 0;
        assert!(!m.begin());
        let mut bad = Magic::default().encode();
        bad[10] = 1;
        assert!(Magic::decode(&bad).is_err());
    }
}
