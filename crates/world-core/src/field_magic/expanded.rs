//! Checked ordinary-caster capacity. This domain adds storage, not additional
//! caster definitions, MP sources, recipient kinds, RNG or runtime admission.
use super::{Caster, Context, Event, Round, Spell, State, MAX_CASTERS};
use std::sync::Arc;

pub const CAPACITY: usize = 128;
pub const EXTRA: usize = CAPACITY - MAX_CASTERS;
pub const RECORD_SIZE: usize = 2_872;
const HEADER: usize = 64;
const ROW_SIZE: usize = 24;
const MAGIC: &[u8; 8] = b"FFXINFX1";
const POLICY: &str = "field-magic-overflow-v1:legacy11-authoritative:117x24-plus64:128-native:original-eligibility-MP100:complete-checked-prepare:no-refill-no-migration:no-RNG:captured-target0-6:original-payment-rotation-delay-cancel:context-preflight:used-history-COW";
pub fn identity() -> u64 {
    crate::area::fingerprint(&[POLICY.as_bytes(), &super::identity().to_le_bytes()].concat())
}
pub fn validate_definition() -> Result<(), String> {
    super::validate_definition()?;
    if MAX_CASTERS != 11 || EXTRA != 117 || HEADER + EXTRA * ROW_SIZE != RECORD_SIZE {
        return Err("Ordinary caster overflow dimensions differ from policy".into());
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Data {
    used: bool,
    casters: [Caster; EXTRA],
}
impl Default for Data {
    fn default() -> Self {
        Self {
            used: false,
            casters: [Caster::default(); EXTRA],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
fn one(caster: Caster) -> State {
    let mut s = State {
        enabled: true,
        ..Default::default()
    };
    s.casters[0] = caster;
    s
}
fn canonical_row(c: Caster) -> bool {
    if c.id == 0 {
        return c == Caster::default();
    }
    c.mp <= super::MP
        && c.hp > 0
        && c.hp <= crate::resources::MAX_RESOURCE
        && c.delay <= 180
        && c.target < 7
        && c.recasts[0] <= Spell::Poison.definition().recast_ticks
        && c.recasts[1] <= Spell::Blind.definition().recast_ticks
        && match c.spell {
            None => c.elapsed == 0 && c.target == 0,
            Some(s) => {
                [Spell::Poison, Spell::Blind].contains(&s)
                    && c.elapsed < s.definition().casting_ticks
                    && c.next_blind == (s == Spell::Poison)
                    && c.delay == 0
                    && c.recasts[super::index(s)] == s.definition().recast_ticks - c.elapsed
            }
        }
}
fn ordered(rows: impl Iterator<Item = Caster>) -> bool {
    let mut prior = 0;
    let mut empty = false;
    for c in rows {
        if !canonical_row(c) {
            return false;
        }
        if c.id == 0 {
            empty = true;
        } else if empty || c.id <= prior {
            return false;
        } else {
            prior = c.id;
        }
    }
    true
}
fn owners(rounds: &[Option<Round>]) -> Result<Vec<Round>, String> {
    let actual: Vec<_> = rounds.iter().flatten().copied().collect();
    if actual.len() > CAPACITY {
        return Err("Ordinary caster owner union exceeds128 native bodies".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for r in &actual {
        if !matches!(r.opponent, crate::practice::Opponent::Area(_))
            || !ids.insert(r.opponent.npc_id())
        {
            return Err("Ordinary caster contexts require unique native owners".into());
        }
        r.validate_for_cap(crate::resources::MAX_RESOURCE)?;
        crate::enemies::builtin()?.resolve(
            r.enemy_reference()
                .ok_or("Ordinary caster owner lacks actual definition")?,
        )?;
    }
    Ok(actual)
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.data.used
    }
    pub fn is_empty(&self) -> bool {
        self.data.casters.iter().all(|c| c.id == 0)
    }
    pub fn count(&self) -> usize {
        self.data.casters.iter().filter(|c| c.id != 0).count()
    }
    pub fn enabled(&self, legacy: &State) -> bool {
        legacy.enabled()
    }
    pub fn ids(&self, legacy: &State) -> Vec<u32> {
        legacy
            .ids()
            .chain(self.data.casters.iter().filter(|c| c.id != 0).map(|c| c.id))
            .collect()
    }
    fn structural(&self, legacy: &State) -> Result<(), String> {
        if !legacy.enabled && *legacy != State::default()
            || !self.used() && *self.data != Data::default()
            || self.used() && !legacy.enabled
            || !ordered(legacy.casters.iter().copied())
            || !ordered(self.data.casters.iter().copied())
        {
            return Err("Noncanonical ordinary caster composite".into());
        }
        if self
            .data
            .casters
            .iter()
            .filter(|c| c.id != 0)
            .any(|c| legacy.casters.iter().any(|old| old.id == c.id))
        {
            return Err("Ordinary caster is duplicated across legacy and overflow".into());
        }
        Ok(())
    }
    fn caster(&self, legacy: &State, id: u32) -> Option<Caster> {
        legacy
            .casters
            .iter()
            .chain(self.data.casters.iter())
            .find(|c| c.id == id && id != 0)
            .copied()
    }
    pub fn mp(&self, legacy: &State, id: u32) -> Option<u16> {
        self.caster(legacy, id).map(|c| c.mp)
    }
    pub fn casting(&self, legacy: &State, id: u32) -> Option<(Spell, u16, u8)> {
        let c = self.caster(legacy, id)?;
        Some((c.spell?, c.elapsed, c.target))
    }
    pub fn busy(&self, legacy: &State, id: u32) -> bool {
        self.caster(legacy, id)
            .is_some_and(|c| c.spell.is_some() || c.delay > 0)
    }
    pub fn needs_roll(&self, legacy: &State, id: u32, ctx: &Context) -> Result<bool, String> {
        self.structural(legacy)?;
        if ctx.id != id {
            return Err("Ordinary caster roll context belongs to another actor".into());
        }
        let caster = self
            .caster(legacy, id)
            .ok_or("Ordinary caster roll has no admitted owner")?;
        Ok(one(caster).needs_roll(id, ctx))
    }
    pub fn drain_mp(&mut self, legacy: &mut State, id: u32, amount: u16) -> Result<u16, String> {
        self.structural(legacy)?;
        if legacy.mp(id).is_some() {
            return Ok(legacy.drain_mp(id, amount));
        }
        let Some(index) = self.data.casters.iter().position(|c| c.id == id && id != 0) else {
            return Ok(0);
        };
        let c = &mut Arc::make_mut(&mut self.data).casters[index];
        let taken = amount.min(c.mp);
        c.mp -= taken;
        Ok(taken)
    }
    pub fn cancel_cast(&mut self, legacy: &mut State, id: u32) -> Result<Option<Event>, String> {
        self.structural(legacy)?;
        if legacy.casters.iter().any(|c| c.id == id && id != 0) {
            return Ok(legacy.cancel_cast(id));
        }
        let Some(index) = self.data.casters.iter().position(|c| c.id == id && id != 0) else {
            return Ok(None);
        };
        if self.data.casters[index].spell.is_none() {
            return Ok(None);
        }
        Ok(super::cancel(
            &mut Arc::make_mut(&mut self.data).casters[index],
        ))
    }
    /// Departure clears world caster work while retaining the original permanent
    /// adoption flag and this extension's inert used provenance.
    pub fn arrive(&mut self, legacy: &mut State) -> Result<(), String> {
        self.structural(legacy)?;
        legacy.arrive();
        if !self.is_empty() {
            Arc::make_mut(&mut self.data).casters = [Caster::default(); EXTRA];
        }
        Ok(())
    }
    fn reconcile_inner(
        &mut self,
        legacy: &mut State,
        scene: u64,
        rounds: &[Option<Round>],
    ) -> Vec<Event> {
        let mut events = legacy.reconcile(scene, rounds);
        if self.is_empty() {
            return events;
        }
        let data = Arc::make_mut(&mut self.data);
        for caster in data.casters.iter_mut().filter(|c| c.id != 0) {
            let mut row = one(*caster);
            events.extend(row.reconcile(scene, rounds));
            *caster = row.casters[0];
        }
        data.casters
            .sort_by_key(|c| if c.id == 0 { u32::MAX } else { c.id });
        events
    }
    pub fn reconcile_checked(
        &mut self,
        legacy: &mut State,
        scene: u64,
        rounds: &[Option<Round>],
    ) -> Result<Vec<Event>, String> {
        self.structural(legacy)?;
        owners(rounds)?;
        let mut old = *legacy;
        let mut next = self.clone();
        let events = next.reconcile_inner(&mut old, scene, rounds);
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(events)
    }
    /// Private capacity primitive. Public preparation derives every (id,hp) from
    /// the frozen actual eligibility predicate and a validated native Round.
    fn allocate_eligible(
        &mut self,
        legacy: &mut State,
        eligible: &[(u32, u16)],
    ) -> Result<(), String> {
        self.structural(legacy)?;
        let mut seen = std::collections::BTreeSet::new();
        if eligible.len() > CAPACITY
            || eligible.iter().any(|(id, hp)| {
                *id == 0 || *hp == 0 || *hp > crate::resources::MAX_RESOURCE || !seen.insert(*id)
            })
        {
            return Err("Invalid or overcapacity ordinary caster eligible set".into());
        }
        let missing = eligible
            .iter()
            .filter(|(id, _)| self.caster(legacy, *id).is_none())
            .count();
        let free = legacy.casters.iter().filter(|c| c.id == 0).count()
            + self.data.casters.iter().filter(|c| c.id == 0).count();
        if missing > free {
            return Err("Ordinary caster capacity128 exhausted".into());
        }
        let mut old = *legacy;
        let mut next = self.clone();
        for &(id, hp) in eligible {
            if next.caster(&old, id).is_some() {
                continue;
            }
            let row = Caster {
                id,
                mp: super::MP,
                delay: 180,
                hp,
                ..Default::default()
            };
            old.enabled = true;
            if let Some(slot) = old.casters.iter_mut().find(|c| c.id == 0) {
                *slot = row;
            } else {
                let data = Arc::make_mut(&mut next.data);
                data.used = true;
                *data
                    .casters
                    .iter_mut()
                    .find(|c| c.id == 0)
                    .ok_or("Ordinary caster preflight allocation disagrees")? = row;
            }
        }
        old.casters
            .sort_by_key(|c| if c.id == 0 { u32::MAX } else { c.id });
        if next.used() {
            Arc::make_mut(&mut next.data).casters.sort_by_key(|c| {
                if c.id == 0 {
                    u32::MAX
                } else {
                    c.id
                }
            });
        }
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(())
    }
    pub fn prepare_checked(
        &mut self,
        legacy: &mut State,
        scene: u64,
        rounds: &[Option<Round>],
        ready: bool,
    ) -> Result<Vec<Event>, String> {
        self.structural(legacy)?;
        let actual = owners(rounds)?;
        let eligible: Vec<_> = actual
            .into_iter()
            .filter(|r| super::eligible(scene, *r))
            .map(|r| (r.opponent.npc_id(), r.enemy_hp))
            .collect();
        if !ready && (legacy.enabled || !eligible.is_empty()) {
            return Err(
                "Ordinary caster preparation lacks adopted control/recovery context".into(),
            );
        }
        let mut old = *legacy;
        let mut next = self.clone();
        let events = next.reconcile_inner(&mut old, scene, rounds);
        next.allocate_eligible(&mut old, &eligible)?;
        next.validate(&old, scene, rounds, ready)?;
        *legacy = old;
        *self = next;
        Ok(events)
    }
    /// Call before rolling paralysis or resistance. A checked frame cannot omit,
    /// duplicate or substitute a caster context and then partly advance clocks.
    pub fn preflight_contexts(&self, legacy: &State, contexts: &[Context]) -> Result<(), String> {
        self.structural(legacy)?;
        let ids = self.ids(legacy);
        let mut seen = std::collections::BTreeSet::new();
        if contexts.len() != ids.len()
            || contexts
                .iter()
                .any(|ctx| !ids.contains(&ctx.id) || !seen.insert(ctx.id))
        {
            return Err("Ordinary caster frame requires every unique admitted context".into());
        }
        Ok(())
    }
    pub fn tick_checked(
        &mut self,
        legacy: &mut State,
        contexts: &[Context],
    ) -> Result<Vec<Event>, String> {
        self.preflight_contexts(legacy, contexts)?;
        let mut old = *legacy;
        let mut next = self.clone();
        let mut events = old.tick(contexts);
        if !next.is_empty() {
            let data = Arc::make_mut(&mut next.data);
            for c in data.casters.iter_mut().filter(|c| c.id != 0) {
                let mut row = one(*c);
                events.extend(row.tick(contexts));
                *c = row.casters[0];
            }
        }
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(events)
    }
    pub fn validate(
        &self,
        legacy: &State,
        scene: u64,
        rounds: &[Option<Round>],
        ready: bool,
    ) -> Result<(), String> {
        validate_definition()?;
        self.structural(legacy)?;
        let actual = owners(rounds)?;
        legacy.validate(scene, rounds, ready)?;
        for c in self.data.casters.iter().filter(|c| c.id != 0) {
            one(*c).validate(scene, rounds, ready)?;
        }
        if legacy.enabled
            && actual
                .into_iter()
                .filter(|r| super::eligible(scene, *r))
                .any(|r| self.caster(legacy, r.opponent.npc_id()).is_none())
        {
            return Err("Ordinary caster preparation omits an eligible native body".into());
        }
        Ok(())
    }
    pub fn encode(
        &self,
        legacy: &State,
        scene: u64,
        rounds: &[Option<Round>],
        ready: bool,
    ) -> Result<Vec<u8>, String> {
        self.validate(legacy, scene, rounds, ready)?;
        let mut bytes = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.count() as u16).to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..28].copy_from_slice(&1u32.to_le_bytes());
        for (c, b) in self
            .data
            .casters
            .iter()
            .zip(bytes[HEADER..].as_chunks_mut::<ROW_SIZE>().0.iter_mut())
        {
            b.copy_from_slice(&one(*c).encode()[32..32 + ROW_SIZE]);
        }
        Ok(bytes)
    }
    pub fn decode(
        bytes: &[u8],
        legacy: &State,
        scene: u64,
        rounds: &[Option<Round>],
        ready: bool,
    ) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid ordinary caster overflow extent".into());
        }
        if bytes.iter().all(|v| *v == 0) {
            let empty = Self::default();
            empty.validate(legacy, scene, rounds, ready)?;
            return Ok(empty);
        }
        let count = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || count > EXTRA
            || bytes[14..16] != [0; 2]
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[24..28] != 1u32.to_le_bytes()
            || bytes[28..HEADER].iter().any(|v| *v != 0)
            || bytes[HEADER + count * ROW_SIZE..].iter().any(|v| *v != 0)
        {
            return Err("Unknown or noncanonical ordinary caster overflow header/tail".into());
        }
        let mut result = Self::default();
        let data = Arc::make_mut(&mut result.data);
        data.used = true;
        for (caster, b) in data.casters.iter_mut().zip(
            bytes[HEADER..HEADER + count * ROW_SIZE]
                .as_chunks::<ROW_SIZE>()
                .0
                .iter(),
        ) {
            let mut row = State {
                enabled: true,
                ..Default::default()
            }
            .encode();
            row[16] = 1;
            row[32..32 + ROW_SIZE].copy_from_slice(b);
            *caster = State::decode(&row, scene, rounds, ready)?.casters[0];
        }
        result.validate(legacy, scene, rounds, ready)?;
        if result.encode(legacy, scene, rounds, ready)?.as_slice() != bytes {
            return Err("Noncanonical ordinary caster overflow encoding".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rounds() -> Vec<Option<Round>> {
        let career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        super::super::ACTORS
            .into_iter()
            .map(|id| {
                Some(Round::for_career(crate::practice::Opponent::Area(id), 100, career).unwrap())
            })
            .collect()
    }
    fn ctx(id: u32) -> Context {
        Context {
            id,
            asleep: false,
            silenced: false,
            paralyzed: false,
            defender: 0,
            available: [true; 7],
            in_range: [true; 7],
            held: [false; 2],
        }
    }
    fn actual_contexts() -> Vec<Context> {
        super::super::ACTORS.into_iter().map(ctx).collect()
    }
    fn prepared() -> (State, Overflow, Vec<Option<Round>>) {
        let rounds = rounds();
        let mut legacy = State::default();
        let mut extra = Overflow::default();
        extra
            .prepare_checked(&mut legacy, 1, &rounds, true)
            .unwrap();
        (legacy, extra, rounds)
    }
    /// Explicit valid prior lane history for the two actual definitions. No
    /// ordinary producer or current catalog capacity-pressure claim is made:
    /// it tests an occupied overflow lane surviving a subsequent legacy hole.
    fn partitioned() -> (State, Overflow, Vec<Option<Round>>) {
        let (mut legacy, mut extra, rounds) = prepared();
        let c = legacy.casters[1];
        legacy.casters[1] = Caster::default();
        let data = Arc::make_mut(&mut extra.data);
        data.used = true;
        data.casters[0] = c;
        extra.validate(&legacy, 1, &rounds, true).unwrap();
        (legacy, extra, rounds)
    }
    fn tick_n(
        extra: &mut Overflow,
        legacy: &mut State,
        contexts: &[Context],
        ticks: u16,
    ) -> Vec<Event> {
        let mut events = vec![];
        for _ in 0..ticks {
            events.extend(extra.tick_checked(legacy, contexts).unwrap());
        }
        events
    }
    #[test]
    fn expanded_nfc_unused_exact_legacy_two_casters_and_zero_append() {
        let rounds = rounds();
        let mut old = State::default();
        old.prepare(1, &rounds);
        let mut legacy = State::default();
        let mut extra = Overflow::default();
        assert!(extra
            .prepare_checked(&mut legacy, 1, &rounds, true)
            .unwrap()
            .is_empty());
        assert_eq!(legacy, old);
        let contexts = actual_contexts();
        for _ in 0..600 {
            assert_eq!(
                extra.tick_checked(&mut legacy, &contexts).unwrap(),
                old.tick(&contexts)
            );
            assert_eq!(legacy.encode(), old.encode());
        }
        assert!(!extra.used());
        let bytes = extra.encode(&legacy, 1, &rounds, true).unwrap();
        assert_eq!(bytes, vec![0; RECORD_SIZE]);
        assert_eq!(
            Overflow::decode(&bytes, &legacy, 1, &rounds, true).unwrap(),
            extra
        );
        let mut predecessor = legacy.encode();
        predecessor[8..16].copy_from_slice(&super::super::legacy_identity().to_le_bytes());
        assert_eq!(
            State::decode(&predecessor, 1, &rounds, true).unwrap(),
            legacy
        );
    }
    #[test]
    fn expanded_nfc_actual_paid_overflow_cold_target_snapshot_and_rotation() {
        let (mut legacy, mut extra, rounds) = partitioned();
        let id = super::super::ACTORS[1];
        let contexts = actual_contexts();
        assert!(tick_n(&mut extra, &mut legacy, &contexts, 179).is_empty());
        assert!(extra.needs_roll(&legacy, id, &ctx(id)).unwrap());
        let mut no_defender = actual_contexts();
        for context in &mut no_defender {
            context.defender = u8::MAX;
        }
        assert!(!extra.needs_roll(&legacy, id, &no_defender[1]).unwrap());
        let mut waiting_legacy = legacy;
        let mut waiting = extra.clone();
        assert!(waiting
            .tick_checked(&mut waiting_legacy, &no_defender)
            .unwrap()
            .is_empty());
        assert_eq!(waiting.mp(&waiting_legacy, id), Some(super::super::MP));
        assert!(waiting.casting(&waiting_legacy, id).is_none());
        assert_eq!(waiting.data.casters[0].delay, 0);

        let events = extra.tick_checked(&mut legacy, &contexts).unwrap();
        assert_eq!(
            events,
            [
                Event::Cast(super::super::ACTORS[0], Spell::Poison, 0),
                Event::Cast(id, Spell::Poison, 0)
            ]
        );
        let d = Spell::Poison.definition();
        assert_eq!(extra.mp(&legacy, id), Some(super::super::MP - d.mp));
        tick_n(&mut extra, &mut legacy, &contexts, 17);
        let old_bytes = legacy.encode();
        let bytes = extra.encode(&legacy, 1, &rounds, true).unwrap();
        let mut cold_legacy = State::decode(&old_bytes, 1, &rounds, true).unwrap();
        let mut cold = Overflow::decode(&bytes, &cold_legacy, 1, &rounds, true).unwrap();
        assert_eq!(extra.casting(&legacy, id), Some((Spell::Poison, 17, 0)));
        let mut changed = actual_contexts();
        changed[1].defender = u8::MAX;
        let mut resolved = vec![];
        for _ in 17..d.casting_ticks {
            let expected = extra.tick_checked(&mut legacy, &changed).unwrap();
            resolved.extend(expected.iter().copied());
            assert_eq!(
                cold.tick_checked(&mut cold_legacy, &changed).unwrap(),
                expected
            );
        }
        assert!(
            resolved.contains(&Event::Resolve(id, Spell::Poison, 0)),
            "the paid cast resolves at its captured original target"
        );
        assert_eq!(cold_legacy, legacy);
        assert_eq!(cold, extra);
        assert!(cold.casting(&cold_legacy, id).is_none());
        assert_eq!(cold.data.casters[0].delay, 180);
        assert_eq!(
            cold.data.casters[0].recasts[0],
            d.recast_ticks - d.casting_ticks
        );
        assert_eq!(cold.mp(&cold_legacy, id), Some(super::super::MP - d.mp));
        changed[1].defender = 1;
        let events = tick_n(&mut cold, &mut cold_legacy, &changed, 180);
        assert!(
            events.contains(&Event::Cast(id, Spell::Blind, 1)),
            "next rotation uses a fresh target only after the paid first cast completed"
        );
        assert_eq!(
            cold.mp(&cold_legacy, id),
            Some(super::super::MP - d.mp - Spell::Blind.definition().mp)
        );
        let frozen = extra.clone();
        assert!(Arc::ptr_eq(&frozen.data, &extra.data));
        extra.drain_mp(&mut legacy, id, 7).unwrap();
        assert!(!Arc::ptr_eq(&frozen.data, &extra.data));
        assert_eq!(frozen.mp(&legacy, id), Some(super::super::MP - d.mp));
    }
    #[test]
    fn expanded_nfc_actual_capture_never_retargets_when_original_recipient_disappears() {
        let (mut legacy, mut extra, rounds) = partitioned();
        let id = super::super::ACTORS[1];
        let initial = actual_contexts();
        tick_n(&mut extra, &mut legacy, &initial, 180);
        let paid = extra.mp(&legacy, id);
        let mut changed = actual_contexts();
        changed[1].defender = 1;
        changed[1].available[0] = false;
        changed[1].in_range[0] = false;
        let events = tick_n(
            &mut extra,
            &mut legacy,
            &changed,
            Spell::Poison.definition().casting_ticks,
        );
        assert!(!events
            .iter()
            .any(|e| matches!(e,Event::Resolve(actor,_,_) if *actor==id)));
        assert!(extra.casting(&legacy, id).is_none());
        assert_eq!(extra.mp(&legacy, id), paid);
        assert_eq!(extra.data.casters[0].delay, 180);
        extra.validate(&legacy, 1, &rounds, true).unwrap();
    }
    #[test]
    fn expanded_nfc_actual_hp_sleep_paralysis_interrupt_keep_paid_recasts_and_no_refill() {
        let (mut legacy, mut extra, mut rounds) = partitioned();
        let id = super::super::ACTORS[1];
        let contexts = actual_contexts();
        tick_n(&mut extra, &mut legacy, &contexts, 180);
        tick_n(&mut extra, &mut legacy, &contexts, 17);
        let paid = extra.mp(&legacy, id);
        let recast = extra.data.casters[0].recasts;
        rounds[1].as_mut().unwrap().enemy_hp -= 1;
        assert_eq!(
            extra
                .prepare_checked(&mut legacy, 1, &rounds, true)
                .unwrap(),
            [Event::Interrupted(id, Spell::Poison)]
        );
        assert_eq!(extra.mp(&legacy, id), paid);
        assert_eq!(extra.data.casters[0].recasts, recast);
        assert_eq!(extra.data.casters[0].delay, 120);
        assert!(extra
            .prepare_checked(&mut legacy, 1, &rounds, true)
            .unwrap()
            .is_empty());
        let mut sleeping = actual_contexts();
        sleeping[1].asleep = true;
        tick_n(&mut extra, &mut legacy, &sleeping, 120);
        assert_eq!(extra.mp(&legacy, id), paid);
        assert_eq!(extra.data.casters[0].delay, 0);
        assert!(extra.casting(&legacy, id).is_none());
        let mut paralyzed = actual_contexts();
        paralyzed[1].paralyzed = true;
        let events = extra.tick_checked(&mut legacy, &paralyzed).unwrap();
        assert!(events.contains(&Event::Paralyzed(id)));
        assert_eq!(extra.mp(&legacy, id), paid);
        assert_eq!(extra.data.casters[0].delay, 120);
        assert!(extra.casting(&legacy, id).is_none());
        tick_n(&mut extra, &mut legacy, &contexts, 120);
        assert!(extra.casting(&legacy, id).is_some());
        let cost = extra.mp(&legacy, id);
        let clocks = extra.data.casters[0].recasts;
        assert!(
            matches!(extra.cancel_cast(&mut legacy,id).unwrap(),Some(Event::Interrupted(actor,Spell::Blind)) if actor==id)
        );
        assert_eq!(extra.mp(&legacy, id), cost);
        assert_eq!(extra.data.casters[0].recasts, clocks);
        assert!(extra.cancel_cast(&mut legacy, id).unwrap().is_none());
        extra.validate(&legacy, 1, &rounds, true).unwrap();
    }
    #[test]
    fn expanded_nfc_holes_preserve_overflow_and_context_failures_are_atomic() {
        let (mut legacy, mut extra, mut rounds) = partitioned();
        let id = super::super::ACTORS[1];
        extra.drain_mp(&mut legacy, id, 100).unwrap();
        rounds[0] = None;
        extra
            .prepare_checked(&mut legacy, 1, &rounds, true)
            .unwrap();
        assert!(legacy.casters.iter().all(|c| c.id == 0));
        assert_eq!(extra.mp(&legacy, id), Some(0));
        assert!(extra.data.casters.iter().any(|c| c.id == id));
        let old = legacy;
        let frozen = extra.clone();
        let before = extra.encode(&legacy, 1, &rounds, true).unwrap();
        assert!(extra.tick_checked(&mut legacy, &[]).is_err());
        assert!(extra
            .tick_checked(&mut legacy, &[ctx(id), ctx(id)])
            .is_err());
        assert!(extra
            .tick_checked(&mut legacy, &[ctx(super::super::ACTORS[0])])
            .is_err());
        assert!(extra
            .needs_roll(&legacy, id, &ctx(super::super::ACTORS[0]))
            .is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra, frozen);
        assert_eq!(extra.encode(&legacy, 1, &rounds, true).unwrap(), before);
        let mut duplicate = rounds.clone();
        duplicate.push(rounds[1]);
        assert!(extra
            .prepare_checked(&mut legacy, 1, &duplicate, true)
            .is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra, frozen);
        assert!(extra
            .prepare_checked(&mut legacy, 1, &rounds, false)
            .is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra, frozen);
    }
    #[test]
    fn expanded_nfc_allocator_128_and_129_refusal_are_explicit_capacity_only() {
        // Actual NFC policy has exactly two Theologists. Unique analytical IDs
        // below test the internal finite allocator and slice ticking, not new
        // eligibility, a loaded128-caster encounter or fabricated native Rounds.
        let hp = rounds()[0].unwrap().enemy_hp;
        let eligible: Vec<_> = (0..128u32).map(|n| (0x02000000 + n, hp)).collect();
        let mut legacy = State::default();
        let mut extra = Overflow::default();
        extra.allocate_eligible(&mut legacy, &eligible).unwrap();
        assert_eq!(extra.count(), 117);
        assert_eq!(extra.ids(&legacy).len(), 128);
        let old = legacy;
        let frozen = extra.clone();
        let mut too_many = eligible.clone();
        too_many.push((0x02000100, hp));
        assert!(extra.allocate_eligible(&mut legacy, &too_many).is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra, frozen);
        let contexts: Vec<_> = eligible.iter().map(|(id, _)| ctx(*id)).collect();
        assert!(extra
            .tick_checked(&mut legacy, &contexts)
            .unwrap()
            .is_empty());
        assert!(legacy.casters.iter().all(|c| c.delay == 179));
        assert!(extra.data.casters.iter().all(|c| c.delay == 179));
        assert!(
            extra.validate(&legacy, 1, &rounds(), true).is_err(),
            "capacity-only rows cannot pass actual eligibility/owner validation"
        );
    }
    #[test]
    fn expanded_nfc_codec_strict_padding_lanes_paid_proof_and_inert_arrival() {
        let (mut legacy, mut extra, rounds) = partitioned();
        let contexts = actual_contexts();
        tick_n(&mut extra, &mut legacy, &contexts, 197);
        let bytes = extra.encode(&legacy, 1, &rounds, true).unwrap();
        assert_eq!(bytes.len(), RECORD_SIZE);
        for at in [
            0,
            8,
            12,
            14,
            16,
            24,
            28,
            63,
            HEADER + 9,
            HEADER + 20,
            HEADER + 23,
            HEADER + ROW_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            assert!(
                Overflow::decode(&bad, &legacy, 1, &rounds, true).is_err(),
                "accepted corruption at{at}"
            );
        }
        let mut bad = bytes.clone();
        bad[HEADER..HEADER + 4].copy_from_slice(&legacy.casters[0].id.to_le_bytes());
        assert!(Overflow::decode(&bad, &legacy, 1, &rounds, true).is_err());
        let mut bad_clock = bytes.clone();
        bad_clock[HEADER + 12..HEADER + 14].copy_from_slice(&0u16.to_le_bytes());
        assert!(Overflow::decode(&bad_clock, &legacy, 1, &rounds, true).is_err());
        assert!(Overflow::decode(&bytes, &legacy, 1, &rounds, false).is_err());
        assert!(Overflow::decode(&bytes, &legacy, 1, &[], true).is_err());
        assert!(Overflow::decode(&bytes[..RECORD_SIZE - 1], &legacy, 1, &rounds, true).is_err());
        extra.arrive(&mut legacy).unwrap();
        assert!(legacy.enabled());
        assert!(extra.used() && extra.is_empty());
        let inert = extra.encode(&legacy, 1, &[], true).unwrap();
        assert_ne!(inert, vec![0; RECORD_SIZE]);
        assert_eq!(
            Overflow::decode(&inert, &legacy, 1, &[], true).unwrap(),
            extra
        );
        let untouched = State::default();
        let absent = Overflow::default();
        assert!(
            absent.validate(&untouched, 1, &rounds, false).is_ok(),
            "old disabled default must not auto-adopt or receive MP"
        );
    }
}
