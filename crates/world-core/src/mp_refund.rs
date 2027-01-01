//! The MP of an interrupted cast (tester: "interruptions should not eat MP").
//!
//! The original client charges a spell when it completes, so an interrupted
//! cast costs nothing. The engine charges it when casting begins (its cost
//! then is certain through the cast) and gives the MP back when the cast is
//! interrupted: every casting record puts what it returns in an [`Amount`]
//! and the authority pays them out once a tick, up to the maximum. The
//! recast, which also starts with the cast, is cleared by the record that
//! holds it (tester: "spells are incurring their cooldown when interrupted").
//!
//! Until then the payment is only set aside. Everything a player reads shows
//! the MP with it ([`crate::authority::State::mana`]), so the MP falls when
//! the spell completes, as on the original client.

/// A transient MP amount. It is no part of a save, so two records that
/// differ only in it are equal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Amount(u16);
impl PartialEq for Amount {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Amount {}
impl Amount {
    pub fn get(self) -> u16 {
        self.0
    }
    pub fn set(&mut self, mp: u16) {
        self.0 = mp;
    }
    pub fn add(&mut self, mp: u16) {
        self.0 = self.0.saturating_add(mp);
    }
    /// The amount, leaving none.
    pub fn take(&mut self) -> u16 {
        std::mem::take(&mut self.0)
    }
}
