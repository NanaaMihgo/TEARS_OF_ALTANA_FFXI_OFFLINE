//! Independently adopted PUP Dagger/Club policy. Native metadata and current
//! owned qualitative descriptions do not certify earlier numerical formulas.
//! Actual payment, recipients, resistance and saved-stream draws are caller-owned.
use crate::{
    attributes::Attribute,
    inventory::Bag,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    physical::Fighter,
    puppetmaster_feedback::Properties,
    puppetmaster_rewards::Book,
    puppetmaster_toolkit,
    skillchains::Chain,
    spellbook::Spell,
    weapon_skills::{Definition, Id, TpAxis},
};

pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster-auxiliary.txt");
pub const RECORD_SIZE: usize = 64;
pub const RECOVERY: u16 = 60;
pub const DAGGER_EX: u32 = 0x0008_2c60;
pub const CLUB_EX: u32 = 0x0001_118a;
pub const CYCLONE_RADIUS: f32 = 3.5;
pub const MOONLIGHT_RADIUS: f32 = 10.;
const PROC: [u16; 3] = [30, 60, 90];
const POISON_DURATION: [u16; 3] = [1800, 3600, 5400];
const REVISION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Physical,
    Wind,
    WindArea,
    Light,
    Drain,
    SelfMp,
    PartyMp,
}
impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Physical => "physical",
            Self::Wind => "wind",
            Self::WindArea => "wind-area",
            Self::Light => "light",
            Self::Drain => "drain",
            Self::SelfMp => "self-mp",
            Self::PartyMp => "party-mp",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TpKind {
    Damage,
    Duration,
    EffectChance,
    Amount,
}
impl TpKind {
    fn key(self) -> &'static str {
        match self {
            Self::Damage => "damage",
            Self::Duration => "duration",
            Self::EffectChance => "chance",
            Self::Amount => "amount",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub id: Id,
    pub name: &'static str,
    pub family: Skill,
    pub threshold: u16,
    pub support_mask: u32,
    pub properties: Properties,
    pub kind: Kind,
    pub tp_kind: TpKind,
    pub definition: Definition,
}
const fn properties(a: Chain, b: Option<Chain>) -> Properties {
    Properties([Some(a), b, None])
}
const fn def(hits: u8, tp_axis: TpAxis, wsc: [u16; 7], ftp: [u16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis,
        effect: None,
        wsc,
        ftp,
        accuracy: [0; 3],
    }
}
pub const EVERY: [Id; 13] = [
    Id::PupViperBite,
    Id::PupShadowstitch,
    Id::PupGustSlash,
    Id::PupCyclone,
    Id::PupEnergySteal,
    Id::PupEnergyDrain,
    Id::PupShiningStrike,
    Id::PupSeraphStrike,
    Id::PupBrainshaker,
    Id::PupStarlight,
    Id::PupMoonlight,
    Id::PupSkullbreaker,
    Id::PupJudgment,
];
pub const ROWS: [Row; 13] = [
    Row {
        id: Id::PupViperBite,
        name: "Viper Bite",
        family: Skill::Dagger,
        threshold: 100,
        support_mask: DAGGER_EX,
        properties: properties(Chain::Scission, None),
        kind: Kind::Physical,
        tp_kind: TpKind::Duration,
        definition: def(1, TpAxis::Duration, [0, 300, 0, 0, 0, 0, 0], [1000; 3]),
    },
    Row {
        id: Id::PupShadowstitch,
        name: "Shadowstitch",
        family: Skill::Dagger,
        threshold: 70,
        support_mask: 0,
        properties: properties(Chain::Reverberation, None),
        kind: Kind::Physical,
        tp_kind: TpKind::EffectChance,
        definition: def(1, TpAxis::EffectChance, [0, 300, 0, 0, 0, 0, 0], [1000; 3]),
    },
    Row {
        id: Id::PupGustSlash,
        name: "Gust Slash",
        family: Skill::Dagger,
        threshold: 40,
        support_mask: 0,
        properties: properties(Chain::Detonation, None),
        kind: Kind::Wind,
        tp_kind: TpKind::Damage,
        definition: def(
            1,
            TpAxis::Damage,
            [200, 200, 0, 0, 0, 0, 0],
            [1000, 2000, 2500],
        ),
    },
    Row {
        id: Id::PupCyclone,
        name: "Cyclone",
        family: Skill::Dagger,
        threshold: 125,
        support_mask: DAGGER_EX,
        properties: properties(Chain::Detonation, Some(Chain::Impaction)),
        kind: Kind::WindArea,
        tp_kind: TpKind::Damage,
        definition: def(
            1,
            TpAxis::Damage,
            [0, 200, 0, 0, 200, 0, 0],
            [1250, 2500, 3000],
        ),
    },
    Row {
        id: Id::PupEnergySteal,
        name: "Energy Steal",
        family: Skill::Dagger,
        threshold: 150,
        support_mask: 0,
        properties: Properties::empty(),
        kind: Kind::Drain,
        tp_kind: TpKind::Amount,
        definition: def(0, TpAxis::Damage, [0; 7], [1000; 3]),
    },
    Row {
        id: Id::PupEnergyDrain,
        name: "Energy Drain",
        family: Skill::Dagger,
        threshold: 175,
        support_mask: DAGGER_EX,
        properties: Properties::empty(),
        kind: Kind::Drain,
        tp_kind: TpKind::Amount,
        definition: def(0, TpAxis::Damage, [0; 7], [1000; 3]),
    },
    Row {
        id: Id::PupShiningStrike,
        name: "Shining Strike",
        family: Skill::Club,
        threshold: 5,
        support_mask: 0,
        properties: properties(Chain::Impaction, None),
        kind: Kind::Light,
        tp_kind: TpKind::Damage,
        definition: def(
            1,
            TpAxis::Damage,
            [200, 0, 0, 0, 0, 200, 0],
            [1000, 2000, 3000],
        ),
    },
    Row {
        id: Id::PupSeraphStrike,
        name: "Seraph Strike",
        family: Skill::Club,
        threshold: 40,
        support_mask: CLUB_EX,
        properties: properties(Chain::Impaction, None),
        kind: Kind::Light,
        tp_kind: TpKind::Damage,
        definition: def(
            1,
            TpAxis::Damage,
            [200, 0, 0, 0, 0, 200, 0],
            [1500, 2500, 3500],
        ),
    },
    Row {
        id: Id::PupBrainshaker,
        name: "Brainshaker",
        family: Skill::Club,
        threshold: 70,
        support_mask: 0,
        properties: properties(Chain::Reverberation, None),
        kind: Kind::Physical,
        tp_kind: TpKind::EffectChance,
        definition: def(1, TpAxis::EffectChance, [300, 0, 0, 0, 0, 0, 0], [1000; 3]),
    },
    Row {
        id: Id::PupStarlight,
        name: "Starlight",
        family: Skill::Club,
        threshold: 100,
        support_mask: 0,
        properties: Properties::empty(),
        kind: Kind::SelfMp,
        tp_kind: TpKind::Amount,
        definition: def(0, TpAxis::Damage, [0; 7], [1000; 3]),
    },
    Row {
        id: Id::PupMoonlight,
        name: "Moonlight",
        family: Skill::Club,
        threshold: 125,
        support_mask: CLUB_EX,
        properties: Properties::empty(),
        kind: Kind::PartyMp,
        tp_kind: TpKind::Amount,
        definition: def(0, TpAxis::Damage, [0; 7], [1000; 3]),
    },
    Row {
        id: Id::PupSkullbreaker,
        name: "Skullbreaker",
        family: Skill::Club,
        threshold: 150,
        support_mask: 0,
        properties: properties(Chain::Induration, Some(Chain::Reverberation)),
        kind: Kind::Physical,
        tp_kind: TpKind::EffectChance,
        definition: def(
            1,
            TpAxis::EffectChance,
            [300, 0, 0, 0, 0, 300, 0],
            [1000; 3],
        ),
    },
    Row {
        id: Id::PupJudgment,
        name: "Judgment",
        family: Skill::Club,
        threshold: 200,
        support_mask: CLUB_EX,
        properties: properties(Chain::Impaction, None),
        kind: Kind::Physical,
        tp_kind: TpKind::Damage,
        definition: def(
            1,
            TpAxis::Damage,
            [300, 0, 0, 0, 0, 300, 0],
            [1500, 2500, 3500],
        ),
    },
];

pub fn row(id: Id) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.id == id)
}
pub fn requires_policy(id: Id) -> bool {
    row(id).is_some()
}
pub fn opens_window(id: Id) -> bool {
    row(id).is_some_and(|r| {
        matches!(
            r.kind,
            Kind::Physical | Kind::Wind | Kind::WindArea | Kind::Light
        )
    })
}
/// MP rows have zero contacts. Their truthful amount axis is Row.tp_kind;
/// the old physical Definition's damage axis is unused by utility dispatch.
pub fn definition(id: Id) -> &'static Definition {
    &row(id).expect("registered PWA row").definition
}

pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend(b"PWA1:v1:64:adopted16:recovery18:u16-max60:reserved-zero:absence-all-zero");
    bytes.extend(REVISION.to_le_bytes());
    bytes.extend((RECORD_SIZE as u64).to_le_bytes());
    bytes.extend(RECOVERY.to_le_bytes());
    bytes.extend(CYCLONE_RADIUS.to_bits().to_le_bytes());
    bytes.extend(MOONLIGHT_RADIUS.to_bits().to_le_bytes());
    bytes.push(Job::Puppetmaster as u8);
    for r in ROWS {
        bytes.extend((r.id as u16).to_le_bytes());
        bytes.extend(r.name.as_bytes());
        bytes.extend([
            0,
            r.family as u8,
            r.kind as u8,
            r.tp_kind as u8,
            r.definition.hits,
            r.definition.tp_axis as u8,
        ]);
        bytes.extend(r.threshold.to_le_bytes());
        bytes.extend(r.support_mask.to_le_bytes());
        for chain in r.properties.0 {
            bytes.push(chain.map_or(0, |c| c as u8));
        }
        for n in r.definition.wsc.into_iter().chain(r.definition.ftp) {
            bytes.extend(n.to_le_bytes());
        }
        for n in r.definition.accuracy {
            bytes.extend(n.to_le_bytes());
        }
    }
    for n in PROC.into_iter().chain(POISON_DURATION) {
        bytes.extend(n.to_le_bytes());
    }
    crate::area::fingerprint(&bytes)
}

pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("PWA1 auxiliary policy1 explicitly-authored")
        || EVERY.map(|id| id as u16) != [17, 18, 19, 20, 21, 22, 160, 161, 162, 163, 164, 165, 167]
        || melee_skills::cap(Job::Puppetmaster, 75, Skill::Dagger) != 225
        || melee_skills::cap(Job::Puppetmaster, 75, Skill::Club) != 210
    {
        return Err("Independent auxiliary scope or unchanged cap policy differs".into());
    }
    for (i, r) in ROWS.into_iter().enumerate() {
        let props = r
            .properties
            .iter()
            .map(Chain::key)
            .collect::<Vec<_>>()
            .join(",");
        let line = format!(
            "row {} {} {} {} {:08x} {} {} {}",
            r.id as u16,
            r.name.replace(' ', "_"),
            r.family.key(),
            r.threshold,
            r.support_mask,
            if props.is_empty() { "-" } else { &props },
            r.kind.key(),
            r.tp_kind.key()
        );
        if r.id != EVERY[i]
            || !SOURCE.lines().any(|source| source == line)
            || r.definition.hits != u8::from(opens_window(r.id))
            || r.definition.effect.is_some()
            || r.properties.is_empty() == opens_window(r.id)
            || !matches!(r.family, Skill::Dagger | Skill::Club)
            || r.support_mask != 0
                && r.support_mask
                    != if r.family == Skill::Dagger {
                        DAGGER_EX
                    } else {
                        CLUB_EX
                    }
        {
            return Err("Independent auxiliary metadata differs from source".into());
        }
    }
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    recovery: u16,
}
impl Field {
    pub fn used(self) -> bool {
        self.adopted
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn recovery(self) -> u16 {
        self.recovery
    }
    pub fn adopt(&mut self) -> bool {
        if *self != Self::default() {
            return false;
        }
        self.adopted = true;
        true
    }
    pub fn commit_use(&mut self) -> bool {
        if !self.adopted || self.recovery > 0 {
            return false;
        }
        self.recovery = RECOVERY;
        true
    }
    pub fn tick(&mut self) {
        self.recovery = self.recovery.saturating_sub(1);
    }
    pub fn validate(self) -> Result<(), String> {
        if self.recovery > RECOVERY || !self.adopted && self.recovery != 0 {
            return Err("Independent auxiliary recovery lacks a legal adopted policy".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..4].copy_from_slice(b"PWA1");
        bytes[4..8].copy_from_slice(&REVISION.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16] = 1;
        bytes[18..20].copy_from_slice(&self.recovery.to_le_bytes());
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong auxiliary record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"PWA1"
            || bytes[4..8] != REVISION.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[16] != 1
        {
            return Err(
                "Unknown auxiliary policy, revision or adoption flag; preserve save".into(),
            );
        }
        let field = Self {
            adopted: true,
            recovery: u16::from_le_bytes(bytes[18..20].try_into().unwrap()),
        };
        if field.encode()? != bytes {
            return Err("Noncanonical auxiliary padding".into());
        }
        Ok(field)
    }
}
pub fn validate_context(
    field: Field,
    career: Career,
    rewards: Book,
    toolkit: puppetmaster_toolkit::Field,
) -> Result<(), String> {
    field.validate()?;
    if !field.used() {
        return Ok(());
    }
    rewards.validate()?;
    toolkit.validate()?;
    if !crate::campaign::nation_play(career.campaign())
        || !rewards.starter_earned()
        || !toolkit.adopted()
    {
        return Err(
            "Auxiliary history needs its campaign, earned Starter and adopted toolkit".into(),
        );
    }
    career.validate(crate::job_content::rules_for(career)?)
}

pub fn eligibility(
    field: Field,
    id: Id,
    career: Career,
    bag: Bag,
    skills: melee_skills::State,
) -> Option<&'static str> {
    let r = row(id)?;
    if !field.adopted() || field.validate().is_err() {
        return Some("Starts by itself once you are out of combat");
    }
    if field.recovery() > 0 {
        return Some("Finish the paid weapon-skill recovery first");
    }
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return Some("Invalid career rules");
    };
    if career.validate(rules).is_err()
        || !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Puppetmaster)
    {
        return Some("Auxiliary weapon skills require campaign main Puppetmaster");
    }
    if !skills.enabled() || !skills.extension_enabled() {
        return Some("Starts by itself once you are out of combat");
    }
    if !bag.loadout.enabled()
        || bag.loadout.validate(bag, career).is_err()
        || bag.weapon.is_none_or(|item| {
            !crate::equipment::allowed(career, item)
                || bag.count(item) == 0
                || bag.count(item) > crate::inventory::stack_limit(item)
        })
    {
        return Some("Equip a legal owned auxiliary weapon");
    }
    if melee_skills::weapon(bag) != r.family {
        return Some("Equip the matching Dagger or Club family");
    }
    if skills.effective(career, r.family) < r.threshold {
        return Some("Train the required main weapon-family skill");
    }
    if r.support_mask != 0
        && !career
            .support_level_for_selected(rules)
            .ok()
            .flatten()
            .is_some_and(|(job, level)| level > 0 && r.support_mask & (1 << job as u8) != 0)
    {
        return Some(
            "Select an earned eligible support job; solo suppression removes EX permission",
        );
    }
    None
}

fn scale(values: [u16; 3], tp: u16) -> u16 {
    crate::puppetmaster_toolkit_master::tp_scale(values, tp)
}
pub fn adjust_physical(id: Id, mut source: Fighter) -> Fighter {
    if id == Id::PupViperBite {
        source.attack = (u32::from(source.attack) * 2).min(u32::from(u16::MAX)) as u16;
    }
    source
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Poison,
    Bind,
    Stun,
    IntelligenceDown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusQuote {
    pub kind: StatusKind,
    pub chance: u8,
    pub power: u16,
    pub ticks: u16,
    pub spell: Option<Spell>,
}
pub fn status(id: Id, tp: u16) -> Option<StatusQuote> {
    let (kind, chance, power, ticks, spell) = match id {
        Id::PupViperBite => (
            StatusKind::Poison,
            100,
            5,
            scale(POISON_DURATION, tp),
            Some(Spell::PoisonII),
        ),
        Id::PupShadowstitch => (
            StatusKind::Bind,
            scale(PROC, tp) as u8,
            1,
            3600,
            Some(Spell::Bind),
        ),
        Id::PupBrainshaker => (
            StatusKind::Stun,
            scale(PROC, tp) as u8,
            1,
            120,
            Some(Spell::Stun),
        ),
        Id::PupSkullbreaker => (
            StatusKind::IntelligenceDown,
            scale(PROC, tp) as u8,
            10,
            3600,
            None,
        ),
        _ => return None,
    };
    Some(StatusQuote {
        kind,
        chance,
        power,
        ticks,
        spell,
    })
}
/// A raw magical quote only. Ignore physical ATK/DEF/damage/pDIF/crit and immunity;
/// the actual typed receiver and resistance adapter own those decisions.
pub fn magical_power(id: Id, tp: u16, skill: u16, source: Fighter, target: Fighter) -> Option<u16> {
    let r = row(id).filter(|r| matches!(r.kind, Kind::Wind | Kind::WindArea | Kind::Light))?;
    let wsc: u32 = r
        .definition
        .wsc
        .into_iter()
        .zip(source.stats.0)
        .map(|(ratio, stat)| u32::from(ratio) * u32::from(stat) / 1000)
        .sum();
    let d_int = (2
        * (i32::from(source.stats.get(Attribute::Intelligence))
            - i32::from(target.stats.get(Attribute::Intelligence))))
    .clamp(-32, 32);
    let base =
        (8 + i64::from(source.level) + i64::from(skill / 5) + i64::from(wsc) + i64::from(d_int))
            .max(0) as u32;
    Some((base * u32::from(scale(r.definition.ftp, tp)) / 1000).min(u32::from(u16::MAX)) as u16)
}
pub fn mp_power(id: Id, tp: u16, skill: u16) -> Option<u16> {
    let (divisor, amounts) = match id {
        Id::PupEnergySteal => (10, [20, 40, 60]),
        Id::PupEnergyDrain => (10, [40, 80, 120]),
        Id::PupStarlight => (5, [20, 40, 60]),
        Id::PupMoonlight => (10, [10, 25, 40]),
        _ => return None,
    };
    Some((skill / divisor).saturating_add(scale(amounts, tp)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        attributes::Values, campaign::Campaign, inventory::Item, puppetmaster_rewards::Component,
    };
    fn adopted() -> Field {
        let mut f = Field::default();
        assert!(f.adopt());
        f
    }
    /// Seeded earned EXP/cap preconditions only; not a native acquisition route.
    fn career() -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Puppetmaster, Campaign::SanDoria).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn skills(c: Career) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        for family in [Skill::Dagger, Skill::Club] {
            for _ in 0..16_384 {
                if s.effective(c, family) == melee_skills::cap(Job::Puppetmaster, 75, family) {
                    break;
                }
                s.train(c, family, 75);
            }
            assert_eq!(
                s.effective(c, family),
                melee_skills::cap(Job::Puppetmaster, 75, family)
            );
        }
        s
    }
    fn bag(c: Career, item: Item) -> Bag {
        let mut b = Bag::default();
        b.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        if b.count(item) == 0 {
            assert!(b.add(item, 1));
        }
        assert!(b.equip(Some(item), c));
        b
    }
    fn support(c: &mut Career, job: Job) {
        // Seed exactly the three proof items, then use the real domain quest
        // mutations; do not invent support flags or grant a support skill cap.
        c.accept_elder_memories().unwrap();
        let mut items = Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(items.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut items), Some(item));
        }
        assert!(c.observe_support_zone());
        assert!(c
            .select_support(
                Some(job),
                crate::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                }
            )
            .unwrap());
    }
    fn fighter(level: u8, stats: [u16; 7]) -> Fighter {
        Fighter {
            level,
            stats: Values(stats),
            damage: 40,
            rank: 5,
            attack: 200,
            defense: 180,
            accuracy: 220,
            evasion: 210,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        }
    }

    #[test]
    fn puppetmaster_auxiliary_catalog_has_exact_native_scope_axes_and_no_mp_windows() {
        validate_definition().unwrap();
        assert_eq!(ROWS.len(), 13);
        assert_eq!(ROWS.iter().filter(|r| r.kind == Kind::Physical).count(), 5);
        assert_eq!(
            ROWS.iter()
                .filter(|r| matches!(r.kind, Kind::Wind | Kind::WindArea | Kind::Light))
                .count(),
            4
        );
        assert_eq!(EVERY.into_iter().filter(|id| opens_window(*id)).count(), 9);
        for r in ROWS {
            assert_eq!(
                definition(r.id) as *const _,
                &row(r.id).unwrap().definition as *const _
            );
            assert!(crate::puppetmaster_feedback_catalog::known_master(r.id));
            assert!(!crate::puppetmaster_feedback_catalog::master_ids().any(|id| id == r.id));
        }
        for old in [
            Id::LegacyWaspSting,
            Id::TrueStrike,
            Id::PupStringingPummel,
            Id::QuestedDagger,
            Id::QuestedClub,
        ] {
            assert!(!requires_policy(old));
            assert!(!opens_window(old));
        }
        assert_eq!(crate::weapon_skills::Id::ALL.len(), 8);
        assert_eq!(
            DAGGER_EX,
            [
                Job::Thief,
                Job::RedMage,
                Job::Bard,
                Job::Ranger,
                Job::Ninja,
                Job::Dancer
            ]
            .into_iter()
            .fold(0, |mask, job| mask | (1 << job as u8))
        );
        assert_eq!(
            CLUB_EX,
            [
                Job::Warrior,
                Job::WhiteMage,
                Job::Paladin,
                Job::DarkKnight,
                Job::BlueMage,
                Job::Samurai
            ]
            .into_iter()
            .fold(0, |mask, job| mask | (1 << job as u8))
        );
        assert_eq!(row(Id::PupViperBite).unwrap().tp_kind, TpKind::Duration);
        for id in [Id::PupShadowstitch, Id::PupBrainshaker, Id::PupSkullbreaker] {
            assert_eq!(definition(id).tp_axis, TpAxis::EffectChance);
        }
        for id in [
            Id::PupEnergySteal,
            Id::PupEnergyDrain,
            Id::PupStarlight,
            Id::PupMoonlight,
        ] {
            assert_eq!(definition(id).hits, 0);
            assert!(row(id).unwrap().properties.is_empty());
        }
    }
    #[test]
    fn puppetmaster_auxiliary_record_is_canonical_and_retains_exact_relative_paid_recovery() {
        let mut absent = Field::default();
        assert!(!absent.commit_use());
        absent.tick();
        assert_eq!(absent.encode().unwrap(), [0; 64]);
        assert_eq!(Field::decode(&[0; 64]).unwrap(), absent);
        let mut f = adopted();
        assert_eq!(f.recovery(), 0);
        assert!(!f.adopt());
        assert!(f.commit_use());
        assert!(!f.commit_use());
        for remaining in (1..=60).rev() {
            assert_eq!(f.recovery(), remaining);
            let encoded = f.encode().unwrap();
            f = Field::decode(&encoded).unwrap();
            for offset in [0, 4, 8, 16, 17, 20, 63] {
                let mut bad = encoded;
                bad[offset] ^= 2;
                assert!(Field::decode(&bad).is_err(), "offset{offset}");
            }
            assert!(!f.commit_use());
            f.tick();
        }
        assert_eq!(f.recovery(), 0);
        f.tick();
        assert!(f.commit_use());
        let mut bad = f.encode().unwrap();
        bad[18..20].copy_from_slice(&61u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        assert!(Field::decode(&bad[..63]).is_err());
        let mut extra = bad.to_vec();
        extra.push(0);
        assert!(Field::decode(&extra).is_err());
        assert!(Field {
            adopted: false,
            recovery: 1
        }
        .encode()
        .is_err());
    }
    #[test]
    fn puppetmaster_auxiliary_context_preserves_history_without_current_job_level_or_stringing() {
        let mut c = career();
        let mut rewards = Book::default();
        let mut ptk = puppetmaster_toolkit::Field::default();
        validate_context(Field::default(), Career::default(), rewards, ptk).unwrap();
        assert!(validate_context(adopted(), c, rewards, ptk).is_err());
        rewards.acquire_component(Component::Starter).unwrap();
        ptk.adopt();
        validate_context(adopted(), c, rewards, ptk).unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
        assert_eq!(melee_skills::career_level(c), 1);
        validate_context(adopted(), c, rewards, ptk).unwrap();
        assert!(validate_context(adopted(), Career::default(), rewards, ptk).is_err());
    }
    #[test]
    fn puppetmaster_auxiliary_permission_uses_main_training_legal_family_and_unsuppressed_ex_support(
    ) {
        let mut c = career();
        let s = skills(c);
        let f = adopted();
        let dagger = bag(c, Item::BronzeKnife);
        let club = bag(c, Item::decode(17026).unwrap());
        assert_eq!(eligibility(f, Id::PupGustSlash, c, dagger, s), None);
        assert_eq!(eligibility(f, Id::PupShiningStrike, c, club, s), None);
        assert!(eligibility(Field::default(), Id::PupGustSlash, c, dagger, s).is_some());
        assert!(eligibility(f, Id::PupGustSlash, c, club, s).is_some());
        assert!(eligibility(f, Id::PupCyclone, c, dagger, s).is_some());
        support(&mut c, Job::Thief);
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::Thief, 1))
        );
        assert_eq!(
            eligibility(f, Id::PupCyclone, c, dagger, s),
            None,
            "main125 threshold does not require THF125 skill"
        );
        assert!(eligibility(f, Id::PupJudgment, c, club, s).is_some());
        c.set_solo_trial(true).unwrap();
        assert!(eligibility(f, Id::PupCyclone, c, dagger, s).is_some());
        assert_eq!(eligibility(f, Id::PupGustSlash, c, dagger, s), None);
        c.set_solo_trial(false).unwrap();
        c.select_support(
            Some(Job::Warrior),
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(eligibility(f, Id::PupJudgment, c, club, s), None);
        let mut untrained = melee_skills::State::default();
        untrained.adopt(c, [0; 4]).unwrap();
        untrained.adopt_extension(c, true).unwrap();
        assert!(eligibility(f, Id::PupShiningStrike, c, club, untrained).is_some());
        for _ in 0..1024 {
            if untrained.effective(c, Skill::Club) == 4 {
                break;
            }
            untrained.train(c, Skill::Club, 75);
        }
        assert_eq!(untrained.effective(c, Skill::Club), 4);
        assert!(eligibility(f, Id::PupShiningStrike, c, club, untrained).is_some());
        for _ in 0..1024 {
            if untrained.effective(c, Skill::Club) == 5 {
                break;
            }
            untrained.train(c, Skill::Club, 75);
        }
        assert_eq!(untrained.effective(c, Skill::Club), 5);
        assert_eq!(
            eligibility(f, Id::PupShiningStrike, c, club, untrained),
            None
        );
        let mut recovering = f;
        recovering.commit_use();
        assert!(eligibility(recovering, Id::PupShiningStrike, c, club, s).is_some());
        assert_eq!(s.effective(c, Skill::Dagger), 225);
        assert_eq!(s.effective(c, Skill::Club), 210);
        let mut unowned = dagger;
        assert!(unowned.equip(None, c));
        assert!(unowned.remove(Item::BronzeKnife, 1));
        // Explicit malformed-ownership refusal fixture: a stale main selector
        // cannot turn the now-absent weapon into a legal auxiliary action.
        unowned.weapon = Some(Item::BronzeKnife);
        assert!(eligibility(f, Id::PupGustSlash, c, unowned, s).is_some());
        let rules = crate::job_content::rules_for(c).unwrap();
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
        assert!(eligibility(f, Id::PupGustSlash, c, dagger, s).is_some());
    }
    #[test]
    fn puppetmaster_auxiliary_status_and_viper_attack_are_bounded_pure_quotes() {
        let a = fighter(75, [50; 7]);
        let mut expected = a;
        expected.attack *= 2;
        assert_eq!(adjust_physical(Id::PupViperBite, a), expected);
        assert_eq!(adjust_physical(Id::PupShadowstitch, a), a);
        let mut high = a;
        high.attack = u16::MAX;
        assert_eq!(adjust_physical(Id::PupViperBite, high).attack, u16::MAX);
        for (tp, chance, poison) in [
            (0, 30, 1800),
            (1000, 30, 1800),
            (1500, 45, 2700),
            (2000, 60, 3600),
            (2500, 75, 4500),
            (3000, 90, 5400),
            (u16::MAX, 90, 5400),
        ] {
            assert_eq!(status(Id::PupViperBite, tp).unwrap().ticks, poison);
            for (id, ticks, power) in [
                (Id::PupShadowstitch, 3600, 1),
                (Id::PupBrainshaker, 120, 1),
                (Id::PupSkullbreaker, 3600, 10),
            ] {
                let q = status(id, tp).unwrap();
                assert_eq!((q.chance, q.ticks, q.power), (chance, ticks, power));
            }
        }
        assert_eq!(status(Id::PupSkullbreaker, 1000).unwrap().spell, None);
        assert_eq!(
            status(Id::PupViperBite, 1000).unwrap().spell,
            Some(Spell::PoisonII)
        );
        assert!(status(Id::PupJudgment, 3000).is_none());
    }
    #[test]
    fn puppetmaster_auxiliary_magic_uses_true_wsc_dint_tp_and_not_physical_damage_stats() {
        let a = fighter(75, [50; 7]);
        let b = fighter(72, [50; 7]);
        // 8+75+floor200/5+20WSC =143, then the row's selected fTP.
        assert_eq!(magical_power(Id::PupGustSlash, 1000, 200, a, b), Some(143));
        assert_eq!(magical_power(Id::PupGustSlash, 2000, 200, a, b), Some(286));
        assert_eq!(magical_power(Id::PupGustSlash, 3000, 200, a, b), Some(357));
        assert_eq!(magical_power(Id::PupCyclone, 1000, 200, a, b), Some(178));
        assert_eq!(
            magical_power(Id::PupShiningStrike, 3000, 200, a, b),
            Some(429)
        );
        assert_eq!(
            magical_power(Id::PupSeraphStrike, 3000, 200, a, b),
            Some(500)
        );
        let mut changed = a;
        changed.attack = 1;
        changed.damage = 0;
        changed.critical = true;
        assert_eq!(
            magical_power(Id::PupGustSlash, 1000, 200, changed, b),
            Some(143)
        );
        changed.stats.0[Attribute::Intelligence as usize] = u16::MAX;
        assert_eq!(
            magical_power(Id::PupGustSlash, 1000, 200, changed, b),
            Some(175)
        );
        let mut low = a;
        low.stats.0[Attribute::Intelligence as usize] = 0;
        assert_eq!(
            magical_power(Id::PupGustSlash, 1000, 200, low, b),
            Some(111)
        );
        assert!(magical_power(Id::PupViperBite, 1000, 200, a, b).is_none());
        let huge = fighter(75, [u16::MAX; 7]);
        assert_eq!(
            magical_power(Id::PupSeraphStrike, 3000, u16::MAX, huge, b),
            Some(u16::MAX)
        );
        assert_eq!(
            magical_power(Id::PupGustSlash, 0, 200, a, b),
            magical_power(Id::PupGustSlash, 1000, 200, a, b)
        );
    }
    #[test]
    fn puppetmaster_auxiliary_mp_quotes_are_amounts_without_hp_contacts_or_window_permissions() {
        for (id, expected) in [
            (Id::PupEnergySteal, [40, 60, 80]),
            (Id::PupEnergyDrain, [60, 100, 140]),
            (Id::PupStarlight, [60, 80, 100]),
            (Id::PupMoonlight, [30, 45, 60]),
        ] {
            for (tp, power) in [1000, 2000, 3000].into_iter().zip(expected) {
                assert_eq!(mp_power(id, tp, 200), Some(power));
            }
            assert!(!opens_window(id));
            assert_eq!(definition(id).hits, 0);
        }
        assert_eq!(mp_power(Id::PupMoonlight, 1500, 200), Some(37));
        assert_eq!(mp_power(Id::PupStarlight, 0, 200), Some(60));
        assert_eq!(mp_power(Id::PupStarlight, u16::MAX, 200), Some(100));
        assert!(mp_power(Id::PupGustSlash, 1000, 200).is_none());
    }

    #[test]
    fn puppetmaster_auxiliary_owned_current_qualitative_metadata_when_available() {
        use std::io::Read;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let load = |slot| {
            let path = formats::ftable::FileTables::path_for(&root, &tables.resolve(slot).unwrap());
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .unwrap()
                .take(2 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .unwrap();
            bytes
        };
        // Three known bounded resources only, using their established decoder.
        // Descriptions establish qualitative axes/properties, not these WSC,
        // fTP, thresholds, support masks or any historical numerical formula.
        let native = formats::weapon_skill_catalog::decode(
            &load(formats::weapon_skill_catalog::NUMERIC_SLOT),
            &load(formats::weapon_skill_catalog::NAME_SLOT),
            &load(formats::weapon_skill_catalog::DESCRIPTION_SLOT),
        )
        .unwrap();
        for row in ROWS {
            let n = &native[row.id as usize];
            assert_eq!(n.id, row.id as u16);
            assert_eq!(n.name_bytes.as_slice(), row.name.as_bytes());
            let description = std::str::from_utf8(&n.description_bytes).unwrap();
            let axis = match row.tp_kind {
                TpKind::Damage => "Damage varies with TP",
                TpKind::Duration => "Duration of poison varies with TP",
                TpKind::EffectChance => "Chance of",
                TpKind::Amount => "Amount",
            };
            assert!(description.contains(axis), "{} qualitative axis", row.name);
            for property in row.properties.iter() {
                assert!(
                    description.contains(property.label()),
                    "{} native property",
                    row.name
                );
            }
            if row.tp_kind == TpKind::Amount {
                assert!(description.contains("varies with TP"));
                assert!(!description.contains("Skillchain"));
            }
        }
    }
}
