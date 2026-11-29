//! Paid bounded NPC behaviors for the authored Secret Weapon encounter. The
//! actual host supplies HP, status eligibility and attributed hit events.
use super::{Mission, Progress, ORCS};
use crate::spellbook::Spell;
pub const SOURCE: &str = include_str!("../../../content/campaign/secret-weapon-combat.txt");
pub const RECORD_SIZE: usize = 128;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    CallWyvern,
    Invincible,
    EagleEyeReady,
    EagleEyeShot,
    ConeReady(u32),
    Cone(u32),
    Cast(Spell),
    Resolve(Spell),
    Interrupted,
}
fn machine_name(id: u32) -> &'static str {
    if id == ORCS[3] {
        "Reaper Clan Warmachine"
    } else {
        "Wolf Clan Warmachine"
    }
}
impl Event {
    pub fn label(self) -> String {
        match self {
            Self::CallWyvern => "Derakbak uses Call Wyvern.".into(),
            Self::Invincible => "Darokbok uses Invincible.".into(),
            Self::EagleEyeReady => "Jagidbod prepares Eagle Eye Shot.".into(),
            Self::EagleEyeShot => "Jagidbod uses Eagle Eye Shot.".into(),
            Self::ConeReady(id) => format!("{} prepares Frontal Barrage.", machine_name(id)),
            Self::Cone(id) => format!("{} uses Frontal Barrage.", machine_name(id)),
            Self::Cast(s) => format!("Darokbok begins {}.", s.definition().label),
            Self::Resolve(s) => format!("Darokbok finishes {}.", s.definition().label),
            Self::Interrupted => "Darokbok's spell is interrupted.".into(),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub hp: [u16; 6],
    pub ready: [bool; 5],
    pub silenced: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Secret {
    enabled: bool,
    active: bool,
    used: u8,
    mp: u16,
    invincible: u16,
    cast: Option<Spell>,
    casting: u16,
    aftercast: u16,
    cure_recast: u16,
    protect_recast: u16,
    protect: u32,
    think: u16,
    cone_recast: [u16; 2],
    cone_windup: [u16; 2],
    tp: [u16; 2],
    eagle: u16,
    last_hp: [u16; 5],
}
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    // Bind only the referenced immutable spell rules. An unrelated scroll
    // addition must not invalidate this area's paid encounter state.
    for spell in [Spell::CureIV, Spell::ProtectIV] {
        let d = spell.definition();
        bytes.extend((spell as u16).to_le_bytes());
        bytes.extend(d.mp.to_le_bytes());
        bytes.extend(d.casting_ticks.to_le_bytes());
        bytes.extend(d.recast_ticks.to_le_bytes());
        let potency = if spell.support() {
            crate::support_magic::entry(spell).potency
        } else {
            crate::party_magic::potency(spell)
        };
        bytes.extend(potency.to_le_bytes());
        bytes.extend(crate::support_magic::duration(spell).to_le_bytes());
    }
    for id in ORCS {
        bytes.extend(
            crate::enemies::builtin()
                .expect("immutable enemies")
                .actor(id)
                .expect("mission actor")
                .reference
                .encode(),
        );
    }
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect::<Vec<_>>();
    if rows!=[
 "FFXI_SECRET_COMBAT 1",
 "policy once-per-attempt paid-start host60 pause-freeze save-restart no-player-resource-reset",
 "pld 0x0108b007 mp500 Invincible threshold50 duration1800 CureIV shared-cost-cast-recast ProtectIV shared-cost-cast-recast-duration think300 aftercast180 interrupt-on-sleep-silence-or-positive-hp-loss",
 "rng 0x0108b008 Eagle_Eye_Shot threshold50 windup30 physical800 range25 accuracy-shared once",
 "drg 0x0108b009 Call_Wyvern admission-once pet0x0108b00c no-resummon",
 "machine 0x0108b00a 0x0108b00b frontal-barrage authored-name tp1000 cost-at-start windup120 recast900 radius8 half-angle45 physical250",
 "policy tp-cap3000 normal-hit-shared-delay received-positive-hp-sample100 invincible-physical-only protect-shared-defense pending-actions-retain-costs",
 "policy control sleep-pld-threshold-minus20 machines-half-duration-including-resist-tiers exact-strengths-approximate silence-blocks-spells-only"] {return Err("Unknown Secret Weapon combat policy; preserve save".into());}
    Ok(())
}
impl Secret {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn active(self) -> bool {
        self.active
    }
    pub fn mp(self) -> u16 {
        self.mp
    }
    pub fn invincible(self) -> u16 {
        self.invincible
    }
    pub fn cast(self) -> Option<Spell> {
        self.cast
    }
    pub fn casting(self) -> u16 {
        self.casting
    }
    pub fn protect(self) -> u32 {
        self.protect
    }
    pub fn tp(self, i: usize) -> u16 {
        self.tp[i]
    }
    /// The area motion record already persists positions/headings. Holding
    /// these actors stationary during a paid windup also locks its cone facing.
    pub fn busy(self, id: u32) -> bool {
        self.presentation_frame(id).is_some()
    }
    pub fn presentation_frame(self, id: u32) -> Option<u16> {
        if !self.active {
            return None;
        }
        if id == ORCS[0] {
            return self.cast.map(|s| {
                ((u32::from(s.definition().casting_ticks - self.casting) * 30
                    / u32::from(s.definition().casting_ticks))
                .min(29)) as u16
            });
        }
        if id == ORCS[1] && self.eagle > 0 {
            return Some(30 - self.eagle);
        }
        ORCS[3..]
            .iter()
            .position(|a| *a == id)
            .filter(|i| self.cone_windup[*i] > 0)
            .map(|i| (120 - self.cone_windup[i]) / 4)
    }
    pub fn needs_action_roll(self, i: usize, hp: u16) -> bool {
        if !self.active || hp == 0 {
            return false;
        }
        match i {
            0 => {
                self.cast.is_none()
                    && (self.used & 1 == 0
                        && u32::from(hp) * 2
                            <= u32::from(
                                crate::enemies::builtin()
                                    .unwrap()
                                    .actor(ORCS[0])
                                    .unwrap()
                                    .hp,
                            )
                        || self.aftercast <= 1 && self.think <= 1)
            }
            1 => {
                self.eagle == 0
                    && self.used & 2 == 0
                    && u32::from(hp) * 2
                        <= u32::from(
                            crate::enemies::builtin()
                                .unwrap()
                                .actor(ORCS[1])
                                .unwrap()
                                .hp,
                        )
            }
            3 | 4 => {
                self.cone_windup[i - 3] == 0
                    && self.cone_recast[i - 3] <= 1
                    && self.tp[i - 3] >= 1000
            }
            _ => false,
        }
    }
    pub fn begin(&mut self, p: Progress) -> bool {
        if self.active || p.active() != Some(Mission::TheSecretWeapon) || p.stage() != 3 {
            return false;
        }
        *self = Self {
            enabled: true,
            active: true,
            used: 4,
            mp: 500,
            think: 300,
            last_hp: std::array::from_fn(|i| {
                crate::enemies::builtin()
                    .unwrap()
                    .actor(ORCS[i])
                    .unwrap()
                    .hp
            }),
            ..Self::default()
        };
        true
    }
    pub fn retire(&mut self) {
        *self = Self {
            enabled: self.enabled,
            ..Self::default()
        };
    }
    pub fn physical_immune(self, id: u32) -> bool {
        self.active && id == ORCS[0] && self.invincible > 0
    }
    pub fn physical_defense(self, id: u32) -> u16 {
        if self.active && id == ORCS[0] && self.protect > 0 {
            crate::support_magic::entry(Spell::ProtectIV).potency
        } else {
            0
        }
    }
    pub fn physical(self, id: u32, damage: u16) -> u16 {
        if !self.active || id != ORCS[0] {
            return damage;
        }
        if self.invincible > 0 {
            return 0;
        }
        crate::loadout::physical_damage(
            damage,
            if self.protect > 0 {
                crate::support_magic::entry(Spell::ProtectIV).potency
            } else {
                0
            },
        )
    }
    pub fn control_threshold(self, id: u32, s: Spell, threshold: u8) -> u8 {
        if self.active
            && id == ORCS[0]
            && matches!(
                s,
                Spell::Sleep | Spell::SleepII | Spell::Sleepga | Spell::SleepgaII
            )
        {
            threshold.saturating_sub(20).max(5)
        } else {
            threshold
        }
    }
    pub fn control_divisor(self, id: u32, s: Spell, divisor: u16) -> u16 {
        if self.active
            && ORCS[3..].contains(&id)
            && matches!(
                s,
                Spell::Sleep | Spell::SleepII | Spell::Sleepga | Spell::SleepgaII
            )
        {
            divisor * 2
        } else {
            divisor
        }
    }
    pub fn mp_for(self, id: u32) -> Option<u16> {
        (self.active && id == ORCS[0]).then_some(self.mp)
    }
    pub fn drain_mp(&mut self, id: u32, requested: u16) -> u16 {
        let n = self.mp_for(id).unwrap_or(0).min(requested);
        self.mp -= n;
        n
    }
    pub fn normal_hit(&mut self, id: u32, amount: u16, delay: u16) {
        if !self.active || amount == 0 {
            return;
        }
        if let Some(i) = ORCS[3..].iter().position(|a| *a == id) {
            self.tp[i] = self.tp[i]
                .saturating_add(crate::melee_skills::tp_for_delay(delay))
                .min(3000);
        }
    }
    /// Actual sleep cancels only this source's work; all paid clocks remain.
    pub(crate) fn interrupt_actor(&mut self, id: u32) -> Option<Event> {
        if !self.active {
            return None;
        }
        if id == ORCS[0] && self.cast.take().is_some() {
            self.casting = 0;
            self.aftercast = 180;
            return Some(Event::Interrupted);
        }
        if id == ORCS[1] {
            self.eagle = 0;
        }
        if let Some(i) = ORCS[3..].iter().position(|actor| *actor == id) {
            self.cone_windup[i] = 0;
        }
        None
    }
    pub fn tick(&mut self, c: Context) -> Vec<Event> {
        if !self.active {
            return vec![];
        }
        let mut events = Vec::new();
        self.invincible = self.invincible.saturating_sub(1);
        self.protect = self.protect.saturating_sub(1);
        self.aftercast = self.aftercast.saturating_sub(1);
        self.cure_recast = self.cure_recast.saturating_sub(1);
        self.protect_recast = self.protect_recast.saturating_sub(1);
        self.think = self.think.saturating_sub(1);
        for i in 0..2 {
            self.cone_recast[i] = self.cone_recast[i].saturating_sub(1);
            if c.hp[i + 3] > 0 && c.hp[i + 3] < self.last_hp[i + 3] {
                self.tp[i] = self.tp[i].saturating_add(100).min(3000);
            }
            if c.hp[i + 3] == 0 || !c.ready[i + 3] {
                self.cone_windup[i] = 0;
            } else if self.cone_windup[i] > 0 {
                self.cone_windup[i] -= 1;
                if self.cone_windup[i] == 0 {
                    events.push(Event::Cone(ORCS[i + 3]));
                }
            } else if self.cone_recast[i] == 0 && self.tp[i] >= 1000 {
                self.tp[i] -= 1000;
                self.cone_windup[i] = 120;
                self.cone_recast[i] = 900;
                events.push(Event::ConeReady(ORCS[i + 3]));
            }
        }
        if c.hp[1] == 0 || !c.ready[1] {
            self.eagle = 0;
        } else if self.eagle > 0 {
            self.eagle -= 1;
            if self.eagle == 0 {
                events.push(Event::EagleEyeShot);
            }
        } else if self.used & 2 == 0
            && u32::from(c.hp[1]) * 2
                <= u32::from(
                    crate::enemies::builtin()
                        .unwrap()
                        .actor(ORCS[1])
                        .unwrap()
                        .hp,
                )
        {
            self.used |= 2;
            self.eagle = 30;
            events.push(Event::EagleEyeReady);
        }
        if c.hp[0] > 0
            && c.ready[0]
            && self.cast.is_none()
            && self.used & 1 == 0
            && u32::from(c.hp[0]) * 2
                <= u32::from(
                    crate::enemies::builtin()
                        .unwrap()
                        .actor(ORCS[0])
                        .unwrap()
                        .hp,
                )
        {
            self.used |= 1;
            self.invincible = 1800;
            events.push(Event::Invincible);
        }
        if c.hp[0] == 0
            || !c.ready[0]
            || c.silenced
            || self.cast.is_some() && c.hp[0] < self.last_hp[0]
        {
            if self.cast.take().is_some() {
                self.casting = 0;
                self.aftercast = 180;
                events.push(Event::Interrupted);
            }
        } else {
            if let Some(s) = self.cast {
                self.casting -= 1;
                if self.casting == 0 {
                    self.cast = None;
                    self.aftercast = 180;
                    if s == Spell::ProtectIV {
                        self.protect = crate::support_magic::duration(s);
                    }
                    events.push(Event::Resolve(s));
                }
            } else if self.aftercast == 0 && self.think == 0 {
                self.think = 300;
                let heal = u32::from(c.hp[0]) * 4
                    < u32::from(
                        crate::enemies::builtin()
                            .unwrap()
                            .actor(ORCS[0])
                            .unwrap()
                            .hp,
                    ) * 3;
                let spell = if heal && self.cure_recast == 0 {
                    Some(Spell::CureIV)
                } else if self.protect == 0 && self.protect_recast == 0 {
                    Some(Spell::ProtectIV)
                } else {
                    None
                };
                if let Some(s) = spell.filter(|s| s.definition().mp <= self.mp) {
                    self.mp -= s.definition().mp;
                    self.cast = Some(s);
                    self.casting = s.definition().casting_ticks;
                    if s == Spell::CureIV {
                        self.cure_recast = s.definition().recast_ticks;
                    } else {
                        self.protect_recast = s.definition().recast_ticks;
                    }
                    events.push(Event::Cast(s));
                }
            }
        }
        if c.hp[0] == 0 {
            self.invincible = 0;
            self.protect = 0;
        }
        self.last_hp.copy_from_slice(&c.hp[..5]);
        events
    }
    pub fn validate_context(self, p: Progress, scene: u64) -> Result<(), String> {
        self.validate()?;
        // Disabled records retain the known pre-controller save74 melee encounter.
        if self.enabled
            && (!p.enabled()
                || self.active != (p.active() == Some(Mission::TheSecretWeapon) && p.stage() == 3)
                || scene != super::HORLAIS)
        {
            return Err("Secret Weapon controller/mission/scene mismatch; preserve save".into());
        }
        Ok(())
    }
    fn validate(self) -> Result<(), String> {
        if !self.enabled && self != Self::default()
            || !self.active
                && self
                    != (Self {
                        enabled: self.enabled,
                        ..Self::default()
                    })
            || self.used & !7 != 0
            || self.active && self.used & 4 == 0
            || self.mp > 500
            || self.invincible > 1800
            || self.aftercast > 180
            || self.think > 300
            || self.invincible > 0 && self.used & 1 == 0
            || self.eagle > 30
            || self.eagle > 0 && self.used & 2 == 0
            || self.protect > crate::support_magic::duration(Spell::ProtectIV)
            || self.cure_recast > Spell::CureIV.definition().recast_ticks
            || self.protect_recast > Spell::ProtectIV.definition().recast_ticks
            || self.cone_windup.iter().any(|v| *v > 120)
            || self.cone_recast.iter().any(|v| *v > 900)
            || self.tp.iter().any(|v| *v > 3000)
            || self.last_hp.iter().enumerate().any(|(i, hp)| {
                *hp > crate::enemies::builtin()
                    .unwrap()
                    .actor(ORCS[i])
                    .unwrap()
                    .hp
            })
            || self.cast.is_some_and(|s| self.mp > 500 - s.definition().mp)
            || match self.cast {
                None => self.casting != 0,
                Some(s) => {
                    ![Spell::CureIV, Spell::ProtectIV].contains(&s)
                        || self.casting == 0
                        || self.casting > s.definition().casting_ticks
                }
            }
        {
            return Err("Invalid paid Secret Weapon state; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"R7E1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = u8::from(self.active);
        b[17] = self.used;
        b[18] = self.cast.map_or(0, |s| s as u8);
        for (at, v) in [
            (20, self.mp),
            (22, self.invincible),
            (24, self.casting),
            (26, self.aftercast),
            (28, self.cure_recast),
            (30, self.protect_recast),
            (36, self.think),
            (38, self.cone_recast[0]),
            (40, self.cone_recast[1]),
            (42, self.cone_windup[0]),
            (44, self.cone_windup[1]),
            (46, self.eagle),
            (48, self.tp[0]),
            (50, self.tp[1]),
        ] {
            b[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        b[32..36].copy_from_slice(&self.protect.to_le_bytes());
        for (i, v) in self.last_hp.into_iter().enumerate() {
            b[52 + i * 2..54 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown Secret Weapon record extent; preserve save".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"R7E1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16] > 1
            || b[19] != 0
            || b[62..].iter().any(|v| *v != 0)
        {
            return Err(
                "Unknown Secret Weapon record revision/identity/padding; preserve save".into(),
            );
        }
        let v = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let s = Self {
            enabled: true,
            active: b[16] == 1,
            used: b[17],
            cast: if b[18] == 0 {
                None
            } else {
                Some(Spell::decode(b[18].into())?)
            },
            mp: v(20),
            invincible: v(22),
            casting: v(24),
            aftercast: v(26),
            cure_recast: v(28),
            protect_recast: v(30),
            protect: u32::from_le_bytes(b[32..36].try_into().unwrap()),
            think: v(36),
            cone_recast: [v(38), v(40)],
            cone_windup: [v(42), v(44)],
            eagle: v(46),
            tp: [v(48), v(50)],
            last_hp: std::array::from_fn(|i| v(52 + i * 2)),
        };
        s.validate()?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entered() -> Progress {
        let mut b = [0; super::super::RECORD_SIZE];
        b[..4].copy_from_slice(b"R8M1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&super::super::identity().to_le_bytes());
        b[16] = 1;
        b[17] = 2;
        b[18] = 3;
        Progress::decode(&b).unwrap()
    }
    fn context() -> Context {
        Context {
            hp: std::array::from_fn(|i| {
                crate::enemies::builtin()
                    .unwrap()
                    .actor(if i < 5 { ORCS[i] } else { super::super::WYVERN })
                    .unwrap()
                    .hp
            }),
            ready: [true; 5],
            silenced: false,
        }
    }
    fn resume(s: Secret) -> Secret {
        let b = s.encode().unwrap();
        let copy = Secret::decode(&b).unwrap();
        assert_eq!(copy, s);
        copy
    }
    #[test]
    fn silence_retains_spells_costs_but_does_not_suppress_invincible_or_distinct_sleep_rules() {
        let mut s = Secret::default();
        s.begin(entered());
        let mut c = context();
        c.silenced = true;
        for _ in 0..300 {
            s.tick(c);
        }
        assert_eq!(s.mp(), 500);
        assert!(s.cast().is_none());
        c.hp[0] = 2750;
        assert!(s.tick(c).contains(&Event::Invincible));
        assert_eq!(s.mp(), 500);
        assert_eq!(s.control_threshold(ORCS[0], Spell::SleepII, 95), 75);
        assert_eq!(s.control_threshold(ORCS[1], Spell::SleepII, 95), 95);
        for d in [1, 2, 4] {
            assert_eq!(s.control_divisor(ORCS[3], Spell::SleepII, d), d * 2);
        }
        c.silenced = false;
        s.tick(c);
        assert_eq!(s.cast(), Some(Spell::CureIV));
        let paid = s.mp();
        c.silenced = true;
        assert!(s.tick(c).contains(&Event::Interrupted));
        assert_eq!(s.mp(), paid);
        assert_eq!(resume(s), s);
    }
    #[test]
    fn specials_are_once_per_attempt_timed_status_gated_and_paid_across_restart() {
        validate_definition().unwrap();
        let mut s = Secret::default();
        assert!(s.begin(entered()));
        assert!(!s.begin(entered()));
        let mut c = context();
        c.hp[0] /= 2;
        c.hp[1] /= 2;
        c.ready[0] = false;
        c.ready[1] = false;
        assert!(s.tick(c).is_empty());
        assert_eq!(s.invincible(), 0);
        c.ready = [true; 5];
        let e = s.tick(c);
        assert!(e.contains(&Event::Invincible));
        assert!(e.contains(&Event::EagleEyeReady));
        assert_eq!(s.invincible(), 1800);
        assert_eq!(s.physical(ORCS[0], 100), 0);
        assert_eq!(s.physical(ORCS[1], 100), 100);
        s = resume(s);
        c.ready[1] = false;
        s.tick(c);
        c.ready[1] = true;
        for _ in 0..1800 {
            assert!(!s.tick(c).contains(&Event::EagleEyeReady));
        }
        assert_eq!(s.invincible(), 0);
        assert!(!s.tick(c).contains(&Event::Invincible));
        s.retire();
        assert!(s.enabled() && !s.active());
        assert_eq!(resume(s), s);
        assert!(s.begin(entered()));
    }
    #[test]
    fn actual_shared_spell_costs_timers_buff_and_interrupt_do_not_refund() {
        let mut s = Secret::default();
        s.begin(entered());
        let mut c = context();
        for _ in 0..300 {
            s.tick(c);
        }
        assert_eq!(s.cast(), Some(Spell::ProtectIV));
        assert_eq!(s.mp(), 500 - Spell::ProtectIV.definition().mp);
        assert_eq!(s.casting(), Spell::ProtectIV.definition().casting_ticks);
        s = resume(s);
        for _ in 0..Spell::ProtectIV.definition().casting_ticks {
            s.tick(c);
        }
        assert_eq!(
            s.protect(),
            crate::support_magic::duration(Spell::ProtectIV)
        );
        assert_eq!(
            s.physical(ORCS[0], 100),
            crate::loadout::physical_damage(
                100,
                crate::support_magic::entry(Spell::ProtectIV).potency
            )
        );
        c.hp[0] = 3000;
        for _ in 0..500 {
            if s.cast() == Some(Spell::CureIV) {
                break;
            }
            s.tick(c);
        }
        assert_eq!(s.cast(), Some(Spell::CureIV));
        let paid = s.mp();
        s = resume(s);
        c.hp[0] -= 1;
        assert!(s.tick(c).contains(&Event::Interrupted));
        assert_eq!(s.mp(), paid);
        assert!(s.cast().is_none());
        assert!(s.cure_recast > 0);
        assert_eq!(resume(s), s);
    }
    #[test]
    fn machine_tp_is_paid_for_a_saved_windup_and_status_cancel_never_refunds() {
        let mut s = Secret::default();
        s.begin(entered());
        let mut c = context();
        while s.tp(0) < 1000 {
            s.normal_hit(ORCS[3], 100, 240);
        }
        let before = s.tp(0);
        assert!(s.tick(c).contains(&Event::ConeReady(ORCS[3])));
        assert_eq!(s.tp(0), before - 1000);
        s = resume(s);
        c.ready[3] = false;
        s.tick(c);
        assert_eq!(s.tp(0), before - 1000);
        assert_eq!(s.cone_windup[0], 0);
        assert!(s.cone_recast[0] > 0);
        c.ready[3] = true;
        assert!(!s.tick(c).contains(&Event::ConeReady(ORCS[3])));
        let b = s.encode().unwrap();
        for at in [0, 4, 8, 16, 17, 18, 19, 62, 127] {
            let mut bad = b;
            bad[at] = 255;
            assert!(Secret::decode(&bad).is_err(), "offset{at}");
        }
        let mut bad = b;
        bad[20..22].copy_from_slice(&501u16.to_le_bytes());
        assert!(Secret::decode(&bad).is_err());
    }
}
