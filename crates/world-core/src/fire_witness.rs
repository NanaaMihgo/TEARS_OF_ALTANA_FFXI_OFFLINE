//! Authority-owned identity for one paid, ordinary Fire action.
//!
//! This component is not an admission policy: callers must retire it at each
//! actor-life boundary and persist it alongside authority state atomically.
//! Legacy saves decode as `None`, never as an inferred in-flight action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life {
    pub actor: u32,
    pub serial: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Casting,
    /// The authority actually cancelled this paid cast at this tick.
    Interrupted {
        tick: u64,
    },
    Result {
        tick: u64,
        amount: u16,
        hit: bool,
        effect_b: Option<crate::battle::EffectB>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub action: u64,
    pub area: u64,
    pub source: Life,
    pub target: Life,
    pub paid_tick: u64,
    pub mp_paid: u16,
    pub phase: Phase,
}
/// Counters are authority state and must survive cold Continue. A counter is
/// never inferred from current combat state or supplied by a presenter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    next: u64,
    area: u64,
    player: Option<Life>,
    creatures: Vec<Life>,
    defeated: Vec<u32>,
    uncertain: Vec<u32>,
    receipt: Option<Receipt>,
}
impl State {
    /// Drain centralized population mutations at an authority boundary. Any
    /// unrepresentable ordering or unknown actor drops admission rather than
    /// guessing a life. Gameplay population data is never changed here.
    pub fn observe_population(&mut self, population: &mut crate::area_combat::Population) {
        for (actor, events) in population.take_presentation_events() {
            if self.area == 0 {
                continue;
            }
            if self.creature_life(actor).is_none()
                || events & crate::area_combat::EVENT_AMBIGUOUS != 0
            {
                *self = self.without_admission();
                continue;
            }
            let result = (|| -> Result<(), &'static str> {
                if events & crate::area_combat::EVENT_RECREATE != 0 {
                    self.recreate(actor)?;
                }
                if events & crate::area_combat::EVENT_WON != 0 {
                    self.mark_defeated(actor)?;
                }
                if events & crate::area_combat::EVENT_AVAILABLE != 0 {
                    self.finish_respawn(actor)?;
                }
                Ok(())
            })();
            if result.is_err() {
                *self = self.without_admission();
            }
        }
    }
    pub fn validate_cast(&self, magic: crate::real_magic::State) -> Result<(), &'static str> {
        if self
            .receipt
            .is_some_and(|receipt| matches!(receipt.phase, Phase::Interrupted { .. }))
            && magic.cast().is_some()
        {
            return Err("interrupted Fire witness has a live cast");
        }
        if let Some(receipt) = self
            .receipt
            .filter(|receipt| receipt.phase == Phase::Casting)
        {
            let cast = magic.cast().ok_or("Fire witness lacks live cast")?;
            if cast.spell != crate::spellbook::Spell::Fire
                || cast.target != Some(crate::practice::Opponent::Area(receipt.target.actor))
            {
                return Err("Fire witness disagrees with live cast");
            }
        }
        Ok(())
    }
    pub fn validate_bound(
        &self,
        area: u64,
        population: &crate::area_combat::Population,
        now: u64,
    ) -> Result<(), &'static str> {
        self.validate(now)?;
        if self.area != 0
            && (self.area != area
                || !population.enabled()
                || !population
                    .ids()
                    .eq(self.creatures.iter().map(|life| life.actor)))
        {
            return Err("Fire witness population mismatch");
        }
        if self.defeated.iter().chain(&self.uncertain).any(|id| {
            population
                .remaining(*id)
                .is_none_or(|remaining| remaining == 0)
        }) {
            return Err("Fire unavailable life lacks a pending timer");
        }
        Ok(())
    }
    /// Structural validation; authority must additionally validate the area,
    /// actor census and action against its restored gameplay snapshot.
    pub fn validate(&self, now: u64) -> Result<(), &'static str> {
        if self.area == 0 {
            return if self.player.is_none()
                && self.creatures.is_empty()
                && self.defeated.is_empty()
                && self.uncertain.is_empty()
                && self.receipt.is_none()
            {
                Ok(())
            } else {
                Err("invalid disabled Fire witness")
            };
        }
        let player = self.player.ok_or("missing Fire player life")?;
        if player.actor != 0
            || player.serial == 0
            || player.serial > self.next
            || self.creatures.len() > crate::area::LEGACY_ACTORS
            || self.creatures.iter().any(|life| {
                life.actor == 0
                    || life.serial == 0
                    || life.serial > self.next
                    || life.serial == player.serial
            })
            || self.creatures.windows(2).any(|p| p[0].actor >= p[1].actor)
        {
            return Err("invalid Fire life census");
        }
        for (index, life) in self.creatures.iter().enumerate() {
            if self.creatures[..index]
                .iter()
                .any(|other| other.serial == life.serial)
            {
                return Err("duplicate Fire life serial");
            }
        }
        if self.defeated.windows(2).any(|p| p[0] >= p[1])
            || self
                .defeated
                .iter()
                .any(|id| self.creature_life(*id).is_none())
        {
            return Err("invalid Fire defeated census");
        }
        if self.uncertain.windows(2).any(|p| p[0] >= p[1])
            || self.uncertain.iter().any(|id| {
                self.creature_life(*id).is_none() || self.defeated.binary_search(id).is_ok()
            })
        {
            return Err("invalid Fire uncertainty census");
        }
        if let Some(r) = self.receipt {
            if r.action == 0
                || r.action > self.next
                || r.area != self.area
                || r.source != player
                || self.creature_life(r.target.actor) != Some(r.target)
                || self.uncertain.binary_search(&r.target.actor).is_ok()
                || r.paid_tick > now
                || r.action == player.serial
                || self.creatures.iter().any(|life| life.serial == r.action)
            {
                return Err("invalid Fire receipt");
            }
            if let Phase::Result { tick, .. } | Phase::Interrupted { tick } = r.phase {
                if tick < r.paid_tick || tick > now {
                    return Err("invalid Fire result tick");
                }
            }
        }
        Ok(())
    }
    pub fn receipt(&self) -> Option<Receipt> {
        self.receipt
    }
    pub fn area(&self) -> u64 {
        self.area
    }
    pub fn used(&self) -> bool {
        self.next != 0
    }
    /// Same-world journal monotonicity. A receipt may retire, but an already
    /// issued serial can never be reintroduced or rewritten as another life.
    pub fn retains_history(&self, before: &Self) -> bool {
        if self.next < before.next {
            return false;
        }
        if self.area != 0 {
            if before.area != 0 && self.area != before.area {
                return false;
            }
            let Some(player) = self.player else {
                return false;
            };
            if before
                .player
                .is_some_and(|old| player != old && player.serial <= before.next)
                || before.player.is_none() && player.serial <= before.next
            {
                return false;
            }
            for life in &self.creatures {
                match before.creature_life(life.actor) {
                    Some(old) if *life != old && life.serial <= before.next => return false,
                    None if life.serial <= before.next => return false,
                    _ => {}
                }
                if before.creature_life(life.actor) == Some(*life)
                    && ((before.defeated.binary_search(&life.actor).is_ok()
                        && self.defeated.binary_search(&life.actor).is_err())
                        || (before.uncertain.binary_search(&life.actor).is_ok()
                            && self.uncertain.binary_search(&life.actor).is_err()
                            && self.defeated.binary_search(&life.actor).is_err()))
                {
                    return false;
                }
            }
            if before.area != 0
                && (self.creatures.len() != before.creatures.len()
                    || self
                        .creatures
                        .iter()
                        .zip(&before.creatures)
                        .any(|(a, b)| a.actor != b.actor))
            {
                return false;
            }
        }
        match (before.receipt, self.receipt) {
            (_, None) => true,
            (None, Some(new)) => new.action > before.next,
            (Some(old), Some(new)) if old.action != new.action => new.action > before.next,
            (Some(old), Some(new)) => {
                old.area == new.area
                    && old.source == new.source
                    && old.target == new.target
                    && old.paid_tick == new.paid_tick
                    && old.mp_paid == new.mp_paid
                    && (old.phase == new.phase
                        || matches!(
                            (old.phase, new.phase),
                            (
                                Phase::Casting,
                                Phase::Result { .. } | Phase::Interrupted { .. }
                            )
                        ))
            }
        }
    }
    pub fn without_admission(&self) -> Self {
        Self {
            next: self.next,
            ..Self::default()
        }
    }
    /// Begin a new area/life lineage from an actual authority population.
    /// The caller must not invoke this to reconstruct a legacy active cast.
    pub fn begin_area(&mut self, area: u64, actor_ids: &[u32]) -> Result<(), &'static str> {
        if area == 0 || actor_ids.len() > crate::area::LEGACY_ACTORS {
            return Err("invalid Fire area population");
        }
        let mut ids = actor_ids.to_vec();
        ids.sort_unstable();
        if ids.contains(&0) || ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("invalid Fire actor IDs");
        }
        let mut next = self.clone();
        next.area = area;
        next.receipt = None;
        next.creatures.clear();
        next.defeated.clear();
        next.uncertain.clear();
        next.player = Some(Life {
            actor: 0,
            serial: next.issue()?,
        });
        for actor in ids {
            let serial = next.issue()?;
            next.creatures.push(Life { actor, serial });
        }
        *self = next;
        Ok(())
    }
    pub fn player_life(&self) -> Option<Life> {
        self.player
    }
    pub fn recreate_player(&mut self) -> Result<(), &'static str> {
        if self.player.is_none() {
            return Ok(());
        }
        let serial = self.issue()?;
        self.player = Some(Life { actor: 0, serial });
        self.retire();
        Ok(())
    }
    pub fn creature_life(&self, actor: u32) -> Option<Life> {
        self.creatures
            .binary_search_by_key(&actor, |life| life.actor)
            .ok()
            .map(|i| self.creatures[i])
    }
    /// Authority records a won combat outcome, not a generic recovery timer.
    pub fn mark_defeated(&mut self, actor: u32) -> Result<(), &'static str> {
        if self.creature_life(actor).is_none() {
            return Err("unknown Fire actor");
        }
        if let Err(index) = self.defeated.binary_search(&actor) {
            self.defeated.insert(index, actor);
        }
        if let Ok(index) = self.uncertain.binary_search(&actor) {
            self.uncertain.remove(index);
        }
        Ok(())
    }
    /// No historical outcome is inferred for an actor already unavailable
    /// when this ledger is adopted. Rebind conservatively on availability.
    pub fn mark_preexisting_unavailable(&mut self, actor: u32) -> Result<(), &'static str> {
        if self.creature_life(actor).is_none() || self.defeated.binary_search(&actor).is_ok() {
            return Err("invalid preexisting unavailable Fire actor");
        }
        if let Err(index) = self.uncertain.binary_search(&actor) {
            self.uncertain.insert(index, actor);
        }
        Ok(())
    }
    /// Won actors respawn; pre-adoption unknowns get a conservative new
    /// binding on availability without asserting their original outcome.
    pub fn finish_respawn(&mut self, actor: u32) -> Result<Option<Life>, &'static str> {
        if self.defeated.binary_search(&actor).is_err()
            && self.uncertain.binary_search(&actor).is_err()
        {
            return Ok(None);
        }
        if let Some(old) = self.creature_life(actor) {
            self.retire_life(old);
        }
        let mut next = self.clone();
        let life = next.recreate(actor)?;
        *self = next;
        Ok(Some(life))
    }
    /// Call only at an actual recreation, not merely on defeat. The old
    /// receipt is retired atomically with the replacement life.
    pub fn recreate(&mut self, actor: u32) -> Result<Life, &'static str> {
        let index = self
            .creatures
            .binary_search_by_key(&actor, |life| life.actor)
            .map_err(|_| "unknown Fire actor")?;
        let mut next = self.clone();
        let old = next.creatures[index];
        // A failed new serial must still revoke the stale presentation proof.
        self.retire_life(old);
        if let Ok(defeated_index) = next.defeated.binary_search(&actor) {
            next.defeated.remove(defeated_index);
        }
        if let Ok(index) = next.uncertain.binary_search(&actor) {
            next.uncertain.remove(index);
        }
        let life = Life {
            actor,
            serial: next.issue()?,
        };
        next.creatures[index] = life;
        next.retire_life(old);
        *self = next;
        Ok(life)
    }
    fn issue(&mut self) -> Result<u64, &'static str> {
        self.next = self
            .next
            .checked_add(1)
            .ok_or("Fire witness serial exhausted")?;
        Ok(self.next)
    }
    /// Call only as part of the authority transaction which accepted the paid
    /// cast, after binding both actor lives. Caller supplies no viewer identity.
    pub fn accept(
        &mut self,
        area: u64,
        source: Life,
        target: Life,
        paid_tick: u64,
        mp_paid: u16,
    ) -> Result<Receipt, &'static str> {
        if area == 0
            || area != self.area
            || self.player != Some(source)
            || self.creature_life(target.actor) != Some(target)
            || self.defeated.binary_search(&target.actor).is_ok()
            || self.uncertain.binary_search(&target.actor).is_ok()
        {
            return Err("invalid Fire life binding");
        }
        let action = self.issue()?;
        let receipt = Receipt {
            action,
            area,
            source,
            target,
            paid_tick,
            mp_paid,
            phase: Phase::Casting,
        };
        self.receipt = Some(receipt);
        Ok(receipt)
    }
    pub fn finish(
        &mut self,
        action: u64,
        tick: u64,
        amount: u16,
        hit: bool,
        effect_b: Option<crate::battle::EffectB>,
    ) -> Result<(), &'static str> {
        let r = self.receipt.as_mut().ok_or("missing Fire witness")?;
        if r.action != action || tick < r.paid_tick || r.phase != Phase::Casting {
            return Err("mismatched Fire result");
        }
        r.phase = Phase::Result {
            tick,
            amount,
            hit,
            effect_b,
        };
        Ok(())
    }
    /// Record only the authority's observed cancellation of this exact cast.
    pub fn interrupt(&mut self, action: u64, tick: u64) -> Result<(), &'static str> {
        let r = self.receipt.as_mut().ok_or("missing Fire witness")?;
        if r.action != action || tick < r.paid_tick || r.phase != Phase::Casting {
            return Err("mismatched Fire interruption");
        }
        r.phase = Phase::Interrupted { tick };
        Ok(())
    }
    pub fn retire(&mut self) {
        self.receipt = None;
    }
    pub fn retire_life(&mut self, life: Life) {
        if self
            .receipt
            .is_some_and(|r| r.source == life || r.target == life)
        {
            self.retire();
        }
    }
}
/// Fixed-size extension, carried only in the new conditional save schema.
/// All unused bytes must be zero. Host snapshot validation supplies `now`.
pub const RECORD_SIZE: usize = 64 + crate::area::LEGACY_ACTORS * 13 + 64;
impl State {
    pub fn encode(&self, now: u64) -> Result<[u8; RECORD_SIZE], &'static str> {
        self.validate(now)?;
        let mut out = [0u8; RECORD_SIZE];
        if !self.used() {
            return Ok(out);
        }
        let interrupted = self
            .receipt
            .is_some_and(|r| matches!(r.phase, Phase::Interrupted { .. }));
        out[..8].copy_from_slice(if interrupted {
            b"FWIT0002"
        } else {
            b"FWIT0001"
        });
        out[8..16].copy_from_slice(&self.next.to_le_bytes());
        out[16..24].copy_from_slice(&self.area.to_le_bytes());
        out[24..32].copy_from_slice(&self.player.map_or(0, |p| p.serial).to_le_bytes());
        out[32..34].copy_from_slice(&(self.creatures.len() as u16).to_le_bytes());
        for (i, life) in self.creatures.iter().enumerate() {
            let at = 64 + i * 13;
            out[at..at + 4].copy_from_slice(&life.actor.to_le_bytes());
            out[at + 4..at + 12].copy_from_slice(&life.serial.to_le_bytes());
            out[at + 12] = if self.defeated.binary_search(&life.actor).is_ok() {
                1
            } else if self.uncertain.binary_search(&life.actor).is_ok() {
                2
            } else {
                0
            };
        }
        if let Some(r) = self.receipt {
            let at = 64 + crate::area::LEGACY_ACTORS * 13;
            out[at] = 1;
            out[at + 8..at + 16].copy_from_slice(&r.action.to_le_bytes());
            out[at + 16..at + 20].copy_from_slice(&r.target.actor.to_le_bytes());
            out[at + 20..at + 28].copy_from_slice(&r.target.serial.to_le_bytes());
            out[at + 28..at + 36].copy_from_slice(&r.paid_tick.to_le_bytes());
            out[at + 46..at + 48].copy_from_slice(&r.mp_paid.to_le_bytes());
            if let Phase::Interrupted { tick } = r.phase {
                out[at + 1] = 2;
                out[at + 36..at + 44].copy_from_slice(&tick.to_le_bytes());
            }
            if let Phase::Result {
                tick,
                amount,
                hit,
                effect_b,
            } = r.phase
            {
                out[at + 1] = 1;
                out[at + 2] = u8::from(hit);
                out[at + 36..at + 44].copy_from_slice(&tick.to_le_bytes());
                out[at + 44..at + 46].copy_from_slice(&amount.to_le_bytes());
                if let Some(effect) = effect_b {
                    out[at + 3] = match effect.origin() {
                        crate::battle::EffectBOrigin::AcceptedNativeField => 1,
                        crate::battle::EffectBOrigin::EngineAuthored => 2,
                    };
                    out[at + 4] = effect.value();
                }
            }
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8], now: u64) -> Result<Self, &'static str> {
        if bytes.len() != RECORD_SIZE {
            return Err("invalid Fire witness extent");
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..8] != b"FWIT0001" && &bytes[..8] != b"FWIT0002" {
            return Err("invalid Fire witness version");
        }
        let u64_at = |at| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        let u32_at = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let next = u64_at(8);
        let area = u64_at(16);
        let player = (area != 0).then_some(Life {
            actor: 0,
            serial: u64_at(24),
        });
        let count = usize::from(u16::from_le_bytes(bytes[32..34].try_into().unwrap()));
        if count > crate::area::LEGACY_ACTORS {
            return Err("invalid Fire actor count");
        }
        let mut creatures = Vec::with_capacity(count);
        let mut defeated = Vec::new();
        let mut uncertain = Vec::new();
        for i in 0..count {
            let at = 64 + i * 13;
            creatures.push(Life {
                actor: u32_at(at),
                serial: u64_at(at + 4),
            });
            match bytes[at + 12] {
                0 => {}
                1 => defeated.push(u32_at(at)),
                2 => uncertain.push(u32_at(at)),
                _ => return Err("invalid Fire actor state"),
            }
        }
        let at = 64 + crate::area::LEGACY_ACTORS * 13;
        let receipt = match bytes[at] {
            0 => None,
            1 => {
                let target = Life {
                    actor: u32_at(at + 16),
                    serial: u64_at(at + 20),
                };
                let phase = match bytes[at + 1] {
                    0 => Phase::Casting,
                    1 => {
                        let hit = match bytes[at + 2] {
                            0 => false,
                            1 => true,
                            _ => return Err("invalid Fire hit"),
                        };
                        let effect_b = match bytes[at + 3] {
                            0 => None,
                            1 | 2 => {
                                let origin = if bytes[at + 3] == 1 {
                                    crate::battle::EffectBOrigin::AcceptedNativeField
                                } else {
                                    crate::battle::EffectBOrigin::EngineAuthored
                                };
                                Some(
                                    crate::battle::EffectB::new(bytes[at + 4], origin)
                                        .map_err(|_| "invalid Fire effect")?,
                                )
                            }
                            _ => return Err("invalid Fire effect origin"),
                        };
                        Phase::Result {
                            tick: u64_at(at + 36),
                            amount: u16::from_le_bytes(bytes[at + 44..at + 46].try_into().unwrap()),
                            hit,
                            effect_b,
                        }
                    }
                    2 if &bytes[..8] == b"FWIT0002" => Phase::Interrupted {
                        tick: u64_at(at + 36),
                    },
                    _ => return Err("invalid Fire phase"),
                };
                Some(Receipt {
                    action: u64_at(at + 8),
                    area,
                    source: player.ok_or("Fire receipt without player")?,
                    target,
                    paid_tick: u64_at(at + 28),
                    mp_paid: u16::from_le_bytes(bytes[at + 46..at + 48].try_into().unwrap()),
                    phase,
                })
            }
            _ => return Err("invalid Fire receipt flag"),
        };
        let state = Self {
            next,
            area,
            player,
            creatures,
            defeated,
            uncertain,
            receipt,
        };
        state.validate(now)?;
        // Canonical re-encoding rejects every reserved byte, unused actor row,
        // and inconsistent optional-effect field without duplicating parsing.
        if state.encode(now)?.as_slice() != bytes {
            return Err("noncanonical Fire witness");
        }
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_receipt_roundtrips_without_rewriting_prior_versions() {
        let mut state = State::default();
        state.begin_area(8, &[7]).unwrap();
        let player = state.player_life().unwrap();
        let target = state.creature_life(7).unwrap();
        let receipt = state.accept(8, player, target, 10, 9).unwrap();
        let casting = state.clone();
        assert_eq!(&state.encode(10).unwrap()[..8], b"FWIT0001");
        assert!(state.interrupt(receipt.action + 1, 11).is_err());
        assert!(state.interrupt(receipt.action, 9).is_err());
        assert_eq!(state, casting);
        state.interrupt(receipt.action, 11).unwrap();
        assert!(state.retains_history(&casting));
        assert!(!casting.retains_history(&state));
        assert!(state.finish(receipt.action, 12, 1, true, None).is_err());
        let bytes = state.encode(11).unwrap();
        assert_eq!(&bytes[..8], b"FWIT0002");
        assert_eq!(State::decode(&bytes, 11).unwrap(), state);
        let mut bad = bytes;
        bad[7] = b'1';
        assert!(State::decode(&bad, 11).is_err());
        assert!(State::decode(&bytes, 10).is_err());
        state.recreate(7).unwrap();
        assert!(state.receipt().is_none());
    }
    #[test]
    fn distinct_action_receipts_and_actor_retirement_are_explicit() {
        let mut state = State::default();
        state.begin_area(8, &[7]).unwrap();
        let player = state.player_life().unwrap();
        let monster = state.creature_life(7).unwrap();
        let a = state.accept(8, player, monster, 10, 9).unwrap();
        let casting = state.clone();
        assert!(state.finish(a.action, 9, 3, true, None).is_err());
        state.finish(a.action, 11, 3, true, None).unwrap();
        assert!(state.retains_history(&casting));
        assert!(
            !casting.retains_history(&state),
            "result cannot rewind to casting"
        );
        let mut forged = state.clone();
        forged.receipt.as_mut().unwrap().mp_paid += 1;
        assert!(
            !forged.retains_history(&state),
            "same action cannot rewrite payment"
        );
        assert!(state.finish(a.action, 12, 3, true, None).is_err());
        assert!(state.finish_respawn(7).unwrap().is_none());
        state.mark_defeated(7).unwrap();
        let mut erased = state.clone();
        erased.defeated.clear();
        assert!(
            !erased.retains_history(&state),
            "same life cannot erase defeated marker"
        );
        let saved = state.encode(11).unwrap();
        state = State::decode(&saved, 11).unwrap();
        let replacement = state.finish_respawn(7).unwrap().unwrap();
        assert!(state.receipt().is_none());
        assert_ne!(monster, replacement);
        assert!(state.accept(8, player, monster, 12, 9).is_err());
        let b = state.accept(8, player, replacement, 12, 9).unwrap();
        assert!(b.action > a.action);
        let encoded = state.encode(12).unwrap();
        assert_eq!(State::decode(&encoded, 12).unwrap(), state);
        let before_arrival = state.clone();
        let mut arrival = state.clone();
        arrival.recreate_player().unwrap();
        assert_ne!(arrival.player_life(), Some(player));
        assert!(arrival.receipt().is_none());
        assert!(arrival.retains_history(&before_arrival));
        assert!(!before_arrival.retains_history(&arrival));
        let mut corrupt = encoded;
        corrupt[35] = 1;
        assert!(State::decode(&corrupt, 12).is_err());
        let mut forged = encoded;
        let receipt = 64 + crate::area::LEGACY_ACTORS * 13;
        forged[receipt + 20..receipt + 28].copy_from_slice(&monster.serial.to_le_bytes());
        assert!(
            State::decode(&forged, 12).is_err(),
            "old target life must not rebind"
        );
        let mut dormant = state.without_admission();
        let saved = dormant.encode(12).unwrap();
        dormant = State::decode(&saved, 12).unwrap();
        assert!(dormant.receipt().is_none());
        dormant.begin_area(8, &[7]).unwrap();
        assert!(dormant.player_life().unwrap().serial > b.action);
    }
    #[test]
    fn unrelated_preexisting_unavailability_keeps_new_target_and_unknown_is_retained() {
        let mut state = State::default();
        state.begin_area(8, &[7, 8, 9]).unwrap();
        state.mark_preexisting_unavailable(8).unwrap();
        let player = state.player_life().unwrap();
        let target = state.creature_life(7).unwrap();
        let unknown = state.creature_life(8).unwrap();
        let known_recovery = state.creature_life(9).unwrap();
        let receipt = state.accept(8, player, target, 10, 9).unwrap();
        assert!(state.accept(8, player, unknown, 10, 9).is_err());
        let mut forged = state.clone();
        forged.uncertain.clear();
        assert!(!forged.retains_history(&state));
        let bytes = state.encode(10).unwrap();
        state = State::decode(&bytes, 10).unwrap();
        assert!(state.finish_respawn(9).unwrap().is_none());
        assert_eq!(state.creature_life(9), Some(known_recovery));
        assert_ne!(state.finish_respawn(8).unwrap(), Some(unknown));
        assert_eq!(state.receipt(), Some(receipt));
    }
}
