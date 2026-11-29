//! Live Fountain pair rules. Numeric stats, casting AI and radius are authored
//! approximations. Admission and actual target/LOS/HP evidence belong to the host.
use super::{world::QUICKSAND, Mission, Progress, FOUNTAIN, SEA_MONKS};
use crate::{
    friendly_afflictions::Effect,
    special_abilities::{Ability, Actor},
};
pub const SOURCE: &str = include_str!("../../../content/campaign/fountain-combat.txt");
pub const RECORD_SIZE: usize = 128;
pub const FORMATION: u32 = 10;
pub const HONOR_MP: u16 = 480;
pub const RECAST: u16 = 1200;
pub const AFTERCAST: u16 = 180;
pub const HOME_RANGE: f32 = 32.;
pub const RANGE: f32 = 20.;
pub const RADIUS: f32 = 10.;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|s| !s.is_empty() && !s.starts_with('#')).eq([
        "FFXI_FOUNTAIN_COMBAT 1",
        "action 1 1 enemy.valor.hundred-fists 0x010d0001 half-hp shared-monk once-per-attempt",
        "action 2 1 enemy.honor.silencega 0x010d0002 spell359 mp32 cast240 recast1200 silence7200",
        "action 3 1 enemy.honor.paralyga 0x010d0002 spell356 mp12 cast240 recast1200 paralyze10800",
        "policy paralysis-spell-and-special-retry120 no-mp-or-special-recast",
        "policy encounter-home-range32 no-global-range-increase",
        "policy honor-mp480 initial-think180 aftercast180 alternate-spells finite-mp no-regen",
        "policy range20 area10 line-of-sight living-active-party current-defender-at-start",
        "policy paid-start sleep-silence-damage-interrupt retain-costs host60 pause-freeze",
        "policy field-pair both-required no-room-transport no-player-refill offline-attempt900s",
    ]) { return Err("Unknown Fountain combat revision; preserve save".into()); }
    crate::special_abilities::validate_definition()?;
    crate::friendly_afflictions::validate_definition()
}
fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::special_abilities::identity().to_le_bytes());
    b.extend(crate::friendly_afflictions::SOURCE.as_bytes());
    for id in SEA_MONKS {
        b.extend(
            crate::enemies::builtin()
                .expect("immutable catalog")
                .actor(id)
                .expect("Fountain enemy")
                .reference
                .encode(),
        );
    }
    crate::area::fingerprint(&b)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Spell {
    Silencega = 1,
    Paralyga = 2,
}
impl Spell {
    pub fn native_id(self) -> u16 {
        match self {
            Self::Silencega => 359,
            Self::Paralyga => 356,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Silencega => "Silencega",
            Self::Paralyga => "Paralyga",
        }
    }
    pub fn effect(self) -> Effect {
        match self {
            Self::Silencega => Effect::Silence,
            Self::Paralyga => Effect::Paralyze,
        }
    }
    pub fn duration(self) -> u16 {
        match self {
            Self::Silencega => 7200,
            Self::Paralyga => 10800,
        }
    }
    fn mp(self) -> u16 {
        match self {
            Self::Silencega => 32,
            Self::Paralyga => 12,
        }
    }
    fn cast_ticks(self) -> u16 {
        match self {
            Self::Silencega => 240,
            Self::Paralyga => 240,
        }
    }
    fn other(self) -> Self {
        match self {
            Self::Silencega => Self::Paralyga,
            Self::Paralyga => Self::Silencega,
        }
    }
    fn decode(id: u8) -> Result<Self, String> {
        match id {
            1 => Ok(Self::Silencega),
            2 => Ok(Self::Paralyga),
            _ => Err("Unknown Honor spell; preserve save".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    HundredFists,
    Cast(Spell, u8),
    Resolve(Spell, u8),
    Interrupted,
}
impl Event {
    pub fn label(self) -> String {
        match self {
            Self::HundredFists => "Valor uses Hundred Fists.".into(),
            Self::Cast(s, _) => format!("Honor begins casting {}.", s.label()),
            Self::Resolve(s, _) => format!("Honor casts {}.", s.label()),
            Self::Interrupted => "Honor's spell is interrupted.".into(),
        }
    }
}
pub struct Context {
    pub hp: [u16; 2],
    pub asleep: [bool; 2],
    pub paralyzed: [bool; 2],
    pub silenced: bool,
    pub defender: u8,
    pub target_in_range: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    active: bool,
    triggered: bool,
    valor_retry: u16,
    special: Actor,
    mp: u16,
    cast: Option<Spell>,
    elapsed: u16,
    target: u8,
    next: Option<Spell>,
    recast: u16,
    aftercast: u16,
    think: u16,
    last_honor_hp: u16,
}
impl Pair {
    pub fn active(self) -> bool {
        self.active
    }
    pub fn mp(self) -> u16 {
        self.mp
    }
    pub fn casting(self) -> Option<(Spell, u16)> {
        self.cast.map(|s| (s, self.elapsed))
    }
    /// The original paid primary byte; a PET primary is authenticated by its
    /// independent PCR receipt rather than by widening this frozen field.
    pub fn paid_cast(self) -> Option<(Spell, u16, u8)> {
        self.cast.map(|s| (s, self.elapsed, self.target))
    }
    /// Recipient invalidation retains the real paid MP and recast, exactly as
    /// the producer's ordinary interrupted-cast path does.
    pub fn cancel_cast(&mut self) -> Option<Event> {
        self.cast.take()?;
        self.elapsed = 0;
        self.target = 0;
        self.aftercast = AFTERCAST;
        Some(Event::Interrupted)
    }
    pub fn busy(self, id: u32) -> bool {
        self.active && id == SEA_MONKS[1] && (self.cast.is_some() || self.aftercast > 0)
    }
    pub fn presentation_frame(self, id: u32) -> Option<u16> {
        (id == SEA_MONKS[1])
            .then(|| self.casting().map(|(_, n)| n % 30))
            .flatten()
    }
    pub fn cycle(self, id: u32, base: u16) -> u16 {
        if self.active && id == SEA_MONKS[0] {
            self.special.cycle(base)
        } else {
            base
        }
    }
    pub fn needs_roll(self, i: usize, hp: [u16; 2]) -> bool {
        self.active
            && match i {
                0 => {
                    !self.triggered && self.valor_retry <= 1 && hp[0] > 0 && hp[0] <= maximum(0) / 2
                }
                1 => {
                    hp[1] > 0
                        && self.cast.is_none()
                        && self.recast <= 1
                        && self.aftercast <= 1
                        && self.think <= 1
                        && self.next.is_some_and(|s| self.mp >= s.mp())
                }
                _ => false,
            }
    }
    pub fn begin(&mut self, progress: Progress, scene: u64) -> bool {
        if self.active
            || scene != QUICKSAND
            || progress.active() != Some(Mission::ComingOfAge)
            || progress.stage() != 3
        {
            return false;
        }
        *self = Self {
            active: true,
            mp: HONOR_MP,
            next: Some(Spell::Silencega),
            think: 180,
            last_honor_hp: maximum(1),
            ..Self::default()
        };
        true
    }
    pub fn drain_mp(&mut self, requested: u16) -> u16 {
        if !self.active {
            return 0;
        }
        let amount = requested.min(self.mp);
        self.mp -= amount;
        amount
    }
    pub fn retire(&mut self) {
        *self = Self::default();
    }
    pub fn tick(&mut self, c: Context) -> Vec<Event> {
        if !self.active {
            return vec![];
        }
        let mut out = Vec::new();
        self.special.tick();
        self.valor_retry = self.valor_retry.saturating_sub(1);
        self.recast = self.recast.saturating_sub(1);
        self.aftercast = self.aftercast.saturating_sub(1);
        self.think = self.think.saturating_sub(1);
        if c.hp[0] > 0
            && c.hp[0] <= maximum(0) / 2
            && !self.triggered
            && self.valor_retry == 0
            && !c.asleep[0]
            && !c.paralyzed[0]
            && self
                .special
                .begin(Ability::HundredFists, crate::jobs::Job::Monk, true)
        {
            self.triggered = true;
            out.push(Event::HundredFists);
        }
        if c.hp[0] > 0
            && c.hp[0] <= maximum(0) / 2
            && !self.triggered
            && self.valor_retry == 0
            && !c.asleep[0]
            && c.paralyzed[0]
        {
            self.valor_retry = crate::friendly_afflictions::RETRY_TICKS;
        }
        if let Some(s) = self.cast {
            if c.hp[1] == 0 || c.asleep[1] || c.silenced || c.hp[1] < self.last_honor_hp {
                self.cast = None;
                self.elapsed = 0;
                self.target = 0;
                self.aftercast = AFTERCAST;
                out.push(Event::Interrupted);
            } else {
                self.elapsed += 1;
                if self.elapsed == s.cast_ticks() {
                    self.cast = None;
                    self.elapsed = 0;
                    self.aftercast = AFTERCAST;
                    out.push(Event::Resolve(s, self.target));
                    self.target = 0;
                }
            }
        } else if c.hp[1] > 0
            && !c.asleep[1]
            && c.paralyzed[1]
            && !c.silenced
            && c.target_in_range
            && self.recast == 0
            && self.aftercast == 0
            && self.think == 0
        {
            self.think = crate::friendly_afflictions::RETRY_TICKS;
        } else if c.hp[1] > 0
            && !c.asleep[1]
            && !c.paralyzed[1]
            && !c.silenced
            && c.target_in_range
            && c.defender <= 6
            && self.recast == 0
            && self.aftercast == 0
            && self.think == 0
        {
            if let Some(s) = self.next.filter(|s| self.mp >= s.mp()) {
                self.mp -= s.mp();
                self.cast = Some(s);
                self.elapsed = 0;
                self.target = c.defender;
                self.recast = RECAST;
                self.next = Some(s.other());
                out.push(Event::Cast(s, c.defender));
            }
        }
        self.last_honor_hp = c.hp[1];
        out
    }
    pub fn validate_context(
        self,
        progress: Progress,
        scene: u64,
        group: crate::battle_group::Group,
        primary: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        self.validate()?;
        let expected = progress.active() == Some(Mission::ComingOfAge) && progress.stage() == 3;
        if !expected
            && (group.formation_id() == Some(FORMATION)
                || group
                    .rounds(primary)
                    .iter()
                    .flatten()
                    .any(|r| r.active() && SEA_MONKS.contains(&r.opponent.npc_id())))
        {
            return Err("Fountain combat lacks mission admission; preserve save".into());
        }
        if expected != self.active
            || self.active && (scene != QUICKSAND || group.formation_id() != Some(FORMATION))
        {
            return Err("Fountain controller/mission/scene mismatch; preserve save".into());
        }
        if expected {
            let rounds = group
                .rounds(primary)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            progress.validate_battle(208, &rounds)?;
            for r in rounds {
                if r.enemy_reference()
                    != Some(
                        crate::enemies::builtin()?
                            .actor(r.opponent.npc_id())?
                            .reference,
                    )
                {
                    return Err("Fountain enemy definition differs; preserve save".into());
                }
            }
        }
        Ok(())
    }
    fn validate(self) -> Result<(), String> {
        validate_definition()?;
        self.special.encode()?;
        if !self.active && self != Self::default()
            || self.active
                && (self.valor_retry > crate::friendly_afflictions::RETRY_TICKS
                    || self.mp > HONOR_MP
                    || self.target > 6
                    || self.recast > RECAST
                    || self.aftercast > AFTERCAST
                    || self.think > 180
                    || self.last_honor_hp > maximum(1)
                    || self.next.is_none()
                    || self.cast.is_some_and(|s| {
                        self.elapsed >= s.cast_ticks()
                            || self.next != Some(s.other())
                            || self.recast < RECAST - self.elapsed
                    })
                    || self.cast.is_none() && (self.elapsed != 0 || self.target != 0)
                    || !self.triggered && self.special != Actor::default()
                    || self.triggered && self.special.last() != Some(Ability::HundredFists))
        {
            return Err("Invalid Fountain paid action state; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.active {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"FNT1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = u8::from(self.triggered);
        b[17] = self.cast.map_or(0, |s| s as u8);
        b[18] = self.target;
        b[19] = self.next.map_or(0, |s| s as u8);
        for (at, n) in [
            (20, self.mp),
            (22, self.elapsed),
            (24, self.recast),
            (26, self.aftercast),
            (28, self.think),
            (30, self.last_honor_hp),
        ] {
            b[at..at + 2].copy_from_slice(&n.to_le_bytes());
        }
        b[32..44].copy_from_slice(&self.special.encode()?);
        b[44..46].copy_from_slice(&self.valor_retry.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown Fountain record extent; preserve save".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..4] != b"FNT1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16] > 1
            || b[46..].iter().any(|n| *n != 0)
        {
            return Err("Unknown Fountain revision/padding; preserve save".into());
        }
        let word = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let s = Self {
            active: true,
            triggered: b[16] != 0,
            valor_retry: word(44),
            cast: if b[17] == 0 {
                None
            } else {
                Some(Spell::decode(b[17])?)
            },
            target: b[18],
            next: Some(Spell::decode(b[19])?),
            mp: word(20),
            elapsed: word(22),
            recast: word(24),
            aftercast: word(26),
            think: word(28),
            last_honor_hp: word(30),
            special: Actor::decode(&b[32..44])?,
        };
        s.validate()?;
        Ok(s)
    }
}
fn maximum(i: usize) -> u16 {
    crate::enemies::builtin()
        .expect("immutable catalog")
        .actor(SEA_MONKS[i])
        .expect("Fountain enemy")
        .hp
}

/// First chapter may ship while later chapters remain gated. This does not
/// claim that the Temple/island/finale battlefield content is present.
pub const PACK_MARKERS: [(&str, &str); 4] = [
    ("nation-finale.rules", super::SOURCE),
    ("nation-finale-world.rules", super::world::SOURCE),
    ("fountain-combat.rules", SOURCE),
    (
        "friendly-afflictions.rules",
        crate::friendly_afflictions::SOURCE,
    ),
];
pub fn available_in(areas: &[crate::area::Definition]) -> Result<bool, String> {
    use crate::area::Role;
    let q = areas.iter().find(|a| a.binding().area_ordinal == 208);
    let Some(q) = q else {
        return Ok(false);
    };
    if q.actor(FOUNTAIN).is_none() && SEA_MONKS.iter().all(|id| q.actor(*id).is_none()) {
        return Ok(false);
    }
    let required = [
        (208, FOUNTAIN, Role::Interactable),
        (208, SEA_MONKS[0], Role::Hostile),
        (208, SEA_MONKS[1], Role::Hostile),
        (230, super::super::ENDRACION, Role::Interactable),
        (233, super::super::journey::HALVER, Role::Interactable),
    ];
    for (ordinal, id, role) in required {
        let area = areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .ok_or("Fountain pack omits a required area")?;
        if area.actor(id).is_none_or(|a| a.role != role)
            || crate::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == ordinal)
                .is_none_or(|l| l.scene != area.binding().scene)
        {
            return Err("Fountain pack has missing or incompatible actors; preserve saves".into());
        }
    }
    if !areas.iter().any(|a| a.binding().area_ordinal == 231) {
        return Err("Fountain ceremony requires Northern San d'Oria".into());
    }
    validate_definition()?;
    super::validate_definition()?;
    super::world::validate_definition()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn progress() -> Progress {
        // Private ready battle, never a product grant or earned-play assertion.
        let mut b = [0; super::super::RECORD_SIZE];
        b[..4].copy_from_slice(b"NFN1");
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        b[8..16].copy_from_slice(&super::super::identity().to_le_bytes());
        b[17] = 1;
        b[18] = 3;
        Progress::decode(&b).unwrap()
    }
    fn context() -> Context {
        Context {
            hp: [maximum(0), maximum(1)],
            asleep: [false; 2],
            paralyzed: [false; 2],
            silenced: false,
            defender: 0,
            target_in_range: true,
        }
    }
    fn pair() -> Pair {
        let mut s = Pair::default();
        assert!(s.begin(progress(), QUICKSAND));
        s
    }
    #[test]
    fn fountain_paid_cast_interrupt_restart_and_finite_mana_are_exact() {
        let mut p = pair();
        for _ in 0..179 {
            assert!(p.tick(context()).is_empty());
        }
        assert_eq!(p.tick(context()), [Event::Cast(Spell::Silencega, 0)]);
        assert_eq!(p.mp(), HONOR_MP - 32);
        for _ in 0..37 {
            p.tick(context());
        }
        let mut loaded = Pair::decode(&p.encode().unwrap()).unwrap();
        assert_eq!(loaded, p);
        let mut hurt = context();
        hurt.hp[1] -= 1;
        assert_eq!(p.tick(hurt), [Event::Interrupted]);
        let mut hurt = context();
        hurt.hp[1] -= 1;
        loaded.tick(hurt);
        assert_eq!(p, loaded);
        assert_eq!(p.mp(), HONOR_MP - 32);
        assert!(p.recast > 0 && p.aftercast == AFTERCAST);
        assert_eq!(p.drain_mp(u16::MAX), HONOR_MP - 32);
        for _ in 0..RECAST + 180 {
            let mut c = context();
            c.hp[1] -= 1;
            assert!(!p.tick(c).iter().any(|e| matches!(e, Event::Cast(..))));
        }
        assert_eq!(p.mp(), 0);
    }
    #[test]
    fn fountain_paralysis_waits_for_new_action_opportunity_and_special_keeps_shared_duration() {
        let mut p = pair();
        for _ in 0..179 {
            p.tick(context());
        }
        let mut para = context();
        para.paralyzed[1] = true;
        assert!(p.tick(para).is_empty());
        assert_eq!(p.think, crate::friendly_afflictions::RETRY_TICKS);
        assert_eq!(p.mp(), HONOR_MP);
        assert_eq!(p.recast, 0);
        assert!(!p.needs_roll(1, context().hp));
        for _ in 1..crate::friendly_afflictions::RETRY_TICKS {
            assert!(p.tick(context()).is_empty());
        }
        assert_eq!(p.tick(context()), [Event::Cast(Spell::Silencega, 0)]);
        let mut half = context();
        half.hp[0] = maximum(0) / 2;
        half.paralyzed[0] = true;
        p.tick(half);
        assert_eq!(p.valor_retry, crate::friendly_afflictions::RETRY_TICKS);
        assert_eq!(p.special, Actor::default());
        for _ in 1..crate::friendly_afflictions::RETRY_TICKS {
            let mut c = context();
            c.hp[0] /= 2;
            p.tick(c);
        }
        let mut half = context();
        half.hp[0] /= 2;
        assert!(p.tick(half).contains(&Event::HundredFists));
        assert_eq!(p.cycle(SEA_MONKS[0], 240), 60);
        assert_eq!(p.cycle(SEA_MONKS[1], 240), 240);
        let mut resumed = Pair::decode(&p.encode().unwrap()).unwrap();
        for _ in 0..Ability::HundredFists.duration() {
            p.tick(context());
            resumed.tick(context());
        }
        assert_eq!(p, resumed);
        assert_eq!(p.cycle(SEA_MONKS[0], 240), 240);
        let mut half = context();
        half.hp[0] /= 2;
        assert!(!p.tick(half).contains(&Event::HundredFists));
    }
    #[test]
    fn fountain_record_rejects_unknowns_and_unadmitted_or_missing_controller() {
        let mut p = pair();
        for _ in 0..180 {
            p.tick(context());
        }
        let bytes = p.encode().unwrap();
        for at in [0, 4, 8, 17, 19, 46, 127] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Pair::decode(&bad).is_err(), "offset {at}");
        }
        for (at, value) in [(20, HONOR_MP + 1), (22, 240), (24, RECAST + 1), (44, 121)] {
            let mut bad = bytes;
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            assert!(Pair::decode(&bad).is_err());
        }
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let r = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(SEA_MONKS[0]),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap();
        let g = crate::battle_group::Group::begin(
            crate::battle_group::builtin()
                .unwrap()
                .current(FORMATION)
                .unwrap(),
            r,
            c,
        )
        .unwrap();
        assert!(p
            .validate_context(progress(), QUICKSAND, g, Some(r))
            .is_ok());
        assert!(Pair::default()
            .validate_context(progress(), QUICKSAND, g, Some(r))
            .is_err());
        assert!(Pair::default()
            .validate_context(Progress::default(), QUICKSAND, g, Some(r))
            .is_err());
        assert!(p.validate_context(progress(), 42, g, Some(r)).is_err());
        assert!(p
            .validate_context(progress(), QUICKSAND, Default::default(), Some(r))
            .is_err());
        let mut forged = progress();
        assert!(forged.victory(208, SEA_MONKS[0]));
        assert!(p.validate_context(forged, QUICKSAND, g, Some(r)).is_err());
    }
    #[test]
    fn fountain_radius_is_actor_and_scene_specific_and_secondary_cycles_survive_target_swap() {
        use crate::{
            battle_group::{builtin, Group, MAX_OTHERS},
            practice::{Opponent, Round},
        };
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let r = Round::for_career(
            Opponent::Area(SEA_MONKS[1]),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap();
        let mut g = Group::begin(builtin().unwrap().current(FORMATION).unwrap(), r, c).unwrap();
        for id in SEA_MONKS {
            assert_eq!(g.movement_radius(id, QUICKSAND), HOME_RANGE);
            assert_eq!(
                builtin().unwrap().navigation_radius(id, QUICKSAND),
                HOME_RANGE
            );
        }
        assert_eq!(
            g.movement_radius(SEA_MONKS[0], 42),
            crate::area_combat::HOME_RANGE
        );
        assert_eq!(
            g.movement_radius(77, QUICKSAND),
            crate::area_combat::HOME_RANGE
        );
        let mut recovery = [180; MAX_OTHERS];
        recovery[0] = 30;
        for _ in 0..600 {
            if g.enemy(SEA_MONKS[0]).unwrap().enemy_swing == Some(29) {
                break;
            }
            g.incoming_with_cycles(
                [true; MAX_OTHERS],
                r.player_hp,
                false,
                recovery,
                (false, 0),
                &[],
                [true; MAX_OTHERS],
                0,
            );
        }
        assert_eq!(g.enemy(SEA_MONKS[0]).unwrap().enemy_swing, Some(29));
        g.incoming_with_cycles(
            [true; MAX_OTHERS],
            r.player_hp,
            false,
            recovery,
            (false, 0),
            &[],
            [true; MAX_OTHERS],
            0,
        );
        assert_eq!(
            u16::from_le_bytes(
                Round::encode_saved(g.enemy(SEA_MONKS[0]))[14..16]
                    .try_into()
                    .unwrap()
            ),
            30,
            "secondary Valor lost the individual recovery cycle"
        );
    }
}
