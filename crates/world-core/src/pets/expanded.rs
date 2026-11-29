//! Checked PET128 native hate and132 captured channels. The two original pet
//! States remain the sole resource, generation, benefit and action authorities.
//! Returned settlement obligations MUST be consumed by the outer Authority
//! candidate's actual lease-return/channel-cancellation adapters before publish.
use super::{CasterBinding, Field, Hate, Lease, Owner, Recipient, State, Tick};
use std::sync::Arc;

pub const NATIVE_CAPACITY: usize = 128;
pub const HATE_EXTRA: usize = NATIVE_CAPACITY - super::HATE_CAPACITY;
pub const CAST_CAPACITY: usize = 132;
pub const CAST_EXTRA: usize = CAST_CAPACITY - super::CAST_CAPACITY;
pub const RECORD_SIZE: usize = 5408;
pub const PLAYER_MELEE: u32 = u32::MAX;
pub const PET_SPELL: u32 = u32::MAX - 1;
pub const PET_PROJECTILE: u32 = u32::MAX - 2;
pub const PET_DARK: u32 = u32::MAX - 3;
const HEADER: usize = 64;
const HATE_ROW: usize = 8;
const CAST_ROW: usize = 28;
const HOSTILE_AT: usize = HEADER + HATE_EXTRA * HATE_ROW;
const CASTS_AT: usize = HOSTILE_AT + HATE_EXTRA * HATE_ROW;
const MAGIC: &[u8; 8] = b"FFXIPTX1";
const POLICY: &str = "pet-overflow-v1:128-native-hate-each:132-unique-casters:legacy11-hate8-capture-authoritative:117x8-each124x28-header64:actual-pet-owner-generation-world:no-new-allocator:no-WYV1-padding-use:claim-zero-membership:set-zero-removes:one-real-State-tick:returned-paid-cancellation-and-expiry-lease-obligations:used-empty-world-until-arrival-canonical-unbound-history";
pub fn identity() -> u64 {
    crate::area::fingerprint(&[POLICY.as_bytes(), &super::wyvern_identity().to_le_bytes()].concat())
}
pub fn validate_definition() -> Result<(), String> {
    super::validate_definition()?;
    if HATE_EXTRA != 117 || CAST_EXTRA != 124 || CASTS_AT + CAST_EXTRA * CAST_ROW != RECORD_SIZE {
        return Err("PET overflow dimensions differ from policy".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Player,
    Hostile,
}
impl Side {
    fn index(self) -> usize {
        match self {
            Self::Player => 0,
            Self::Hostile => 1,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Life {
    generation: u32,
    owner: u32,
}
impl Life {
    fn actual(state: State, side: Side) -> Option<Self> {
        match (side, state.owner()) {
            (Side::Player, Some(Owner::Player)) => Some(Self {
                generation: state.generation(),
                owner: 0,
            }),
            (Side::Hostile, Some(Owner::Hostile(owner))) => Some(Self {
                generation: state.generation(),
                owner,
            }),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    used: bool,
    world: Option<(u64, u64)>,
    lives: [Option<Life>; 2],
    hate: [Vec<Hate>; 2],
    casts: Vec<CasterBinding>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overflow {
    data: Arc<Data>,
}
/// Native entries plus four distinct actual player channel aliases. No channel
/// is allocated per pet recipient, and no native caster can occupy two rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caster {
    Native(u32),
    PlayerSpell,
    PlayerProjectile,
    PlayerDark,
    PlayerMelee,
}
pub fn caster(id: u32) -> Result<Caster, String> {
    Ok(match id {
        PLAYER_MELEE => Caster::PlayerMelee,
        PET_SPELL => Caster::PlayerSpell,
        PET_PROJECTILE => Caster::PlayerProjectile,
        PET_DARK => Caster::PlayerDark,
        _ => {
            crate::enemies::builtin()?.actor(id)?;
            Caster::Native(id)
        }
    })
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settlement {
    /// Actual source leases, never reconstructed return bodies. Only Charmed
    /// leases imply a native HP return; callers also settle job/controller links.
    pub leases: [Option<Lease>; 2],
    /// Cancel the corresponding actual paid channels without refunding costs.
    pub cancelled: Vec<CasterBinding>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickResult {
    pub ticks: [Tick; 2],
    /// Event evidence only; never encode these as the published Field. Apply
    /// post-clock/periodic packets before consuming retirement obligations.
    pub pre_recipients: [Option<Recipient>; 2],
    pub post_tick: [State; 2],
    pub settlement: Settlement,
}
/// Independently obtained actual paid clocks. Restore requires exact elapsed;
/// retain_casts separately keeps the frozen >= stored-elapsed rule.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub enabled: bool,
    pub scene: u64,
    pub population: u64,
    pub natives: &'a [u32],
    pub paid: &'a [(u32, u16, u16)],
    pub friendly_mask: u8,
}
pub struct View<'a> {
    legacy: &'a Field,
    overflow: &'a Overflow,
}
fn pet(field: &Field, side: Side) -> State {
    match side {
        Side::Player => field.player,
        Side::Hostile => field.hostile,
    }
}
fn pet_mut(field: &mut Field, side: Side) -> &mut State {
    match side {
        Side::Player => &mut field.player,
        Side::Hostile => &mut field.hostile,
    }
}
fn one_hate(mut state: State, row: Hate) -> State {
    state.hate = [Hate::default(); super::HATE_CAPACITY];
    state.hate[0] = row;
    state
}
fn one_cast(mut field: Field, row: CasterBinding) -> Field {
    field.casters = [None; super::CAST_CAPACITY];
    field.casters[0] = Some(row);
    field
}
fn legacy_casts(field: &Field) -> Result<Vec<CasterBinding>, String> {
    let mut rows = Vec::new();
    let mut empty = false;
    let mut previous = 0;
    for entry in field.casters {
        match entry {
            None => empty = true,
            Some(e) => {
                if empty
                    || e.caster <= previous
                    || e.spell == 0
                    || !super::valid_recipient(e.recipient)
                {
                    return Err("Noncanonical original captured channels".into());
                }
                previous = e.caster;
                rows.push(e);
            }
        }
    }
    Ok(rows)
}
fn recipient_live(field: &Field, r: Recipient, world: Option<(u64, u64)>) -> bool {
    if !field.recipient(r) {
        return false;
    }
    let state = match r {
        Recipient::PlayerPet { .. } => Some(field.player),
        Recipient::HostilePet { .. } => Some(field.hostile),
        _ => None,
    };
    state.is_none_or(|s| world.is_none_or(|w| s.placed() && (s.scene(), s.population()) == w))
}
impl View<'_> {
    fn hate(&self, side: Side, target: u32) -> Option<Hate> {
        pet(self.legacy, side)
            .hate
            .into_iter()
            .chain(self.overflow.data.hate[side.index()].iter().copied())
            .find(|h| h.target == target && target != 0)
    }
    pub fn enmity_entry(&self, side: Side, target: u32) -> Option<(u16, u16)> {
        self.hate(side, target).map(|h| (h.ce, h.ve))
    }
    pub fn enmity_score(&self, side: Side, target: u32) -> u32 {
        self.hate(side, target)
            .map_or(0, |h| u32::from(h.ce) + u32::from(h.ve))
    }
    pub fn enmity_targets(&self, side: Side) -> impl Iterator<Item = u32> + '_ {
        pet(self.legacy, side)
            .hate
            .into_iter()
            .chain(self.overflow.data.hate[side.index()].iter().copied())
            .filter(|h| h.target != 0)
            .map(|h| h.target)
    }
    pub fn cast_bindings(&self) -> impl Iterator<Item = CasterBinding> + '_ {
        self.legacy
            .casters
            .into_iter()
            .flatten()
            .chain(self.overflow.data.casts.iter().copied())
    }
    pub fn cast_recipient(&self, caster: u32, spell: u16) -> Option<Recipient> {
        self.cast_bindings()
            .find(|e| e.caster == caster && e.spell == spell)
            .map(|e| e.recipient)
    }
}
impl Overflow {
    pub fn used(&self) -> bool {
        self.data.used
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.data.world
    }
    pub fn hate_count(&self, side: Side) -> usize {
        self.data.hate[side.index()].len()
    }
    pub fn cast_count(&self) -> usize {
        self.data.casts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.hate.iter().all(Vec::is_empty) && self.data.casts.is_empty()
    }
    fn canonical(&self) -> Result<(), String> {
        if !self.used() {
            return if *self.data == Data::default() {
                Ok(())
            } else {
                Err("Unused PET overflow contains state".into())
            };
        }
        let Some((scene, population)) = self.world() else {
            return if self.is_empty() && self.data.lives == [None; 2] {
                Ok(())
            } else {
                Err("Unbound PET history contains rows or owners".into())
            };
        };
        if scene == 0 || population == 0 {
            return Err("Bound PET overflow world is zero".into());
        }
        for side in [Side::Player, Side::Hostile] {
            let i = side.index();
            let life = self.data.lives[i];
            if self.hate_count(side) > HATE_EXTRA
                || !self.data.hate[i].is_empty() && life.is_none()
                || life
                    .is_some_and(|l| l.generation == 0 || (side == Side::Player) != (l.owner == 0))
            {
                return Err("Invalid PET hate owner/extent".into());
            }
            let mut previous = 0;
            for h in &self.data.hate[i] {
                if h.target == 0 || h.target <= previous || h.ce > 10000 || h.ve > 10000 {
                    return Err("Invalid PET overflow hate row/order".into());
                }
                previous = h.target;
            }
        }
        if self.cast_count() > CAST_EXTRA {
            return Err("PET overflow capture extent exceeded".into());
        }
        let mut previous = 0;
        for e in &self.data.casts {
            if e.caster <= previous || e.spell == 0 || !super::valid_recipient(e.recipient) {
                return Err("Invalid PET overflow captured row/order".into());
            }
            previous = e.caster;
        }
        Ok(())
    }
    fn structural(&self, field: &Field) -> Result<(), String> {
        validate_definition()?;
        self.canonical()?;
        legacy_casts(field)?;
        // Lifecycle settlement may legitimately see stale recipient generations;
        // source resource records and all row grammar still require validation.
        let mut sources = *field;
        sources.casters = [None; super::CAST_CAPACITY];
        for side in [Side::Player, Side::Hostile] {
            let s = pet_mut(&mut sources, side);
            if s.opposing_hate.is_some_and(|(r, _, _)| !field.recipient(r)) {
                s.opposing_hate = None;
            }
        }
        sources.validate_record()?;
        for side in [Side::Player, Side::Hostile] {
            let old = pet(field, side);
            let extra = &self.data.hate[side.index()];
            if old.hate.iter().filter(|h| h.target != 0).count() + extra.len() > NATIVE_CAPACITY
                || extra
                    .iter()
                    .any(|h| old.hate.iter().any(|o| o.target == h.target))
            {
                return Err("PET native hate exceeds128 or duplicates a lane".into());
            }
        }
        if field.casters.iter().flatten().count() + self.cast_count() > CAST_CAPACITY
            || self.data.casts.iter().any(|e| {
                field
                    .casters
                    .iter()
                    .flatten()
                    .any(|old| old.caster == e.caster)
            })
        {
            return Err("PET captures exceed132 or duplicate a caster".into());
        }
        Ok(())
    }
    pub fn checked_view<'a>(&'a self, field: &'a Field) -> Result<View<'a>, String> {
        self.structural(field)?;
        field.validate_record()?;
        if let Some(world) = self.world() {
            for side in [Side::Player, Side::Hostile] {
                let s = pet(field, side);
                let life = self.data.lives[side.index()];
                if s.placed() && (s.scene(), s.population()) != world {
                    return Err("PET overflow differs from placed source world".into());
                }
                if let Some(l) = life {
                    if !s.present()
                        || s.generation() != l.generation
                        || Life::actual(s, side) != Some(l)
                    {
                        return Err("PET overflow retains another source generation/owner".into());
                    }
                }
                if !self.data.hate[side.index()].is_empty()
                    && (!s.alive() || !s.placed() || Life::actual(s, side) != life)
                {
                    return Err("PET overflow hate lacks its living placed generation".into());
                }
            }
            for e in field.casters.iter().flatten().chain(&self.data.casts) {
                caster(e.caster)?;
                if !recipient_live(field, e.recipient, Some(world)) {
                    return Err("Captured PET recipient is stale or unplaced".into());
                }
            }
        }
        Ok(View {
            legacy: field,
            overflow: self,
        })
    }
    fn bind(&mut self, field: &Field, world: (u64, u64)) -> Result<(), String> {
        if world.0 == 0 || world.1 == 0 || self.world().is_some_and(|w| w != world) {
            return Err("PET overflow requires its nonzero actual world".into());
        }
        for side in [Side::Player, Side::Hostile] {
            let s = pet(field, side);
            if s.placed() && (s.scene(), s.population()) != world {
                return Err("PET source world differs from overflow admission".into());
            }
        }
        let data = Arc::make_mut(&mut self.data);
        data.used = true;
        data.world = Some(world);
        Ok(())
    }
    fn staged<T>(
        &mut self,
        field: &mut Field,
        op: impl FnOnce(&mut Field, &mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.checked_view(field)?;
        let mut f = *field;
        let mut next = self.clone();
        let result = op(&mut f, &mut next)?;
        next.checked_view(&f)?;
        *field = f;
        *self = next;
        Ok(result)
    }
    fn edit_hate<T>(
        &mut self,
        field: &mut Field,
        side: Side,
        target: u32,
        create: bool,
        op: impl FnOnce(&mut State) -> Result<T, String>,
    ) -> Result<T, String> {
        self.staged(field, |f, next| {
            let s = pet(f, side);
            let i = side.index();
            if s.hate.iter().any(|h| h.target == target && target != 0) {
                return op(pet_mut(f, side));
            }
            if let Some(at) = next.data.hate[i]
                .iter()
                .position(|h| h.target == target && target != 0)
            {
                let mut row = one_hate(s, next.data.hate[i][at]);
                let result = op(&mut row)?;
                let rows = &mut Arc::make_mut(&mut next.data).hate[i];
                if row.hate[0].target == 0 {
                    rows.remove(at);
                } else {
                    rows[at] = row.hate[0];
                }
                return Ok(result);
            }
            if !create || s.hate.iter().any(|h| h.target == 0) {
                return op(pet_mut(f, side));
            }
            if next.hate_count(side) == HATE_EXTRA {
                return Err("Complete PET native hate capacity exhausted".into());
            }
            crate::enemies::builtin()?.actor(target)?;
            let mut row = one_hate(s, Hate::default());
            let result = op(&mut row)?;
            if row.hate[0].target == 0 {
                return Ok(result);
            }
            next.bind(f, (s.scene(), s.population()))?;
            let data = Arc::make_mut(&mut next.data);
            data.lives[i] = Life::actual(s, side);
            data.hate[i].push(row.hate[0]);
            data.hate[i].sort_by_key(|h| h.target);
            Ok(result)
        })
    }
    pub fn enmity_claim(
        &mut self,
        field: &mut Field,
        side: Side,
        target: u32,
        ce: u16,
        ve: u16,
    ) -> Result<(), String> {
        self.edit_hate(field, side, target, true, |s| {
            s.enmity_claim(target, ce, ve)
        })
    }
    pub fn enmity_damage(
        &mut self,
        field: &mut Field,
        side: Side,
        target: u32,
        hp: u16,
    ) -> Result<(), String> {
        if hp == 0 {
            self.checked_view(field)?;
            return Ok(());
        }
        self.edit_hate(field, side, target, true, |s| s.enmity_damage(target, hp))
    }
    pub fn set_enmity(
        &mut self,
        field: &mut Field,
        side: Side,
        target: u32,
        ce: u16,
        ve: u16,
    ) -> Result<bool, String> {
        self.edit_hate(field, side, target, ce != 0 || ve != 0, |s| {
            s.set_enmity(target, ce, ve)
        })
    }
    pub fn enmity_space(
        &self,
        field: &Field,
        side: Side,
        target: u32,
    ) -> Result<(u16, u16), String> {
        let view = self.checked_view(field)?;
        let s = pet(field, side);
        if !s.alive() || !s.placed() || target == 0 {
            return Err("Pet threat requires a living placed source".into());
        }
        if let Some((ce, ve)) = view.enmity_entry(side, target) {
            return Ok((10000 - ce, 10000 - ve));
        }
        if view.enmity_targets(side).count() == NATIVE_CAPACITY {
            return Err("Complete PET native hate capacity exhausted".into());
        }
        Ok((10000, 10000))
    }
    pub fn enmity_hurt(
        &mut self,
        field: &mut Field,
        side: Side,
        target: u32,
        hp: u16,
    ) -> Result<(), String> {
        self.edit_hate(field, side, target, false, |s| {
            s.enmity_hurt(target, hp);
            Ok(())
        })
    }
    pub fn retain_enemies(
        &mut self,
        field: &mut Field,
        side: Side,
        ids: &[u32],
    ) -> Result<(), String> {
        self.staged(field, |f, next| {
            pet_mut(f, side).retain_enemies(ids);
            if !next.data.hate[side.index()].is_empty() {
                Arc::make_mut(&mut next.data).hate[side.index()]
                    .retain(|h| ids.contains(&h.target));
            }
            Ok(())
        })
    }
    pub fn bind_cast(
        &mut self,
        field: &mut Field,
        caster_id: u32,
        spell: u16,
        elapsed: u16,
        recipient: Recipient,
        world: (u64, u64),
    ) -> Result<(), String> {
        self.staged(field, |f, next| {
            if next.world().is_some_and(|w| w != world) {
                return Err("PET captured channel belongs to another world".into());
            }
            if f.casters.iter().flatten().any(|e| e.caster == caster_id) {
                return f.bind_cast(caster_id, spell, elapsed, recipient);
            }
            if let Some(at) = next.data.casts.iter().position(|e| e.caster == caster_id) {
                let mut row = one_cast(*f, next.data.casts[at]);
                row.bind_cast(caster_id, spell, elapsed, recipient)?;
                Arc::make_mut(&mut next.data).casts[at] = row.casters[0].unwrap();
                return Ok(());
            }
            if f.casters.iter().any(Option::is_none) {
                return f.bind_cast(caster_id, spell, elapsed, recipient);
            }
            if next.cast_count() == CAST_EXTRA {
                return Err("Complete PET capture capacity exhausted".into());
            }
            caster(caster_id)?;
            let mut row = *f;
            row.casters = [None; super::CAST_CAPACITY];
            row.bind_cast(caster_id, spell, elapsed, recipient)?;
            next.bind(f, world)?;
            let rows = &mut Arc::make_mut(&mut next.data).casts;
            rows.push(row.casters[0].unwrap());
            rows.sort_by_key(|r| r.caster);
            Ok(())
        })
    }
    pub fn advance_cast(
        &mut self,
        field: &mut Field,
        caster: u32,
        spell: u16,
        elapsed: u16,
    ) -> Result<bool, String> {
        self.staged(field, |f, next| {
            if f.casters.iter().flatten().any(|e| e.caster == caster) {
                return Ok(f.advance_cast(caster, spell, elapsed));
            }
            if let Some(at) = next
                .data
                .casts
                .iter()
                .position(|e| e.caster == caster && e.spell == spell)
            {
                let mut row = one_cast(*f, next.data.casts[at]);
                let result = row.advance_cast(caster, spell, elapsed);
                Arc::make_mut(&mut next.data).casts[at] = row.casters[0].unwrap();
                return Ok(result);
            }
            Ok(false)
        })
    }
    pub fn clear_cast(
        &mut self,
        field: &mut Field,
        caster: u32,
    ) -> Result<Option<CasterBinding>, String> {
        self.staged(field, |f, next| {
            let old = f
                .casters
                .iter()
                .flatten()
                .chain(&next.data.casts)
                .find(|e| e.caster == caster)
                .copied();
            f.clear_cast(caster);
            if let Some(at) = next.data.casts.iter().position(|e| e.caster == caster) {
                Arc::make_mut(&mut next.data).casts.remove(at);
            }
            Ok(old)
        })
    }
    pub fn retain_casts(
        &mut self,
        field: &mut Field,
        paid: &[(u32, u16, u16)],
    ) -> Result<Vec<CasterBinding>, String> {
        self.staged(field, |f, next| {
            let removed: Vec<_> = f
                .casters
                .iter()
                .flatten()
                .chain(&next.data.casts)
                .filter(|e| {
                    !paid
                        .iter()
                        .any(|(a, s, t)| *a == e.caster && *s == e.spell && *t >= e.elapsed)
                })
                .copied()
                .collect();
            f.retain_casts(paid);
            if !next.data.casts.is_empty() {
                Arc::make_mut(&mut next.data).casts.retain(|e| {
                    paid.iter()
                        .any(|(a, s, t)| *a == e.caster && *s == e.spell && *t >= e.elapsed)
                });
            }
            Ok(removed)
        })
    }
    fn settle_links(&mut self, field: &mut Field) -> Result<Vec<CasterBinding>, String> {
        if let Some(world) = self.world() {
            for side in [Side::Player, Side::Hostile] {
                let s = pet(field, side);
                if s.placed() && (s.scene(), s.population()) != world {
                    return Err("Explicit PET arrival is required before world change".into());
                }
                let i = side.index();
                let previous = self.data.lives[i];
                let changed = previous.is_some_and(|l| {
                    s.generation() != l.generation
                        || s.present() && Life::actual(s, side) != Some(l)
                });
                if changed || !s.alive() || !s.placed() {
                    let data = Arc::make_mut(&mut self.data);
                    data.hate[i].clear();
                    if previous.is_some() {
                        data.lives[i] = Life::actual(s, side);
                    }
                }
            }
        }
        for side in [Side::Player, Side::Hostile] {
            let stale = pet(field, side)
                .opposing_hate
                .is_some_and(|(r, _, _)| !field.recipient(r));
            if stale {
                pet_mut(field, side).opposing_hate = None;
            }
        }
        let removed: Vec<_> = field
            .casters
            .iter()
            .flatten()
            .chain(&self.data.casts)
            .filter(|e| !recipient_live(field, e.recipient, self.world()))
            .copied()
            .collect();
        for e in &removed {
            field.clear_cast(e.caster);
        }
        if !removed.is_empty() {
            Arc::make_mut(&mut self.data)
                .casts
                .retain(|e| !removed.iter().any(|old| old.caster == e.caster));
        }
        Ok(removed)
    }
    /// Explicit lifecycle reconciliation, including stale original PCR rows.
    /// The returned real-channel cancellations are mandatory outer obligations.
    pub fn reconcile(&mut self, field: &mut Field) -> Result<Settlement, String> {
        self.structural(field)?;
        let mut f = *field;
        let mut next = self.clone();
        let cancelled = next.settle_links(&mut f)?;
        next.checked_view(&f)?;
        *field = f;
        *self = next;
        Ok(Settlement {
            cancelled,
            ..Settlement::default()
        })
    }
    pub fn retire(&mut self, field: &mut Field, side: Side) -> Result<Settlement, String> {
        self.staged(field, |f, next| {
            let mut leases = [None; 2];
            leases[side.index()] = pet_mut(f, side).retire();
            let cancelled = next.settle_links(f)?;
            Ok(Settlement { leases, cancelled })
        })
    }
    fn arrival(&mut self, field: &mut Field, local: bool) -> Result<Settlement, String> {
        self.staged(field, |f, next| {
            let leases = [f.player.lease(), f.hostile.lease()];
            let cancelled = f
                .casters
                .iter()
                .flatten()
                .chain(&next.data.casts)
                .copied()
                .collect();
            if local {
                f.arrive_local();
            } else {
                f.arrive();
            }
            let used = next.used();
            next.data = Arc::new(Data {
                used,
                ..Data::default()
            });
            Ok(Settlement { leases, cancelled })
        })
    }
    pub fn arrive_local(&mut self, field: &mut Field) -> Result<Settlement, String> {
        self.arrival(field, true)
    }
    pub fn arrive(&mut self, field: &mut Field) -> Result<Settlement, String> {
        self.arrival(field, false)
    }
    /// Exact old clocks once each. Expiry is retired only on this staged
    /// candidate, with its actual post-tick Lease returned for mandatory native
    /// return before outer publication. No native return is performed here.
    pub fn tick(&mut self, field: &mut Field) -> Result<TickResult, String> {
        self.staged(field, |f, next| {
            let pre_recipients = [f.player.recipient(), f.hostile.recipient()];
            let ticks = [f.player.tick(), f.hostile.tick()];
            let post_tick = [f.player, f.hostile];
            let mut leases = [None; 2];
            for side in [Side::Player, Side::Hostile] {
                let i = side.index();
                if !next.data.hate[i].is_empty() {
                    for h in &mut Arc::make_mut(&mut next.data).hate[i] {
                        h.ve = h.ve.saturating_sub(1);
                    }
                }
                if ticks[i].expired {
                    leases[i] = pet_mut(f, side).retire();
                }
            }
            let cancelled = next.settle_links(f)?;
            Ok(TickResult {
                pre_recipients,
                post_tick,
                ticks,
                settlement: Settlement { leases, cancelled },
            })
        })
    }
    /// Explicit local table reset. Native-target cancellation follows the old
    /// retain_enemies semantics; outer job receipts must settle on the same
    /// candidate. This does not refill resources or reset paid generation/clocks.
    pub fn clear(&mut self, field: &mut Field) -> Result<Vec<CasterBinding>, String> {
        self.staged(field, |f, next| {
            let cancelled = f
                .casters
                .iter()
                .flatten()
                .chain(&next.data.casts)
                .copied()
                .collect();
            f.player.retain_enemies(&[]);
            f.hostile.retain_enemies(&[]);
            f.casters = [None; super::CAST_CAPACITY];
            *next = Self::default();
            Ok(cancelled)
        })
    }
    pub fn validate(&self, field: &Field, ctx: Context<'_>) -> Result<(), String> {
        let view = self.checked_view(field)?;
        if ctx.natives.len() > NATIVE_CAPACITY
            || ctx
                .natives
                .iter()
                .enumerate()
                .any(|(i, id)| *id == 0 || ctx.natives[..i].contains(id))
            || ctx.paid.len() > CAST_CAPACITY
            || ctx
                .paid
                .iter()
                .enumerate()
                .any(|(i, (id, _, _))| ctx.paid[..i].iter().any(|(old, _, _)| old == id))
        {
            return Err(
                "PET context exceeds complete bounds or duplicates an owner/channel".into(),
            );
        }
        if self.used() {
            if !ctx.enabled {
                return Err("PET overflow requires its admitted policy".into());
            }
            if self.world().is_none() && ctx.scene == 0 && ctx.population == 0 {
                if !ctx.natives.is_empty()
                    || !ctx.paid.is_empty()
                    || view.cast_bindings().next().is_some()
                    || [Side::Player, Side::Hostile].into_iter().any(|side| {
                        let source = pet(field, side);
                        source.placed()
                            || source.typed_threat()
                            || view.enmity_targets(side).next().is_some()
                    })
                {
                    return Err(
                        "Worldless PET history retains owners, paid channels or placed threat"
                            .into(),
                    );
                }
                return Ok(());
            }
            if ctx.scene == 0
                || ctx.population == 0
                || self
                    .world()
                    .is_some_and(|w| w != (ctx.scene, ctx.population))
            {
                return Err("PET overflow lacks its admitted actual world".into());
            }
            for id in ctx.natives {
                crate::enemies::builtin()?.actor(*id)?;
            }
            for (id, _, _) in ctx.paid {
                if matches!(caster(*id)?,Caster::Native(n)if !ctx.natives.contains(&n)) {
                    return Err("Paid native channel has no actual owner".into());
                }
            }
        }
        for side in [Side::Player, Side::Hostile] {
            let source = pet(field, side);
            if self.used()
                && source.placed()
                && (source.scene(), source.population()) != (ctx.scene, ctx.population)
            {
                return Err("PET source differs from the actual context world".into());
            }
            if self.used()
                && side == Side::Hostile
                && source.placed()
                && matches!(source.owner(), Some(Owner::Hostile(id)) if !ctx.natives.contains(&id))
            {
                return Err("Hostile PET lacks its actual native owner".into());
            }
            if view
                .enmity_targets(side)
                .any(|id| !ctx.natives.contains(&id))
            {
                return Err("PET native hate retains a retired body".into());
            }
        }
        for e in view.cast_bindings() {
            if self.used()
                && !matches!(caster(e.caster)?, Caster::Native(_))
                && ctx.friendly_mask & 1 == 0
            {
                return Err("Captured player channel lacks its living owner".into());
            }
            if !ctx
                .paid
                .iter()
                .any(|(id, s, t)| *id == e.caster && *s == e.spell && *t == e.elapsed)
            {
                return Err("Captured PET channel differs from its actual paid clock".into());
            }
            if self.used()
                && matches!(caster(e.caster)?,Caster::Native(id)if !ctx.natives.contains(&id))
            {
                return Err("Captured native channel lacks its actual owner".into());
            }
            let permitted = match e.recipient {
                Recipient::Player => ctx.friendly_mask & 1 != 0,
                Recipient::Companion(m) => ctx.friendly_mask & (1 << m as u8) != 0,
                Recipient::PlayerPet { .. } => {
                    ctx.friendly_mask & 1 != 0
                        && recipient_live(field, e.recipient, Some((ctx.scene, ctx.population)))
                }
                Recipient::HostilePet { .. } => {
                    recipient_live(field, e.recipient, Some((ctx.scene, ctx.population)))
                }
            };
            if !permitted {
                return Err("Captured PET channel retains an unavailable recipient".into());
            }
        }
        Ok(())
    }
    pub fn encode(&self, field: &Field) -> Result<Vec<u8>, String> {
        self.checked_view(field)?;
        let mut b = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        super::put32(&mut b, 8, 1);
        super::put16(&mut b, 12, self.hate_count(Side::Player) as u16);
        super::put16(&mut b, 14, self.hate_count(Side::Hostile) as u16);
        super::put16(&mut b, 16, self.cast_count() as u16);
        super::put16(&mut b, 18, if self.world().is_some() { 3 } else { 1 });
        if let Some(l) = self.data.lives[0] {
            super::put32(&mut b, 20, l.generation);
        }
        if let Some(l) = self.data.lives[1] {
            super::put32(&mut b, 24, l.generation);
            super::put32(&mut b, 28, l.owner);
        }
        super::put64(&mut b, 32, identity());
        if let Some((s, p)) = self.world() {
            super::put64(&mut b, 40, s);
            super::put64(&mut b, 48, p);
        }
        for side in [Side::Player, Side::Hostile] {
            let start = if side == Side::Player {
                HEADER
            } else {
                HOSTILE_AT
            };
            for (i, h) in self.data.hate[side.index()].iter().enumerate() {
                let at = start + i * HATE_ROW;
                super::put32(&mut b, at, h.target);
                super::put16(&mut b, at + 4, h.ce);
                super::put16(&mut b, at + 6, h.ve);
            }
        }
        for (i, e) in self.data.casts.iter().enumerate() {
            let at = CASTS_AT + i * CAST_ROW;
            super::put32(&mut b, at, e.caster);
            super::put16(&mut b, at + 4, e.spell);
            super::put16(&mut b, at + 6, e.elapsed);
            super::encode_recipient(e.recipient, &mut b[at + 8..at + 28]);
        }
        Ok(b)
    }
    pub fn decode(b: &[u8], field: &Field) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid PET overflow extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            let result = Self::default();
            result.checked_view(field)?;
            return Ok(result);
        }
        let counts = [
            usize::from(super::get16(b, 12)),
            usize::from(super::get16(b, 14)),
            usize::from(super::get16(b, 16)),
        ];
        let flags = super::get16(b, 18);
        if &b[..8] != MAGIC
            || super::get32(b, 8) != 1
            || ![1, 3].contains(&flags)
            || counts[0] > HATE_EXTRA
            || counts[1] > HATE_EXTRA
            || counts[2] > CAST_EXTRA
            || super::get64(b, 32) != identity()
            || b[56..HEADER].iter().any(|n| *n != 0)
            || b[HEADER + counts[0] * HATE_ROW..HOSTILE_AT]
                .iter()
                .any(|n| *n != 0)
            || b[HOSTILE_AT + counts[1] * HATE_ROW..CASTS_AT]
                .iter()
                .any(|n| *n != 0)
            || b[CASTS_AT + counts[2] * CAST_ROW..].iter().any(|n| *n != 0)
        {
            return Err("Unknown or noncanonical PET overflow header/tail".into());
        }
        let world = if flags == 3 {
            Some((super::get64(b, 40), super::get64(b, 48)))
        } else {
            if b[40..56].iter().any(|n| *n != 0) {
                return Err("Unbound PET history has a world".into());
            }
            None
        };
        let player = super::get32(b, 20);
        let hostile = super::get32(b, 24);
        let owner = super::get32(b, 28);
        if hostile == 0 && owner != 0 {
            return Err("Orphan PET hostile source owner".into());
        }
        let lives = [
            (player != 0).then_some(Life {
                generation: player,
                owner: 0,
            }),
            (hostile != 0).then_some(Life {
                generation: hostile,
                owner,
            }),
        ];
        let mut hate = [Vec::with_capacity(counts[0]), Vec::with_capacity(counts[1])];
        for side in [Side::Player, Side::Hostile] {
            let start = if side == Side::Player {
                HEADER
            } else {
                HOSTILE_AT
            };
            for i in 0..counts[side.index()] {
                let at = start + i * HATE_ROW;
                hate[side.index()].push(Hate {
                    target: super::get32(b, at),
                    ce: super::get16(b, at + 4),
                    ve: super::get16(b, at + 6),
                });
            }
        }
        let mut casts = Vec::with_capacity(counts[2]);
        for i in 0..counts[2] {
            let at = CASTS_AT + i * CAST_ROW;
            casts.push(CasterBinding {
                caster: super::get32(b, at),
                spell: super::get16(b, at + 4),
                elapsed: super::get16(b, at + 6),
                recipient: super::decode_recipient(&b[at + 8..at + 28])?,
            });
        }
        let result = Self {
            data: Arc::new(Data {
                used: true,
                world,
                lives,
                hate,
                casts,
            }),
        };
        result.checked_view(field)?;
        if result.encode(field)?.as_slice() != b {
            return Err("Noncanonical PET overflow bytes".into());
        }
        Ok(result)
    }
}
#[cfg(test)]
mod capture_tests;
#[cfg(test)]
mod tests;
