//! Opt-in ordinary party abilities. Period gates/timers are distinguished from
//! authored range, strength interpolation and enmity selections in SOURCE.
use crate::{
    job_abilities,
    jobs::{Career, Job},
    physical,
};
pub const SOURCE: &str = include_str!("../content/campaign/party-abilities.txt");
pub const RECORD_SIZE: usize = 96;
pub const ACTORS: usize = 7;
const LINES: [&str; 10] = [
    "FFXI_PARTY_ABILITIES 1",
    "record EAB1 revision1 fixed96 header32 clocks8 recipients7x8 requires-campaign-MEL1-JAB1 no-grants no-rng-reset",
    "ability 1 Provoke WAR5 main-support recast1800 CE1 VE1800 authored-range15-LOS",
    "ability 2 Warcry WAR35 main-support recast18000 duration1800 authored-range15-LOS",
    "ability 3 Accomplice THF65 main-support recast18000 shared-THF transfer50 authored-range15-LOS",
    "ability 4 Collaborator THF65 main-support recast3600 shared-THF transfer25 authored-range15-LOS",
    "policy Warcry-baseATK-plus-floor-baseATK-times-n-div256 n-floor-effective-WARlevel-minus1-div4-plus5 retrospective-authored-interpolant measured2009-WAR37-n14-WAR75-n23 no-INT no-final-damage-multiplier",
    "policy Warcry-save-castlevel35-through75 retain-stronger-active same-or-stronger-refresh1800 bench-travel-retain KO-clear-buff-not-clocks pause-freeze",
    "policy valid-empty-transfer-pays paralysis-pays-noeffect admission-failure-no-cost no-extra-RNG no-companion-producers old-JAB1-identities-unchanged",
    "evidence official20071120-Accomplice official20080311-Collaborator GAMEWatch20080324-timers Macstorm2006-Warcry Ashmada20090320-strength full-curve-radius-stacking-authored-not-retail-proof",
];
const DURATION: u16 = 1800;
const DIVISOR: u32 = 256;
const LEVEL_DIVISOR: u8 = 4;
const LEVEL_BASE: u8 = 5;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Ability {
    Provoke = 1,
    Warcry = 2,
    Accomplice = 3,
    Collaborator = 4,
}
impl Ability {
    pub const ALL: [Self; 4] = [
        Self::Provoke,
        Self::Warcry,
        Self::Accomplice,
        Self::Collaborator,
    ];
    pub fn from_id(id: u16) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|a| a.id() == id)
            .ok_or("Unknown party ability".into())
    }
    pub fn id(self) -> u16 {
        self as u16
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Provoke => "Provoke",
            Self::Warcry => "Warcry",
            Self::Accomplice => "Accomplice",
            Self::Collaborator => "Collaborator",
        }
    }
    pub fn job(self) -> Job {
        match self {
            Self::Provoke | Self::Warcry => Job::Warrior,
            _ => Job::Thief,
        }
    }
    pub fn required_level(self) -> u8 {
        match self {
            Self::Provoke => 5,
            Self::Warcry => 35,
            _ => 65,
        }
    }
    pub fn recast(self) -> u16 {
        match self {
            Self::Provoke => 1800,
            Self::Collaborator => 3600,
            _ => 18000,
        }
    }
    pub fn is_transfer(self) -> bool {
        matches!(self, Self::Accomplice | Self::Collaborator)
    }
    fn clock(self) -> usize {
        match self {
            Self::Provoke => 0,
            Self::Warcry => 1,
            _ => 2,
        }
    }
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq(LINES) {
        return Err("Unknown party ability policy".into());
    }
    physical::validate_definition()?;
    job_abilities::validate_definition()
}
/// Identity dependency is acyclic: ENV1 -> EAB1 -> both source byte strings.
pub fn identity() -> u64 {
    let mut data = b"ffxi-party-abilities-v1\0".to_vec();
    data.extend(SOURCE.as_bytes());
    data.extend(crate::enmity::SOURCE.as_bytes());
    data.extend(physical::identity().to_le_bytes());
    data.extend(job_abilities::identity().to_le_bytes());
    data.extend(DURATION.to_le_bytes());
    data.extend(DIVISOR.to_le_bytes());
    data.extend([LEVEL_DIVISOR, LEVEL_BASE]);
    data.extend(crate::enmity::policy_bytes());
    for a in Ability::ALL {
        data.extend(a.id().to_le_bytes());
        data.extend(a.name().as_bytes());
        data.extend([a.job() as u8, a.required_level(), a.clock() as u8]);
        data.extend(a.recast().to_le_bytes());
    }
    crate::area::fingerprint(&data)
}
fn effective_level(c: Career, job: Job) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return 0;
    };
    if c.validate(rules).is_err() {
        return 0;
    }
    if c.main() == Some(job) {
        return c.progress(job, rules).map_or(0, |p| p.level);
    }
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(j, _)| *j == job)
        .map_or(0, |(_, l)| l)
}
pub fn effective_warrior_level(c: Career) -> u8 {
    effective_level(c, Job::Warrior)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Buff {
    ticks: u16,
    level: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    enabled: bool,
    clocks: [u16; 3],
    buffs: [Buff; ACTORS],
}
impl Book {
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, a: Ability, less: u32) {
        crate::ability_wait::begin(&mut self.clocks[a.clock()], a.recast().into(), less);
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(
        &mut self,
        c: Career,
        p: physical::Context,
        j: job_abilities::State,
        ready: bool,
    ) -> Result<bool, String> {
        validate_definition()?;
        crate::enmity::validate_definition()?;
        if !ready
            || !p.enabled()
            || !j.enabled()
            || c.main().is_none()
            || !crate::campaign::nation_play(c.campaign())
        {
            return Err("Party abilities require the complete campaign MEL1/JAB1 pack".into());
        }
        c.validate(crate::job_content::rules_for(c)?)?;
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(
        self,
        c: Career,
        p: physical::Context,
        j: job_abilities::State,
    ) -> Result<(), String> {
        self.validate_record()?;
        if self.enabled {
            Self::default().adopt(c, p, j, true)?;
        }
        Ok(())
    }
    fn validate_record(self) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled party ability payload".into())
            };
        }
        if self.clocks[0] > 1800
            || self.clocks[1] > 18000
            || self.clocks[2] > 18000
            || self.buffs.iter().any(|b| {
                if b.ticks == 0 {
                    b.level != 0
                } else {
                    b.ticks > DURATION + crate::gear_mods::LONGEST_WARCRY
                        || !(35..=crate::post75::MAX_LEVEL).contains(&b.level)
                }
            })
        {
            return Err("Invalid party ability timer or source level".into());
        }
        Ok(())
    }
    pub fn cooldown(self, a: Ability) -> u16 {
        self.clocks[a.clock()]
    }
    pub fn blocker(self, a: Ability, c: Career) -> Option<&'static str> {
        if !self.enabled {
            Some("Starts by itself once you are out of combat")
        } else if !crate::campaign::nation_play(c.campaign()) {
            Some("Party abilities require a campaign career")
        } else if effective_level(c, a.job()) < a.required_level() {
            Some("Actual main or support job level is too low")
        } else if self.cooldown(a) > 0 {
            Some("Party ability is recharging")
        } else {
            None
        }
    }
    pub fn begin(&mut self, a: Ability, c: Career) -> Result<(), String> {
        if let Some(reason) = self.blocker(a, c) {
            return Err(reason.into());
        }
        self.clocks[a.clock()] = a.recast();
        Ok(())
    }
    pub fn tick(&mut self) {
        for c in &mut self.clocks {
            *c = c.saturating_sub(1);
        }
        for b in &mut self.buffs {
            b.ticks = b.ticks.saturating_sub(1);
            if b.ticks == 0 {
                *b = Buff::default();
            }
        }
    }
    pub fn warcry(&mut self, actor: u8, sourcelevel: u8) -> Result<bool, String> {
        self.warcry_for(actor, sourcelevel, 0)
    }
    /// [`Self::warcry`] with the ticks the caster's worn gear adds.
    pub fn warcry_for(&mut self, actor: u8, sourcelevel: u8, more: u16) -> Result<bool, String> {
        if !self.enabled
            || actor as usize >= ACTORS
            || !(35..=crate::post75::MAX_LEVEL).contains(&sourcelevel)
        {
            return Err("Invalid Warcry recipient or cast level".into());
        }
        let b = &mut self.buffs[actor as usize];
        if b.ticks > 0 && potency(b.level) > potency(sourcelevel) {
            return Ok(false);
        }
        let next = Buff {
            ticks: DURATION + more.min(crate::gear_mods::LONGEST_WARCRY),
            level: sourcelevel,
        };
        let changed = *b != next;
        *b = next;
        Ok(changed)
    }
    pub fn remaining(self, actor: u8) -> u16 {
        self.buffs.get(actor as usize).map_or(0, |b| b.ticks)
    }
    pub fn source_level(self, actor: u8) -> u8 {
        self.buffs.get(actor as usize).map_or(0, |b| b.level)
    }
    pub fn attack(self, actor: u8, base: u16) -> u16 {
        if !self.enabled || self.remaining(actor) == 0 {
            return base;
        }
        (u32::from(base) + u32::from(base) * u32::from(potency(self.source_level(actor))) / DIVISOR)
            .min(u32::from(u16::MAX)) as u16
    }
    pub fn clear_buff(&mut self, actor: u8) {
        if let Some(b) = self.buffs.get_mut(actor as usize) {
            *b = Buff::default();
        }
    }
    pub fn buff_mask(self) -> u8 {
        self.buffs.iter().enumerate().fold(0, |mask, (i, b)| {
            mask | if b.ticks > 0 { 1 << i } else { 0 }
        })
    }
    /// Supply all recruited actors, including benched companions. Player always remains.
    pub fn reconcile_recruited(&mut self, mask: u8) {
        for (i, buff) in self.buffs.iter_mut().enumerate().skip(1) {
            if mask & (1 << i) == 0 {
                *buff = Buff::default();
            }
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"EAB1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&physical::identity().to_le_bytes());
        b[24..32].copy_from_slice(&job_abilities::identity().to_le_bytes());
        for (i, c) in self.clocks.into_iter().enumerate() {
            b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        for (i, buff) in self.buffs.into_iter().enumerate() {
            let at = 40 + i * 8;
            b[at..at + 2].copy_from_slice(&buff.ticks.to_le_bytes());
            b[at + 2] = buff.level;
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown party ability extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        crate::enmity::validate_definition()?;
        let mut next = Self {
            enabled: true,
            ..Self::default()
        };
        let header = next.encode();
        if b[..32] != header[..32] || b[38..40] != [0, 0] {
            return Err("Unknown party ability source/revision/padding".into());
        }
        for (i, c) in next.clocks.iter_mut().enumerate() {
            *c = u16::from_le_bytes(b[32 + i * 2..34 + i * 2].try_into().unwrap());
        }
        for (i, buff) in next.buffs.iter_mut().enumerate() {
            let at = 40 + i * 8;
            if b[at + 3..at + 8].iter().any(|v| *v != 0) {
                return Err("Unknown Warcry reserved bytes".into());
            }
            buff.ticks = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            buff.level = b[at + 2];
        }
        next.validate_record()?;
        Ok(next)
    }
}
fn potency(level: u8) -> u8 {
    level.saturating_sub(1) / LEVEL_DIVISOR + LEVEL_BASE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Bag, jobs::ChangeContext};
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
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
    fn physical() -> physical::Context {
        let mut b = [0; physical::RECORD_SIZE];
        b[..4].copy_from_slice(b"MEL1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&physical::identity().to_le_bytes());
        physical::Context::decode(&b).unwrap()
    }
    fn adopted(c: Career) -> Book {
        let mut j = job_abilities::State::default();
        j.adopt(c, true).unwrap();
        let mut b = Book::default();
        assert!(b.adopt(c, physical(), j, true).unwrap());
        b
    }
    #[test]
    fn eab1_party_source_ids_prerequisites_and_legacy_zero() {
        validate_definition().unwrap();
        crate::enmity::validate_definition().unwrap();
        assert!(Ability::from_id(0).is_err());
        assert!(Ability::from_id(5).is_err());
        for (a, id, job, level, ticks) in [
            (Ability::Provoke, 1, Job::Warrior, 5, 1800),
            (Ability::Warcry, 2, Job::Warrior, 35, 18000),
            (Ability::Accomplice, 3, Job::Thief, 65, 18000),
            (Ability::Collaborator, 4, Job::Thief, 65, 3600),
        ] {
            assert_eq!(Ability::from_id(id).unwrap(), a);
            assert_eq!(
                (a.job(), a.required_level(), a.recast()),
                (job, level, ticks)
            );
        }
        let c = career(Job::Warrior, 35);
        let mut book = Book::default();
        let mut jab = job_abilities::State::default();
        jab.adopt(c, true).unwrap();
        let old = jab.encode();
        assert!(book
            .adopt(c, physical::Context::default(), jab, true)
            .is_err());
        assert!(book
            .adopt(c, physical(), job_abilities::State::default(), true)
            .is_err());
        assert!(book.adopt(c, physical(), jab, false).is_err());
        assert_eq!(book.encode(), [0; 96]);
        assert!(book.adopt(c, physical(), jab, true).unwrap());
        assert!(!book.adopt(c, physical(), jab, true).unwrap());
        assert_eq!(jab.encode(), old);
        assert!(book.enabled());
        assert_ne!(book.encode(), [0; 96]);
        book.validate(c, physical(), jab).unwrap();
        assert!(book.validate(c, physical::Context::default(), jab).is_err());
        assert_eq!(Book::decode(&[0; 96]).unwrap(), Book::default());
        assert!(Book::decode(&[0; 95]).is_err());
    }
    #[test]
    fn eab1_party_earned_boundaries_and_shared_thief_clock() {
        for (job, ability, level) in [
            (Job::Warrior, Ability::Provoke, 5),
            (Job::Warrior, Ability::Warcry, 35),
            (Job::Thief, Ability::Accomplice, 65),
            (Job::Thief, Ability::Collaborator, 65),
        ] {
            let low = career(job, level - 1);
            let mut b = adopted(low);
            let before = b;
            assert!(b.begin(ability, low).is_err());
            assert_eq!(b, before);
            let c = career(job, level);
            assert!(b.begin(ability, c).is_ok());
            assert_eq!(b.cooldown(ability), ability.recast());
        }
        let c = career(Job::Thief, 65);
        let mut b = adopted(c);
        b.begin(Ability::Collaborator, c).unwrap();
        assert_eq!(b.cooldown(Ability::Accomplice), 3600);
        let paid = b;
        assert!(b.begin(Ability::Accomplice, c).is_err());
        assert_eq!(b, paid);
        for _ in 0..3600 {
            b.tick();
        }
        b.begin(Ability::Accomplice, c).unwrap();
        assert_eq!(b.cooldown(Ability::Collaborator), 18000);
        for _ in 0..18000 {
            b.tick();
        }
        assert!(b.enabled());
        assert_eq!(b.buff_mask(), 0);
        assert_ne!(b.encode(), [0; 96]);
    }
    #[test]
    fn eab1_party_support_uses_real_selected_earned_and_main_level() {
        let mut c = career(Job::Warrior, 75);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let change = ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        assert!(c
            .change_main(Job::Monk, change, crate::job_content::rules_for(c).unwrap())
            .unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(34)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::Warrior), change).unwrap());
        assert_eq!(effective_warrior_level(c), 34);
        let mut b = adopted(c);
        assert!(b.begin(Ability::Warcry, c).is_err());
        let rules = crate::job_content::rules_for(c).unwrap();
        let to35 = crate::campaign::progression()
            .unwrap()
            .threshold(35)
            .unwrap()
            - c.progress(Job::Monk, rules).unwrap().total_xp;
        c.award(to35, rules).unwrap();
        assert_eq!(effective_warrior_level(c), 35);
        b.begin(Ability::Warcry, c).unwrap();
        b.warcry(0, effective_warrior_level(c)).unwrap();
        assert!(c.select_support(None, change).unwrap());
        assert_eq!(effective_warrior_level(c), 0);
        assert_eq!(b.attack(0, 369), 387); // saved cast, not current support
        assert!(b.blocker(Ability::Accomplice, c).is_some());
    }
    #[test]
    fn eab1_party_warcry_measured_strength_real_recipient_expiry_and_no_overwrite() {
        let c = career(Job::Warrior, 75);
        let mut b = adopted(c);
        assert!(b.warcry(0, 34).is_err());
        assert!(b.warcry(7, 75).is_err());
        b.warcry(1, 37).unwrap();
        assert_eq!(b.attack(1, 428), 451);
        assert_eq!(b.attack(1, 452), 476);
        assert_eq!(b.attack(0, 428), 428);
        assert_eq!(b.attack(2, 428), 428);
        b.warcry(2, 75).unwrap();
        assert_eq!(b.attack(2, 419), 456);
        b.tick();
        let before = b;
        assert!(!b.warcry(2, 37).unwrap());
        assert_eq!(b, before);
        b.warcry(2, 75).unwrap();
        assert_eq!(b.remaining(2), 1800);
        b.reconcile_recruited(0b111);
        assert_eq!(b.remaining(1), 1799); // recruited bench retained
        b.clear_buff(1);
        assert_eq!(b.attack(1, 428), 428);
        assert_eq!(b.remaining(2), 1800);
        assert_eq!(b.buff_mask(), 4);
        assert_eq!(b.attack(2, u16::MAX), u16::MAX);
        b.reconcile_recruited(1);
        assert_eq!(b.buff_mask(), 0);
        b.warcry(0, 75).unwrap();
        for _ in 0..1800 {
            b.tick();
        }
        assert_eq!(b.source_level(0), 0);
        assert_eq!(b.attack(0, 419), 419);
        assert!(b.enabled());
    }
    #[test]
    fn eab1_party_strict_codec_pins_sources_timers_castlevel_and_padding() {
        let c = career(Job::Warrior, 75);
        let mut b = adopted(c);
        b.begin(Ability::Warcry, c).unwrap();
        b.warcry(6, 75).unwrap();
        let encoded = b.encode();
        assert_eq!(Book::decode(&encoded).unwrap(), b);
        for at in [0, 4, 8, 16, 24, 38, 39, 43, 95] {
            let mut bad = encoded;
            bad[at] ^= 1;
            assert!(Book::decode(&bad).is_err(), "byte {at}");
        }
        let mut bad = encoded;
        bad[34..36].copy_from_slice(&18001u16.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[90] = 34;
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[88..90].fill(0);
        assert!(Book::decode(&bad).is_err());
        let mut bad = encoded;
        bad[88..90].copy_from_slice(&(1801 + crate::gear_mods::LONGEST_WARCRY).to_le_bytes());
        assert!(Book::decode(&bad).is_err());
    }
}
