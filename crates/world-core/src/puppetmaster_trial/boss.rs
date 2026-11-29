//! Pure independent owner/Valkeng policy and paid receipts. No returned event
//! delivers damage, buffs or Stun: those authoritative adapters remain gated.
use super::progress::Attempt;
use crate::{
    pets::{Recipient, Target},
    puppetmaster_feedback::Key,
    spellbook::Spell,
    weapon_skills::Id,
};
pub const RECORD_SIZE: usize = 512;
pub const ACTION_BASE: u16 = 0xC000;
pub const OWNER_WINDUP: u16 = 45;
pub const OWNER_RECOVERY: u16 = 180;
pub const MANEUVER_INTERVAL: u16 = 600;
pub const MANEUVER_CYCLE: [u8; 3] = [0, 4, 6]; // Authored Fire, Thunder, Light.
pub const OVERDRIVE_DURATION: u16 = 1800;
pub const EXCEPTION_INTERVAL: u16 = 600;
pub const ABILITY_WINDUP: u16 = 1;
pub const ABILITY_RECOVERY: u16 = 60;
pub const EXCEPTION_WINDUP: u16 = 120;
pub const EXCEPTION_RECOVERY: u16 = 240;
pub const OVERDRIVE_THRESHOLD_PERCENT: u16 = 50;
const OWNER_WS_TAG: u8 = 1;
const MANEUVER_TAG: u8 = 2;
const OVERDRIVE_TAG: u8 = 3;
const STUN_TAG: u8 = 4;
const SPIKES_TAG: u8 = 5;
const ENFEEBLE_TAG: u8 = 6;
pub const ENFEEBLES: [Spell; 6] = [
    Spell::Burn,
    Spell::Frost,
    Spell::Choke,
    Spell::Rasp,
    Spell::Shock,
    Spell::Drown,
];
pub const RUNTIME_DELIVERY_SUPPORTED: bool = false;
pub fn identity() -> u64 {
    let mut b=b"PUP-boss512-v1:binding0:flags1:cursor2:TP4:recovery6:maneuver8:exception10:generation12:RNG16:attempt24:owner-pending48:pet-pending176:blocks128:tail304zero:RNG-delivery-gated-zero".to_vec();
    for n in [
        RECORD_SIZE as u64,
        u64::from(ACTION_BASE),
        u64::from(OWNER_WINDUP),
        u64::from(OWNER_RECOVERY),
        u64::from(MANEUVER_INTERVAL),
        u64::from(OVERDRIVE_DURATION),
        u64::from(EXCEPTION_INTERVAL),
        u64::from(ABILITY_WINDUP),
        u64::from(ABILITY_RECOVERY),
        u64::from(EXCEPTION_WINDUP),
        u64::from(EXCEPTION_RECOVERY),
        u64::from(OVERDRIVE_THRESHOLD_PERCENT),
        1000,
        3000,
    ] {
        b.extend(n.to_le_bytes());
    }
    b.extend(MANEUVER_CYCLE);
    b.extend([
        OWNER_WS_TAG,
        MANEUVER_TAG,
        OVERDRIVE_TAG,
        STUN_TAG,
        SPIKES_TAG,
        ENFEEBLE_TAG,
    ]);
    b.push(u8::from(RUNTIME_DELIVERY_SUPPORTED));
    let mut actions = vec![
        Action::OwnerWs(Id::RagingFists),
        Action::Overdrive,
        Action::ExceptionalStun,
        Action::ExceptionalShockSpikes,
    ];
    actions.extend(MANEUVER_CYCLE.map(Action::Maneuver));
    actions.extend(ENFEEBLES.map(Action::ExceptionalEnfeeble));
    for a in actions {
        b.extend(a.action_id().to_le_bytes());
        b.extend(a.mp().to_le_bytes());
        b.extend(a.timing().0.to_le_bytes());
        b.extend(a.timing().1.to_le_bytes());
        b.push(u8::from(a.pet_source()));
        b.extend(a.spell().map_or(0, |s| s as u16).to_le_bytes());
        if let Action::OwnerWs(id) = a {
            b.extend(id.id().to_le_bytes());
        }
    }
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    let source = super::acquisition::SOURCE;
    let rows=[format!("owner-WS Raging_Fists TP1000-3000 windup{} recovery{} actual-payment-impact-integration-gated",OWNER_WINDUP,OWNER_RECOVERY),format!("maneuvers Fire Thunder Light interval{}ticks actual-burden-stat-and-timer-integration-gated",MANEUVER_INTERVAL),format!("overdrive once threshold-owner-or-petHP-at-most{}percent duration{}ticks actual-effect-integration-gated",OVERDRIVE_THRESHOLD_PERCENT,OVERDRIVE_DURATION)];
    if rows.iter().any(|r| !source.lines().any(|s| s == r))
        || MANEUVER_CYCLE != [0, 4, 6]
        || RUNTIME_DELIVERY_SUPPORTED
    {
        return Err("PUP boss compiled policy differs from gated source".into());
    }
    Boss::default().validate()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Gated,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    OwnerWs(Id),
    Maneuver(u8),
    Overdrive,
    ExceptionalStun,
    ExceptionalShockSpikes,
    ExceptionalEnfeeble(Spell),
}
impl Action {
    pub fn delivery(self) -> Delivery {
        Delivery::Gated
    }
    pub fn pet_source(self) -> bool {
        matches!(
            self,
            Self::ExceptionalStun | Self::ExceptionalShockSpikes | Self::ExceptionalEnfeeble(_)
        )
    }
    pub fn requires_valkeng(self) -> bool {
        !matches!(self, Self::OwnerWs(_))
    }
    pub fn spell(self) -> Option<Spell> {
        match self {
            Self::ExceptionalStun => Some(Spell::Stun),
            Self::ExceptionalShockSpikes => Some(Spell::ShockSpikes),
            Self::ExceptionalEnfeeble(s) => Some(s),
            _ => None,
        }
    }
    pub fn action_id(self) -> u16 {
        match self {
            Self::OwnerWs(_) => ACTION_BASE,
            Self::Maneuver(e) => ACTION_BASE + 16 + u16::from(e),
            Self::Overdrive => ACTION_BASE + 32,
            Self::ExceptionalStun => ACTION_BASE + 48,
            Self::ExceptionalShockSpikes => ACTION_BASE + 49,
            Self::ExceptionalEnfeeble(s) => {
                ACTION_BASE + 64 + ENFEEBLES.iter().position(|v| *v == s).unwrap_or(6) as u16
            }
        }
    }
    pub fn timing(self) -> (u16, u16) {
        match self {
            Self::OwnerWs(_) => (OWNER_WINDUP, OWNER_RECOVERY),
            Self::Maneuver(_) | Self::Overdrive => (ABILITY_WINDUP, ABILITY_RECOVERY),
            _ => (EXCEPTION_WINDUP, EXCEPTION_RECOVERY),
        }
    }
    pub fn mp(self) -> u16 {
        self.spell().map_or(0, |s| s.definition().mp)
    }
    pub fn validate(self) -> Result<(), String> {
        match self {
            Self::OwnerWs(Id::RagingFists)
            | Self::Overdrive
            | Self::ExceptionalStun
            | Self::ExceptionalShockSpikes => Ok(()),
            Self::Maneuver(e) if MANEUVER_CYCLE.contains(&e) => Ok(()),
            Self::ExceptionalEnfeeble(s) if ENFEEBLES.contains(&s) => Ok(()),
            _ => Err("Unsupported independent PUP boss action".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionSource {
    Owner,
    Valkeng { generation: u32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaidAction {
    pub attempt: Attempt,
    pub action: Action,
    pub source: ActionSource,
    pub target: Target,
    pub target_key: Option<Key>,
    pub windup: u16,
    pub remaining: u16,
    pub recovery: u16,
    pub paid_tp: u16,
    pub paid_mp: u16,
    pub mp_before: u16,
    pub mp_after: u16,
}
fn hostile_target(t: Target) -> bool {
    matches!(
        t,
        Target::Friendly(
            Recipient::Player
                | Recipient::PlayerPet {
                    generation: 1..=u32::MAX
                }
        )
    )
}
impl PaidAction {
    pub fn validate(self) -> Result<(), String> {
        self.attempt.validate()?;
        self.action.validate()?;
        if (self.windup, self.recovery) != self.action.timing()
            || self.remaining > self.windup
            || self.paid_mp != self.action.mp()
            || self.mp_before.checked_sub(self.paid_mp) != Some(self.mp_after)
        {
            return Err("PUP boss paid timing/resource proof differs".into());
        }
        if let Some(k) = self.target_key {
            k.validate()?;
            if k.target != self.target {
                return Err("PUP boss target lifetime differs".into());
            }
        }
        match (self.action, self.source) {
            (Action::OwnerWs(_), ActionSource::Owner)
                if hostile_target(self.target)
                    && self.target_key.is_some()
                    && (1000..=3000).contains(&self.paid_tp)
                    && self.paid_mp == 0
                    && self.mp_before == 0 => {}
            (Action::Maneuver(_) | Action::Overdrive, ActionSource::Owner)
                if matches!(self.target,Target::Friendly(Recipient::HostilePet{owner,generation:1..=u32::MAX})if owner==self.attempt.owner)
                    && self.target_key.is_none()
                    && self.paid_tp == 0
                    && self.mp_before == 0 => {}
            (
                Action::ExceptionalShockSpikes,
                ActionSource::Valkeng {
                    generation: 1..=u32::MAX,
                },
            ) if matches!(self.target,Target::Friendly(Recipient::HostilePet{owner,generation})if owner==self.attempt.owner&&self.source==ActionSource::Valkeng{generation})
                && self.target_key.is_none()
                && self.paid_tp == 0 => {}
            (
                Action::ExceptionalStun | Action::ExceptionalEnfeeble(_),
                ActionSource::Valkeng {
                    generation: 1..=u32::MAX,
                },
            ) if hostile_target(self.target) && self.target_key.is_some() && self.paid_tp == 0 => {}
            _ => return Err("PUP boss action/source/recipient differs".into()),
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub attempt: Option<Attempt>,
    pub running: bool,
    pub engaged: bool,
    pub player_alive: bool,
    pub owner_alive: bool,
    pub owner_blocked: bool,
    pub owner_hp: u16,
    pub owner_max_hp: u16,
    pub owner_in_range: bool,
    pub owner_target: Option<Target>,
    pub owner_key: Option<Key>,
    pub pet_generation: Option<u32>,
    pub pet_alive: bool,
    pub pet_blocked: bool,
    pub pet_free: bool,
    pub pet_mp: u16,
    pub pet_hp: u16,
    pub pet_max_hp: u16,
    pub pet_in_range: bool,
    pub pet_target: Option<Target>,
    pub pet_key: Option<Key>,
    pub target_stunned: bool,
    pub spikes_active: bool,
    pub active_enfeebles: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Boss {
    attempt: Option<Attempt>,
    valkeng_generation: Option<u32>,
    valkeng_defeated: bool,
    owner_tp: u16,
    owner_recovery: u16,
    maneuver_clock: u16,
    pet_exception_clock: u16,
    overdrive_used: bool,
    maneuver_cursor: u8,
    exception_rng: u64,
    owner_pending: Option<PaidAction>,
    pet_pending: Option<PaidAction>,
}
impl Boss {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn attempt(self) -> Option<Attempt> {
        self.attempt
    }
    pub fn valkeng_generation(self) -> Option<u32> {
        self.valkeng_generation
    }
    pub fn valkeng_defeated(self) -> bool {
        self.valkeng_defeated
    }
    pub fn owner_tp(self) -> u16 {
        self.owner_tp
    }
    pub fn owner_recovery(self) -> u16 {
        self.owner_recovery
    }
    pub fn maneuver_clock(self) -> u16 {
        self.maneuver_clock
    }
    pub fn pet_exception_clock(self) -> u16 {
        self.pet_exception_clock
    }
    pub fn overdrive_used(self) -> bool {
        self.overdrive_used
    }
    pub fn exception_rng(self) -> u64 {
        self.exception_rng
    }
    pub fn owner_pending(self) -> Option<PaidAction> {
        self.owner_pending
    }
    pub fn pet_pending(self) -> Option<PaidAction> {
        self.pet_pending
    }
    pub fn start(&mut self, stamp: Attempt) -> Result<bool, String> {
        self.validate()?;
        stamp.validate()?;
        if self.used() {
            return Ok(false);
        }
        self.attempt = Some(stamp);
        Ok(true)
    }
    pub fn retire(&mut self) {
        *self = Self::default();
    }
    pub fn bind_valkeng(&mut self, generation: u32) -> bool {
        if self.attempt.is_none() || generation == 0 || self.valkeng_generation.is_some() {
            return false;
        }
        self.valkeng_generation = Some(generation);
        true
    }
    pub fn observe_valkeng(&mut self, generation: u32, alive: bool) -> bool {
        if self.valkeng_generation != Some(generation)
            || generation == 0
            || alive
            || self.valkeng_defeated
        {
            return false;
        }
        self.valkeng_defeated = true;
        self.pet_pending = None;
        if self
            .owner_pending
            .is_some_and(|p| p.action.requires_valkeng())
        {
            self.owner_pending = None;
        }
        true
    }
    /// The future actual landed producer owns these credits. Polling never does.
    pub fn credit_owner_tp(&mut self, gain: u16) -> u16 {
        if self.attempt.is_none() {
            return 0;
        }
        let accepted = gain.min(3000 - self.owner_tp);
        self.owner_tp += accepted;
        accepted
    }
    pub fn drain_owner_tp(&mut self, requested: u16) -> u16 {
        let n = requested.min(self.owner_tp);
        self.owner_tp -= n;
        n
    }
    fn active(self, c: Context) -> bool {
        self.attempt.is_some()
            && self.attempt == c.attempt
            && c.running
            && c.engaged
            && c.player_alive
            && c.owner_alive
    }
    fn pet_bound(self, c: Context) -> bool {
        !self.valkeng_defeated
            && self.valkeng_generation.is_some()
            && self.valkeng_generation == c.pet_generation
            && c.pet_alive
    }
    fn owner_ready(self, c: Context) -> bool {
        self.active(c)
            && !c.owner_blocked
            && self.owner_pending.is_none()
            && self.owner_recovery == 0
    }
    fn pet_ready(self, c: Context) -> bool {
        self.active(c)
            && self.pet_bound(c)
            && !c.pet_blocked
            && c.pet_free
            && self.pet_pending.is_none()
            && self.pet_exception_clock == 0
    }
    fn half_hp(c: Context) -> bool {
        c.owner_max_hp > 0
            && c.owner_hp <= c.owner_max_hp
            && u32::from(c.owner_hp) * 100
                <= u32::from(c.owner_max_hp) * u32::from(OVERDRIVE_THRESHOLD_PERCENT)
            || c.pet_max_hp > 0
                && c.pet_hp <= c.pet_max_hp
                && u32::from(c.pet_hp) * 100
                    <= u32::from(c.pet_max_hp) * u32::from(OVERDRIVE_THRESHOLD_PERCENT)
    }
    /// Read-only authored priority. Exceptional spell intents are data, not a
    /// claim that Stun, Lightning spikes or enfeebles have a runtime consumer.
    pub fn candidate(self, c: Context) -> Option<Action> {
        if self.owner_ready(c) {
            if self.pet_bound(c) && !self.overdrive_used && Self::half_hp(c) {
                return Some(Action::Overdrive);
            }
            if self.pet_bound(c) && self.maneuver_clock == 0 {
                return Some(Action::Maneuver(
                    MANEUVER_CYCLE[usize::from(self.maneuver_cursor)],
                ));
            }
            if self.owner_tp >= 1000
                && c.owner_in_range
                && c.owner_target.is_some_and(hostile_target)
                && c.owner_key.is_some()
            {
                return Some(Action::OwnerWs(Id::RagingFists));
            }
        }
        if self.pet_ready(c) {
            if !c.spikes_active && c.pet_mp >= Action::ExceptionalShockSpikes.mp() {
                return Some(Action::ExceptionalShockSpikes);
            }
            if c.pet_in_range && c.pet_target.is_some_and(hostile_target) && c.pet_key.is_some() {
                if !c.target_stunned && c.pet_mp >= Action::ExceptionalStun.mp() {
                    return Some(Action::ExceptionalStun);
                }
                for (i, s) in ENFEEBLES.into_iter().enumerate() {
                    if c.active_enfeebles & (1 << i) == 0 && c.pet_mp >= s.definition().mp {
                        return Some(Action::ExceptionalEnfeeble(s));
                    }
                }
            }
        }
        None
    }
    /// Stage in a cloned authoritative State. For PET actions the caller must
    /// also make exactly this debit through the real PET channel before publish.
    pub fn begin(&mut self, c: Context, action: Action) -> Result<Option<PaidAction>, String> {
        self.validate()?;
        action.validate()?;
        if !self.active(c) {
            return Ok(None);
        }
        let stamp = self.attempt.unwrap();
        let pet_target = self.valkeng_generation.map(|generation| {
            Target::Friendly(Recipient::HostilePet {
                owner: stamp.owner,
                generation,
            })
        });
        let (target, target_key, source, paid_tp, mp_before) = match action {
            Action::OwnerWs(_)
                if self.owner_ready(c)
                    && self.owner_tp >= 1000
                    && c.owner_in_range
                    && c.owner_target.is_some_and(hostile_target)
                    && c.owner_key.is_some() =>
            {
                (
                    c.owner_target.unwrap(),
                    c.owner_key,
                    ActionSource::Owner,
                    self.owner_tp,
                    0,
                )
            }
            Action::Maneuver(e)
                if self.owner_ready(c)
                    && self.pet_bound(c)
                    && self.maneuver_clock == 0
                    && e == MANEUVER_CYCLE[usize::from(self.maneuver_cursor)] =>
            {
                (pet_target.unwrap(), None, ActionSource::Owner, 0, 0)
            }
            Action::Overdrive
                if self.owner_ready(c)
                    && self.pet_bound(c)
                    && !self.overdrive_used
                    && Self::half_hp(c) =>
            {
                (pet_target.unwrap(), None, ActionSource::Owner, 0, 0)
            }
            Action::ExceptionalShockSpikes
                if self.pet_ready(c) && !c.spikes_active && c.pet_mp >= action.mp() =>
            {
                (
                    pet_target.unwrap(),
                    None,
                    ActionSource::Valkeng {
                        generation: self.valkeng_generation.unwrap(),
                    },
                    0,
                    c.pet_mp,
                )
            }
            Action::ExceptionalStun
                if self.pet_ready(c)
                    && !c.target_stunned
                    && c.pet_in_range
                    && c.pet_target.is_some_and(hostile_target)
                    && c.pet_key.is_some()
                    && c.pet_mp >= action.mp() =>
            {
                (
                    c.pet_target.unwrap(),
                    c.pet_key,
                    ActionSource::Valkeng {
                        generation: self.valkeng_generation.unwrap(),
                    },
                    0,
                    c.pet_mp,
                )
            }
            Action::ExceptionalEnfeeble(s)
                if self.pet_ready(c)
                    && c.pet_in_range
                    && c.pet_target.is_some_and(hostile_target)
                    && c.pet_key.is_some()
                    && c.active_enfeebles
                        & (1 << ENFEEBLES.iter().position(|v| *v == s).unwrap())
                        == 0
                    && c.pet_mp >= action.mp() =>
            {
                (
                    c.pet_target.unwrap(),
                    c.pet_key,
                    ActionSource::Valkeng {
                        generation: self.valkeng_generation.unwrap(),
                    },
                    0,
                    c.pet_mp,
                )
            }
            _ => return Ok(None),
        };
        let (windup, recovery) = action.timing();
        let paid = PaidAction {
            attempt: stamp,
            action,
            source,
            target,
            target_key,
            windup,
            remaining: windup,
            recovery,
            paid_tp,
            paid_mp: action.mp(),
            mp_before,
            mp_after: mp_before - action.mp(),
        };
        paid.validate()?;
        if action.pet_source() {
            self.pet_pending = Some(paid);
            self.pet_exception_clock = EXCEPTION_INTERVAL;
        } else {
            self.owner_pending = Some(paid);
            self.owner_recovery = recovery;
            match action {
                Action::OwnerWs(_) => self.owner_tp -= paid_tp,
                Action::Maneuver(_) => {
                    self.maneuver_clock = MANEUVER_INTERVAL;
                    self.maneuver_cursor = (self.maneuver_cursor + 1) % 3;
                }
                Action::Overdrive => self.overdrive_used = true,
                _ => {}
            }
        }
        Ok(Some(paid))
    }
    /// Interrupt only the actual PET source; the owner's paid work is separate.
    pub fn cancel_pet(&mut self) -> bool {
        self.pet_pending.take().is_some()
    }
    /// The native owner can sleep while the independently paid PET stays awake.
    pub fn cancel_owner(&mut self) -> bool {
        self.owner_pending.take().is_some()
    }
    pub fn cancel(&mut self) -> bool {
        let changed = self.owner_pending.is_some() || self.pet_pending.is_some();
        self.owner_pending = None;
        self.pet_pending = None;
        changed
    }
    fn ready_receipt(self, c: Context, p: PaidAction) -> bool {
        if !self.active(c) || p.attempt != self.attempt.unwrap() {
            return false;
        }
        if p.action.requires_valkeng() && !self.pet_bound(c) {
            return false;
        }
        match p.action {
            Action::OwnerWs(_) => {
                !c.owner_blocked
                    && c.owner_in_range
                    && Some(p.target) == c.owner_target
                    && p.target_key == c.owner_key
            }
            Action::Maneuver(_) | Action::Overdrive => !c.owner_blocked,
            Action::ExceptionalShockSpikes => !c.pet_blocked,
            _ => {
                !c.pet_blocked
                    && c.pet_in_range
                    && Some(p.target) == c.pet_target
                    && p.target_key == c.pet_key
            }
        }
    }
    /// Two independent channels can become ready on the same real tick.
    /// These returned receipts still require gated actual impact delivery.
    pub fn tick(&mut self, c: Context) -> [Option<PaidAction>; 2] {
        if self.attempt != c.attempt || !c.running {
            return [None, None];
        }
        self.owner_recovery = self.owner_recovery.saturating_sub(1);
        self.maneuver_clock = self.maneuver_clock.saturating_sub(1);
        self.pet_exception_clock = self.pet_exception_clock.saturating_sub(1);
        let mut out = [None, None];
        for (i, p) in [self.owner_pending, self.pet_pending]
            .into_iter()
            .enumerate()
        {
            if let Some(mut p) = p {
                let next = if self.ready_receipt(c, p) {
                    p.remaining = p.remaining.saturating_sub(1);
                    if p.remaining == 0 {
                        out[i] = Some(p);
                        None
                    } else {
                        Some(p)
                    }
                } else {
                    None
                };
                if i == 0 {
                    self.owner_pending = next;
                } else {
                    self.pet_pending = next;
                }
            }
        }
        out
    }
    pub fn validate(self) -> Result<(), String> {
        let Some(stamp) = self.attempt else {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unbound PUP boss state".into())
            };
        };
        stamp.validate()?;
        if self.owner_tp > 3000
            || self.owner_recovery > OWNER_RECOVERY.max(ABILITY_RECOVERY)
            || self.maneuver_clock > MANEUVER_INTERVAL
            || self.pet_exception_clock > EXCEPTION_INTERVAL
            || self.maneuver_cursor >= 3
            || self.exception_rng != 0
            || self.valkeng_generation == Some(0)
            || self.valkeng_generation.is_none()
                && (self.valkeng_defeated
                    || self.overdrive_used
                    || self.maneuver_cursor != 0
                    || self.maneuver_clock > 0
                    || self.pet_pending.is_some())
        {
            return Err("PUP boss clocks/binding/unsupported RNG differs".into());
        }
        for (i, p) in [self.owner_pending, self.pet_pending]
            .into_iter()
            .enumerate()
        {
            if let Some(p) = p {
                p.validate()?;
                if p.attempt != stamp
                    || p.action.pet_source() != (i == 1)
                    || p.remaining == 0
                    || p.action.requires_valkeng() && self.valkeng_defeated
                {
                    return Err("PUP boss pending actor differs".into());
                }
                if let ActionSource::Valkeng { generation } = p.source {
                    if self.valkeng_generation != Some(generation) {
                        return Err("PUP boss PET receipt generation differs".into());
                    }
                }
                if matches!(p.action, Action::Maneuver(_) | Action::Overdrive)
                    && !matches!(p.target,Target::Friendly(Recipient::HostilePet{generation,..})if self.valkeng_generation==Some(generation))
                {
                    return Err("PUP boss ability recipient differs".into());
                }
                if p.action == Action::Overdrive && !self.overdrive_used
                    || matches!(p.action, Action::Maneuver(_)) && self.maneuver_clock == 0
                    || p.action.pet_source() && self.pet_exception_clock == 0
                {
                    return Err("PUP boss pending lacks its paid clock".into());
                }
                let elapsed = p.windup - p.remaining;
                if i == 0 && self.owner_recovery != p.recovery.saturating_sub(elapsed)
                    || matches!(p.action, Action::Maneuver(_))
                        && self.maneuver_clock != MANEUVER_INTERVAL.saturating_sub(elapsed)
                    || i == 1
                        && self.pet_exception_clock != EXCEPTION_INTERVAL.saturating_sub(elapsed)
                    || matches!(p.action,Action::Maneuver(e) if e!=MANEUVER_CYCLE[usize::from((self.maneuver_cursor+2)%3)])
                {
                    return Err("PUP boss pending elapsed clocks or maneuver differ".into());
                }
            }
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        let Some(stamp) = self.attempt else {
            return Ok(b);
        };
        b[0] = 1;
        b[1] = u8::from(self.valkeng_defeated) | (u8::from(self.overdrive_used) << 1);
        b[2] = self.maneuver_cursor;
        for (at, n) in [
            (4, self.owner_tp),
            (6, self.owner_recovery),
            (8, self.maneuver_clock),
            (10, self.pet_exception_clock),
        ] {
            b[at..at + 2].copy_from_slice(&n.to_le_bytes());
        }
        b[12..16].copy_from_slice(&self.valkeng_generation.unwrap_or(0).to_le_bytes());
        b[16..24].copy_from_slice(&self.exception_rng.to_le_bytes());
        Writer {
            b: &mut b[24..48],
            n: 0,
        }
        .attempt(stamp);
        for (start, p) in [(48, self.owner_pending), (176, self.pet_pending)] {
            if let Some(p) = p {
                let mut w = Writer {
                    b: &mut b[start..start + 128],
                    n: 0,
                };
                w.u8(1);
                w.paid(p);
            }
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PUP boss extent differs".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if b[0] != 1 || b[1] & !3 != 0 {
            return Err("PUP boss flags differ".into());
        }
        let u16at = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
        let g = u32::from_le_bytes(b[12..16].try_into().unwrap());
        let mut r = Reader {
            b: &b[24..48],
            n: 0,
        };
        let mut f = Self {
            attempt: Some(r.attempt()),
            valkeng_generation: (g > 0).then_some(g),
            valkeng_defeated: b[1] & 1 != 0,
            overdrive_used: b[1] & 2 != 0,
            maneuver_cursor: b[2],
            owner_tp: u16at(4),
            owner_recovery: u16at(6),
            maneuver_clock: u16at(8),
            pet_exception_clock: u16at(10),
            exception_rng: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            owner_pending: None,
            pet_pending: None,
        };
        for (start, pet) in [(48, false), (176, true)] {
            let mut r = Reader {
                b: &b[start..start + 128],
                n: 0,
            };
            let p = match r.u8() {
                0 => None,
                1 => Some(r.paid()?),
                _ => return Err("PUP boss pending marker differs".into()),
            };
            if pet {
                f.pet_pending = p;
            } else {
                f.owner_pending = p;
            }
        }
        f.validate()?;
        if f.encode()?.as_slice() != b {
            return Err("Noncanonical PUP boss reserved bytes".into());
        }
        Ok(f)
    }
}
struct Writer<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Writer<'_> {
    fn bytes(&mut self, b: &[u8]) {
        self.b[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    fn attempt(&mut self, a: Attempt) {
        self.u32(a.number);
        self.u64(a.scene);
        self.u64(a.population);
        self.u32(a.owner);
    }
    fn target(&mut self, t: Target) {
        let (tag, id, g) = match t {
            Target::Enemy(id) => (1, id, 0),
            Target::Friendly(Recipient::Player) => (2, 0, 0),
            Target::Friendly(Recipient::Companion(m)) => (3, m as u32, 0),
            Target::Friendly(Recipient::PlayerPet { generation }) => (4, 0, generation),
            Target::Friendly(Recipient::HostilePet { owner, generation }) => (5, owner, generation),
        };
        self.u8(tag);
        self.u32(id);
        self.u32(g);
    }
    fn paid(&mut self, p: PaidAction) {
        self.attempt(p.attempt);
        let (tag, v) = match p.action {
            Action::OwnerWs(id) => (OWNER_WS_TAG, id.id()),
            Action::Maneuver(e) => (MANEUVER_TAG, u16::from(e)),
            Action::Overdrive => (OVERDRIVE_TAG, 0),
            Action::ExceptionalStun => (STUN_TAG, 0),
            Action::ExceptionalShockSpikes => (SPIKES_TAG, 0),
            Action::ExceptionalEnfeeble(s) => (ENFEEBLE_TAG, s as u16),
        };
        self.u8(tag);
        self.u16(v);
        match p.source {
            ActionSource::Owner => {
                self.u8(1);
                self.u32(0);
            }
            ActionSource::Valkeng { generation } => {
                self.u8(2);
                self.u32(generation);
            }
        }
        self.target(p.target);
        if let Some(k) = p.target_key {
            self.u8(1);
            self.target(k.target);
            self.u64(k.epoch);
        } else {
            self.bytes(&[0; 18]);
        }
        for n in [
            p.windup,
            p.remaining,
            p.recovery,
            p.paid_tp,
            p.paid_mp,
            p.mp_before,
            p.mp_after,
        ] {
            self.u16(n);
        }
    }
}
struct Reader<'a> {
    b: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let b = self.b[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        b
    }
    fn u8(&mut self) -> u8 {
        self.bytes::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.bytes())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.bytes())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.bytes())
    }
    fn attempt(&mut self) -> Attempt {
        Attempt {
            number: self.u32(),
            scene: self.u64(),
            population: self.u64(),
            owner: self.u32(),
        }
    }
    fn target(&mut self) -> Result<Target, String> {
        let (tag, id, g) = (self.u8(), self.u32(), self.u32());
        Ok(match (tag, id, g) {
            (1, 1..=u32::MAX, 0) => Target::Enemy(id),
            (2, 0, 0) => Target::Friendly(Recipient::Player),
            (3, 1..=6, 0) => Target::Friendly(Recipient::Companion(crate::party::Member::decode(
                id as u8,
            )?)),
            (4, 0, 1..=u32::MAX) => Target::Friendly(Recipient::PlayerPet { generation: g }),
            (5, 1..=u32::MAX, 1..=u32::MAX) => Target::Friendly(Recipient::HostilePet {
                owner: id,
                generation: g,
            }),
            _ => return Err("PUP boss encoded target differs".into()),
        })
    }
    fn paid(&mut self) -> Result<PaidAction, String> {
        let attempt = self.attempt();
        let (tag, v) = (self.u8(), self.u16());
        let action = match (tag, v) {
            (OWNER_WS_TAG, id) => Action::OwnerWs(Id::from_id(id)?),
            (MANEUVER_TAG, 0..=7) => Action::Maneuver(v as u8),
            (OVERDRIVE_TAG, 0) => Action::Overdrive,
            (STUN_TAG, 0) => Action::ExceptionalStun,
            (SPIKES_TAG, 0) => Action::ExceptionalShockSpikes,
            (ENFEEBLE_TAG, id) => Action::ExceptionalEnfeeble(Spell::decode(id)?),
            _ => return Err("PUP boss encoded action differs".into()),
        };
        let source = match (self.u8(), self.u32()) {
            (1, 0) => ActionSource::Owner,
            (2, generation @ 1..=u32::MAX) => ActionSource::Valkeng { generation },
            _ => return Err("PUP boss encoded source differs".into()),
        };
        let target = self.target()?;
        let target_key = match self.u8() {
            0 => {
                self.bytes::<17>();
                None
            }
            1 => Some(Key {
                target: self.target()?,
                epoch: self.u64(),
            }),
            _ => return Err("PUP boss encoded key differs".into()),
        };
        Ok(PaidAction {
            attempt,
            action,
            source,
            target,
            target_key,
            windup: self.u16(),
            remaining: self.u16(),
            recovery: self.u16(),
            paid_tp: self.u16(),
            paid_mp: self.u16(),
            mp_before: self.u16(),
            mp_after: self.u16(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stamp() -> Attempt {
        Attempt {
            number: 1,
            scene: super::super::ARENA_SCENE,
            population: 9,
            owner: super::super::MENTOR_ACTOR,
        }
    }
    fn context() -> Context {
        let target = Target::Friendly(Recipient::Player);
        let key = Some(Key { target, epoch: 1 });
        Context {
            attempt: Some(stamp()),
            running: true,
            engaged: true,
            player_alive: true,
            owner_alive: true,
            owner_hp: 100,
            owner_max_hp: 100,
            owner_in_range: true,
            owner_target: Some(target),
            owner_key: key,
            pet_generation: Some(7),
            pet_alive: true,
            pet_free: true,
            pet_mp: 500,
            pet_hp: 100,
            pet_max_hp: 100,
            pet_in_range: true,
            pet_target: Some(target),
            pet_key: key,
            ..Context::default()
        }
    }
    fn bound() -> Boss {
        let mut b = Boss::default();
        assert!(b.start(stamp()).unwrap());
        assert!(b.bind_valkeng(7));
        b
    }
    #[test]
    fn independent_pup_boss_candidate_never_pays_and_mp_refusal_is_exact() {
        let mut b = bound();
        let mut c = context();
        let before = b;
        for _ in 0..20 {
            assert!(b.candidate(c).is_some());
        }
        assert_eq!(b, before);
        c.pet_mp = Action::ExceptionalShockSpikes.mp() - 1;
        assert!(b
            .begin(c, Action::ExceptionalShockSpikes)
            .unwrap()
            .is_none());
        assert_eq!(b, before);
        c.pet_mp = 500;
        let p = b.begin(c, Action::ExceptionalShockSpikes).unwrap().unwrap();
        assert_eq!(p.mp_before - p.mp_after, Spell::ShockSpikes.definition().mp);
        assert_eq!(p.paid_mp, Spell::ShockSpikes.definition().mp);
        assert_eq!(p.action.delivery(), Delivery::Gated);
        assert_eq!(b.exception_rng(), 0);
        const { assert!(!RUNTIME_DELIVERY_SUPPORTED) };
    }
    #[test]
    fn independent_pup_owner_ws_survives_valkeng_defeat_without_respawn() {
        let mut b = bound();
        let mut c = context();
        b.credit_owner_tp(2300);
        let p = b
            .begin(c, Action::OwnerWs(Id::RagingFists))
            .unwrap()
            .unwrap();
        assert_eq!(p.paid_tp, 2300);
        assert_eq!(b.owner_tp(), 0);
        b.begin(c, Action::ExceptionalStun).unwrap().unwrap();
        assert!(b.observe_valkeng(7, false));
        assert!(!b.bind_valkeng(8));
        assert!(b.pet_pending().is_none());
        assert!(b.owner_pending().is_some());
        c.pet_alive = false;
        c.pet_generation = None;
        let mut landed = None;
        for _ in 0..OWNER_WINDUP {
            let out = b.tick(c);
            assert!(out[1].is_none());
            landed = landed.or(out[0]);
        }
        assert_eq!(landed.unwrap().source, ActionSource::Owner);
        assert_eq!(landed.unwrap().paid_tp, 2300);
        assert!(b.owner_pending().is_none());
        assert_eq!(Boss::decode(&b.encode().unwrap()).unwrap(), b);
    }
    #[test]
    fn bard_sleep_cancels_one_paid_boss_source_while_other_receipt_completes_after_cold() {
        for sleeping_pet in [false, true] {
            let mut boss = bound();
            let c = context();
            boss.credit_owner_tp(1000);
            let owner = boss
                .begin(c, Action::OwnerWs(Id::RagingFists))
                .unwrap()
                .unwrap();
            let pet = boss.begin(c, Action::ExceptionalStun).unwrap().unwrap();
            let recovery = boss.owner_recovery();
            let exception = boss.pet_exception_clock();
            assert!(if sleeping_pet {
                boss.cancel_pet()
            } else {
                boss.cancel_owner()
            });
            assert_eq!(boss.owner_tp(), 0);
            assert_eq!(boss.owner_recovery(), recovery);
            assert_eq!(boss.pet_exception_clock(), exception);
            let mut cold = Boss::decode(&boss.encode().unwrap()).unwrap();
            let mut delivered = Vec::new();
            for _ in 0..owner.windup.max(pet.windup) {
                let out = boss.tick(c);
                assert_eq!(cold.tick(c), out);
                assert_eq!(boss, cold);
                delivered.extend(out.into_iter().flatten());
            }
            assert_eq!(delivered.len(), 1);
            assert_eq!(
                delivered[0].action,
                if sleeping_pet {
                    owner.action
                } else {
                    pet.action
                }
            );
            assert!(boss.owner_pending().is_none() && boss.pet_pending().is_none());
            assert_eq!(boss.owner_tp(), 0);
            assert!(boss.tick(c).into_iter().all(|p| p.is_none()));
        }
    }
    #[test]
    fn independent_pup_overdrive_and_maneuvers_are_once_paid_domain_events() {
        let mut b = bound();
        let mut c = context();
        c.pet_hp = 50;
        assert_eq!(b.candidate(c), Some(Action::Overdrive));
        b.begin(c, Action::Overdrive).unwrap().unwrap();
        assert!(b.overdrive_used());
        let out = b.tick(c);
        assert_eq!(out[0].unwrap().action, Action::Overdrive);
        for _ in 1..60 {
            b.tick(c);
        }
        assert!(b.begin(c, Action::Overdrive).unwrap().is_none());
        b.begin(c, Action::Maneuver(0)).unwrap().unwrap();
        assert_eq!(b.maneuver_clock(), 600);
        let clock = b.maneuver_clock();
        b.cancel();
        assert_eq!(b.maneuver_clock(), clock);
        assert!(b.overdrive_used());
        assert_eq!(Boss::decode(&b.encode().unwrap()).unwrap(), b);
    }
    #[test]
    fn independent_pup_paid_channels_continue_cancel_and_reserved_bytes() {
        let mut b = bound();
        let c = context();
        b.credit_owner_tp(1000);
        b.begin(c, Action::OwnerWs(Id::RagingFists))
            .unwrap()
            .unwrap();
        b.begin(c, Action::ExceptionalEnfeeble(Spell::Burn))
            .unwrap()
            .unwrap();
        for _ in 0..20 {
            b.tick(c);
        }
        let mut restored = Boss::decode(&b.encode().unwrap()).unwrap();
        for _ in 20..120 {
            assert_eq!(b.tick(c), restored.tick(c));
        }
        assert_eq!(b, restored);
        assert_eq!(Boss::default().encode().unwrap(), [0; 512]);
        for at in [3, 340, 511] {
            let mut bytes = b.encode().unwrap();
            bytes[at] = 1;
            assert!(Boss::decode(&bytes).is_err());
        }
        let mut bad = stamp();
        bad.owner = crate::limit_break::stars::SUMMONER_MAAT;
        let mut empty = Boss::default();
        assert!(empty.start(bad).is_err());
        assert_eq!(empty, Boss::default());
    }
    #[test]
    fn independent_pup_boss_rejects_accelerated_paid_clocks() {
        let mut b = bound();
        let c = context();
        b.credit_owner_tp(1000);
        b.begin(c, Action::OwnerWs(Id::RagingFists))
            .unwrap()
            .unwrap();
        b.begin(c, Action::ExceptionalStun).unwrap().unwrap();
        for _ in 0..20 {
            b.tick(c);
        }
        let mut forged = b;
        forged.owner_recovery -= 1;
        assert!(forged.validate().is_err());
        let mut bytes = b.encode().unwrap();
        bytes[6..8].copy_from_slice(&1u16.to_le_bytes());
        assert!(Boss::decode(&bytes).is_err());
        let mut forged = b;
        forged.pet_exception_clock = 1;
        assert!(forged.validate().is_err());
        let mut forged = b;
        forged.owner_pending.as_mut().unwrap().remaining -= 1;
        assert!(forged.validate().is_err());
        let mut maneuver = bound();
        maneuver.begin(c, Action::Maneuver(0)).unwrap().unwrap();
        let mut forged = maneuver;
        forged.maneuver_clock -= 1;
        assert!(forged.validate().is_err());
        let mut forged = maneuver;
        forged.owner_pending.as_mut().unwrap().action = Action::Maneuver(4);
        assert!(forged.validate().is_err());
        validate_definition().unwrap();
        assert_ne!(identity(), 0);
    }
}
