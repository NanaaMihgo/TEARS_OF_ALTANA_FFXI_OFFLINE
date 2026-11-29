//! Checked 128-native Control composition. The original eight status and MP
//! lanes remain authoritative; only additional rows live in this COW record.
//! These domain operations do not admit encounters, grant spells or enable Horde.
use super::{Buff, Enemy, Field, Pool, Round, Spell, KINDS, MAX_ENEMIES};
use std::sync::Arc;

pub const CAPACITY: usize = 128;
pub const EXTRA: usize = CAPACITY - MAX_ENEMIES;
pub const RECORD_SIZE: usize = 11_584;
const HEADER: usize = 64;
const STATUS_SIZE: usize = 80;
const POOL_SIZE: usize = 16;
const POOLS_AT: usize = HEADER + EXTRA * STATUS_SIZE;
const MAGIC: &[u8; 8] = b"FFXICTX1";
const POLICY: &str = "control-overflow-v1:128-native:legacy8-authoritative:status120x80:pool120x16:header64:all16-kinds:independent-namespaces:checked-complete-eligible-pools:no-refill-no-migration:no-rng:global180-expiry-first:context-live-unique:used-history-cow";

pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            POLICY.as_bytes(),
            &super::field_enspell_ii_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    super::validate_definition()?;
    if MAX_ENEMIES != 8
        || KINDS != 16
        || EXTRA != 120
        || POOLS_AT + EXTRA * POOL_SIZE != RECORD_SIZE
    {
        return Err("Control overflow dimensions differ from its policy".into());
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Data {
    used: bool,
    statuses: [Enemy; EXTRA],
    pools: [Pool; EXTRA],
}
impl Default for Data {
    fn default() -> Self {
        Self {
            used: false,
            statuses: [Enemy::default(); EXTRA],
            pools: [Pool::default(); EXTRA],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}

fn row_valid(row: Enemy) -> bool {
    if row.id == 0 {
        return row == Enemy::default();
    }
    row.buffs.iter().any(|b| b.remaining > 0)
        && row.buffs.iter().enumerate().all(|(k, b)| match b.spell {
            Some(s) => {
                super::kind(s) == Some(k) && b.remaining > 0 && b.remaining <= super::duration(s)
            }
            None => b.remaining == 0,
        })
}
fn ordered(ids: impl Iterator<Item = u32>) -> bool {
    let mut previous = 0;
    let mut empty = false;
    for id in ids {
        if id == 0 {
            empty = true;
        } else if empty || id <= previous {
            return false;
        } else {
            previous = id;
        }
    }
    true
}
fn context(rounds: &[Option<Round>]) -> Result<Vec<Round>, String> {
    let rows: Vec<_> = rounds.iter().flatten().copied().collect();
    if rows.len() > CAPACITY {
        return Err("Control owner union exceeds128 native bodies".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for r in &rows {
        let crate::practice::Opponent::Area(id) = r.opponent else {
            return Err("Expanded Control requires actual native Round contexts".into());
        };
        if !ids.insert(id) {
            return Err("Control contexts duplicate a native owner".into());
        }
        r.validate_for_cap(crate::resources::MAX_RESOURCE)?;
        crate::enemies::builtin()?.resolve(
            r.enemy_reference()
                .ok_or("Control native owner lacks its bound definition")?,
        )?;
    }
    Ok(rows)
}
fn one(row: Enemy) -> Field {
    let mut field = Field::default();
    field.enemies[0] = row;
    field
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.data.used
    }
    pub fn is_empty(&self) -> bool {
        self.data.statuses.iter().all(|r| r.id == 0) && self.data.pools.iter().all(|r| r.id == 0)
    }
    pub fn status_count(&self) -> usize {
        self.data.statuses.iter().filter(|r| r.id != 0).count()
    }
    pub fn pool_count(&self) -> usize {
        self.data.pools.iter().filter(|r| r.id != 0).count()
    }
    fn structural(&self, legacy: &Field) -> Result<(), String> {
        if !self.used() && *self.data != Data::default() {
            return Err("Unused Control overflow has state".into());
        }
        if !ordered(legacy.enemies.iter().map(|e| e.id))
            || !ordered(self.data.statuses.iter().map(|e| e.id))
            || !ordered(legacy.pools.iter().map(|p| p.id))
            || !ordered(self.data.pools.iter().map(|p| p.id))
            || legacy
                .enemies
                .iter()
                .chain(self.data.statuses.iter())
                .any(|e| !row_valid(*e))
            || legacy
                .pools
                .iter()
                .chain(self.data.pools.iter())
                .any(|p| p.id == 0 && *p != Pool::default())
        {
            return Err("Noncanonical Control composite rows".into());
        }
        if self
            .data
            .statuses
            .iter()
            .filter(|e| e.id != 0)
            .any(|e| legacy.enemies.iter().any(|old| old.id == e.id))
            || self
                .data
                .pools
                .iter()
                .filter(|p| p.id != 0)
                .any(|p| legacy.pools.iter().any(|old| old.id == p.id))
        {
            return Err("Control target is duplicated across legacy and overflow lanes".into());
        }
        Ok(())
    }
    fn status_field(&self, legacy: &Field, id: u32) -> Field {
        if legacy.enemies.iter().any(|r| r.id == id && id != 0) {
            *legacy
        } else {
            self.data
                .statuses
                .iter()
                .find(|r| r.id == id && id != 0)
                .map_or_else(Field::default, |r| one(*r))
        }
    }
    pub fn buffs(&self, legacy: &Field, id: u32) -> [Buff; KINDS] {
        self.status_field(legacy, id).buffs(id)
    }
    pub fn buff_for(&self, legacy: &Field, id: u32, s: Spell) -> Buff {
        self.status_field(legacy, id).buff_for(id, s)
    }
    pub fn asleep(&self, legacy: &Field, id: u32) -> bool {
        self.status_field(legacy, id).asleep(id)
    }
    pub fn bound(&self, legacy: &Field, id: u32) -> bool {
        self.status_field(legacy, id).bound(id)
    }
    pub fn silenced(&self, legacy: &Field, id: u32) -> bool {
        self.status_field(legacy, id).silenced(id)
    }
    pub fn stunned(&self, legacy: &Field, id: u32) -> bool {
        self.status_field(legacy, id).stunned(id)
    }
    pub fn paralyzed(&self, legacy: &Field, id: u32) -> bool {
        self.status_field(legacy, id).paralyzed(id)
    }
    pub fn paralyze_chance_percent(&self, legacy: &Field, id: u32) -> u8 {
        self.status_field(legacy, id).paralyze_chance_percent(id)
    }
    pub fn movement(&self, legacy: &Field, id: u32) -> u16 {
        self.status_field(legacy, id).movement(id)
    }
    pub fn accuracy(&self, legacy: &Field, id: u32, base: u16) -> u16 {
        self.status_field(legacy, id).accuracy(id, base)
    }
    pub fn evasion(&self, legacy: &Field, id: u32, base: u16) -> u16 {
        self.status_field(legacy, id).evasion(id, base)
    }
    pub fn outgoing(&self, legacy: &Field, id: u32, base: u16) -> u16 {
        self.status_field(legacy, id).outgoing(id, base)
    }
    pub fn incoming(&self, legacy: &Field, id: u32, base: u16) -> u16 {
        self.status_field(legacy, id).incoming(id, base)
    }
    pub fn elemental_resistance_bonus(&self, legacy: &Field, id: u32, s: Spell) -> u8 {
        self.status_field(legacy, id)
            .elemental_resistance_bonus(id, s)
    }
    pub fn slow_pause(&self, legacy: &Field, id: u32, tick: u64) -> bool {
        self.status_field(legacy, id).slow_pause(id, tick)
    }
    pub fn mp(&self, legacy: &Field, id: u32) -> Option<u16> {
        legacy.mp(id).or_else(|| {
            self.data
                .pools
                .iter()
                .find(|p| p.id == id && id != 0)
                .map(|p| p.mp)
        })
    }
    fn compact(data: &mut Data) {
        for e in &mut data.statuses {
            if e.buffs.iter().all(|b| b.remaining == 0) {
                *e = Enemy::default();
            }
        }
        data.statuses
            .sort_by_key(|e| if e.id == 0 { u32::MAX } else { e.id });
        data.pools
            .sort_by_key(|p| if p.id == 0 { u32::MAX } else { p.id });
    }
    fn mutate_status<R>(
        &mut self,
        legacy: &mut Field,
        id: u32,
        operation: impl FnOnce(&mut Field) -> R,
    ) -> Result<Option<R>, String> {
        self.structural(legacy)?;
        if legacy.enemies.iter().any(|r| r.id == id && id != 0) {
            let mut staged = *legacy;
            let result = operation(&mut staged);
            staged.compact();
            self.structural(&staged)?;
            *legacy = staged;
            return Ok(Some(result));
        }
        let Some(index) = self
            .data
            .statuses
            .iter()
            .position(|r| r.id == id && id != 0)
        else {
            return Ok(None);
        };
        let mut row = one(self.data.statuses[index]);
        let result = operation(&mut row);
        row.compact();
        let mut next = self.clone();
        let data = Arc::make_mut(&mut next.data);
        data.statuses[index] = row.enemies[0];
        Self::compact(data);
        next.structural(legacy)?;
        *self = next;
        Ok(Some(result))
    }
    pub fn apply(
        &mut self,
        legacy: &mut Field,
        id: u32,
        spell: Spell,
        divisor: u16,
    ) -> Result<bool, String> {
        if !matches!(divisor, 1 | 2 | 4 | 8) || super::kind(spell).is_none() {
            return Ok(false);
        }
        self.apply_duration(legacy, id, spell, super::duration(spell) / divisor)
    }
    pub fn apply_duration(
        &mut self,
        legacy: &mut Field,
        id: u32,
        spell: Spell,
        ticks: u16,
    ) -> Result<bool, String> {
        self.structural(legacy)?;
        if id == 0 || super::kind(spell).is_none() || ticks == 0 || ticks > super::duration(spell) {
            return Ok(false);
        }
        if let Some(applied) =
            self.mutate_status(legacy, id, |f| f.apply_duration(id, spell, ticks))?
        {
            return Ok(applied);
        }
        if legacy.enemies.iter().any(|e| e.id == 0) {
            let mut next = *legacy;
            let applied = next.apply_duration(id, spell, ticks);
            self.structural(&next)?;
            *legacy = next;
            return Ok(applied);
        }
        let Some(index) = self.data.statuses.iter().position(|e| e.id == 0) else {
            return Err("Control status capacity128 exhausted".into());
        };
        let mut field = Field::default();
        let applied = field.apply_duration(id, spell, ticks);
        if !applied {
            return Ok(false);
        }
        let mut next = self.clone();
        let data = Arc::make_mut(&mut next.data);
        data.used = true;
        data.statuses[index] = field.enemies[0];
        Self::compact(data);
        next.structural(legacy)?;
        *self = next;
        Ok(true)
    }
    pub fn clear_ailments(&mut self, legacy: &mut Field, id: u32) -> Result<(), String> {
        self.mutate_status(legacy, id, |f| f.clear_ailments(id))?;
        Ok(())
    }
    pub fn clear_family(
        &mut self,
        legacy: &mut Field,
        id: u32,
        spell: Spell,
    ) -> Result<(), String> {
        self.mutate_status(legacy, id, |f| f.clear_family(id, spell))?;
        Ok(())
    }
    pub fn clear_poison(&mut self, legacy: &mut Field, id: u32) -> Result<(), String> {
        self.mutate_status(legacy, id, |f| f.clear_poison(id))?;
        Ok(())
    }
    pub fn hurt(
        &mut self,
        legacy: &mut Field,
        id: u32,
        positive: bool,
        break_bind: bool,
    ) -> Result<(), String> {
        self.mutate_status(legacy, id, |f| f.hurt(id, positive, break_bind))?;
        Ok(())
    }
    /// Complete eligible-set preparation is atomic. Existing depleted pools keep
    /// their exact lanes even when an earlier legacy pool has retired.
    pub fn prepare_checked(
        &mut self,
        legacy: &mut Field,
        rounds: &[Option<Round>],
    ) -> Result<(), String> {
        self.structural(legacy)?;
        let actual = context(rounds)?;
        let mut old = *legacy;
        let mut next = self.clone();
        next.reconcile_inner(&mut old, &actual);
        let eligible: Vec<_> = actual
            .iter()
            .filter(|r| r.active())
            .filter_map(|r| super::pool_cap(*r).map(|cap| (r.opponent.npc_id(), cap)))
            .collect();
        next.prepare_pool_rows(&mut old, &eligible)?;
        next.validate(&old, true, rounds)?;
        *legacy = old;
        *self = next;
        Ok(())
    }
    /// Allocation primitive, reachable publicly only after actual Round eligibility
    /// has been established. Separate from context preparation for finite capacity
    /// proofs without inventing additional current caster definitions.
    fn prepare_pool_rows(
        &mut self,
        legacy: &mut Field,
        eligible: &[(u32, u16)],
    ) -> Result<(), String> {
        self.structural(legacy)?;
        let mut ids = std::collections::BTreeSet::new();
        if eligible.len() > CAPACITY
            || eligible
                .iter()
                .any(|(id, cap)| *id == 0 || *cap == 0 || *cap > 700 || !ids.insert(*id))
        {
            return Err("Invalid or overcapacity eligible Control pool set".into());
        }
        let mut old = *legacy;
        let mut next = self.clone();
        let missing = eligible
            .iter()
            .filter(|(id, _)| next.mp(&old, *id).is_none())
            .count();
        let free = old.pools.iter().filter(|p| p.id == 0).count()
            + next.data.pools.iter().filter(|p| p.id == 0).count();
        if missing > free {
            return Err("Control MP capacity128 exhausted".into());
        }
        for &(id, cap) in eligible {
            if next.mp(&old, id).is_some() {
                continue;
            }
            if let Some(pool) = old.pools.iter_mut().find(|p| p.id == 0) {
                *pool = Pool { id, mp: cap };
            } else {
                let data = Arc::make_mut(&mut next.data);
                data.used = true;
                *data
                    .pools
                    .iter_mut()
                    .find(|p| p.id == 0)
                    .ok_or("Control MP preflight allocation disagrees")? = Pool { id, mp: cap };
            }
        }
        old.pools
            .sort_by_key(|p| if p.id == 0 { u32::MAX } else { p.id });
        Self::compact(Arc::make_mut(&mut next.data));
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(())
    }
    fn reconcile_inner(&mut self, legacy: &mut Field, actual: &[Round]) {
        let live = |id| {
            actual
                .iter()
                .any(|r| r.active() && r.opponent.npc_id() == id)
        };
        let rounds: Vec<_> = actual.iter().copied().map(Some).collect();
        legacy.reconcile(&rounds);
        let data = Arc::make_mut(&mut self.data);
        for row in &mut data.statuses {
            if !live(row.id) {
                *row = Enemy::default();
            }
        }
        for pool in &mut data.pools {
            if !live(pool.id) {
                *pool = Pool::default();
            }
        }
        Self::compact(data);
    }
    pub fn reconcile(
        &mut self,
        legacy: &mut Field,
        rounds: &[Option<Round>],
    ) -> Result<(), String> {
        self.structural(legacy)?;
        let actual = context(rounds)?;
        let mut old = *legacy;
        let mut next = self.clone();
        next.reconcile_inner(&mut old, &actual);
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(())
    }
    pub fn drain_mp(&mut self, legacy: &mut Field, id: u32, amount: u16) -> Result<u16, String> {
        self.structural(legacy)?;
        if legacy.mp(id).is_some() {
            return Ok(legacy.drain_mp(id, amount));
        }
        let Some(index) = self.data.pools.iter().position(|p| p.id == id && id != 0) else {
            return Ok(0);
        };
        let pool = &mut Arc::make_mut(&mut self.data).pools[index];
        let taken = amount.min(pool.mp);
        pool.mp -= taken;
        Ok(taken)
    }
    pub fn advance_tick(&mut self, legacy: &mut Field) -> Result<(), String> {
        self.structural(legacy)?;
        if self.status_count() == 0 {
            legacy.advance_tick();
            return Ok(());
        }
        let mut old = *legacy;
        old.advance_tick();
        let mut next = self.clone();
        let data = Arc::make_mut(&mut next.data);
        for row in &mut data.statuses {
            for buff in &mut row.buffs {
                buff.remaining = buff.remaining.saturating_sub(1);
                if buff.remaining == 0 {
                    *buff = Buff::default();
                }
            }
        }
        Self::compact(data);
        next.structural(&old)?;
        *legacy = old;
        *self = next;
        Ok(())
    }
    pub fn pulses(&self, legacy: &Field, tick: u64) -> Vec<(u32, Spell, u16)> {
        let mut out = legacy.pulses(tick);
        for row in self.data.statuses.iter().filter(|e| e.id != 0) {
            out.extend(one(*row).pulses(tick));
        }
        out
    }
    pub fn validate(
        &self,
        legacy: &Field,
        enabled: bool,
        rounds: &[Option<Round>],
    ) -> Result<(), String> {
        validate_definition()?;
        self.structural(legacy)?;
        let actual = context(rounds)?;
        for row in legacy
            .enemies
            .iter()
            .chain(self.data.statuses.iter())
            .filter(|e| e.id != 0)
        {
            if !actual
                .iter()
                .any(|r| r.active() && r.opponent.npc_id() == row.id)
            {
                return Err("Control status lacks an active actual owner".into());
            }
            if !enabled
                && row
                    .buffs
                    .iter()
                    .any(|b| b.spell.is_some_and(|s| !super::is_enspell_ii(s)))
            {
                return Err("Control status lacks adopted policy".into());
            }
        }
        let pools: Vec<_> = legacy
            .pools
            .iter()
            .chain(self.data.pools.iter())
            .filter(|p| p.id != 0)
            .collect();
        if !enabled && !pools.is_empty() {
            return Err("Control MP pools lack adopted policy".into());
        }
        for pool in &pools {
            if !actual
                .iter()
                .find(|r| r.active() && r.opponent.npc_id() == pool.id)
                .and_then(|r| super::pool_cap(*r))
                .is_some_and(|cap| pool.mp <= cap)
            {
                return Err("Control MP pool lacks its actual eligible definition/cap".into());
            }
        }
        if enabled
            && actual
                .iter()
                .filter(|r| r.active())
                .filter(|r| super::pool_cap(**r).is_some())
                .any(|r| pools.iter().filter(|p| p.id == r.opponent.npc_id()).count() != 1)
        {
            return Err("Control MP coverage is incomplete".into());
        }
        Ok(())
    }
    pub fn encode(
        &self,
        legacy: &Field,
        enabled: bool,
        rounds: &[Option<Round>],
    ) -> Result<Vec<u8>, String> {
        self.validate(legacy, enabled, rounds)?;
        let mut bytes = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.status_count() as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&(self.pool_count() as u16).to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..28].copy_from_slice(&1u32.to_le_bytes());
        for (row, chunk) in self.data.statuses.iter().zip(
            bytes[HEADER..POOLS_AT]
                .as_chunks_mut::<STATUS_SIZE>()
                .0
                .iter_mut(),
        ) {
            chunk[..4].copy_from_slice(&row.id.to_le_bytes());
            for (buff, b) in row
                .buffs
                .iter()
                .zip(chunk[16..].as_chunks_mut::<4>().0.iter_mut())
            {
                b[..2].copy_from_slice(&buff.spell.map_or(0, |s| s as u16).to_le_bytes());
                b[2..4].copy_from_slice(&buff.remaining.to_le_bytes());
            }
        }
        for (pool, b) in self
            .data
            .pools
            .iter()
            .zip(bytes[POOLS_AT..].as_chunks_mut::<POOL_SIZE>().0.iter_mut())
        {
            b[..4].copy_from_slice(&pool.id.to_le_bytes());
            b[4..6].copy_from_slice(&pool.mp.to_le_bytes());
        }
        Ok(bytes)
    }
    pub fn decode(
        bytes: &[u8],
        legacy: &Field,
        enabled: bool,
        rounds: &[Option<Round>],
    ) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid Control overflow extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            let empty = Self::default();
            empty.validate(legacy, enabled, rounds)?;
            return Ok(empty);
        }
        let statuses = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        let pools = usize::from(u16::from_le_bytes(bytes[14..16].try_into().unwrap()));
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || statuses > EXTRA
            || pools > EXTRA
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[24..28] != 1u32.to_le_bytes()
            || bytes[28..HEADER].iter().any(|b| *b != 0)
            || bytes[HEADER + statuses * STATUS_SIZE..POOLS_AT]
                .iter()
                .any(|b| *b != 0)
            || bytes[POOLS_AT + pools * POOL_SIZE..]
                .iter()
                .any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical Control overflow header/tail".into());
        }
        let mut result = Self::default();
        let data = Arc::make_mut(&mut result.data);
        data.used = true;
        for (row, b) in data.statuses.iter_mut().zip(
            bytes[HEADER..HEADER + statuses * STATUS_SIZE]
                .as_chunks::<STATUS_SIZE>()
                .0
                .iter(),
        ) {
            if b[4..16].iter().any(|v| *v != 0) {
                return Err("Nonzero Control status reserved bytes".into());
            }
            row.id = u32::from_le_bytes(b[..4].try_into().unwrap());
            if row.id == 0 {
                return Err("Empty counted Control status".into());
            }
            for (buff, b) in row.buffs.iter_mut().zip(b[16..].as_chunks::<4>().0.iter()) {
                let id = u16::from_le_bytes(b[..2].try_into().unwrap());
                buff.spell = if id == 0 {
                    None
                } else {
                    Some(Spell::decode(id)?)
                };
                buff.remaining = u16::from_le_bytes(b[2..4].try_into().unwrap());
            }
        }
        for (pool, b) in data.pools.iter_mut().zip(
            bytes[POOLS_AT..POOLS_AT + pools * POOL_SIZE]
                .as_chunks::<POOL_SIZE>()
                .0
                .iter(),
        ) {
            if b[6..].iter().any(|v| *v != 0) {
                return Err("Nonzero Control pool reserved bytes".into());
            }
            pool.id = u32::from_le_bytes(b[..4].try_into().unwrap());
            pool.mp = u16::from_le_bytes(b[4..6].try_into().unwrap());
            if pool.id == 0 {
                return Err("Empty counted Control pool".into());
            }
        }
        result.validate(legacy, enabled, rounds)?;
        if result.encode(legacy, enabled, rounds)?.as_slice() != bytes {
            return Err("Noncanonical Control overflow encoding".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, Job},
        practice::Opponent,
    };
    fn career() -> Career {
        Career::start_campaign_encounters(Job::BlackMage, Campaign::SanDoria).unwrap()
    }
    /// Real catalog native actors and immutable bound definitions; this is a
    /// storage/owner-union fixture, not an assertion of their co-location/access.
    fn natives(count: usize) -> Vec<Option<Round>> {
        let ids: std::collections::BTreeSet<_> = include_str!("../../content/campaign/enemies.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.split_whitespace();
                if p.next()? != "spawn" {
                    return None;
                }
                p.next()?;
                u32::from_str_radix(p.next()?.trim_start_matches("0x"), 16).ok()
            })
            .collect();
        ids.into_iter()
            .filter_map(|id| {
                Round::for_career(Opponent::Area(id), 100, career())
                    .ok()
                    .map(Some)
            })
            .take(count)
            .collect()
    }
    fn id(r: Option<Round>) -> u32 {
        r.unwrap().opponent.npc_id()
    }
    fn actual_casters() -> Vec<Option<Round>> {
        [0x01094009, 0x0109719f]
            .into_iter()
            .map(|id| Some(Round::for_career(Opponent::Area(id), 100, career()).unwrap()))
            .collect()
    }
    fn populated(count: usize) -> (Field, Overflow, Vec<Option<Round>>) {
        let rounds = natives(count);
        assert_eq!(rounds.len(), count);
        let mut legacy = Field::default();
        let mut extra = Overflow::default();
        extra.prepare_checked(&mut legacy, &rounds).unwrap();
        for r in &rounds {
            assert!(extra.apply(&mut legacy, id(*r), Spell::Poison, 1).unwrap());
        }
        extra.validate(&legacy, true, &rounds).unwrap();
        (legacy, extra, rounds)
    }
    #[test]
    fn expanded_control_unused_is_exact_legacy_and_all_zero_append() {
        let rounds = natives(8);
        let mut old = Field::default();
        old.prepare_pools(&rounds);
        let mut legacy = old;
        let mut extra = Overflow::default();
        for (r, s) in rounds.iter().zip([
            Spell::SleepII,
            Spell::SlowII,
            Spell::BioII,
            Spell::EnfireII,
            Spell::Bind,
            Spell::Flash,
            Spell::Stun,
            Spell::PoisonII,
        ]) {
            assert_eq!(
                extra.apply(&mut legacy, id(*r), s, 1).unwrap(),
                old.apply(id(*r), s, 1)
            );
        }
        for tick in 1..=181 {
            old.advance_tick();
            extra.advance_tick(&mut legacy).unwrap();
            assert_eq!(legacy, old);
            assert_eq!(extra.pulses(&legacy, tick), old.pulses(tick));
        }
        assert!(!extra.used());
        assert_eq!(legacy.encode(true).unwrap(), old.encode(true).unwrap());
        let bytes = extra.encode(&legacy, true, &rounds).unwrap();
        assert_eq!(bytes, vec![0; RECORD_SIZE]);
        assert_eq!(
            Overflow::decode(&bytes, &legacy, true, &rounds).unwrap(),
            extra
        );
    }
    #[test]
    fn expanded_control_128_actual_native_statuses_and_129th_rollback() {
        let (mut legacy, mut extra, rounds) = populated(128);
        assert_eq!(extra.status_count(), 120);
        assert_eq!(legacy.enemies.iter().filter(|e| e.id != 0).count(), 8);
        let before = extra.encode(&legacy, true, &rounds).unwrap();
        let old = legacy;
        let more = natives(129);
        assert_eq!(more.len(), 129);
        assert!(extra
            .apply(&mut legacy, id(more[128]), Spell::Sleep, 1)
            .is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra.encode(&legacy, true, &rounds).unwrap(), before);
        assert!(extra.prepare_checked(&mut legacy, &more).is_err());
        assert_eq!(legacy, old);
        assert_eq!(extra.encode(&legacy, true, &rounds).unwrap(), before);
        let mut dup = rounds.clone();
        dup[127] = dup[0];
        assert!(extra.validate(&legacy, true, &dup).is_err());
        let decoded = Overflow::decode(&before, &legacy, true, &rounds).unwrap();
        assert_eq!(decoded, extra);
        assert_eq!(decoded.encode(&legacy, true, &rounds).unwrap(), before);
    }
    #[test]
    fn expanded_control_all16_families_use_real_legacy_rules_and_independent_timers() {
        let (mut legacy, mut extra, rounds) = populated(9);
        let target = id(rounds[8]);
        for s in [
            Spell::BioII,
            Spell::PoisonII,
            Spell::SleepII,
            Spell::Bind,
            Spell::Gravity,
            Spell::SlowII,
            Spell::ParalyzeII,
            Spell::Silence,
            Spell::Flash,
            Spell::Stun,
            Spell::EnfireII,
            Spell::EnblizzardII,
            Spell::EnaeroII,
            Spell::EnstoneII,
            Spell::EnthunderII,
            Spell::EnwaterII,
        ] {
            assert!(extra.apply(&mut legacy, target, s, 1).unwrap());
        }
        assert_eq!(
            extra
                .buffs(&legacy, target)
                .iter()
                .filter(|b| b.spell.is_some())
                .count(),
            16
        );
        assert!(!extra.apply(&mut legacy, target, Spell::Sleep, 1).unwrap());
        assert!(
            extra.asleep(&legacy, target)
                && extra.bound(&legacy, target)
                && extra.silenced(&legacy, target)
                && extra.stunned(&legacy, target)
                && extra.paralyzed(&legacy, target)
        );
        assert_eq!(extra.movement(&legacy, target), 0);
        assert_eq!(extra.paralyze_chance_percent(&legacy, target), 30);
        assert_eq!(extra.accuracy(&legacy, target, 100), 80);
        assert_eq!(extra.evasion(&legacy, target, 100), 90);
        assert_eq!(extra.outgoing(&legacy, target, 100), 90);
        assert_eq!(extra.incoming(&legacy, target, 100), 100);
        assert_eq!(
            extra.elemental_resistance_bonus(&legacy, target, Spell::WaterIII),
            super::super::ENSPELL_II_RESISTANCE_BONUS
        );
        assert!(extra.slow_pause(&legacy, target, 3));
        assert!(!extra.slow_pause(&legacy, target, 2));
        extra.hurt(&mut legacy, target, false, true).unwrap();
        assert!(extra.asleep(&legacy, target));
        assert!(extra.bound(&legacy, target));
        extra.hurt(&mut legacy, target, true, false).unwrap();
        assert!(!extra.asleep(&legacy, target));
        assert!(extra.bound(&legacy, target));
        extra.hurt(&mut legacy, target, true, true).unwrap();
        assert!(!extra.bound(&legacy, target));
        assert_eq!(
            extra.movement(&legacy, target),
            0,
            "independent Stun still prevents movement"
        );
        for _ in 0..120 {
            extra.advance_tick(&mut legacy).unwrap();
        }
        assert!(!extra.stunned(&legacy, target));
        assert_eq!(extra.movement(&legacy, target), 50);
        assert!(extra.pulses(&legacy, 179).is_empty());
        let pulses = extra.pulses(&legacy, 180);
        assert!(pulses
            .iter()
            .any(|(id, s, _)| *id == target && *s == Spell::BioII));
        assert!(pulses
            .iter()
            .any(|(id, s, _)| *id == target && *s == Spell::PoisonII));
        extra.clear_poison(&mut legacy, target).unwrap();
        assert!(extra
            .pulses(&legacy, 360)
            .iter()
            .all(|(id, s, _)| *id != target || *s != Spell::PoisonII));
        extra
            .clear_family(&mut legacy, target, Spell::Slow)
            .unwrap();
        assert!(!extra.slow_pause(&legacy, target, 6));
        extra.validate(&legacy, true, &rounds).unwrap();
    }
    #[test]
    fn expanded_control_overflow_lane_never_migrates_when_a_legacy_hole_opens() {
        let (mut legacy, mut extra, mut rounds) = populated(10);
        let target = id(rounds[8]);
        extra.apply(&mut legacy, target, Spell::SleepII, 1).unwrap();
        let duration = extra.buff_for(&legacy, target, Spell::SleepII).remaining;
        let original = extra.clone();
        assert!(Arc::ptr_eq(&extra.data, &original.data));
        rounds[0] = None;
        extra.reconcile(&mut legacy, &rounds).unwrap();
        assert!(!Arc::ptr_eq(&extra.data, &original.data));
        assert!(extra.apply(&mut legacy, target, Spell::SlowII, 1).unwrap());
        assert!(legacy.enemies.iter().all(|e| e.id != target));
        assert_eq!(
            extra.buff_for(&legacy, target, Spell::SleepII).remaining,
            duration
        );
        assert!(
            !original.slow_pause(&legacy, target, 3),
            "COW sibling cannot acquire the new Slow effect"
        );
        let more = natives(11);
        let newcomer = id(more[10]);
        rounds.push(more[10]);
        assert!(extra.apply(&mut legacy, newcomer, Spell::Bio, 1).unwrap());
        assert!(legacy.enemies.iter().any(|e| e.id == newcomer));
        assert!(extra.data.statuses.iter().any(|e| e.id == target));
        extra.validate(&legacy, true, &rounds).unwrap();
    }
    #[test]
    fn expanded_control_actual_two_eligible_casters_deplete_and_cold_without_refill() {
        let casters = actual_casters();
        let mut rounds = natives(8);
        rounds.extend(casters.iter().copied());
        let mut legacy = Field::default();
        let mut extra = Overflow::default();
        assert!(
            extra.validate(&legacy, true, &rounds).is_err(),
            "all eligible pools are required"
        );
        extra.prepare_checked(&mut legacy, &rounds).unwrap();
        for row in &rounds[..8] {
            extra
                .apply(&mut legacy, id(*row), Spell::Poison, 1)
                .unwrap();
        }
        extra
            .apply(&mut legacy, id(casters[0]), Spell::SleepII, 1)
            .unwrap();
        assert!(extra.data.statuses.iter().any(|e| e.id == id(casters[0])));
        assert!(
            legacy.pools.iter().any(|p| p.id == id(casters[0])),
            "status and MP lanes are independent"
        );
        assert_eq!(extra.mp(&legacy, id(casters[0])), Some(500));
        assert_eq!(extra.mp(&legacy, id(casters[1])), Some(700));
        assert_eq!(
            extra.drain_mp(&mut legacy, id(casters[0]), 600).unwrap(),
            500
        );
        assert_eq!(extra.drain_mp(&mut legacy, id(casters[1]), 37).unwrap(), 37);
        extra
            .apply(&mut legacy, id(casters[0]), Spell::SleepII, 1)
            .unwrap();
        extra.prepare_checked(&mut legacy, &rounds).unwrap();
        assert_eq!(extra.mp(&legacy, id(casters[0])), Some(0));
        assert_eq!(extra.mp(&legacy, id(casters[1])), Some(663));
        let old = legacy.encode(true).unwrap();
        let bytes = extra.encode(&legacy, true, &rounds).unwrap();
        let mut restored_legacy = Field::decode(&old, true).unwrap();
        let mut restored = Overflow::decode(&bytes, &restored_legacy, true, &rounds).unwrap();
        restored
            .prepare_checked(&mut restored_legacy, &rounds)
            .unwrap();
        assert_eq!(restored.mp(&restored_legacy, id(casters[0])), Some(0));
        assert_eq!(restored.mp(&restored_legacy, id(casters[1])), Some(663));
        assert_eq!(restored_legacy.encode(true).unwrap(), old);
        assert_eq!(
            restored.encode(&restored_legacy, true, &rounds).unwrap(),
            bytes
        );
        let ordinary = natives(1);
        restored
            .prepare_checked(&mut restored_legacy, &ordinary)
            .unwrap();
        assert_eq!(restored.mp(&restored_legacy, id(casters[0])), None);
    }
    #[test]
    fn expanded_control_128_pool_allocator_capacity_is_separate_from_actual_caster_admission() {
        // The frozen catalog supplies only Ruby and High Priest. These128
        // analytical IDs prove the private row allocator's finite capacity and
        // no-refill rule using caps obtained from their real bound References.
        // They are never supplied to public Round validation or decoded as
        // fabricated current casters; no new MP eligibility is claimed.
        let real = actual_casters();
        let caps = [
            super::super::pool_cap(real[0].unwrap()).unwrap(),
            super::super::pool_cap(real[1].unwrap()).unwrap(),
        ];
        let eligible: Vec<_> = (0..128u32)
            .map(|n| (0x02000000 + n, caps[n as usize % 2]))
            .collect();
        let mut legacy = Field::default();
        let mut extra = Overflow::default();
        extra.prepare_pool_rows(&mut legacy, &eligible).unwrap();
        assert_eq!(extra.pool_count(), 120);
        let target = eligible[8].0;
        assert_eq!(extra.drain_mp(&mut legacy, target, 91).unwrap(), 91);
        for &(id, _) in &eligible[8..16] {
            extra.apply(&mut legacy, id, Spell::SleepII, 1).unwrap();
        }
        extra
            .apply(&mut legacy, eligible[0].0, Spell::Poison, 1)
            .unwrap();
        assert!(legacy.enemies.iter().any(|e| e.id == target));
        assert!(extra.data.pools.iter().any(|p| p.id == target));
        assert!(legacy.pools.iter().any(|p| p.id == eligible[0].0));
        assert!(extra.data.statuses.iter().any(|e| e.id == eligible[0].0));
        let saved = extra.clone();
        let saved_old = legacy;
        let mut too_many = eligible.clone();
        too_many.push((0x02000100, caps[0]));
        assert!(extra.prepare_pool_rows(&mut legacy, &too_many).is_err());
        assert_eq!(legacy, saved_old);
        assert_eq!(extra, saved);
        legacy.pools[0] = Pool::default();
        legacy
            .pools
            .sort_by_key(|p| if p.id == 0 { u32::MAX } else { p.id });
        let remaining: Vec<_> = eligible.iter().copied().skip(1).collect();
        extra.prepare_pool_rows(&mut legacy, &remaining).unwrap();
        assert_eq!(extra.mp(&legacy, target), Some(caps[0] - 91));
        assert!(legacy.pools.iter().all(|p| p.id != target));
        assert!(extra.data.pools.iter().any(|p| p.id == target));
        assert!(
            extra.validate(&legacy, true, &real).is_err(),
            "allocator-only fixture cannot pass actual-owner validation"
        );
    }
    #[test]
    fn expanded_control_codec_rejects_padding_duplicate_lanes_and_actual_context_mismatch() {
        let (legacy, extra, rounds) = populated(10);
        let bytes = extra.encode(&legacy, true, &rounds).unwrap();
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
            HEADER + 4,
            HEADER + 15,
            HEADER + 2 * STATUS_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            assert!(
                Overflow::decode(&bad, &legacy, true, &rounds).is_err(),
                "accepted corruption at{at}"
            );
        }
        let mut duplicate = bytes.clone();
        duplicate[HEADER..HEADER + 4].copy_from_slice(&legacy.enemies[0].id.to_le_bytes());
        assert!(Overflow::decode(&duplicate, &legacy, true, &rounds).is_err());
        let mut wrong = rounds.clone();
        wrong[8] = None;
        assert!(Overflow::decode(&bytes, &legacy, true, &wrong).is_err());
        assert!(Overflow::decode(&bytes[..RECORD_SIZE - 1], &legacy, true, &rounds).is_err());
        let mut long = bytes.clone();
        long.push(0);
        assert!(Overflow::decode(&long, &legacy, true, &rounds).is_err());
        assert!(Overflow::decode(&bytes, &legacy, false, &rounds).is_err());
        let mut retired = extra.clone();
        let mut old = legacy;
        retired.reconcile(&mut old, &[]).unwrap();
        assert!(retired.used() && retired.is_empty());
        let inert = retired.encode(&old, true, &[]).unwrap();
        assert_ne!(inert, vec![0; RECORD_SIZE]);
        assert_eq!(Overflow::decode(&inert, &old, true, &[]).unwrap(), retired);
    }
    #[test]
    fn expanded_control_enspell_only_disabled_policy_and_expiry_before_pulse_are_preserved() {
        let rounds = natives(9);
        let mut legacy = Field::default();
        let mut extra = Overflow::default();
        for r in &rounds {
            extra
                .apply(&mut legacy, id(*r), Spell::EnfireII, 1)
                .unwrap();
        }
        extra.validate(&legacy, false, &rounds).unwrap();
        let bytes = extra.encode(&legacy, false, &rounds).unwrap();
        assert_eq!(
            Overflow::decode(&bytes, &legacy, false, &rounds).unwrap(),
            extra
        );
        let target = id(rounds[8]);
        extra.clear_ailments(&mut legacy, target).unwrap();
        extra
            .apply_duration(&mut legacy, target, Spell::Poison, 1)
            .unwrap();
        extra.advance_tick(&mut legacy).unwrap();
        assert!(extra.pulses(&legacy, 180).is_empty());
        assert_eq!(extra.buff_for(&legacy, target, Spell::Poison).remaining, 0);
    }
}
