//! Pre-June2010 summoning controls and paid master receipts. Magnitudes are
//! explicit offline policies; no decode, dismissal or travel grants resources.
use crate::post75_traits::{self, id};
use crate::{
    jobs::{Career, Job},
    pets,
};
pub const SOURCE: &str = include_str!("../content/campaign/summoner.txt");
pub const RECORD_SIZE: usize = 384;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
pub const ASTRAL_DURATION: u32 = 180 * 60;
pub const FAVOR_DURATION: u32 = 7200 * 60;
pub const PULSE: u16 = 180;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Summon {
    FireSpirit = 0,
    IceSpirit,
    AirSpirit,
    EarthSpirit,
    ThunderSpirit,
    WaterSpirit,
    LightSpirit,
    DarkSpirit,
    Carbuncle,
    Fenrir,
    Ifrit,
    Titan,
    Leviathan,
    Garuda,
    Shiva,
    Ramuh,
    Diabolos,
    Odin,
    Alexander,
}
impl Summon {
    pub const ALL: [Self; 19] = [
        Self::FireSpirit,
        Self::IceSpirit,
        Self::AirSpirit,
        Self::EarthSpirit,
        Self::ThunderSpirit,
        Self::WaterSpirit,
        Self::LightSpirit,
        Self::DarkSpirit,
        Self::Carbuncle,
        Self::Fenrir,
        Self::Ifrit,
        Self::Titan,
        Self::Leviathan,
        Self::Garuda,
        Self::Shiva,
        Self::Ramuh,
        Self::Diabolos,
        Self::Odin,
        Self::Alexander,
    ];
    pub const EVERY: [Self; 19] = Self::ALL;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .get(usize::from(n))
            .copied()
            .ok_or_else(|| "Unknown summoning contract".into())
    }
    pub fn from_spell(n: u16) -> Result<Self, String> {
        n.checked_sub(288)
            .and_then(|i| u8::try_from(i).ok())
            .ok_or_else(|| "Unknown summoning spell".to_owned())
            .and_then(Self::decode)
    }
    pub fn spell(self) -> u16 {
        288 + self as u16
    }
    pub fn profile(self) -> u16 {
        match self {
            Self::Carbuncle => 4,
            Self::FireSpirit
            | Self::IceSpirit
            | Self::AirSpirit
            | Self::EarthSpirit
            | Self::ThunderSpirit
            | Self::WaterSpirit
            | Self::LightSpirit
            | Self::DarkSpirit => 20 + self as u16,
            _ => 19 + self as u16,
        }
    }
    pub fn label(self) -> &'static str {
        [
            "Fire Spirit",
            "Ice Spirit",
            "Air Spirit",
            "Earth Spirit",
            "Thunder Spirit",
            "Water Spirit",
            "Light Spirit",
            "Dark Spirit",
            "Carbuncle",
            "Fenrir",
            "Ifrit",
            "Titan",
            "Leviathan",
            "Garuda",
            "Shiva",
            "Ramuh",
            "Diabolos",
            "Odin",
            "Alexander",
        ][self as usize]
    }
    pub fn spirit(self) -> bool {
        (self as u8) < 8
    }
    pub fn terminal(self) -> bool {
        matches!(self, Self::Odin | Self::Alexander)
    }
    pub fn level(self) -> u8 {
        if self.terminal() {
            75
        } else {
            1
        }
    }
    pub fn element(self) -> crate::skillchains::Element {
        use crate::skillchains::Element::*;
        match self {
            Self::FireSpirit | Self::Ifrit => Fire,
            Self::IceSpirit | Self::Shiva => Ice,
            Self::AirSpirit | Self::Garuda => Wind,
            Self::EarthSpirit | Self::Titan => Earth,
            Self::ThunderSpirit | Self::Ramuh => Lightning,
            Self::WaterSpirit | Self::Leviathan => Water,
            Self::LightSpirit | Self::Carbuncle | Self::Alexander => Light,
            _ => Darkness,
        }
    }
    pub fn mp(self) -> u16 {
        if self.spirit() {
            10
        } else {
            match self {
                Self::Carbuncle => 5,
                Self::Fenrir | Self::Diabolos => 15,
                Self::Odin | Self::Alexander => 0,
                _ => 7,
            }
        }
    }
    pub fn casting_ticks(self, merits: Merits) -> u16 {
        let base = if self.spirit() || self.terminal() {
            60
        } else {
            300
        };
        base * (100 - u16::from(merits.cast_time) * 5) / 100
    }
    pub fn recast_ticks(self) -> u32 {
        if self.terminal() {
            3600
        } else {
            300
        }
    }
    pub fn from_profile(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.profile() == id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    AstralFlow = 1,
    Release,
    Assault,
    Retreat,
    ElementalSiphon,
    AvatarsFavor,
}
impl Ability {
    pub const ALL: [Self; 6] = [
        Self::AstralFlow,
        Self::Release,
        Self::Assault,
        Self::Retreat,
        Self::ElementalSiphon,
        Self::AvatarsFavor,
    ];
    pub const EVERY: [Self; 6] = Self::ALL;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|a| *a as u8 == n)
            .ok_or_else(|| "Unknown Summoner ability".into())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::AstralFlow => "Astral Flow",
            Self::Release => "Release",
            Self::Assault => "Assault",
            Self::Retreat => "Retreat",
            Self::ElementalSiphon => "Elemental Siphon",
            Self::AvatarsFavor => "Avatar's Favor",
        }
    }
    pub fn level(self) -> u8 {
        match self {
            Self::ElementalSiphon => 50,
            Self::AvatarsFavor => 55,
            _ => 1,
        }
    }
    pub fn recast(self) -> u32 {
        match self {
            Self::AstralFlow => SPECIAL_RECAST,
            Self::ElementalSiphon | Self::AvatarsFavor => 18000,
            _ => 0,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub physical_accuracy: u8,
    pub physical_attack: u8,
    pub magic_accuracy: u8,
    pub magic_attack: u8,
    pub cast_time: u8,
    pub meteor_strike: u8,
    pub heavenly_strike: u8,
    pub wind_blade: u8,
    pub geocrush: u8,
    pub thunderstorm: u8,
    pub grand_fall: u8,
}
impl Merits {
    pub fn ranks(self) -> [u8; 11] {
        [
            self.physical_accuracy,
            self.physical_attack,
            self.magic_accuracy,
            self.magic_attack,
            self.cast_time,
            self.meteor_strike,
            self.heavenly_strike,
            self.wind_blade,
            self.geocrush,
            self.thunderstorm,
            self.grand_fall,
        ]
    }
    pub fn validate(self) -> Result<(), String> {
        let r = self.ranks();
        if r.into_iter().any(|n| n > 5)
            || r[..5].iter().sum::<u8>() > 10
            || r[5..].iter().sum::<u8>() > 10
        {
            Err("Invalid Summoner merit allocation".into())
        } else {
            Ok(())
        }
    }
    pub fn pact_rank(self, s: Summon) -> u8 {
        match s {
            Summon::Ifrit => self.meteor_strike,
            Summon::Shiva => self.heavenly_strike,
            Summon::Garuda => self.wind_blade,
            Summon::Titan => self.geocrush,
            Summon::Ramuh => self.thunderstorm,
            Summon::Leviathan => self.grand_fall,
            _ => 0,
        }
    }
}
pub fn native_level(c: Career) -> u8 {
    if c.main() == Some(Job::Summoner) {
        return crate::melee_skills::career_level(c);
    }
    crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.support_level_for_selected(r).ok())
        .flatten()
        .filter(|(job, _)| *job == Job::Summoner)
        .map_or(0, |(_, level)| level)
}

pub fn earned_merits(c: Career, m: Merits) -> Merits {
    if c.main() == Some(Job::Summoner) && native_level(c) >= 75 {
        m
    } else {
        Merits::default()
    }
}
pub fn skill_cap(level: u8) -> u16 {
    if level == 0 {
        0
    } else {
        crate::melee_skills::grade_cap("A-", level)
    }
}
/// Above 75 each family here continues its level-75 magnitude by the retail
/// rise (`post75_traits::scaled`).
pub fn max_mp_percent(level: u8) -> u16 {
    let base = match level {
        0..=9 => 0,
        10..=29 => 10,
        30..=49 => 20,
        50..=69 => 30,
        _ => 40,
    };
    post75_traits::scaled(id::MAX_MP_BOOST, Job::Summoner, level, base, 100) as u16
}
/// Authored 10% per tier at the retail levels; re788 adds the fifth tier at
/// 70 (LandSandBoat's `traits`: Clear Mind V).
pub fn clear_mind_percent(level: u8) -> u16 {
    let base = 10
        * u16::from(crate::retail_traits::rank_at(
            crate::jobs::Job::Summoner,
            level,
            crate::retail_traits::Trait::ClearMind,
        ));
    post75_traits::scaled(id::CLEAR_MIND, Job::Summoner, level, base.into(), 100) as u16
}
pub fn auto_refresh(level: u8) -> u16 {
    let base = u16::from(level >= 25);
    post75_traits::scaled(id::AUTO_REFRESH, Job::Summoner, level, base.into(), 50) as u16
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UseContext {
    pub career: Career,
    pub alive: bool,
    pub busy: bool,
    pub pet: pets::State,
    pub scene: u64,
    pub population: u64,
    pub master_mp: u16,
    pub shared_special: u32,
    pub learned: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummonPayment {
    pub target: Option<pets::Target>,
    pub summon: Summon,
    pub sequence: u32,
    pub scene: u64,
    pub population: u64,
    pub paid_mp: u16,
    pub windup: u16,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PactPayment {
    pub id: crate::summoner_pacts::Id,
    pub summon: Summon,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub target: pets::Target,
    pub paid_mp: u16,
    pub paid_tp: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 19],
    special: u32,
    siphon: u32,
    favor_clock: u32,
    astral: u32,
    favor: u32,
    favor_elapsed: u32,
    rage: u32,
    ward: u32,
    perp_phase: u16,
    refresh_phase: u16,
    skill: u16,
    skill_rng: u32,
    sequence: u32,
    summon: Option<SummonPayment>,
    pact: Option<PactPayment>,
    /// MP owed for interrupted summonings (`crate::mp_refund`).
    owed: crate::mp_refund::Amount,
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn summon_recast(self, s: Summon) -> u32 {
        self.recasts[s as usize]
    }
    pub(crate) fn tempo_clear_summon(
        &mut self,
        summon: Summon,
        expected: u32,
    ) -> Result<bool, String> {
        self.validate_record()?;
        if self.summon_recast(summon) != expected
            || self.summon.is_some_and(|payment| payment.summon == summon)
        {
            return Ok(false);
        }
        let mut next = *self;
        next.recasts[summon as usize] = 0;
        next.validate_record()?;
        *self = next;
        Ok(true)
    }
    pub fn recast(self, a: Ability) -> u32 {
        match a {
            Ability::AstralFlow => self.special,
            Ability::ElementalSiphon => self.siphon,
            Ability::AvatarsFavor => self.favor_clock,
            _ => 0,
        }
    }
    pub fn shared_special_recast(self) -> u32 {
        self.special
    }
    pub fn astral_remaining(self) -> u32 {
        self.astral
    }
    pub fn favor_remaining(self) -> u32 {
        self.favor
    }
    pub fn favor_elapsed(self) -> u32 {
        self.favor_elapsed
    }
    pub fn perp_phase(self) -> u16 {
        self.perp_phase
    }
    pub fn summoning_skill(self) -> u16 {
        self.skill / 10
    }
    pub fn raw_skill(self) -> u16 {
        self.skill
    }
    pub fn summon(self) -> Option<SummonPayment> {
        self.summon
    }
    pub fn payment(self) -> Option<PactPayment> {
        self.pact
    }
    pub fn generation(self) -> u32 {
        self.sequence
    }
    pub fn rage_recast(self) -> u32 {
        self.rage_ward(false)
    }
    pub fn ward_recast(self) -> u32 {
        self.rage_ward(true)
    }
    fn rage_ward(self, ward: bool) -> u32 {
        if ward {
            self.ward
        } else {
            self.rage
        }
    }
    pub fn summon_blocker(self, s: Summon, ctx: UseContext) -> Option<&'static str> {
        if !ctx.alive {
            return Some("Summoner must be alive");
        }
        if ctx.scene == 0 || ctx.population == 0 {
            return Some("Summoning requires an actual scene and population");
        }
        if native_level(ctx.career) < s.level() {
            return Some("Earn the required Summoner level");
        }
        if !ctx.learned {
            return Some("Earn this summoning contract first");
        }
        if ctx.busy || self.summon.is_some() || self.pact.is_some() {
            return Some("Finish the current action first");
        }
        if ctx.pet.present() {
            return Some("Release the occupied pet slot first");
        }
        if self.summon_recast(s) > 0 {
            return Some("Summoning spell is recovering");
        }
        if s.terminal() && (ctx.career.main() != Some(Job::Summoner) || self.astral == 0) {
            return Some("Level75 main Summoner Astral Flow is required");
        }
        let mp = if s.terminal() {
            u16::from(native_level(ctx.career)) * 2
        } else {
            s.mp()
        };
        if ctx.master_mp < mp {
            return Some("Not enough master MP");
        }
        None
    }
    pub fn begin_targeted_summon(
        &mut self,
        s: Summon,
        ctx: UseContext,
        m: Merits,
        target: Option<pets::Target>,
    ) -> Result<SummonPayment, String> {
        if s == Summon::Odin
            && !target.is_some_and(|t| {
                valid_target(t)
                    && matches!(
                        t,
                        pets::Target::Enemy(_)
                            | pets::Target::Friendly(pets::Recipient::HostilePet { .. })
                    )
            })
            || s != Summon::Odin && target.is_some()
        {
            return Err("Summon target does not match its terminal action".into());
        }
        if let Some(b) = self.summon_blocker(s, ctx) {
            return Err(b.into());
        }
        let m = earned_merits(ctx.career, m);
        m.validate()?;
        let sequence = self
            .sequence
            .checked_add(1)
            .ok_or("Summon generation exhausted")?;
        let windup = s.casting_ticks(m);
        let p = SummonPayment {
            target,
            summon: s,
            sequence,
            scene: ctx.scene,
            population: ctx.population,
            paid_mp: if s.terminal() { ctx.master_mp } else { s.mp() },
            windup,
            remaining: windup,
        };
        self.sequence = sequence;
        self.recasts[s as usize] = s.recast_ticks();
        self.summon = Some(p);
        if self.perp_phase == 0 {
            self.perp_phase = PULSE
        }
        Ok(p)
    }
    pub fn take_ready_summon(&mut self) -> Option<SummonPayment> {
        let p = self.summon.filter(|p| p.remaining == 0)?;
        self.summon = None;
        Some(p)
    }
    pub fn cancel_summon(&mut self) -> bool {
        let summon = self.summon.take();
        if let Some(payment) = summon {
            self.owed.add(payment.paid_mp);
            self.recasts[payment.summon as usize] = 0;
        }
        summon.is_some()
    }
    pub(crate) fn take_owed(&mut self) -> u16 {
        self.owed.take()
    }
    pub fn cancel_pact(&mut self) -> bool {
        self.pact.take().is_some()
    }
    pub fn clear_payment(&mut self) {
        self.pact = None;
    }
    pub fn ability_blocker(self, a: Ability, ctx: UseContext) -> Option<&'static str> {
        if !ctx.alive {
            return Some("Summoner must be alive");
        }
        if native_level(ctx.career) < a.level() {
            return Some("Earn the required Summoner level");
        }
        if ctx.busy || self.summon.is_some() {
            return Some("Finish the current action first");
        }
        if self.recast(a) > 0 {
            return Some("Summoner ability is recovering");
        }
        if a == Ability::AstralFlow
            && (ctx.career.main() != Some(Job::Summoner) || ctx.shared_special > 0)
        {
            return Some("Main Summoner shared special is recovering");
        }
        if a == Ability::ElementalSiphon
            && (!ctx.pet.alive() || ctx.pet.owner() != Some(pets::Owner::Player))
        {
            return Some("Summon your own living spirit first");
        }
        if a == Ability::ElementalSiphon
            && !ctx
                .pet
                .profile_reference()
                .and_then(|p| Summon::from_profile(p.id))
                .is_some_and(Summon::spirit)
        {
            return Some("Summon your own living spirit first");
        }
        if matches!(a, Ability::Release | Ability::Assault | Ability::Retreat) && !ctx.pet.alive() {
            return Some("Summon a living avatar or spirit first");
        }
        None
    }
    pub fn begin_ability(&mut self, a: Ability, ctx: UseContext) -> Result<(), String> {
        if let Some(b) = self.ability_blocker(a, ctx) {
            return Err(b.into());
        }
        match a {
            Ability::AstralFlow => {
                self.special = SPECIAL_RECAST;
                self.astral = ASTRAL_DURATION
            }
            Ability::ElementalSiphon => self.siphon = a.recast(),
            Ability::AvatarsFavor => {
                self.favor_clock = a.recast();
                self.favor = if self.favor > 0 { 0 } else { FAVOR_DURATION };
                self.favor_elapsed = 0
            }
            _ => {}
        }
        Ok(())
    }
    pub fn siphon_amount(self, c: Career, pet: pets::State) -> u16 {
        if !pet.alive()
            || !pet
                .profile_reference()
                .and_then(|p| Summon::from_profile(p.id))
                .is_some_and(Summon::spirit)
        {
            0
        } else {
            (self.summoning_skill() + u16::from(native_level(c))).min(pet.mp())
        }
    }
    pub fn perpetuation_cost(self, c: Career, pet: pets::State) -> u16 {
        let Some(s) = pet
            .profile_reference()
            .and_then(|p| Summon::from_profile(p.id))
        else {
            return 0;
        };
        if !pet.alive() || self.astral > 0 || s.terminal() {
            return 0;
        }
        let level = native_level(c);
        let base = if s.spirit() {
            1 + u16::from(level) / 10
        } else if s == Summon::Carbuncle {
            1 + u16::from(level) / 15
        } else {
            1 + u16::from(level) / 6
        };
        base.saturating_sub(u16::from(self.favor > 0 && !s.spirit()) * 2)
    }
    pub fn perpetuation_pulse(&mut self, pet: pets::State) -> bool {
        if !pet.alive() {
            return false;
        }
        if self.perp_phase == 0 {
            self.perp_phase = PULSE
        }
        self.perp_phase -= 1;
        if self.perp_phase == 0 {
            self.perp_phase = PULSE;
            true
        } else {
            false
        }
    }
    pub fn refresh_pulse(&mut self, c: Career, alive: bool) -> u16 {
        if !alive || auto_refresh(native_level(c)) == 0 {
            return 0;
        }
        if self.refresh_phase == 0 {
            self.refresh_phase = PULSE
        }
        self.refresh_phase -= 1;
        if self.refresh_phase == 0 {
            self.refresh_phase = PULSE;
            // 1 MP to 89; Auto Refresh II (90) doubles it.
            auto_refresh(native_level(c))
        } else {
            0
        }
    }
    pub fn favor_power(self, s: Summon) -> u16 {
        if self.favor == 0 || s.spirit() || s.terminal() {
            return 0;
        }
        let stage = (self.favor_elapsed / 900).min(5) as u16;
        let skill = self.summoning_skill() / 100;
        match s {
            Summon::Carbuncle => 1 + stage,
            Summon::Diabolos => 1 + stage / 2,
            _ => 2 + stage * 2 + skill,
        }
    }
    pub fn gain_skill(&mut self, c: Career) -> u16 {
        let cap = skill_cap(native_level(c)) * 10;
        if cap == 0 || self.skill >= cap {
            return 0;
        }
        self.skill_rng = self
            .skill_rng
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        let gain = if self.skill_rng % 100 < 50 {
            1 + self.skill_rng as u16 % 3
        } else {
            0
        };
        let before = self.skill;
        self.skill = self.skill.saturating_add(gain).min(cap);
        self.skill - before
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        let calling = self.summon.map(|p| p.summon as usize);
        for (i, n) in self.recasts.iter_mut().enumerate() {
            if calling != Some(i) {
                crate::ability_wait::cut(n, extra);
            }
        }
    }
    pub fn tick(&mut self) {
        for n in &mut self.recasts {
            *n = n.saturating_sub(1)
        }
        for n in [
            &mut self.special,
            &mut self.siphon,
            &mut self.favor_clock,
            &mut self.astral,
            &mut self.favor,
            &mut self.rage,
            &mut self.ward,
        ] {
            *n = n.saturating_sub(1)
        }
        if self.favor > 0 {
            self.favor_elapsed = self.favor_elapsed.saturating_add(1).min(4500)
        } else {
            self.favor_elapsed = 0
        }
        if let Some(p) = &mut self.summon {
            p.remaining = p.remaining.saturating_sub(1)
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.special, SPECIAL_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        crate::ability_wait::cut(&mut self.siphon, extra);
        crate::ability_wait::cut(&mut self.favor_clock, extra);
        // A paid pact keeps the clock that proves it.
        if self.pact.is_none() {
            crate::ability_wait::cut(&mut self.rage, extra);
            crate::ability_wait::cut(&mut self.ward, extra);
        }
    }
    pub fn arrive(&mut self) {
        self.summon = None;
        self.pact = None;
        self.favor = 0;
        self.favor_elapsed = 0;
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, pet: pets::State) {
        if c.main() != Some(Job::Summoner) {
            self.astral = 0;
        }
        if native_level(c) < 55 {
            self.favor = 0;
            self.favor_elapsed = 0;
        }
        if native_level(c) == 0 || !alive {
            self.summon = None;
            self.pact = None;
            self.astral = 0;
            self.favor = 0;
            self.favor_elapsed = 0;
        }
        if self
            .pact
            .is_some_and(|p| !pet.alive() || pet.generation() != p.generation)
        {
            self.pact = None
        }
        if !pet.alive() {
            self.favor_elapsed = 0
        }
    }
}
impl State {
    pub fn pact_blocker(
        self,
        id: crate::summoner_pacts::Id,
        ctx: UseContext,
        m: Merits,
        target: pets::Target,
    ) -> Option<&'static str> {
        if crate::summoner_pacts::Id::decode(id.0).is_err() {
            return Some("Unknown blood pact");
        }
        let d = id.definition();
        if d.summon.terminal() {
            return Some("Terminal summon executes its prepaid action automatically");
        }
        if !valid_target(target) {
            return Some("Choose an actual recipient for this pact");
        }
        if !ctx.alive {
            return Some("Summoner must be alive");
        }
        if !crate::summoner_pacts::eligible(ctx.career, id, m) {
            return Some("Earn this blood pact's level and merit rank");
        }
        if ctx.busy || self.summon.is_some() || self.pact.is_some() {
            return Some("Finish the current action first");
        }
        if !ctx.pet.alive()
            || !ctx.pet.placed()
            || ctx.pet.scene() != ctx.scene
            || ctx.pet.population() != ctx.population
            || ctx.pet.profile_reference().map(|p| p.id) != Some(d.summon.profile())
            || ctx.pet.owner() != Some(pets::Owner::Player)
        {
            return Some("Summon this pact's living avatar first");
        }
        if ctx.pet.committed() {
            return Some("Avatar is recovering");
        }
        if self.rage_ward(d.group == crate::summoner_pacts::Group::Ward) > 0 {
            return Some("Blood pact group is recovering");
        }
        if d.flow && (self.astral == 0 || ctx.career.main() != Some(Job::Summoner)) {
            return Some("Astral Flow is required");
        }
        if d.cost(native_level(ctx.career), ctx.master_mp).is_none() {
            return Some("Not enough master MP");
        }
        if d.hostile()
            != matches!(
                target,
                pets::Target::Enemy(_) | pets::Target::Friendly(pets::Recipient::HostilePet { .. })
            )
        {
            return Some("Choose an actual recipient for this pact");
        }
        if !d.hostile()
            && !matches!(
                target,
                pets::Target::Friendly(pets::Recipient::Player | pets::Recipient::Companion(_))
            )
        {
            return Some("Choose a living party recipient");
        }
        None
    }
    pub fn begin_pact(
        &mut self,
        id: crate::summoner_pacts::Id,
        ctx: UseContext,
        m: Merits,
        target: pets::Target,
    ) -> Result<PactPayment, String> {
        if let Some(b) = self.pact_blocker(id, ctx, m, target) {
            return Err(b.into());
        }
        let d = id.definition();
        let p = PactPayment {
            id,
            summon: d.summon,
            generation: ctx.pet.generation(),
            scene: ctx.scene,
            population: ctx.population,
            target,
            paid_mp: d
                .cost(native_level(ctx.career), ctx.master_mp)
                .ok_or("Not enough master MP")?,
            paid_tp: if d.group == crate::summoner_pacts::Group::Rage {
                ctx.pet.tp()
            } else {
                0
            },
        };
        if d.group == crate::summoner_pacts::Group::Ward {
            self.ward = 3600
        } else {
            self.rage = 3600
        }
        self.pact = Some(p);
        Ok(p)
    }
    /// Worn gear's shorter blood pact recast, just paid.
    pub fn shorten_pact(&mut self, ward: bool, ticks: u32) {
        let recast = if ward { &mut self.ward } else { &mut self.rage };
        *recast = recast.saturating_sub(ticks);
    }
    pub fn clear_merit_effects(&mut self) {
        self.pact = None;
        self.summon = None;
    }
    pub fn reset_favor_ramp(&mut self) {
        self.favor_elapsed = 0;
    }
    pub fn validate_record(self) -> Result<(), String> {
        if self
            .recasts
            .into_iter()
            .zip(Summon::ALL)
            .any(|(n, s)| n > s.recast_ticks())
            || self.special > SPECIAL_RECAST
            || self.siphon > 18000
            || self.favor_clock > 18000
            || self.astral > ASTRAL_DURATION
            || self.favor > FAVOR_DURATION
            || self.favor_elapsed > 4500
            || self.favor == 0 && self.favor_elapsed != 0
            || self.rage > 3600
            || self.ward > 3600
            || self.perp_phase > PULSE
            || self.refresh_phase > PULSE
            || self.skill > skill_cap(crate::post75::MAX_LEVEL) * 10
            || self.astral > 0
                && (self.special == 0
                    || self.special != SPECIAL_RECAST - ASTRAL_DURATION + self.astral)
        {
            return Err("Invalid Summoner clock, skill or special provenance".into());
        }
        if let Some(p) = self.summon {
            if p.scene == 0
                || p.population == 0
                || p.sequence == 0
                || p.sequence != self.sequence
                || p.windup == 0
                || p.windup > 300
                || p.remaining > p.windup
                || !(0..=5).any(|cast_time| {
                    p.summon.casting_ticks(Merits {
                        cast_time,
                        ..Merits::default()
                    }) == p.windup
                })
                || p.summon == Summon::Odin
                    && !p.target.is_some_and(|t| {
                        valid_target(t)
                            && matches!(
                                t,
                                pets::Target::Enemy(_)
                                    | pets::Target::Friendly(pets::Recipient::HostilePet { .. })
                            )
                    })
                || p.summon != Summon::Odin && p.target.is_some()
                || p.paid_mp == 0
                || !p.summon.terminal() && p.paid_mp != p.summon.mp()
                || p.remaining > 0
                    && self.summon_recast(p.summon)
                        != p.summon.recast_ticks() - u32::from(p.windup) + u32::from(p.remaining)
                || p.remaining == 0
                    && self.summon_recast(p.summon) > p.summon.recast_ticks() - u32::from(p.windup)
            {
                return Err("Invalid paid summoning receipt".into());
            }
        }
        if let Some(p) = self.pact {
            let d = p.id.definition();
            if d.summon != p.summon
                || p.generation == 0
                || p.scene == 0
                || p.population == 0
                || p.paid_mp == 0
                || !d.flow && p.paid_mp != d.mp
                || p.paid_tp > 3000
                || d.group == crate::summoner_pacts::Group::Ward && p.paid_tp != 0
                || !p.summon.terminal()
                    && self.rage_ward(d.group == crate::summoner_pacts::Group::Ward) == 0
                || !valid_target(p.target)
                || !d.hostile()
                    && !matches!(
                        p.target,
                        pets::Target::Friendly(
                            pets::Recipient::Player | pets::Recipient::Companion(_)
                        )
                    )
                || d.hostile()
                    != matches!(
                        p.target,
                        pets::Target::Enemy(_)
                            | pets::Target::Friendly(pets::Recipient::HostilePet { .. })
                    )
            {
                return Err("Invalid master-paid blood pact receipt".into());
            }
        }
        if self.summon.is_some() && self.pact.is_some() {
            return Err("Simultaneous Summoner master receipts".into());
        }
        Ok(())
    }
    pub fn validate(
        self,
        c: Career,
        alive: bool,
        pet: pets::State,
        m: Merits,
    ) -> Result<(), String> {
        self.validate_record()?;
        m.validate()?;
        let cap = c
            .progress(Job::Summoner, crate::job_content::rules_for(c)?)
            .map_or(0, |p| skill_cap(p.level) * 10);
        if self.skill > cap {
            return Err("Summoning skill exceeds earned career".into());
        }
        if self.astral > 0 && c.main() != Some(Job::Summoner)
            || self.favor > 0 && native_level(c) < 55
        {
            return Err("Summoner main-only effect lacks eligible career".into());
        }
        if (!alive || native_level(c) == 0)
            && (self.summon.is_some() || self.pact.is_some() || self.astral > 0 || self.favor > 0)
        {
            return Err("Summoner live effects lack their earned living owner".into());
        }
        if let Some(p) = self.pact {
            if !pet.alive()
                || pet.owner() != Some(pets::Owner::Player)
                || pet.generation() != p.generation
                || pet.profile_reference().map(|r| r.id) != Some(p.summon.profile())
                || !crate::summoner_pacts::eligible(c, p.id, m)
                || p.id.definition().flow && p.paid_mp < u16::from(native_level(c)) * 2
            {
                return Err("Blood pact receipt lacks its exact avatar and earned action".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"SMN1");
        put32(&mut b, 4, 1);
        put64(&mut b, 8, identity());
        for (i, n) in self.recasts.into_iter().enumerate() {
            put32(&mut b, 32 + i * 4, n)
        }
        for (i, n) in [
            self.special,
            self.siphon,
            self.favor_clock,
            self.astral,
            self.favor,
            self.favor_elapsed,
            self.rage,
            self.ward,
        ]
        .into_iter()
        .enumerate()
        {
            put32(&mut b, 108 + i * 4, n)
        }
        put16(&mut b, 140, self.perp_phase);
        put16(&mut b, 142, self.refresh_phase);
        put16(&mut b, 144, self.skill);
        put32(&mut b, 148, self.skill_rng);
        put32(&mut b, 152, self.sequence);
        if let Some(p) = self.summon {
            let at = 156;
            b[at] = 1;
            b[at + 1] = p.summon as u8;
            put16(&mut b, at + 2, p.paid_mp);
            put32(&mut b, at + 4, p.sequence);
            put64(&mut b, at + 8, p.scene);
            put64(&mut b, at + 16, p.population);
            put16(&mut b, at + 24, p.windup);
            put16(&mut b, at + 26, p.remaining);
            if let Some(t) = p.target {
                encode_target(t, &mut b[at + 28..at + 44])
            }
        }
        if let Some(p) = self.pact {
            let at = 204;
            b[at] = 1;
            b[at + 1] = p.summon as u8;
            put16(&mut b, at + 2, p.id.0);
            put32(&mut b, at + 4, p.generation);
            put64(&mut b, at + 8, p.scene);
            put64(&mut b, at + 16, p.population);
            put16(&mut b, at + 24, p.paid_mp);
            put16(&mut b, at + 26, p.paid_tp);
            encode_target(p.target, &mut b[at + 28..at + 44])
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Summoner record extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SMN1" || get32(b, 4) != 1 || get64(b, 8) != identity() {
            return Err("Unknown Summoner record/source; preserve save".into());
        }
        let mut s = Self::default();
        for (i, n) in s.recasts.iter_mut().enumerate() {
            *n = get32(b, 32 + i * 4)
        }
        s.special = get32(b, 108);
        s.siphon = get32(b, 112);
        s.favor_clock = get32(b, 116);
        s.astral = get32(b, 120);
        s.favor = get32(b, 124);
        s.favor_elapsed = get32(b, 128);
        s.rage = get32(b, 132);
        s.ward = get32(b, 136);
        s.perp_phase = get16(b, 140);
        s.refresh_phase = get16(b, 142);
        s.skill = get16(b, 144);
        s.skill_rng = get32(b, 148);
        s.sequence = get32(b, 152);
        if b[156] != 0 {
            if b[156] != 1 {
                return Err("Invalid summoning receipt tag".into());
            }
            s.summon = Some(SummonPayment {
                target: if b[184] == 0 {
                    None
                } else {
                    Some(decode_target(&b[184..200])?)
                },
                summon: Summon::decode(b[157])?,
                paid_mp: get16(b, 158),
                sequence: get32(b, 160),
                scene: get64(b, 164),
                population: get64(b, 172),
                windup: get16(b, 180),
                remaining: get16(b, 182),
            })
        }
        if b[204] != 0 {
            if b[204] != 1 {
                return Err("Invalid blood pact receipt tag".into());
            }
            s.pact = Some(PactPayment {
                summon: Summon::decode(b[205])?,
                id: crate::summoner_pacts::Id::decode(get16(b, 206))?,
                generation: get32(b, 208),
                scene: get64(b, 212),
                population: get64(b, 220),
                paid_mp: get16(b, 228),
                paid_tp: get16(b, 230),
                target: decode_target(&b[232..248])?,
            })
        }
        s.validate_record()?;
        if s.encode() != b {
            return Err("Noncanonical Summoner record/padding".into());
        }
        Ok(s)
    }
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::summoner_pacts::identity().to_le_bytes());
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    const POLICY:[&str;11]=["FFXI_SUMMONER 1","record SMN1 revision1 fixed384 master-paid receipts no-frozen-prefix-changes","policy nineteen-spells288-through306 no-CaitSith ordinary-avatar-and-spirit-level1 terminal75 main-only-AstralFlow shared7200seconds duration180seconds","policy native-current-metadata-summon-MP-and-casttime authored-era-adoption no-historical-magnitude-claim","policy one-slot master-MP-at-admission no-refund no-decode-spawn exact-generation-scene-population independent-Rage-Ward60seconds","policy authored-perp180tickphase survives-dismiss-travel no-free-first-pulse AstralFlowzero-perp Favor-minus2 no-negative-cost no-offline-ticks","policy authored-Siphon skill-plus-level bounded-actual-spiritMP no-weather-no-moon-bonus five-minute-recast","policy authored-Favor300second-recast7200second-duration ramp75seconds nine-live-auras source-range-and-LOS no-stored-recipient-buff","policy authored-traits MaxMP10percent-at10-plus10-each20 cap40 ClearMind10percent-at15-plus10-each15 cap40 AutoRefresh1MP180ticks-at25","policy summoning-skill38 separate-earned-counter tenths rankA no-grant actual-paid-successful-summon-and-pact-only preserved-rng","policy authored-G1 physical-accuracy3 physical-attack2 magic-accuracy3 magic-attack2 cast-minus5percent per-rank G2-extra-rank400TP-bonus capped-actual-resolver"];
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(POLICY)
    {
        return Err("Unknown Summoner policy".into());
    }
    crate::summoner_pacts::validate_definition()?;
    crate::summoner_wards::validate_definition()?;
    let lines: Vec<_> = PROFILE_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.len() != 19 || lines[0] != "FFXI_SUMMONER_PROFILES 1" {
        return Err("Unknown Summoner profiles".into());
    }
    for (i, s) in Summon::ALL
        .into_iter()
        .filter(|s| *s != Summon::Carbuncle)
        .enumerate()
    {
        let d = profile_definition(s.profile())?;
        if lines[i + 1].split_whitespace().nth(1) != Some(s.profile().to_string().as_str())
            || d.hp == 0
            || d.cycle == 0
            || d.cycle > 3600
            || d.hp > 9999
            || d.mp > 9999
        {
            return Err("Invalid Summoner profile census".into());
        }
    }
    Ok(())
}

fn put16(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes())
}
fn put32(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes())
}
fn put64(b: &mut [u8], i: usize, n: u64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes())
}
fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn get64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
fn valid_target(t: pets::Target) -> bool {
    match t {
        pets::Target::Enemy(id) => id != 0,
        pets::Target::Friendly(pets::Recipient::Player | pets::Recipient::Companion(_)) => true,
        pets::Target::Friendly(pets::Recipient::PlayerPet { generation }) => generation > 0,
        pets::Target::Friendly(pets::Recipient::HostilePet { owner, generation }) => {
            owner > 0 && generation > 0
        }
    }
}
fn encode_target(t: pets::Target, b: &mut [u8]) {
    match t {
        pets::Target::Enemy(id) => {
            b[0] = 1;
            put32(b, 4, id)
        }
        pets::Target::Friendly(pets::Recipient::Player) => b[0] = 2,
        pets::Target::Friendly(pets::Recipient::Companion(m)) => {
            b[0] = 3;
            b[1] = m as u8
        }
        pets::Target::Friendly(pets::Recipient::PlayerPet { generation }) => {
            b[0] = 4;
            put32(b, 4, generation)
        }
        pets::Target::Friendly(pets::Recipient::HostilePet { owner, generation }) => {
            b[0] = 5;
            put32(b, 4, owner);
            put32(b, 8, generation)
        }
    }
}
fn decode_target(b: &[u8]) -> Result<pets::Target, String> {
    let t = match b[0] {
        1 => pets::Target::Enemy(get32(b, 4)),
        2 => pets::Target::Friendly(pets::Recipient::Player),
        3 => pets::Target::Friendly(pets::Recipient::Companion(crate::party::Member::decode(
            b[1],
        )?)),
        4 => pets::Target::Friendly(pets::Recipient::PlayerPet {
            generation: get32(b, 4),
        }),
        5 => pets::Target::Friendly(pets::Recipient::HostilePet {
            owner: get32(b, 4),
            generation: get32(b, 8),
        }),
        _ => return Err("Unknown blood pact recipient".into()),
    };
    if !valid_target(t) {
        return Err("Invalid blood pact recipient".into());
    }
    Ok(t)
}
pub const PROFILE_SOURCE: &str = include_str!("../content/campaign/summoner-profiles.txt");
pub fn profile_definition(id: u16) -> Result<pets::Definition, String> {
    let s = Summon::from_profile(id)
        .filter(|s| *s != Summon::Carbuncle)
        .ok_or("Unknown Summoner profile; preserve save")?;
    let line = PROFILE_SOURCE
        .lines()
        .find(|l| l.starts_with(&format!("profile {id} ")))
        .ok_or("Missing Summoner profile")?;
    let fields: Vec<_> = line.split_whitespace().collect();
    if fields.len() != 9 || fields[2] != format!("{s:?}") {
        return Err("Invalid Summoner profile source".into());
    }
    let n = |i: usize| {
        fields[i]
            .parse::<u16>()
            .map_err(|_| "Invalid Summoner profile number".to_owned())
    };
    Ok(pets::Definition {
        reference: pets::ProfileReference {
            id,
            revision: 1,
            fingerprint: crate::area::fingerprint(line.as_bytes()),
        },
        label: s.label(),
        kind: pets::Kind::Avatar,
        hp: n(3)?,
        hp_growth: n(4)?,
        mp: n(5)?,
        mp_growth: n(6)?,
        damage: n(7)?,
        cycle: n(8)?,
    })
}
impl State {
    /// Terminal summons have already paid all master MP at summon admission. This
    /// binds their single automatic action without another fee or a group-clock reset.
    pub fn bind_terminal(
        &mut self,
        paid: SummonPayment,
        pet: pets::State,
        target: pets::Target,
    ) -> Result<PactPayment, String> {
        if !paid.summon.terminal()
            || paid.sequence != self.sequence
            || paid.remaining != 0
            || self.summon.is_some()
            || self.pact.is_some()
            || paid.paid_mp < 150
            || paid.summon == Summon::Odin && paid.target != Some(target)
            || !pet.alive()
            || pet.owner() != Some(pets::Owner::Player)
            || pet.profile_reference().map(|p| p.id) != Some(paid.summon.profile())
            || pet.scene() != paid.scene
            || pet.population() != paid.population
        {
            return Err("Terminal summon lacks its exact prepaid avatar".into());
        }
        let id = crate::summoner_pacts::Id::decode(if paid.summon == Summon::Odin {
            670
        } else {
            671
        })?;
        let d = id.definition();
        if !valid_target(target)
            || !d.hostile()
                && !matches!(
                    target,
                    pets::Target::Friendly(pets::Recipient::Player | pets::Recipient::Companion(_))
                )
            || d.hostile()
                != matches!(
                    target,
                    pets::Target::Enemy(_)
                        | pets::Target::Friendly(pets::Recipient::HostilePet { .. })
                )
        {
            return Err("Terminal summon lacks its actual recipient".into());
        }
        let p = PactPayment {
            id,
            summon: paid.summon,
            generation: pet.generation(),
            scene: paid.scene,
            population: paid.population,
            target,
            paid_mp: paid.paid_mp,
            paid_tp: 0,
        };
        self.pact = Some(p);
        Ok(p)
    }
}

impl State {
    pub fn begin_summon(
        &mut self,
        s: Summon,
        ctx: UseContext,
        m: Merits,
    ) -> Result<SummonPayment, String> {
        self.begin_targeted_summon(s, ctx, m, None)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Favor {
    Regeneration,
    DoubleAttack,
    MagicAttack,
    Evasion,
    Defense,
    Critical,
    MagicAccuracy,
    MagicEvasion,
    Refresh,
}
impl Summon {
    pub fn favor(self) -> Option<Favor> {
        Some(match self {
            Self::Carbuncle => Favor::Regeneration,
            Self::Ifrit => Favor::DoubleAttack,
            Self::Shiva => Favor::MagicAttack,
            Self::Garuda => Favor::Evasion,
            Self::Titan => Favor::Defense,
            Self::Ramuh => Favor::Critical,
            Self::Leviathan => Favor::MagicAccuracy,
            Self::Fenrir => Favor::MagicEvasion,
            Self::Diabolos => Favor::Refresh,
            _ => return None,
        })
    }
}
impl State {
    pub fn favor_projection(self, pet: pets::State) -> Option<(Favor, u16)> {
        if !pet.alive()
            || !pet.placed()
            || pet.owner() != Some(pets::Owner::Player)
            || self.favor == 0
        {
            return None;
        }
        let s = pet
            .profile_reference()
            .and_then(|p| Summon::from_profile(p.id))?;
        Some((s.favor()?, self.favor_power(s)))
    }
}
pub fn pet_physical_accuracy(c: Career, m: Merits) -> u16 {
    u16::from(earned_merits(c, m).physical_accuracy) * 3
}
pub fn pet_physical_attack(c: Career, m: Merits) -> u16 {
    u16::from(earned_merits(c, m).physical_attack) * 2
}
pub fn pet_magic_accuracy(c: Career, m: Merits) -> u16 {
    u16::from(earned_merits(c, m).magic_accuracy) * 3
}
pub fn pet_magic_attack(c: Career, m: Merits) -> u16 {
    u16::from(earned_merits(c, m).magic_attack) * 2
}
pub fn pact_tp_bonus(c: Career, id: crate::summoner_pacts::Id, m: Merits) -> u16 {
    let d = id.definition();
    if d.merit {
        u16::from(earned_merits(c, m).pact_rank(d.summon).saturating_sub(1)) * 400
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        // Max MP Boost 40% x80/60 at 76, x100/60 at 96.
        let mp = max_mp_percent;
        assert_eq!([mp(75), mp(76), mp(95), mp(96)], [40, 53, 53, 66]);
        // Clear Mind 50% x18/15 at 91; Auto Refresh 1 -> 2 MP at 90.
        let cm = clear_mind_percent;
        assert_eq!([cm(75), cm(90), cm(91)], [50, 50, 60]);
        assert_eq!(
            [auto_refresh(75), auto_refresh(89), auto_refresh(90)],
            [1, 1, 2]
        );
        let pulse = |l| {
            let c = post75_traits::career_at(Job::Summoner, l);
            let mut s = State::default();
            (0..PULSE).map(|_| s.refresh_pulse(c, true)).sum::<u16>()
        };
        assert_eq!([pulse(89), pulse(90)], [1, 2]);
        let c = post75_traits::career_at(Job::Summoner, 96);
        assert_eq!(max_mp_percent(native_level(c)), 66);
    }
    fn career(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Summoner, crate::campaign::Campaign::SanDoria)
                .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn pet(s: Summon) -> pets::State {
        let mut p = pets::State::default();
        p.admit(pets::Admission::called(pets::Owner::Player, s.profile(), 75, 10, 20).unwrap())
            .unwrap();
        assert!(p.place(10, 20, glam::Vec3::ZERO, 0.));
        p
    }
    fn ctx(c: Career, p: pets::State) -> UseContext {
        UseContext {
            career: c,
            alive: true,
            busy: false,
            pet: p,
            scene: 10,
            population: 20,
            master_mp: 1000,
            shared_special: 0,
            learned: true,
        }
    }
    #[test]
    fn summoner_complete_census_preserves_carbuncle_and_excludes_postcutoff() {
        validate_definition().unwrap();
        assert_eq!(Summon::ALL.len(), 19);
        assert_eq!(Summon::Carbuncle.profile(), 4);
        assert!(Summon::from_spell(307).is_err());
        for s in Summon::ALL {
            assert_eq!(Summon::from_spell(s.spell()).unwrap(), s);
            assert_eq!(Summon::from_profile(s.profile()), Some(s));
            if s != Summon::Carbuncle {
                let d = profile_definition(s.profile()).unwrap();
                assert_eq!(d.reference.id, s.profile());
                assert_eq!(d.kind, pets::Kind::Avatar)
            }
        }
        assert_eq!(skill_cap(0), 0);
        assert_eq!(State::default().encode(), [0; RECORD_SIZE]);
    }
    #[test]
    fn summoner_master_paid_cast_continue_interrupt_and_travel_keep_paid_clocks() {
        let c = career(75);
        let mut s = State::default();
        let p = s
            .begin_summon(
                Summon::Carbuncle,
                ctx(c, pets::State::default()),
                Merits::default(),
            )
            .unwrap();
        assert_eq!(p.paid_mp, 5);
        for _ in 0..125 {
            s.tick()
        }
        let mut continued = State::decode(&s.encode()).unwrap();
        assert_eq!(s, continued);
        for _ in 125..300 {
            s.tick();
            continued.tick();
            assert_eq!(s, continued)
        }
        assert_eq!(s.take_ready_summon().unwrap().remaining, 0);
        assert!(s.take_ready_summon().is_none());
        continued.arrive();
        assert!(continued.summon().is_none());
        assert_eq!(continued.perp_phase(), 180);
        let mut interrupted = State::default();
        interrupted
            .begin_summon(
                Summon::Ifrit,
                ctx(c, pets::State::default()),
                Merits::default(),
            )
            .unwrap();
        interrupted.tick();
        assert!(interrupted.cancel_summon());
        assert_eq!(interrupted.summon_recast(Summon::Ifrit), 0);
        assert!(interrupted
            .begin_summon(
                Summon::Ifrit,
                ctx(c, pets::State::default()),
                Merits::default()
            )
            .is_ok());
    }
    #[test]
    fn summoner_rage_and_ward_are_independent_and_do_not_alias_terminal_spell_recasts() {
        let c = career(75);
        let p = pet(Summon::Carbuncle);
        let mut s = State::default();
        let poison = crate::summoner_pacts::Id::decode(513).unwrap();
        let heal = crate::summoner_pacts::Id::decode(512).unwrap();
        let paid = s
            .begin_pact(
                poison,
                ctx(c, p),
                Merits::default(),
                pets::Target::Enemy(17),
            )
            .unwrap();
        assert_eq!(paid.paid_mp, 11);
        assert_eq!((s.rage_recast(), s.ward_recast()), (3600, 0));
        assert_eq!(s.summon_recast(Summon::Odin), 0);
        s.clear_payment();
        s.begin_pact(
            heal,
            ctx(c, p),
            Merits::default(),
            pets::Target::Friendly(pets::Recipient::Player),
        )
        .unwrap();
        assert_eq!((s.rage_recast(), s.ward_recast()), (3600, 3600));
        let saved = State::decode(&s.encode()).unwrap();
        assert_eq!(saved, s);
        s.clear_payment();
        let before = s;
        assert!(s
            .begin_pact(
                poison,
                ctx(c, p),
                Merits::default(),
                pets::Target::Enemy(17)
            )
            .is_err());
        assert_eq!(s, before);
        assert!(s
            .begin_pact(
                crate::summoner_pacts::Id(663),
                ctx(c, p),
                Merits::default(),
                pets::Target::Enemy(17)
            )
            .is_err());
    }
    #[test]
    fn summoner_perp_and_refresh_exact_relative_phase_survive_continue_without_free_first_pulse() {
        let c = career(75);
        let p = pet(Summon::Carbuncle);
        let mut s = State::default();
        for _ in 0..179 {
            assert!(!s.perpetuation_pulse(p));
            assert_eq!(s.refresh_pulse(c, true), 0)
        }
        assert_eq!(s.perp_phase(), 1);
        let mut restored = State::decode(&s.encode()).unwrap();
        s.arrive();
        assert_eq!(s.perp_phase(), 1);
        assert!(s.perpetuation_pulse(p));
        assert!(restored.perpetuation_pulse(p));
        assert_eq!(s.refresh_pulse(c, true), 1);
        assert_eq!(restored.refresh_pulse(c, true), 1);
        assert_eq!(s.perpetuation_cost(c, p), 6);
    }
    #[test]
    fn summoner_terminal_receipt_keeps_original_target_single_payment_and_no_group_reset() {
        let c = career(75);
        let context = ctx(c, pets::State::default());
        let mut s = State::default();
        s.begin_ability(Ability::AstralFlow, context).unwrap();
        assert!(s
            .begin_summon(Summon::Odin, context, Merits::default())
            .is_err());
        let target = pets::Target::Enemy(17);
        let initial = s
            .begin_targeted_summon(Summon::Odin, context, Merits::default(), Some(target))
            .unwrap();
        assert_eq!(initial.paid_mp, 1000);
        for _ in 0..60 {
            s.tick()
        }
        let mut restored = State::decode(&s.encode()).unwrap();
        let p = s.take_ready_summon().unwrap();
        assert_eq!(p.target, Some(target));
        assert_eq!(restored.take_ready_summon(), Some(p));
        let avatar = pet(Summon::Odin);
        assert!(s.bind_terminal(p, avatar, pets::Target::Enemy(19)).is_err());
        let paid = s.bind_terminal(p, avatar, target).unwrap();
        assert_eq!(paid.paid_mp, initial.paid_mp);
        assert_eq!(paid.id.0, 670);
        assert_eq!((s.rage_recast(), s.ward_recast()), (0, 0));
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert!(s.bind_terminal(p, avatar, target).is_err());
    }
    #[test]
    fn summoner_merits_have_two_independent_totals_and_six_actual_pact_unlocks() {
        let c = career(75);
        let m = Merits {
            physical_accuracy: 5,
            physical_attack: 5,
            meteor_strike: 5,
            grand_fall: 5,
            ..Merits::default()
        };
        m.validate().unwrap();
        assert!(crate::summoner_pacts::eligible(
            c,
            crate::summoner_pacts::Id(551),
            m
        ));
        assert!(!crate::summoner_pacts::eligible(
            c,
            crate::summoner_pacts::Id(615),
            m
        ));
        assert!(Merits {
            magic_attack: 1,
            ..m
        }
        .validate()
        .is_err());
        assert!(Merits {
            heavenly_strike: 1,
            ..m
        }
        .validate()
        .is_err());
        assert_eq!(
            Summon::Ifrit.casting_ticks(Merits {
                cast_time: 5,
                ..Merits::default()
            }),
            225
        );
    }
    #[test]
    fn summoner_codec_rejects_forged_padding_cost_target_skill_and_sp_provenance() {
        let c = career(75);
        let mut s = State::default();
        s.begin_summon(
            Summon::Carbuncle,
            ctx(c, pets::State::default()),
            Merits::default(),
        )
        .unwrap();
        for at in [16, 146, 184, 200, 268, 383] {
            let mut b = s.encode();
            b[at] = 1;
            assert!(State::decode(&b).is_err(), "padding {at}")
        }
        let mut b = s.encode();
        b[158] = 99;
        assert!(State::decode(&b).is_err());
        let mut bad = s;
        bad.astral = 10;
        assert!(State::decode(&bad.encode()).is_err());
        bad = s;
        bad.skill = skill_cap(crate::post75::MAX_LEVEL) * 10 + 1;
        assert!(State::decode(&bad.encode()).is_err());
    }
    #[test]
    fn summoner_earned_skill_is_bounded_and_continue_retains_rng_without_decode_progress() {
        let c = career(1);
        let mut s = State::default();
        for _ in 0..20 {
            s.gain_skill(c);
        }
        let mut restored = State::decode(&s.encode()).unwrap();
        assert_eq!(s, restored);
        for _ in 0..100 {
            assert_eq!(s.gain_skill(c), restored.gain_skill(c));
            assert_eq!(s, restored)
        }
        assert_eq!(s.raw_skill(), skill_cap(1) * 10);
        s.validate(c, true, pets::State::default(), Merits::default())
            .unwrap();
    }
}
