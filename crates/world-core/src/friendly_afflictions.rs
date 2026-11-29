//! Character-global negative effects. Host actor zero is the player; 1..=6 are
//! stable companion identities, including the benched roster member. Enemy
//! control fields and local encounter controllers keep their separate records.
use crate::{jobs::Career, party::Member};

pub const SOURCE: &str = include_str!("../content/campaign/friendly-afflictions.txt");
pub const RECORD_SIZE: usize = 96;
pub const EXTRA_SOURCE: &str = include_str!("../content/campaign/friendly-damage-afflictions.txt");
pub const EXTRA_SIZE: usize = 16 + 7 * 16;
pub const DAMAGE_MAX: u16 = 36_000;
pub const POISON_PERIOD: u16 = 180;
pub const SILENCE_MAX: u16 = 120 * 60;
pub const PARALYZE_MAX: u16 = 180 * 60;
pub const CHANCE_PERCENT: u8 = 20;
pub const RETRY_TICKS: u16 = 120;

pub fn validate_definition() -> Result<(), String> {
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_FRIENDLY_AFFLICTIONS 1",
            "actors player companion-roster-1-through-6",
            "silence max-ticks 7200 blocks-spells interrupts-paid-casts",
            "paralyze max-ticks 10800 chance-percent 20",
            "paralyze spell no-mp-no-spell-recast retry-ticks 120",
            "paralyze normal-ability spend-recast special-ability no-recast retry-ticks 120",
            "paralyze melee lose-round item consume weapon-skill unaffected",
            "policy extend-duration-max death-clear benched-timers-run travel-retain pause-freeze",
        ])
    {
        return Err("Unknown friendly-affliction revision; preserve save".into());
    }
    Ok(())
}
fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Silence,
    Paralyze,
    Poison,
    Blind,
}
impl Effect {
    pub fn label(self) -> &'static str {
        match self {
            Self::Silence => "Silence",
            Self::Paralyze => "Paralyze",
            Self::Poison => "Poison",
            Self::Blind => "Blind",
        }
    }
    fn max(self) -> u16 {
        match self {
            Self::Silence => SILENCE_MAX,
            Self::Paralyze => PARALYZE_MAX,
            Self::Poison | Self::Blind => DAMAGE_MAX,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Spell,
    Ability,
    Special,
    Melee,
    Item,
    WeaponSkill,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Spell => "spell",
            Self::Ability => "ability",
            Self::Special => "special ability",
            Self::Melee => "attack",
            Self::Item => "item",
            Self::WeaponSkill => "weapon skill",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt {
    Proceed,
    Paralyzed,
    Retry,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Actor {
    silence: u16,
    paralyze: u16,
    spell_retry: u16,
    special_retry: u16,
    poison: u16,
    poison_phase: u16,
    poison_damage: u16,
    blind: u16,
    blind_accuracy: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    enabled: bool,
    extra_adopted: bool,
    actors: [Actor; 7],
}
impl Field {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn extra_enabled(self) -> bool {
        self.extra_adopted
    }
    pub fn accuracy(self, actor: u8, base: u16) -> u16 {
        base.saturating_sub(
            self.actors
                .get(usize::from(actor))
                .map_or(0, |a| a.blind_accuracy),
        )
    }
    /// Trusted content adoption, never a client grant. The caller must first
    /// validate the complete pack. Repeated adoption cannot clear an effect.
    pub fn adopt(&mut self, career: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(career.campaign()) {
            return Err("Friendly afflictions require the complete campaign pack".into());
        }
        if self.enabled {
            return Ok(false);
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn remaining(self, actor: u8, effect: Effect) -> u16 {
        self.actors
            .get(usize::from(actor))
            .map_or(0, |a| match effect {
                Effect::Silence => a.silence,
                Effect::Paralyze => a.paralyze,
                Effect::Poison => a.poison,
                Effect::Blind => a.blind,
            })
    }
    pub fn potency(self, actor: u8, effect: Effect) -> u16 {
        self.actors
            .get(usize::from(actor))
            .map_or(0, |a| match effect {
                Effect::Poison => a.poison_damage,
                Effect::Blind => a.blind_accuracy,
                Effect::Silence | Effect::Paralyze => 1,
            })
    }
    /// Move a supported ailment between player/companion slots while retaining
    /// its duration and the stronger recipient potency. A same-slot transfer
    /// is rejected and cannot clear or refresh the ailment.
    pub fn transfer(&mut self, from: u8, to: u8, effect: Effect) -> bool {
        if from == to || !self.enabled || from > 6 || to > 6 {
            return false;
        }
        let ticks = self.remaining(from, effect);
        if ticks == 0 {
            return false;
        }
        let potency = self.potency(from, effect);
        let recipient_ticks = self.remaining(to, effect);
        let recipient_potency = self.potency(to, effect);
        self.remove(from, effect);
        if matches!(effect, Effect::Poison | Effect::Blind) {
            self.apply_potent(
                to,
                effect,
                ticks.max(recipient_ticks),
                potency.max(recipient_potency),
            );
        } else {
            self.apply(to, effect, ticks.max(recipient_ticks));
        }
        true
    }
    pub fn silenced(self, actor: u8) -> bool {
        self.remaining(actor, Effect::Silence) > 0
    }
    /// Authored Esuna selection. The caster must carry one supported ailment;
    /// a single cast removes the same ailment from the nearby active party.
    pub fn esuna_effect(self, actor: u8) -> Option<Effect> {
        [
            Effect::Silence,
            Effect::Paralyze,
            Effect::Poison,
            Effect::Blind,
        ]
        .into_iter()
        .find(|effect| self.remaining(actor, *effect) > 0)
    }
    pub fn label(self, actor: u8) -> Option<&'static str> {
        let mask = [
            Effect::Silence,
            Effect::Paralyze,
            Effect::Poison,
            Effect::Blind,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |mask, (i, e)| {
            mask | (usize::from(self.remaining(actor, e) > 0) << i)
        });
        [
            None,
            Some("Silence"),
            Some("Paralysis"),
            Some("Silence + Paralysis"),
            Some("Poison"),
            Some("Silence + Poison"),
            Some("Paralysis + Poison"),
            Some("Silence + Paralysis + Poison"),
            Some("Blind"),
            Some("Silence + Blind"),
            Some("Paralysis + Blind"),
            Some("Silence + Paralysis + Blind"),
            Some("Poison + Blind"),
            Some("Silence + Poison + Blind"),
            Some("Paralysis + Poison + Blind"),
            Some("Silence + Paralysis + Poison + Blind"),
        ][mask]
    }
    pub fn retry(self, actor: u8, action: Action) -> u16 {
        self.actors
            .get(usize::from(actor))
            .map_or(0, |a| match action {
                Action::Spell => a.spell_retry,
                Action::Special => a.special_retry,
                _ => 0,
            })
    }
    /// No partial mutation for unsupported durations or identities. Targets,
    /// living state, radius and resistance are supplied by the authority.
    pub fn apply(&mut self, actor: u8, effect: Effect, ticks: u16) -> bool {
        if matches!(effect, Effect::Poison | Effect::Blind) {
            return self.apply_potent(
                actor,
                effect,
                ticks,
                if effect == Effect::Poison { 1 } else { 10 },
            );
        }
        if !self.enabled || ticks == 0 || ticks > effect.max() {
            return false;
        }
        let Some(a) = self.actors.get_mut(usize::from(actor)) else {
            return false;
        };
        let slot = match effect {
            Effect::Silence => &mut a.silence,
            Effect::Paralyze => &mut a.paralyze,
            Effect::Poison | Effect::Blind => unreachable!(),
        };
        let changed = ticks > *slot;
        *slot = (*slot).max(ticks);
        changed
    }
    /// Trusted encounter magnitudes, not client-supplied status or damage grants.
    pub fn apply_potent(&mut self, actor: u8, effect: Effect, ticks: u16, potency: u16) -> bool {
        if !self.enabled
            || actor > 6
            || ticks == 0
            || ticks > DAMAGE_MAX
            || potency == 0
            || !matches!(effect, Effect::Poison | Effect::Blind)
            || potency > if effect == Effect::Poison { 1000 } else { 255 }
        {
            return false;
        }
        let a = &mut self.actors[usize::from(actor)];
        let (remaining, magnitude) = if effect == Effect::Poison {
            (&mut a.poison, &mut a.poison_damage)
        } else {
            (&mut a.blind, &mut a.blind_accuracy)
        };
        if potency < *magnitude || potency == *magnitude && ticks <= *remaining {
            return false;
        }
        *remaining = if potency == *magnitude {
            (*remaining).max(ticks)
        } else {
            ticks
        };
        *magnitude = potency;
        self.extra_adopted = true;
        true
    }
    pub fn remove(&mut self, actor: u8, effect: Effect) -> bool {
        let Some(a) = self.actors.get_mut(usize::from(actor)) else {
            return false;
        };
        let slot = match effect {
            Effect::Silence => &mut a.silence,
            Effect::Paralyze => &mut a.paralyze,
            Effect::Poison => {
                a.poison_phase = 0;
                a.poison_damage = 0;
                &mut a.poison
            }
            Effect::Blind => {
                a.blind_accuracy = 0;
                &mut a.blind
            }
        };
        let changed = *slot > 0;
        *slot = 0;
        changed
    }
    /// Status removal preserves already-paid short action retry locks.
    pub fn cure(&mut self, actor: u8) {
        self.remove(actor, Effect::Silence);
        self.remove(actor, Effect::Paralyze);
        self.remove(actor, Effect::Poison);
        self.remove(actor, Effect::Blind);
    }
    pub fn clear(&mut self, actor: u8) {
        if let Some(a) = self.actors.get_mut(usize::from(actor)) {
            *a = Actor::default();
        }
    }
    /// Call only at an eligible action opportunity, never once per simulation
    /// tick. The saved host RNG is sampled once, and only while paralyzed.
    /// Caller applies the action-specific costs after this decision.
    pub fn attempt(&mut self, actor: u8, action: Action, roll: impl FnOnce() -> bool) -> Attempt {
        if self.retry(actor, action) > 0 {
            return Attempt::Retry;
        }
        if action == Action::WeaponSkill || self.remaining(actor, Effect::Paralyze) == 0 || !roll()
        {
            return Attempt::Proceed;
        }
        let a = &mut self.actors[usize::from(actor)];
        match action {
            Action::Spell => a.spell_retry = RETRY_TICKS,
            Action::Special => a.special_retry = RETRY_TICKS,
            _ => (),
        }
        Attempt::Paralyzed
    }
    pub fn tick(&mut self) -> [u16; 7] {
        let mut damage = [0; 7];
        for (i, a) in self.actors.iter_mut().enumerate() {
            for t in [
                &mut a.silence,
                &mut a.paralyze,
                &mut a.spell_retry,
                &mut a.special_retry,
            ] {
                *t = t.saturating_sub(1);
            }
            if a.poison > 0 {
                a.poison -= 1;
                a.poison_phase += 1;
                if a.poison_phase == POISON_PERIOD {
                    damage[i] = a.poison_damage;
                    a.poison_phase = 0;
                }
                if a.poison == 0 {
                    a.poison_phase = 0;
                    a.poison_damage = 0;
                }
            }
            a.blind = a.blind.saturating_sub(1);
            if a.blind == 0 {
                a.blind_accuracy = 0;
            }
        }
        damage
    }
    pub fn reconcile(&mut self, career: Career, alive: bool, party: crate::party_battle::State) {
        if !alive {
            self.clear(0);
        }
        for m in Member::ALL {
            if !career.party().is_recruited(m) || party.actor(m).hp == 0 {
                self.clear(m as u8);
            }
        }
    }
    pub fn validate(
        self,
        career: Career,
        alive: bool,
        party: crate::party_battle::State,
    ) -> Result<(), String> {
        self.record_valid()?;
        if self.enabled && !crate::campaign::nation_play(career.campaign()) {
            return Err("Friendly afflictions lack campaign rules; preserve save".into());
        }
        let mut checked = self;
        checked.reconcile(career, alive, party);
        if checked != self {
            return Err("Dead or unowned actor retains afflictions; preserve save".into());
        }
        Ok(())
    }
    pub fn validate_cast(
        self,
        real: crate::real_magic::State,
        magic: crate::magic::Magic,
        party: crate::party_battle::State,
    ) -> Result<(), String> {
        if self.silenced(0) && (real.cast().is_some() || magic.casting.is_some())
            || Member::ALL
                .into_iter()
                .any(|m| self.silenced(m as u8) && party.casting_pose(m).is_some())
        {
            return Err("Silenced actor retains an active spell; preserve save".into());
        }
        Ok(())
    }
    fn record_valid(self) -> Result<(), String> {
        validate_definition()?;
        validate_extra_definition()?;
        if !self.enabled && self != Self::default()
            || self.actors.iter().any(|a| {
                a.silence > SILENCE_MAX
                    || a.paralyze > PARALYZE_MAX
                    || a.spell_retry > RETRY_TICKS
                    || a.special_retry > RETRY_TICKS
                    || a.poison > DAMAGE_MAX
                    || a.blind > DAMAGE_MAX
                    || a.poison_phase >= POISON_PERIOD
                    || a.poison_damage > 1000
                    || a.blind_accuracy > 255
                    || (a.poison == 0) != (a.poison_damage == 0)
                    || a.poison == 0 && a.poison_phase != 0
                    || (a.blind == 0) != (a.blind_accuracy == 0)
                    || !self.extra_adopted && (a.poison > 0 || a.blind > 0)
            })
        {
            return Err("Invalid friendly-affliction record; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.record_valid()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(bytes);
        }
        bytes[..4].copy_from_slice(b"FAL1");
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, a) in self.actors.iter().enumerate() {
            for (j, value) in [a.silence, a.paralyze, a.spell_retry, a.special_retry]
                .into_iter()
                .enumerate()
            {
                let at = 16 + i * 8 + j * 2;
                bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
            }
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid friendly-affliction length; preserve save".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"FAL1"
            || bytes[4..8] != [0; 4]
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[72..] != [0; 24]
        {
            return Err("Unknown friendly-affliction revision; preserve save".into());
        }
        let mut s = Self {
            enabled: true,
            ..Self::default()
        };
        for (i, a) in s.actors.iter_mut().enumerate() {
            let value = |j: usize| {
                u16::from_le_bytes(
                    bytes[16 + i * 8 + j * 2..18 + i * 8 + j * 2]
                        .try_into()
                        .unwrap(),
                )
            };
            *a = Actor {
                silence: value(0),
                paralyze: value(1),
                spell_retry: value(2),
                special_retry: value(3),
                ..Actor::default()
            };
        }
        s.record_valid()?;
        Ok(s)
    }
    pub fn encode_extra(self) -> Result<[u8; EXTRA_SIZE], String> {
        self.record_valid()?;
        let mut b = [0; EXTRA_SIZE];
        if !self.extra_adopted {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"FEX1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::area::fingerprint(EXTRA_SOURCE.as_bytes()).to_le_bytes());
        for (i, a) in self.actors.iter().enumerate() {
            let row = &mut b[16 + i * 16..32 + i * 16];
            row[0] = i as u8;
            for (j, v) in [
                a.poison,
                a.poison_phase,
                a.poison_damage,
                a.blind,
                a.blind_accuracy,
            ]
            .into_iter()
            .enumerate()
            {
                row[2 + j * 2..4 + j * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        Ok(b)
    }
    pub fn decode_extra(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != EXTRA_SIZE {
            return Err("Invalid damage-affliction extent; preserve save".into());
        }
        if self.extra_adopted {
            return if self.encode_extra()? == b {
                Ok(())
            } else {
                Err("Damage afflictions already restored; preserve save".into())
            };
        }
        if b == [0; EXTRA_SIZE] {
            return Ok(());
        }
        if !self.enabled
            || &b[..4] != b"FEX1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != crate::area::fingerprint(EXTRA_SOURCE.as_bytes()).to_le_bytes()
        {
            return Err("Unknown damage-affliction policy; preserve save".into());
        }
        let mut next = *self;
        next.extra_adopted = true;
        for (i, row) in b[16..].as_chunks::<16>().0.iter().enumerate() {
            if row[0] as usize != i || row[1] != 0 || row[12..] != [0; 4] {
                return Err("Invalid damage-affliction entry; preserve save".into());
            }
            let n = |j: usize| u16::from_le_bytes(row[2 + j * 2..4 + j * 2].try_into().unwrap());
            let a = &mut next.actors[i];
            a.poison = n(0);
            a.poison_phase = n(1);
            a.poison_damage = n(2);
            a.blind = n(3);
            a.blind_accuracy = n(4);
        }
        next.record_valid()?;
        *self = next;
        Ok(())
    }
}

pub fn validate_extra_definition() -> Result<(), String> {
    if !EXTRA_SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_FRIENDLY_DAMAGE_AFFLICTIONS 1",
        "record FEX1 revision1 actors7 fixed128 first-application-permanent-adoption",
        "poison max-ticks36000 period180 potency1-1000 default1 lethal no-tp no-cast-interrupt wake-sleep blocks-rest",
        "policy poison-and-regen-net-before-cap raw-poison-wakes-sleep no-dead-recovery",
        "blind max-ticks36000 accuracy1-255 default10 ordinary-melee-and-physical-weaponskills",
        "policy stronger-replaces same-potency-extend-max weaker-rejected pulse-phase-retained",
        "policy host60 pause-freeze travel-retain benched-timers-run death-clear no-offline-ticks",
        "recovery chakra-poison-blind benediction-all preserve-paid-retry-locks no-resource-refund",
        "policy no-new-cure-spells-or-ordinary-producer-claimed existing-chakra-hp-approximation-retained",
    ]) { return Err("Unknown damage-affliction definitions; preserve save".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Field {
        Field {
            enabled: true,
            ..Field::default()
        }
    }
    #[test]
    fn actions_roll_once_at_opportunity_and_preserve_independent_retry_timers() {
        let mut f = field();
        assert_eq!(
            f.attempt(0, Action::Spell, || panic!("not afflicted")),
            Attempt::Proceed
        );
        assert!(f.apply(0, Effect::Paralyze, PARALYZE_MAX));
        assert_eq!(
            f.attempt(0, Action::WeaponSkill, || panic!("WS unaffected")),
            Attempt::Proceed
        );
        assert_eq!(f.attempt(0, Action::Spell, || true), Attempt::Paralyzed);
        assert_eq!(
            f.attempt(0, Action::Spell, || panic!("retry cannot reroll")),
            Attempt::Retry
        );
        assert_eq!(f.attempt(0, Action::Ability, || true), Attempt::Paralyzed);
        assert_eq!(f.attempt(0, Action::Special, || true), Attempt::Paralyzed);
        for _ in 0..RETRY_TICKS {
            f.tick();
        }
        assert_eq!(f.attempt(0, Action::Spell, || false), Attempt::Proceed);
        assert_eq!(f.remaining(0, Effect::Paralyze), PARALYZE_MAX - RETRY_TICKS);
        assert_eq!(f.remaining(1, Effect::Paralyze), 0);
    }
    #[test]
    fn transfer_moves_duration_and_keeps_stronger_existing_recipient_effect() {
        let mut f = field();
        assert!(f.apply_potent(1, Effect::Poison, 300, 8));
        assert!(f.apply_potent(0, Effect::Poison, 500, 5));
        assert!(f.transfer(1, 0, Effect::Poison));
        assert_eq!(f.remaining(1, Effect::Poison), 0);
        assert_eq!(f.remaining(0, Effect::Poison), 500);
        assert_eq!(f.potency(0, Effect::Poison), 8);
        assert!(!f.transfer(0, 0, Effect::Poison));
        assert!(f.apply(1, Effect::Paralyze, 700));
        assert!(f.transfer(1, 0, Effect::Paralyze));
        assert_eq!(f.remaining(1, Effect::Paralyze), 0);
        assert_eq!(f.remaining(0, Effect::Paralyze), 700);
    }
    #[test]
    fn record_roundtrips_every_roster_member_and_rejects_unknown_revisions() {
        let mut f = field();
        for actor in 0..=6 {
            assert!(f.apply(actor, Effect::Silence, 100 + u16::from(actor)));
        }
        let bytes = f.encode().unwrap();
        assert_eq!(Field::decode(&bytes).unwrap(), f);
        for at in [0, 3, 4, 8, 15, 72, 95] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Field::decode(&bad).is_err(), "offset {at}");
        }
        let mut bad = bytes;
        bad[16..18].copy_from_slice(&(SILENCE_MAX + 1).to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        assert!(Field::decode(&bytes[..95]).is_err());
    }
    #[test]
    fn invalid_application_is_atomic_and_cures_do_not_refund_retry_cost() {
        let mut f = field();
        assert!(!f.apply(7, Effect::Silence, 1));
        assert!(!f.apply(0, Effect::Silence, SILENCE_MAX + 1));
        assert_eq!(f, field());
        f.apply(0, Effect::Paralyze, 20);
        f.attempt(0, Action::Spell, || true);
        assert!(f.remove(0, Effect::Paralyze));
        assert_eq!(f.retry(0, Action::Spell), RETRY_TICKS);
        f.clear(0);
        assert_eq!(f, field());
        assert!(!Field::default().apply(0, Effect::Silence, 10));
    }
    #[test]
    fn poison_pulses_restore_the_exact_phase_without_changing_frozen_fal1_bytes() {
        let mut old = field();
        old.apply(0, Effect::Silence, 1000);
        let mut f = old;
        assert!(f.apply_potent(0, Effect::Poison, 360, 3));
        for _ in 0..37 {
            assert_eq!(f.tick(), [0; 7]);
            old.tick();
        }
        assert_eq!(f.encode().unwrap(), old.encode().unwrap());
        let mut restored = Field::decode(&f.encode().unwrap()).unwrap();
        restored.decode_extra(&f.encode_extra().unwrap()).unwrap();
        assert_eq!(restored, f);
        let mut sum = 0;
        for tick in 38..=360 {
            let n = f.tick();
            assert_eq!(restored.tick(), n);
            assert_eq!(n[0], if tick % 180 == 0 { 3 } else { 0 });
            sum += n[0];
        }
        assert_eq!(sum, 6);
        assert_eq!(f.remaining(0, Effect::Poison), 0);
        assert!(f.extra_enabled());
        assert_eq!(f, restored);
    }
    #[test]
    fn poison_refresh_never_delays_a_paid_pulse_and_stronger_effects_own_their_duration() {
        let mut f = field();
        f.apply_potent(0, Effect::Poison, 500, 2);
        for _ in 0..125 {
            f.tick();
        }
        let before = f;
        assert!(!f.apply_potent(0, Effect::Poison, 1000, 1));
        assert_eq!(f, before);
        assert!(f.apply_potent(0, Effect::Poison, 600, 2));
        assert!(f.apply_potent(0, Effect::Poison, 100, 3));
        for _ in 0..54 {
            assert_eq!(f.tick()[0], 0);
        }
        assert_eq!(f.tick()[0], 3);
        assert_eq!(f.remaining(0, Effect::Poison), 45);
        assert!(f.remove(0, Effect::Poison));
        assert_eq!(f.actors[0].poison_phase, 0);
        assert_eq!(f.actors[0].poison_damage, 0);
    }
    #[test]
    fn blind_is_a_bounded_flat_accuracy_penalty_and_recovery_retains_retry_costs() {
        let mut f = field();
        f.apply_potent(6, Effect::Blind, 10, 20);
        assert_eq!(f.accuracy(6, 100), 80);
        assert_eq!(f.accuracy(6, 10), 0);
        assert_eq!(f.accuracy(0, 100), 100);
        assert_eq!(
            f.attempt(6, Action::Melee, || panic!(
                "Blind does not consume paralysis randomness"
            )),
            Attempt::Proceed
        );
        for _ in 0..10 {
            f.tick();
        }
        assert_eq!(f.accuracy(6, 100), 100);
        for effect in [
            Effect::Silence,
            Effect::Paralyze,
            Effect::Poison,
            Effect::Blind,
        ] {
            f.apply(0, effect, 900);
        }
        f.attempt(0, Action::Spell, || true);
        assert_eq!(f.label(0), Some("Silence + Paralysis + Poison + Blind"));
        f.remove(0, Effect::Poison);
        f.remove(0, Effect::Blind);
        assert_eq!(f.label(0), Some("Silence + Paralysis"));
        assert_eq!(f.retry(0, Action::Spell), RETRY_TICKS);
        f.cure(0);
        assert_eq!(f.label(0), None);
        assert_eq!(f.retry(0, Action::Spell), RETRY_TICKS);
    }
    #[test]
    fn extra_restore_is_atomic_strict_idempotent_and_permanently_adopted() {
        let mut f = field();
        for (effect, potency, ticks, actor) in [
            (Effect::Poison, 0, 1, 0),
            (Effect::Blind, 256, 1, 0),
            (Effect::Poison, 1001, 1, 0),
            (Effect::Poison, 1, 0, 0),
            (Effect::Blind, 1, DAMAGE_MAX + 1, 0),
            (Effect::Blind, 1, 1, 7),
        ] {
            assert!(!f.apply_potent(actor, effect, ticks, potency));
            assert_eq!(f, field());
        }
        f.apply(6, Effect::Blind, 500);
        f.apply(0, Effect::Poison, 500);
        let b = f.encode_extra().unwrap();
        for at in [0, 4, 8, 16, 17, 28, 112, 127] {
            let mut bad = b;
            bad[at] ^= 128;
            let mut restored = field();
            assert!(restored.decode_extra(&bad).is_err(), "{at}");
            assert_eq!(restored, field());
        }
        for (at, value) in [
            (18, DAMAGE_MAX + 1),
            (20, POISON_PERIOD),
            (22, 0),
            (22, 1001),
        ] {
            let mut bad = b;
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            let mut restored = field();
            assert!(restored.decode_extra(&bad).is_err());
            assert_eq!(restored, field());
        }
        let mut restored = field();
        restored.decode_extra(&b).unwrap();
        restored.decode_extra(&b).unwrap();
        assert_eq!(restored, f);
        assert!(restored.decode_extra(&[0; EXTRA_SIZE]).is_err());
        restored.clear(0);
        restored.clear(6);
        assert!(restored.extra_enabled());
        let mut empty = field();
        empty
            .decode_extra(&restored.encode_extra().unwrap())
            .unwrap();
        assert_eq!(empty, restored);
    }
}
