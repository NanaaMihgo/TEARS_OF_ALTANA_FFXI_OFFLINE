//! Independent, bounded pet resources and scene bindings. No acquisition is
//! granted here; each job's authority owns admission and paid provenance.
use crate::{
    enemies::Reference as EnemyReference,
    jobs::{Career, Job},
    party::Member,
};
use glam::Vec3;
pub mod expanded;
pub const SOURCE: &str = include_str!("../content/campaign/pets.txt");
pub const RECORD_SIZE: usize = 1280;
pub const STATE_SIZE: usize = 512;
pub const HATE_CAPACITY: usize = 11;
pub const CAST_CAPACITY: usize = 8;
pub const CLOCKS: usize = 8;
pub const MAX_CLOCK: u32 = 7200 * 60;
pub const MAX_LIFETIME: u32 = 7200 * 60;
pub const FAMILIAR_DURATION: u32 = 1800 * 60;
pub const MAX_GRAVITY: u16 = 7200;
pub const BENEFIT_COUNT: usize = 5;
const FAMILIAR_POLICY: &str = "extension PET1 revision2 familiar bytes432-435 fixed-maxhp110percent-floor-cap9999 remaining-max108000ticks live-charmed-or-jug generation-owned no-currentHP-grant expiry-clear-arrive-clamp KO-retire-clear lease-native-cap paid-SP-provenance-in-job-context";
const THREAT_POLICY: &str = "extension PET1 revision3 threat friendly7-CEVE-bytes436-463 opposing-typed-pet-bytes464-479 bounded10000 independent-of-ENV1 source-owner-direction generation-bound no-actor7 legacy-first-ties gravity-bytes484-485 fixed-movement50 max7200ticks dot480-483 tier-exclusive-relative180pulse statabsorbs8-bytes486-509 max20-duration5400";
const WYVERN_POLICY: &str = "extension PET1 revision4 hate-padding88 WYV1 growthXP0-through1000 tiers200 HP-ATK-DEF-plus5percent-ACCplus2-per-tier no-currentHP-grant gearHPzero five-benefits-typed-source-u32clock-actual-Stoneskin-pool Regen123-authored-recipient-phase180-preserved-refresh catalog-potency travel-reset-growth clamp no-refund";
fn wyvern_identity() -> u64 {
    crate::area::fingerprint(
        &[
            threat_identity().to_le_bytes().as_slice(),
            WYVERN_POLICY.as_bytes(),
        ]
        .concat(),
    )
}
/// A retained actual effect. Potency is always derived from its source spell;
/// Stoneskin alone carries an actual, diminishing absorption pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Benefit {
    pub spell: Option<crate::spellbook::Spell>,
    pub remaining: u32,
    pub pool: u16,
}
fn benefit_slot(spell: crate::spellbook::Spell) -> Option<usize> {
    use crate::spellbook::Spell::*;
    match spell {
        Protect | ProtectII | ProtectIII | ProtectIV | Protectra | ProtectraII | ProtectraIII
        | ProtectraIV | ProtectraV => Some(0),
        Shell | ShellII | ShellIII | ShellIV | Shellra | ShellraII | ShellraIII | ShellraIV
        | ShellraV => Some(1),
        Haste => Some(2),
        Stoneskin => Some(3),
        Regen | RegenII | RegenIII => Some(4),
        _ => None,
    }
}
fn benefit_power(b: Benefit) -> u16 {
    b.spell
        .filter(|s| *s != crate::spellbook::Spell::Stoneskin)
        .map_or(0, |s| crate::support_magic::entry(s).potency)
}
fn benefit_valid(b: Benefit, slot: usize) -> bool {
    match b.spell {
        None => b == Benefit::default(),
        Some(spell) => {
            benefit_slot(spell) == Some(slot)
                && b.remaining > 0
                && b.remaining
                    <= if slot == 3 {
                        u32::from(crate::stoneskin::DURATION)
                    } else {
                        crate::support_magic::duration(spell)
                    }
                && if slot == 3 {
                    (1..=350).contains(&b.pool)
                } else {
                    b.pool == 0
                }
        }
    }
}
const HEADER: [&str; 8] = [
    "FFXI_PETS 1",
    "record PET1 revision1 field1280 player512 hostile512 recipients256 old-actor0-through6-unchanged",
    "policy one-player-pet one-hostile-pet finite-resources generation-bound-actions pause-freezes no-offline-grants",
    "policy independent-status-and-hate old-ENV1-unchanged legacy-wins-equal-hate typed-recipients-no-actor7",
    "policy charm-source-scene-population-reference real-source-HP release-before-outgoing-save no-rewards",
    "policy travel-charm-release character-owned-resource-retention clear-pose-target-hate-pending-no-refund",
    "policy clocks8 max432000ticks lifetime-max432000ticks jug-and-charm-finite no-free-tick-grants",
    "policy statuses12 stronger-replaces same-extends weaker-refused poison-pulse180 positive-HP-damage-wakes-sleep",
];
pub fn identity() -> u64 {
    crate::area::fingerprint(HEADER.join("\n").as_bytes())
}
fn familiar_identity() -> u64 {
    let mut bytes = identity().to_le_bytes().to_vec();
    bytes.extend_from_slice(FAMILIAR_POLICY.as_bytes());
    crate::area::fingerprint(&bytes)
}
fn threat_identity() -> u64 {
    let mut bytes = familiar_identity().to_le_bytes().to_vec();
    bytes.extend_from_slice(THREAT_POLICY.as_bytes());
    crate::area::fingerprint(&bytes)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Charmed = 1,
    Jug = 2,
    Wyvern = 3,
    Avatar = 4,
    Automaton = 5,
}
impl Kind {
    pub fn decode(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::Charmed),
            2 => Ok(Self::Jug),
            3 => Ok(Self::Wyvern),
            4 => Ok(Self::Avatar),
            5 => Ok(Self::Automaton),
            _ => Err("Unknown pet kind; preserve save".into()),
        }
    }
    pub fn job(self) -> Job {
        match self {
            Self::Charmed | Self::Jug => Job::Beastmaster,
            Self::Wyvern => Job::Dragoon,
            Self::Avatar => Job::Summoner,
            Self::Automaton => Job::Puppetmaster,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Charmed => "Charmed pet",
            Self::Jug => "Called pet",
            Self::Wyvern => "Wyvern",
            Self::Avatar => "Avatar",
            Self::Automaton => "Automaton",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Player,
    Hostile(u32),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Order {
    #[default]
    Follow = 0,
    Stay = 1,
    Attack = 2,
}
impl Order {
    pub fn decode(n: u8) -> Result<Self, String> {
        match n {
            0 => Ok(Self::Follow),
            1 => Ok(Self::Stay),
            2 => Ok(Self::Attack),
            _ => Err("Unknown pet order".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    Attack = 1,
    Follow = 2,
    Stay = 3,
    Dismiss = 4,
}
impl Command {
    pub fn decode(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::Attack),
            2 => Ok(Self::Follow),
            3 => Ok(Self::Stay),
            4 => Ok(Self::Dismiss),
            _ => Err("Unknown pet command".into()),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Attack => "Fight",
            Self::Follow => "Heel",
            Self::Stay => "Stay",
            Self::Dismiss => "Dismiss",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Player,
    Companion(Member),
    PlayerPet { generation: u32 },
    HostilePet { owner: u32, generation: u32 },
}
impl Recipient {
    /// ENGINE: the recipient as the engine's log text names it without a
    /// presentation name ("you", a companion's label, "your pet", "the
    /// enemy's pet"); the viewer puts the pet's own name in.
    pub fn label(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Player => "you".into(),
            Self::Companion(m) => crate::party_battle::label(m).into(),
            Self::PlayerPet { .. } => "your pet".into(),
            Self::HostilePet { .. } => "the enemy's pet".into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Enemy(u32),
    Friendly(Recipient),
}
impl Target {
    /// ENGINE: the target as the engine's log text names it: an enemy by
    /// its placeholder label (`practice::Opponent::label`, which the viewer
    /// replaces with the enemy's name), else [`Recipient::label`].
    pub fn label(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Enemy(id) => crate::practice::Opponent::Area(id).label(),
            Self::Friendly(r) => r.label(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileReference {
    pub id: u16,
    pub revision: u16,
    pub fingerprint: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub reference: ProfileReference,
    pub label: &'static str,
    pub kind: Kind,
    pub hp: u16,
    pub hp_growth: u16,
    pub mp: u16,
    pub mp_growth: u16,
    pub damage: u16,
    pub cycle: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub hp: u16,
    pub mp: u16,
    pub tp: u16,
}
type ProfileRow = (
    &'static str,
    Kind,
    &'static str,
    u16,
    u16,
    u16,
    u16,
    u16,
    u16,
);
const ROWS: [ProfileRow; 11] = [
    (
        "profile 1 1 Charmed charmed 0 0 0 0 0 240",
        Kind::Charmed,
        "Charmed pet",
        0,
        0,
        0,
        0,
        0,
        240,
    ),
    (
        "profile 2 1 Called_Rabbit jug 100 8 0 0 6 240",
        Kind::Jug,
        "Called Rabbit",
        100,
        8,
        0,
        0,
        6,
        240,
    ),
    (
        "profile 3 1 Wyvern wyvern 90 7 0 0 7 240",
        Kind::Wyvern,
        "Wyvern",
        90,
        7,
        0,
        0,
        7,
        240,
    ),
    (
        "profile 4 1 Carbuncle avatar 80 6 50 3 5 240",
        Kind::Avatar,
        "Carbuncle",
        80,
        6,
        50,
        3,
        5,
        240,
    ),
    (
        "profile 5 1 Harlequin automaton 100 8 50 3 6 240",
        Kind::Automaton,
        "Harlequin",
        100,
        8,
        50,
        3,
        6,
        240,
    ),
    (
        "profile 6 1 Hare_Familiar jug 100 8 0 0 6 240",
        Kind::Jug,
        "Hare Familiar",
        100,
        8,
        0,
        0,
        6,
        240,
    ),
    (
        "profile 7 1 Keeneared_Steffi jug 110 9 0 0 7 240",
        Kind::Jug,
        "Keeneared Steffi",
        110,
        9,
        0,
        0,
        7,
        240,
    ),
    (
        "profile 8 1 Sheep_Familiar jug 120 9 0 0 7 240",
        Kind::Jug,
        "Sheep Familiar",
        120,
        9,
        0,
        0,
        7,
        240,
    ),
    (
        "profile 9 1 Lullaby_Melodia jug 130 10 0 0 8 240",
        Kind::Jug,
        "Lullaby Melodia",
        130,
        10,
        0,
        0,
        8,
        240,
    ),
    (
        "profile 10 1 Crab_Familiar jug 140 10 0 0 6 240",
        Kind::Jug,
        "Crab Familiar",
        140,
        10,
        0,
        0,
        6,
        240,
    ),
    (
        "profile 11 1 Courier_Carrie jug 150 11 0 0 7 240",
        Kind::Jug,
        "Courier Carrie",
        150,
        11,
        0,
        0,
        7,
        240,
    ),
];
pub fn validate_definition() -> Result<(), String> {
    let lines: Vec<_> = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.len() != HEADER.len() + ROWS.len() + 3
        || lines[..HEADER.len()] != HEADER
        || lines[HEADER.len() + ROWS.len()] != FAMILIAR_POLICY
        || lines[HEADER.len() + ROWS.len() + 1] != THREAT_POLICY
        || lines.last().copied() != Some(WYVERN_POLICY)
    {
        return Err("Unknown shared pet policy".into());
    }
    for (i, row) in ROWS.iter().enumerate() {
        if lines[HEADER.len() + i] != row.0 {
            return Err("Pet profile/source mismatch".into());
        }
    }
    Ok(())
}
pub fn profile(id: u16) -> Result<Definition, String> {
    if (38..=61).contains(&id) {
        return crate::puppetmaster::profile_definition(id);
    }
    if (20..=37).contains(&id) {
        return crate::summoner::profile_definition(id);
    }
    if crate::beastmaster::JUG_PROFILES.contains(&id) {
        return crate::beastmaster::jug_profile(id);
    }
    let i = usize::from(id)
        .checked_sub(1)
        .filter(|i| *i < ROWS.len())
        .ok_or("Unknown pet profile; preserve save")?;
    let (row, kind, label, hp, hp_growth, mp, mp_growth, damage, cycle) = ROWS[i];
    Ok(Definition {
        reference: ProfileReference {
            id,
            revision: 1,
            fingerprint: crate::area::fingerprint(row.as_bytes()),
        },
        label,
        kind,
        hp,
        hp_growth,
        mp,
        mp_growth,
        damage,
        cycle,
    })
}
fn resolve(r: ProfileReference) -> Result<Definition, String> {
    let d = profile(r.id)?;
    if d.reference != r {
        Err("Unknown pet profile revision; preserve save".into())
    } else {
        Ok(d)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Admission {
    pub owner: Owner,
    pub kind: Kind,
    pub profile: ProfileReference,
    pub level: u8,
    pub hp: u16,
    pub mp: u16,
    pub tp: u16,
    pub scene: u64,
    pub population: u64,
    pub source_actor: u32,
    pub native: Option<EnemyReference>,
    pub lifetime: u32,
    pub position: Vec3,
    pub heading: f32,
    pub placed: bool,
}
impl Admission {
    pub fn called(
        owner: Owner,
        profile_id: u16,
        level: u8,
        scene: u64,
        population: u64,
    ) -> Result<Self, String> {
        let d = profile(profile_id)?;
        if d.kind == Kind::Charmed {
            return Err("Charm requires a source-bound admission".into());
        }
        // ENGINE-AUTHORED: the pet definitions are the level-75 ones, so a
        // master past 75 calls the pet at 75 (the bound the engine's monsters
        // keep too) rather than being refused.
        let level = level.min(MAX_PET_LEVEL);
        let caps = definition_caps(d, level, None)?;
        Ok(Self {
            owner,
            kind: d.kind,
            profile: d.reference,
            level,
            hp: caps.hp,
            mp: caps.mp,
            tp: 0,
            scene,
            population,
            source_actor: 0,
            native: None,
            lifetime: if d.kind == Kind::Jug { 1800 * 60 } else { 0 },
            position: Vec3::ZERO,
            heading: 0.,
            placed: false,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub action: u16,
    pub target: Target,
    pub generation: u32,
    pub scene: u64,
    pub windup: u16,
    pub remaining: u16,
    pub paid_mp: u16,
    pub paid_tp: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    Sleep = 0,
    Stun = 1,
    Silence = 2,
    Poison = 3,
    Paralyze = 4,
    Blind = 5,
    Bind = 6,
    Slow = 7,
    Petrify = 8,
    Virus = 9,
    Curse = 10,
    Plague = 11,
}
impl Status {
    pub const ALL: [Self; 12] = [
        Self::Sleep,
        Self::Stun,
        Self::Silence,
        Self::Poison,
        Self::Paralyze,
        Self::Blind,
        Self::Bind,
        Self::Slow,
        Self::Petrify,
        Self::Virus,
        Self::Curse,
        Self::Plague,
    ];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Effect {
    ticks: u16,
    potency: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Hate {
    target: u32,
    ce: u16,
    ve: u16,
}
/// The pending action that is a pet's ordinary swing.
pub const SWING: u16 = 1;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lease {
    pub kind: Kind,
    pub owner: Owner,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub actor: u32,
    pub native: Option<EnemyReference>,
    pub hp: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    pub expired: bool,
    pub died: bool,
    pub action_ready: bool,
    pub poison: u16,
    pub dot: u16,
    pub regen: u16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    kind: Option<Kind>,
    owner: Option<Owner>,
    generation: u32,
    definition: Option<ProfileReference>,
    level: u8,
    hp: u16,
    mp: u16,
    tp: u16,
    scene: u64,
    population: u64,
    source_actor: u32,
    native: Option<EnemyReference>,
    lifetime: u32,
    position: Vec3,
    heading: f32,
    placed: bool,
    order: Order,
    target: Option<Target>,
    clocks: [u32; CLOCKS],
    pending: Option<Pending>,
    recovery: u16,
    effects: [Effect; 12],
    pulse: u16,
    hate: [Hate; HATE_CAPACITY],
    familiar_remaining: u32,
    friendly_hate: [[u16; 2]; 7],
    opposing_hate: Option<(Recipient, u16, u16)>,
    gravity: u16,
    dot: u8,
    dot_power: u8,
    dot_ticks: u16,
    stat_ticks: [u16; 8],
    stat_power: [u8; 8],
    wyvern_xp: u16,
    benefits: [Benefit; BENEFIT_COUNT],
    regen_phase: u16,
}
impl Default for State {
    fn default() -> Self {
        Self {
            kind: None,
            owner: None,
            generation: 0,
            definition: None,
            level: 0,
            hp: 0,
            mp: 0,
            tp: 0,
            scene: 0,
            population: 0,
            source_actor: 0,
            native: None,
            lifetime: 0,
            position: Vec3::ZERO,
            heading: 0.,
            placed: false,
            order: Order::Follow,
            target: None,
            clocks: [0; CLOCKS],
            pending: None,
            recovery: 0,
            effects: [Effect::default(); 12],
            pulse: 0,
            hate: [Hate::default(); HATE_CAPACITY],
            familiar_remaining: 0,
            friendly_hate: [[0; 2]; 7],
            opposing_hate: None,
            gravity: 0,
            dot: 0,
            dot_power: 0,
            dot_ticks: 0,
            stat_ticks: [0; 8],
            stat_power: [0; 8],
            wyvern_xp: 0,
            benefits: [Benefit::default(); BENEFIT_COUNT],
            regen_phase: 0,
        }
    }
}
/// The highest level a pet definition describes.
pub const MAX_PET_LEVEL: u8 = 75;
fn definition_caps(
    d: Definition,
    level: u8,
    native: Option<EnemyReference>,
) -> Result<Caps, String> {
    if !(1..=MAX_PET_LEVEL).contains(&level) {
        return Err("Invalid pet level".into());
    }
    if d.kind == Kind::Charmed {
        let n =
            crate::enemies::builtin()?.resolve(native.ok_or("Charmed pet lacks native enemy")?)?;
        if n.level != level {
            return Err("Charm source level mismatch".into());
        }
        Ok(Caps {
            hp: n.hp,
            mp: 0,
            tp: 3000,
        })
    } else if native.is_some() {
        Err("Called pet unexpectedly retains a native enemy".into())
    } else {
        Ok(Caps {
            hp: d.hp + d.hp_growth * u16::from(level - 1),
            mp: d.mp + d.mp_growth * u16::from(level - 1),
            tp: 3000,
        })
    }
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn present(self) -> bool {
        self.kind.is_some()
    }
    pub fn alive(self) -> bool {
        self.present() && self.hp > 0
    }
    pub fn kind(self) -> Option<Kind> {
        self.kind
    }
    pub fn owner(self) -> Option<Owner> {
        self.owner
    }
    pub fn generation(self) -> u32 {
        self.generation
    }
    pub fn profile(self) -> Result<Definition, String> {
        resolve(self.definition.ok_or("Absent pet has no profile")?)
    }
    pub fn profile_reference(self) -> Option<ProfileReference> {
        self.definition
    }
    pub fn caps(self) -> Caps {
        let mut cap = familiar_caps(self.base_caps(), self.familiar_remaining > 0);
        cap.hp =
            ((u32::from(cap.hp) * (100 + u32::from(self.growth_percent()))) / 100).min(9999) as u16;
        cap
    }
    fn base_caps(self) -> Caps {
        self.profile()
            .and_then(|d| definition_caps(d, self.level, self.native))
            .unwrap_or(Caps {
                hp: 0,
                mp: 0,
                tp: 3000,
            })
    }
    pub fn revision_four_used(self) -> bool {
        self.wyvern_xp > 0
            || self.regen_phase > 0
            || self.benefits.iter().any(|b| b.spell.is_some())
    }
    pub fn wyvern_xp(self) -> u16 {
        self.wyvern_xp
    }
    pub fn growth_tier(self) -> u8 {
        (self.wyvern_xp / 200) as u8
    }
    pub fn growth_percent(self) -> u16 {
        u16::from(self.growth_tier()) * 5
    }
    /// Only authority-proven ordinary combat awards may call this method.
    /// Merit diversion still qualifies; admission never heals current HP.
    pub fn award_wyvern_xp(&mut self, xp: u32) -> u16 {
        if !self.alive() || self.kind != Some(Kind::Wyvern) || self.owner != Some(Owner::Player) {
            return 0;
        }
        let before = self.wyvern_xp;
        self.wyvern_xp = (u32::from(before).saturating_add(xp)).min(1000) as u16;
        self.wyvern_xp - before
    }
    pub fn clear_wyvern_growth(&mut self) -> bool {
        let changed = self.wyvern_xp != 0;
        self.wyvern_xp = 0;
        self.hp = self.hp.min(self.caps().hp);
        changed
    }
    pub fn benefits(self) -> [Benefit; BENEFIT_COUNT] {
        self.benefits
    }
    pub fn benefit(self, spell: crate::spellbook::Spell) -> Benefit {
        benefit_slot(spell).map_or(Benefit::default(), |i| self.benefits[i])
    }
    pub fn apply_benefit(&mut self, b: Benefit) -> bool {
        let Some(slot) = b.spell.and_then(benefit_slot) else {
            return false;
        };
        let old = self.benefits[slot];
        if !self.alive()
            || !benefit_valid(b, slot)
            || benefit_power(b) < benefit_power(old)
            || benefit_power(b) == benefit_power(old)
                && b.remaining <= old.remaining
                && b.pool <= old.pool
        {
            return false;
        }
        self.benefits[slot] = b;
        if slot == 4 && self.regen_phase == 0 {
            self.regen_phase = 180;
        }
        true
    }
    pub fn clear_benefits(&mut self) {
        self.benefits = [Benefit::default(); BENEFIT_COUNT];
        self.regen_phase = 0;
    }
    /// Remove one actual spell benefit in stable family order. Dependent
    /// Stoneskin absorption belongs to its own slot; unrelated Regen work
    /// retains its exact phase rather than being cleared and reapplied.
    pub fn dispel_benefit(&mut self) -> Option<crate::spellbook::Spell> {
        let i = self
            .benefits
            .iter()
            .position(|benefit| benefit.spell.is_some())?;
        let spell = self.benefits[i].spell;
        self.benefits[i] = Benefit::default();
        if i == 4 {
            self.regen_phase = 0;
        }
        spell
    }
    pub fn regen_phase(self) -> u16 {
        self.regen_phase
    }
    pub fn protect_bonus(self) -> u16 {
        benefit_power(self.benefits[0])
    }
    pub fn shell_power(self) -> u16 {
        benefit_power(self.benefits[1])
    }
    pub fn haste_percent(self) -> u16 {
        benefit_power(self.benefits[2])
    }
    pub fn melee_cycle(self, base: u16) -> u16 {
        ((u32::from(base) * u32::from(100u16.saturating_sub(self.haste_percent()))) / 100).max(1)
            as u16
    }
    pub fn magical_damage(self, amount: u16) -> u16 {
        ((u32::from(amount) * u32::from(1024u16.saturating_sub(self.shell_power()))) / 1024) as u16
    }
    pub fn absorb_damage(&mut self, amount: u16) -> u16 {
        let absorbed = amount.min(self.benefits[3].pool);
        self.benefits[3].pool -= absorbed;
        if self.benefits[3].pool == 0 {
            self.benefits[3] = Benefit::default();
        }
        amount - absorbed
    }
    pub fn familiar_remaining(self) -> u32 {
        self.familiar_remaining
    }
    pub fn gravity_remaining(self) -> u16 {
        self.gravity
    }
    pub fn movement_percent(self) -> u16 {
        if self.gravity > 0 {
            50
        } else {
            100
        }
    }
    pub fn apply_gravity(&mut self, ticks: u16) -> bool {
        if !self.alive()
            || !self.placed
            || ticks == 0
            || ticks > MAX_GRAVITY
            || ticks <= self.gravity
        {
            return false;
        }
        self.gravity = ticks;
        true
    }
    pub fn clear_gravity(&mut self) -> bool {
        let changed = self.gravity > 0;
        self.gravity = 0;
        changed
    }
    pub fn dot_spell(self) -> Option<crate::spellbook::Spell> {
        dot_definition(self.dot).map(|d| d.0)
    }
    pub fn dot_remaining(self) -> u16 {
        self.dot_ticks
    }
    pub fn apply_dot(&mut self, spell: crate::spellbook::Spell, divisor: u16) -> bool {
        let Some((kind, (_, power, duration))) = (1..=6)
            .filter_map(|kind| dot_definition(kind).map(|d| (kind, d)))
            .find(|(_, d)| {
                d.0 == spell
                    || spell == crate::spellbook::Spell::Diaga
                        && d.0 == crate::spellbook::Spell::Dia
            })
        else {
            return false;
        };
        if !self.alive() || !self.placed || !matches!(divisor, 1 | 2 | 4) || kind < self.dot {
            return false;
        }
        let ticks = duration / divisor;
        if kind == self.dot && ticks <= self.dot_ticks {
            return false;
        }
        self.dot = kind;
        self.dot_power = power;
        self.dot_ticks = ticks;
        true
    }
    pub fn incoming_physical_percent(self) -> u16 {
        match self.dot {
            1 => 110,
            3 | 5 => 115,
            _ => 100,
        }
    }
    pub fn outgoing_physical_percent(self) -> u16 {
        match self.dot {
            2 => 95,
            4 => 90,
            6 => 85,
            _ => 100,
        }
    }
    pub fn apply_stat_absorb(
        &mut self,
        stat: crate::dark_magic::Stat,
        amount: u16,
        ticks: u16,
    ) -> bool {
        let i = stat as usize;
        if !self.alive()
            || !self.placed
            || amount == 0
            || amount > 20
            || ticks == 0
            || ticks > crate::dark_magic::ABSORB_DURATION
            || amount < u16::from(self.stat_power[i])
            || amount == u16::from(self.stat_power[i]) && ticks <= self.stat_ticks[i]
        {
            return false;
        }
        self.stat_power[i] = amount as u8;
        self.stat_ticks[i] = ticks;
        true
    }
    pub fn stat_penalty(self, stat: crate::dark_magic::Stat) -> u16 {
        u16::from(self.stat_power[stat as usize])
    }
    pub fn stat_remaining(self, stat: crate::dark_magic::Stat) -> u16 {
        self.stat_ticks[stat as usize]
    }
    pub fn clear_stat_absorbs(&mut self) {
        self.stat_power = [0; 8];
        self.stat_ticks = [0; 8];
    }
    pub fn apply_fighter_modifiers(self, f: &mut crate::physical::Fighter) {
        let before = f.stats.0;
        for (i, value) in f.stats.0.iter_mut().enumerate() {
            *value = value.saturating_sub(u16::from(self.stat_power[i])).max(1);
        }
        let after = f.stats.0;
        f.attack = f.attack.saturating_sub(before[0] / 2 - after[0] / 2);
        f.defense = f.defense.saturating_sub(before[2] / 2 - after[2] / 2);
        f.accuracy = f.accuracy.saturating_sub(
            (before[1] / 2 - after[1] / 2).saturating_add(u16::from(self.stat_power[7])),
        );
        f.evasion = f.evasion.saturating_sub(
            (before[3] / 2 - after[3] / 2).saturating_add(if self.gravity > 0 { 10 } else { 0 }),
        );
        let scale = 100 + u32::from(self.growth_percent());
        f.attack = (u32::from(f.attack) * scale / 100).min(u32::from(u16::MAX)) as u16;
        f.defense = (u32::from(f.defense) * scale / 100).min(u32::from(u16::MAX)) as u16;
        f.defense = f.defense.saturating_add(self.protect_bonus());
        f.accuracy = f.accuracy.saturating_add(u16::from(self.growth_tier()) * 2);
    }
    /// The job authority admits and pays the SP before invoking this fixed
    /// modifier. Increasing the cap never grants current HP or refreshes it.
    pub fn apply_familiar(&mut self) -> bool {
        if !self.alive()
            || !matches!(self.kind, Some(Kind::Charmed | Kind::Jug))
            || self.familiar_remaining > 0
        {
            return false;
        }
        self.familiar_remaining = FAMILIAR_DURATION;
        true
    }
    pub fn clear_familiar(&mut self) -> bool {
        if self.familiar_remaining == 0 {
            return false;
        }
        self.familiar_remaining = 0;
        self.hp = self.hp.min(self.base_caps().hp);
        true
    }
    /// Fixed authored BST extension, separate from the HP modifier. The job
    /// authority must first admit the paid Familiar effect on this generation.
    pub fn extend_familiar_charm(&mut self) -> bool {
        if !self.alive() || self.kind != Some(Kind::Charmed) || self.familiar_remaining == 0 {
            return false;
        }
        let duration = self.lifetime.max(FAMILIAR_DURATION);
        if duration == self.lifetime {
            return false;
        }
        self.lifetime = duration;
        true
    }
    pub fn level(self) -> u8 {
        self.level
    }
    pub fn hp(self) -> u16 {
        self.hp
    }
    pub fn mp(self) -> u16 {
        self.mp
    }
    pub fn tp(self) -> u16 {
        self.tp
    }
    pub fn position(self) -> Vec3 {
        self.position
    }
    pub fn heading(self) -> f32 {
        self.heading
    }
    pub fn placed(self) -> bool {
        self.placed
    }
    pub fn scene(self) -> u64 {
        self.scene
    }
    pub fn population(self) -> u64 {
        self.population
    }
    pub fn source_actor(self) -> Option<u32> {
        (self.source_actor != 0).then_some(self.source_actor)
    }
    pub fn native(self) -> Option<EnemyReference> {
        self.native
    }
    pub fn lifetime(self) -> u32 {
        self.lifetime
    }
    pub fn order(self) -> Order {
        self.order
    }
    pub fn target(self) -> Option<Target> {
        self.target
    }
    pub fn pending(self) -> Option<Pending> {
        self.pending
    }
    pub fn recovery(self) -> u16 {
        self.recovery
    }
    pub fn recast(self, slot: usize) -> u32 {
        self.clocks.get(slot).copied().unwrap_or(u32::MAX)
    }
    pub fn recipient(self) -> Option<Recipient> {
        self.owner
            .map(|o| match o {
                Owner::Player => Recipient::PlayerPet {
                    generation: self.generation,
                },
                Owner::Hostile(owner) => Recipient::HostilePet {
                    owner,
                    generation: self.generation,
                },
            })
            .filter(|_| self.alive())
    }
    pub fn admits(self, r: Recipient) -> bool {
        self.recipient() == Some(r)
    }
    pub fn lease(self) -> Option<Lease> {
        Some(Lease {
            kind: self.kind?,
            owner: self.owner?,
            generation: self.generation,
            scene: self.scene,
            population: self.population,
            actor: self.source_actor,
            native: self.native,
            hp: if self.kind == Some(Kind::Wyvern) {
                self.hp.min(self.caps().hp)
            } else {
                self.hp.min(self.base_caps().hp)
            },
        })
    }
    pub fn admit(&mut self, a: Admission) -> Result<bool, String> {
        if self.present() {
            return Ok(false);
        }
        let d = resolve(a.profile)?;
        if d.kind != a.kind {
            return Err("Pet kind/profile mismatch".into());
        }
        let caps = definition_caps(d, a.level, a.native)?;
        if a.hp == 0
            || a.hp > caps.hp
            || a.mp > caps.mp
            || a.tp > caps.tp
            || a.scene == 0
            || a.population == 0
            || matches!(a.owner, Owner::Hostile(0))
            || !finite_pose(a.position, a.heading)
            || a.kind == Kind::Charmed
                && (a.source_actor == 0 || a.native.is_none() || a.lifetime == 0 || !a.placed)
            || a.kind != Kind::Charmed && (a.source_actor != 0 || a.native.is_some())
        {
            return Err("Invalid trusted pet admission".into());
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or("Pet generation exhausted; preserve save")?;
        let next = Self {
            kind: Some(a.kind),
            owner: Some(a.owner),
            generation,
            definition: Some(a.profile),
            level: a.level,
            hp: a.hp,
            mp: a.mp,
            tp: a.tp,
            scene: a.scene,
            population: a.population,
            source_actor: a.source_actor,
            native: a.native,
            lifetime: a.lifetime,
            position: if a.placed { a.position } else { Vec3::ZERO },
            heading: if a.placed { a.heading } else { 0. },
            placed: a.placed,
            clocks: self.clocks,
            ..Self::default()
        };
        next.validate()?;
        *self = next;
        Ok(true)
    }
    pub fn place(&mut self, scene: u64, population: u64, position: Vec3, heading: f32) -> bool {
        if !self.alive()
            || scene == 0
            || population == 0
            || !finite_pose(position, heading)
            || self.scene != 0 && (scene != self.scene || population != self.population)
        {
            return false;
        }
        self.scene = scene;
        self.population = population;
        self.position = position;
        self.heading = heading;
        self.placed = true;
        true
    }
    pub fn set_position(&mut self, position: Vec3, heading: f32) -> bool {
        self.placed && self.place(self.scene, self.population, position, heading)
    }
    pub fn set_order(&mut self, order: Order) -> bool {
        if !self.alive() || order == self.order {
            return false;
        }
        if order == Order::Attack && (!self.placed || self.target.is_none()) {
            return false;
        }
        self.order = order;
        if order != Order::Attack {
            self.target = None;
            self.cancel_action();
        }
        true
    }
    pub fn set_target(&mut self, target: Option<Target>) -> bool {
        if !self.alive()
            || target.is_some() && !self.placed
            || target.is_some_and(|t| {
                !valid_target(t) || self.recipient().is_some_and(|r| t == Target::Friendly(r))
            })
        {
            return false;
        }
        if self.target == target {
            return false;
        }
        self.target = target;
        self.cancel_action();
        if target.is_none() && self.order == Order::Attack {
            self.order = Order::Follow;
        }
        true
    }
    pub fn pay_clock(&mut self, slot: usize, ticks: u32) -> bool {
        let Some(n) = self.clocks.get_mut(slot) else {
            return false;
        };
        if *n != 0 || ticks == 0 || ticks > MAX_CLOCK {
            return false;
        }
        *n = ticks;
        true
    }
    #[allow(clippy::too_many_arguments)] // One atomic receipt binds the action, target, timing and exact costs.
    pub fn begin_action(
        &mut self,
        action: u16,
        target: Target,
        windup: u16,
        recovery: u16,
        mp: u16,
        tp: u16,
    ) -> bool {
        if action == 0
            || windup == 0
            || !self.alive()
            || !self.placed
            || self.pending.is_some()
            || self.recovery != 0
            || !valid_target(target)
            || mp > self.mp
            || tp > self.tp
            || self.blocked()
        {
            return false;
        }
        self.mp -= mp;
        self.tp -= tp;
        self.pending = Some(Pending {
            action,
            target,
            generation: self.generation,
            scene: self.scene,
            windup,
            remaining: windup,
            paid_mp: mp,
            paid_tp: tp,
        });
        self.recovery = recovery.max(windup);
        true
    }
    pub fn take_ready_action(&mut self) -> Option<Pending> {
        let p = self.pending.filter(|p| p.remaining == 0)?;
        self.pending = None;
        Some(p)
    }
    /// Whether a paid move, pact or cast of the pet's own holds it. Its
    /// ordinary swing and the wait for the next do not: the master's command
    /// comes before them.
    pub fn committed(self) -> bool {
        self.pending.is_some_and(|p| p.action != SWING)
    }
    /// The swing under way and its wait give way to the master's command.
    pub fn yield_swing(&mut self) {
        if !self.committed() {
            self.pending = None;
            self.recovery = 0;
        }
    }
    pub fn cancel_action(&mut self) -> bool {
        self.pending.take().is_some()
    }
    /// Pay a real nonlethal HP cost without mitigation, pools, wake or TP.
    pub fn pay_hp_cost(&mut self, amount: u16) -> bool {
        if !self.alive() || amount == 0 || amount >= self.hp {
            return false;
        }
        self.hp -= amount;
        true
    }
    pub fn receive_damage(&mut self, n: u16) -> u16 {
        if !self.alive() {
            return 0;
        }
        let amount = self.absorb_damage(n);
        let actual = amount.min(self.hp);
        self.hp -= actual;
        if actual > 0 {
            self.clear_status(Status::Sleep);
        }
        if self.hp == 0 {
            self.wyvern_xp = 0;
            self.clear_benefits();
            self.familiar_remaining = 0;
            self.friendly_hate = [[0; 2]; 7];
            self.opposing_hate = None;
            self.gravity = 0;
            self.dot = 0;
            self.dot_power = 0;
            self.dot_ticks = 0;
            self.clear_stat_absorbs();
            self.cancel_action();
            self.target = None;
            self.order = Order::Follow;
            self.effects = [Effect::default(); 12];
            self.pulse = 0;
            self.hate = [Hate::default(); HATE_CAPACITY];
        }
        actual
    }
    /// Lower PUP effective ceilings never widen a frozen profile envelope.
    pub fn heal_capped(&mut self, n: u16, cap: u16) -> u16 {
        self.heal(n.min(cap.min(self.caps().hp).saturating_sub(self.hp)))
    }
    pub fn restore_mp_capped(&mut self, n: u16, cap: u16) -> u16 {
        self.restore_mp(n.min(cap.min(self.caps().mp).saturating_sub(self.mp)))
    }
    /// Clamp only; assembly changes/travel cannot refill resources.
    pub fn clamp_caps(&mut self, caps: Caps) -> bool {
        let before = (self.hp, self.mp, self.tp);
        let envelope = self.caps();
        self.hp = self.hp.min(caps.hp.min(envelope.hp));
        self.mp = self.mp.min(caps.mp.min(envelope.mp));
        self.tp = self.tp.min(caps.tp.min(envelope.tp));
        before != (self.hp, self.mp, self.tp)
    }
    pub fn heal(&mut self, n: u16) -> u16 {
        if !self.alive() {
            return 0;
        }
        let actual = n.min(self.caps().hp - self.hp);
        self.hp += actual;
        actual
    }
    pub fn spend_mp(&mut self, n: u16) -> bool {
        if !self.alive() || n > self.mp {
            return false;
        }
        self.mp -= n;
        true
    }
    pub fn spend_tp(&mut self, n: u16) -> bool {
        if !self.alive() || n > self.tp {
            return false;
        }
        self.tp -= n;
        true
    }
    pub fn grant_tp(&mut self, n: u16) -> u16 {
        if !self.alive() {
            return 0;
        }
        let actual = n.min(3000 - self.tp);
        self.tp += actual;
        actual
    }
    pub fn restore_mp(&mut self, n: u16) -> u16 {
        if !self.alive() {
            return 0;
        }
        let actual = n.min(self.caps().mp - self.mp);
        self.mp += actual;
        actual
    }
    pub fn apply_status(&mut self, s: Status, ticks: u16, potency: u16) -> bool {
        if !self.alive() || ticks == 0 {
            return false;
        }
        let old = self.effects[s as usize];
        let next = if old.ticks == 0 || potency > old.potency {
            Effect { ticks, potency }
        } else if potency == old.potency {
            Effect {
                ticks: old.ticks.max(ticks),
                potency,
            }
        } else {
            old
        };
        self.effects[s as usize] = next;
        if s == Status::Poison && self.pulse == 0 {
            self.pulse = 180;
        }
        if matches!(s, Status::Sleep | Status::Stun | Status::Petrify) {
            self.cancel_action();
        }
        old != next
    }
    pub fn remaining(self, s: Status) -> u16 {
        self.effects[s as usize].ticks
    }
    pub fn potency(self, s: Status) -> u16 {
        self.effects[s as usize].potency
    }
    pub fn clear_poison(&mut self) -> bool {
        self.clear_status(Status::Poison)
    }
    pub fn clear_status(&mut self, s: Status) -> bool {
        let changed = self.effects[s as usize] != Effect::default();
        self.effects[s as usize] = Effect::default();
        if s == Status::Poison {
            self.pulse = 0;
        }
        changed
    }
    pub fn blocked(self) -> bool {
        [Status::Sleep, Status::Stun, Status::Petrify]
            .into_iter()
            .any(|s| self.remaining(s) > 0)
    }
    pub fn enmity_claim(&mut self, target: u32, ce: u16, ve: u16) -> Result<(), String> {
        if !self.alive() || !self.placed || target == 0 {
            return Err("Pet enmity requires its living placed source".into());
        }
        let index = self
            .hate
            .iter()
            .position(|h| h.target == target)
            .or_else(|| self.hate.iter().position(|h| h.target == 0))
            .ok_or("Pet hate capacity exhausted")?;
        let h = &mut self.hate[index];
        h.target = target;
        h.ce = h.ce.saturating_add(ce).min(10000);
        h.ve = h.ve.saturating_add(ve).min(10000);
        self.hate.sort_by_key(|h| (h.target == 0, h.target));
        Ok(())
    }
    pub fn enmity_damage(&mut self, target: u32, hp: u16) -> Result<(), String> {
        if hp == 0 {
            return Ok(());
        }
        self.enmity_claim(target, hp.saturating_mul(2), hp.saturating_mul(6))
    }
    pub fn enmity_entry(self, target: u32) -> Option<(u16, u16)> {
        self.hate
            .into_iter()
            .find(|h| h.target == target && target != 0)
            .map(|h| (h.ce, h.ve))
    }
    pub fn enmity_space(self, target: u32) -> Result<(u16, u16), String> {
        if !self.alive() || !self.placed || target == 0 {
            return Err("Pet threat requires a living placed source".into());
        }
        if let Some(h) = self.enmity_entry(target) {
            return Ok((10000 - h.0, 10000 - h.1));
        }
        if self.hate.iter().any(|h| h.target == 0) {
            Ok((10000, 10000))
        } else {
            Err("Pet hate capacity exhausted".into())
        }
    }
    pub fn set_enmity(&mut self, target: u32, ce: u16, ve: u16) -> Result<bool, String> {
        if !self.alive() || !self.placed || target == 0 {
            return Err("Pet threat requires a living placed source".into());
        }
        if ce > 10000 || ve > 10000 {
            return Err("Pet threat exceeds bounded policy".into());
        }
        let old = self.enmity_entry(target).unwrap_or((0, 0));
        if ce == 0 && ve == 0 {
            if let Some(h) = self.hate.iter_mut().find(|h| h.target == target) {
                *h = Hate::default();
            }
        } else {
            let at = self
                .hate
                .iter()
                .position(|h| h.target == target)
                .or_else(|| self.hate.iter().position(|h| h.target == 0))
                .ok_or("Pet hate capacity exhausted")?;
            self.hate[at] = Hate { target, ce, ve };
        }
        self.hate.sort_by_key(|h| (h.target == 0, h.target));
        Ok(old != (ce, ve))
    }
    fn recipient_allowed(self, r: Recipient) -> bool {
        match (self.owner, r) {
            (Some(Owner::Hostile(_)), Recipient::Player | Recipient::Companion(_)) => true,
            (Some(Owner::Hostile(_)), Recipient::PlayerPet { generation }) => generation > 0,
            (Some(Owner::Player), Recipient::HostilePet { owner, generation }) => {
                owner > 0 && generation > 0
            }
            _ => false,
        }
    }
    pub fn recipient_entry(self, r: Recipient) -> Option<(u16, u16)> {
        if !self.recipient_allowed(r) {
            return None;
        }
        let entry = match r {
            Recipient::Player => self.friendly_hate[0],
            Recipient::Companion(m) => self.friendly_hate[m as usize],
            _ => {
                let (other, ce, ve) = self.opposing_hate?;
                if other != r {
                    return None;
                }
                [ce, ve]
            }
        };
        (entry != [0, 0]).then_some((entry[0], entry[1]))
    }
    pub fn recipient_space(self, r: Recipient) -> Result<(u16, u16), String> {
        if !self.alive() || !self.placed || !self.recipient_allowed(r) {
            return Err("Pet threat recipient has invalid source/owner".into());
        }
        if matches!(
            r,
            Recipient::PlayerPet { .. } | Recipient::HostilePet { .. }
        ) && self.opposing_hate.is_some_and(|(other, _, _)| other != r)
        {
            return Err("Opposing pet generation must be retired before replacement".into());
        }
        let (ce, ve) = self.recipient_entry(r).unwrap_or((0, 0));
        Ok((10000 - ce, 10000 - ve))
    }
    pub fn set_recipient_enmity(&mut self, r: Recipient, ce: u16, ve: u16) -> Result<bool, String> {
        self.recipient_space(r)?;
        if ce > 10000 || ve > 10000 {
            return Err("Pet recipient threat exceeds bounded policy".into());
        }
        let previous = self.recipient_entry(r).unwrap_or((0, 0));
        match r {
            Recipient::Player => self.friendly_hate[0] = [ce, ve],
            Recipient::Companion(m) => self.friendly_hate[m as usize] = [ce, ve],
            _ => {
                self.opposing_hate = if ce == 0 && ve == 0 {
                    None
                } else {
                    Some((r, ce, ve))
                }
            }
        }
        Ok(previous != (ce, ve))
    }
    pub fn enmity_recipient(&mut self, r: Recipient, ce: u16, ve: u16) -> Result<(), String> {
        let (room_ce, room_ve) = self.recipient_space(r)?;
        let old = self.recipient_entry(r).unwrap_or((0, 0));
        self.set_recipient_enmity(r, old.0 + ce.min(room_ce), old.1 + ve.min(room_ve))?;
        Ok(())
    }
    pub fn recipient_victim(self, candidates: &[Recipient]) -> Option<Recipient> {
        let mut winner = None;
        let mut best = 0u32;
        for r in candidates {
            if let Some((ce, ve)) = self.recipient_entry(*r) {
                let score = u32::from(ce) + u32::from(ve);
                if score > best {
                    best = score;
                    winner = Some(*r);
                }
            }
        }
        winner
    }
    pub fn recipient_hurt(&mut self, r: Recipient, hp: u16) {
        self.recipient_hurt_with_cap(r, hp, self.caps().hp);
    }
    pub fn recipient_hurt_with_cap(&mut self, r: Recipient, hp: u16, max_hp: u16) {
        let Some((ce, ve)) = self.recipient_entry(r) else {
            return;
        };
        let loss = (u32::from(hp) * 1800 / u32::from(max_hp.max(1))).min(10000) as u16;
        let _ = self.set_recipient_enmity(r, ce.saturating_sub(loss), ve);
    }
    pub fn retain_recipients(&mut self, recipients: &[Recipient]) {
        if !recipients.contains(&Recipient::Player) {
            self.friendly_hate[0] = [0, 0];
        }
        for m in Member::ALL {
            if !recipients.contains(&Recipient::Companion(m)) {
                self.friendly_hate[m as usize] = [0, 0];
            }
        }
        if self
            .opposing_hate
            .is_some_and(|(r, _, _)| !recipients.contains(&r))
        {
            self.opposing_hate = None;
        }
    }
    fn typed_threat(self) -> bool {
        self.friendly_hate.iter().any(|h| *h != [0, 0]) || self.opposing_hate.is_some()
    }
    pub fn enmity_hurt(&mut self, target: u32, hp: u16) {
        let cap = self.caps().hp.max(1);
        if let Some(h) = self
            .hate
            .iter_mut()
            .find(|h| h.target == target && target != 0)
        {
            h.ce =
                h.ce.saturating_sub((1800 * u32::from(hp) / u32::from(cap)).min(10000) as u16);
        }
    }
    pub fn enmity_score(self, target: u32) -> u32 {
        self.hate
            .iter()
            .find(|h| h.target == target && target != 0)
            .map_or(0, |h| u32::from(h.ce) + u32::from(h.ve))
    }
    pub fn enmity_targets(self) -> impl Iterator<Item = u32> {
        self.hate
            .into_iter()
            .filter(|h| h.target != 0)
            .map(|h| h.target)
    }
    pub fn retain_enemies(&mut self, ids: &[u32]) {
        for h in &mut self.hate {
            if !ids.contains(&h.target) {
                *h = Hate::default();
            }
        }
        self.hate.sort_by_key(|h| (h.target == 0, h.target));
        if self
            .target
            .is_some_and(|t| matches!(t,Target::Enemy(id)if !ids.contains(&id)))
        {
            self.set_target(None);
        }
    }
    pub fn tick(&mut self) -> Tick {
        // Recipient-relative phase is authored; a copied source's remaining
        // duration is exact, but its global native pulse phase is not copied.
        let regen_power = benefit_power(self.benefits[4]);
        let regen_due = if regen_power > 0 && self.alive() {
            self.regen_phase = self.regen_phase.saturating_sub(1);
            self.regen_phase == 0
        } else {
            false
        };
        for b in &mut self.benefits {
            b.remaining = b.remaining.saturating_sub(1);
            if b.remaining == 0 {
                *b = Benefit::default();
            }
        }
        if self.benefits[4].spell.is_none() {
            self.regen_phase = 0;
        } else if regen_due {
            self.regen_phase = 180;
        }
        self.gravity = self.gravity.saturating_sub(1);
        for (i, n) in self.stat_ticks.iter_mut().enumerate() {
            *n = n.saturating_sub(1);
            if *n == 0 {
                self.stat_power[i] = 0;
            }
        }
        for n in &mut self.clocks {
            *n = n.saturating_sub(1);
        }
        self.recovery = self.recovery.saturating_sub(1);
        if self.familiar_remaining == 1 {
            self.clear_familiar();
        } else {
            self.familiar_remaining = self.familiar_remaining.saturating_sub(1);
        }
        for h in &mut self.hate {
            h.ve = h.ve.saturating_sub(1);
        }
        for h in &mut self.friendly_hate {
            h[1] = h[1].saturating_sub(1);
        }
        if let Some((r, ce, ve)) = self.opposing_hate {
            let ve = ve.saturating_sub(1);
            self.opposing_hate = if ce == 0 && ve == 0 {
                None
            } else {
                Some((r, ce, ve))
            };
        }
        if !self.alive() {
            return Tick::default();
        }
        let mut out = Tick::default();
        if self.lifetime > 0 {
            self.lifetime -= 1;
            out.expired = self.lifetime == 0;
        }
        let poisoned = self.remaining(Status::Poison) > 0;
        let poison_power = self.potency(Status::Poison);
        for e in &mut self.effects {
            e.ticks = e.ticks.saturating_sub(1);
            if e.ticks == 0 {
                e.potency = 0;
            }
        }
        if poisoned {
            self.pulse = self.pulse.saturating_sub(1);
            if self.pulse == 0 {
                out.poison = self.receive_damage(poison_power);
                self.pulse = if self.alive() && self.remaining(Status::Poison) > 0 {
                    180
                } else {
                    0
                };
            }
        }
        if self.remaining(Status::Poison) == 0 {
            self.pulse = 0;
        }
        if self.dot_ticks > 0 {
            self.dot_ticks -= 1;
            if self.dot_ticks.is_multiple_of(180) {
                out.dot = self.receive_damage(u16::from(self.dot_power));
            }
            if self.dot_ticks == 0 {
                self.dot = 0;
                self.dot_power = 0;
            }
        }
        if regen_due && !out.expired && self.alive() {
            out.regen = self.heal(regen_power);
        }
        out.died = self.hp == 0;
        if out.expired || out.died {
            self.cancel_action();
            self.target = None;
            self.order = Order::Follow;
        } else if !self.blocked() {
            if let Some(p) = &mut self.pending {
                p.remaining = p.remaining.saturating_sub(1);
                out.action_ready = p.remaining == 0;
            }
        }
        out
    }
    /// Return the source lease before clearing it; runtime settles native
    /// recovery/respawn without rewards. Paid clocks and generation remain.
    pub fn retire(&mut self) -> Option<Lease> {
        let lease = self.lease();
        let clocks = self.clocks;
        let generation = self.generation;
        *self = Self {
            clocks,
            generation,
            ..Self::default()
        };
        lease
    }
    pub fn release(&mut self) -> Option<Lease> {
        self.retire()
    }
    pub fn arrive(&mut self) -> Option<Lease> {
        self.clear_wyvern_growth();
        self.arrive_local()
    }
    /// Same-scene transport clears world bindings without first reducing the
    /// growth cap; restoring XP after a clamp would permanently lose real HP.
    pub fn arrive_local(&mut self) -> Option<Lease> {
        self.clear_familiar();
        if self.kind == Some(Kind::Charmed) {
            return self.retire();
        }
        if self.present() {
            self.scene = 0;
            self.population = 0;
            self.position = Vec3::ZERO;
            self.heading = 0.;
            self.placed = false;
            self.target = None;
            self.order = Order::Follow;
            self.cancel_action();
            self.hate = [Hate::default(); HATE_CAPACITY];
            self.friendly_hate = [[0; 2]; 7];
            self.opposing_hate = None;
        }
        None
    }
    pub fn validate(self) -> Result<(), String> {
        if self.clocks.iter().any(|n| *n > MAX_CLOCK) || self.lifetime > MAX_LIFETIME {
            return Err("Pet paid timer exceeds the shared bounded policy".into());
        }
        if !self.present() {
            let expected = Self {
                generation: self.generation,
                clocks: self.clocks,
                ..Self::default()
            };
            return if self == expected {
                Ok(())
            } else {
                Err("Empty pet retains actor state".into())
            };
        }
        if (self.benefits[4].spell.is_some() && !(1..=180).contains(&self.regen_phase))
            || self.benefits[4].spell.is_none() && self.regen_phase != 0
        {
            return Err("Invalid recipient-relative pet Regen phase".into());
        }
        let kind = self.kind.unwrap();
        let owner = self.owner.ok_or("Pet has no owner")?;
        let d = self.profile()?;
        definition_caps(d, self.level, self.native)?;
        let cap = self.caps();
        if self.wyvern_xp > 1000
            || self.wyvern_xp > 0
                && (kind != Kind::Wyvern || !self.alive() || owner != Owner::Player)
            || self
                .benefits
                .into_iter()
                .enumerate()
                .any(|(i, b)| !benefit_valid(b, i) || b.spell.is_some() && !self.alive())
        {
            return Err("Invalid PET1 growth or copied benefit".into());
        }
        if d.kind != kind
            || self.generation == 0
            || matches!(owner, Owner::Hostile(0))
            || self.hp > cap.hp
            || self.mp > cap.mp
            || self.tp > cap.tp
            || self.gravity > MAX_GRAVITY
            || self.gravity > 0 && !self.alive()
            || self.dot > 0 && !self.alive()
            || self.familiar_remaining > FAMILIAR_DURATION
            || self.familiar_remaining > 0
                && (!self.alive() || !matches!(kind, Kind::Charmed | Kind::Jug))
            || !finite_pose(self.position, self.heading)
            || (self.scene == 0) != (self.population == 0)
            || self.placed && self.scene == 0
            || !self.placed && (self.position != Vec3::ZERO || self.heading != 0.)
            || kind == Kind::Charmed
                && (self.source_actor == 0
                    || self.native.is_none()
                    || self.scene == 0
                    || !self.placed
                    || self.lifetime == 0)
            || kind == Kind::Jug && self.lifetime == 0
            || kind != Kind::Charmed && (self.source_actor != 0 || self.native.is_some())
            || self.order == Order::Attack && (!self.placed || self.target.is_none())
            || self.target.is_some() && !self.placed
            || self.target.is_some_and(|t| {
                !valid_target(t) || self.recipient().is_some_and(|r| t == Target::Friendly(r))
            })
            || self.pulse > 180
            || self.remaining(Status::Poison) == 0 && self.pulse != 0
            || self.effects.iter().any(|e| e.ticks == 0 && e.potency != 0)
        {
            return Err("Invalid pet actor/source/resources/pose".into());
        }
        let mut ended = false;
        if self.dot == 0 && (self.dot_ticks != 0 || self.dot_power != 0)
            || self.dot > 0
                && dot_definition(self.dot).is_none_or(|(_, power, duration)| {
                    self.dot_ticks == 0 || self.dot_ticks > duration || self.dot_power != power
                })
        {
            return Err("Invalid distinct pet Dia/Bio effect".into());
        }
        for i in 0..8 {
            if self.stat_power[i] > 20
                || self.stat_ticks[i] > crate::dark_magic::ABSORB_DURATION
                || (self.stat_power[i] == 0) != (self.stat_ticks[i] == 0)
                || self.stat_power[i] > 0 && !self.alive()
            {
                return Err("Invalid bounded pet stat Absorb".into());
            }
        }
        if self.typed_threat() && (!self.alive() || !self.placed)
            || self.friendly_hate.iter().flatten().any(|n| *n > 10000)
            || self.friendly_hate.iter().any(|h| *h != [0, 0])
                && !matches!(owner, Owner::Hostile(_))
            || self.opposing_hate.is_some_and(|(r, ce, ve)| {
                !self.recipient_allowed(r) || ce > 10000 || ve > 10000 || ce == 0 && ve == 0
            })
        {
            return Err("Invalid independent pet recipient threat".into());
        }
        let mut previous = 0;
        for h in self.hate {
            if h.target == 0 {
                ended = true;
                if h != Hate::default() {
                    return Err("Noncanonical empty pet hate".into());
                }
            } else if ended
                || h.target <= previous
                || h.ce > 10000
                || h.ve > 10000
                || !self.alive()
                || !self.placed
            {
                return Err("Invalid pet hate membership".into());
            }
            previous = h.target;
        }
        if let Some(p) = self.pending {
            if p.action == 0
                || p.generation != self.generation
                || p.scene != self.scene
                || p.scene == 0
                || p.windup == 0
                || p.remaining > p.windup
                || p.remaining > self.recovery
                || self.blocked()
                || p.paid_mp > cap.mp
                || p.paid_tp > 3000
                || !valid_target(p.target)
                || !self.alive()
                || !self.placed
            {
                return Err("Invalid generation-bound paid pet action".into());
            }
        }
        if !self.alive()
            && (self.target.is_some()
                || self.pending.is_some()
                || self.effects.iter().any(|e| e.ticks > 0))
        {
            return Err("Dead pet retains live actions or effects".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; STATE_SIZE] {
        let mut b = [0; STATE_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PET1");
        let familiar = self.familiar_remaining > 0;
        let wyvern = self.revision_four_used();
        let threat = self.typed_threat()
            || self.gravity > 0
            || self.dot > 0
            || self.stat_power.iter().any(|p| *p > 0);
        put32(
            &mut b,
            4,
            if wyvern {
                4
            } else if threat {
                3
            } else if familiar {
                2
            } else {
                1
            },
        );
        put64(
            &mut b,
            8,
            if wyvern {
                wyvern_identity()
            } else if threat {
                threat_identity()
            } else if familiar {
                familiar_identity()
            } else {
                identity()
            },
        );
        b[16] = self.kind.map_or(0, |k| k as u8);
        b[17] = match self.owner {
            None => 0,
            Some(Owner::Player) => 1,
            Some(Owner::Hostile(_)) => 2,
        };
        b[18] = self.order as u8;
        b[19] = self.level;
        put32(&mut b, 20, self.generation);
        if let Some(d) = self.definition {
            put16(&mut b, 24, d.id);
            put16(&mut b, 26, d.revision);
            put64(&mut b, 32, d.fingerprint);
        }
        b[28] = u8::from(self.placed);
        put32(
            &mut b,
            40,
            match self.owner {
                Some(Owner::Hostile(id)) => id,
                _ => 0,
            },
        );
        put32(&mut b, 44, self.source_actor);
        put64(&mut b, 48, self.scene);
        put64(&mut b, 56, self.population);
        if let Some(r) = self.native {
            b[64..80].copy_from_slice(&r.encode());
        }
        put16(&mut b, 80, self.hp);
        put16(&mut b, 82, self.mp);
        put16(&mut b, 84, self.tp);
        put32(&mut b, 88, self.lifetime);
        for (i, n) in [
            self.position.x,
            self.position.y,
            self.position.z,
            self.heading,
        ]
        .into_iter()
        .enumerate()
        {
            put32(&mut b, 92 + i * 4, n.to_bits());
        }
        if let Some(t) = self.target {
            encode_target(t, &mut b[112..128]);
        }
        for (i, n) in self.clocks.into_iter().enumerate() {
            put32(&mut b, 128 + i * 4, n);
        }
        if let Some(p) = self.pending {
            put16(&mut b, 160, p.action);
            put16(&mut b, 162, p.windup);
            put16(&mut b, 164, p.remaining);
            put16(&mut b, 166, p.paid_mp);
            put16(&mut b, 168, p.paid_tp);
            put32(&mut b, 172, p.generation);
            put64(&mut b, 176, p.scene);
            encode_target(p.target, &mut b[184..200]);
        }
        put16(&mut b, 200, self.recovery);
        put16(&mut b, 202, self.pulse);
        for (i, e) in self.effects.into_iter().enumerate() {
            put16(&mut b, 208 + i * 4, e.ticks);
            put16(&mut b, 210 + i * 4, e.potency);
        }
        for (i, h) in self.hate.into_iter().enumerate() {
            let at = 256 + i * 16;
            put32(&mut b, at, h.target);
            put16(&mut b, at + 4, h.ce);
            put16(&mut b, at + 6, h.ve);
        }
        if wyvern {
            let mut ext = [0u8; 88];
            ext[..4].copy_from_slice(b"WYV1");
            put16(&mut ext, 4, self.wyvern_xp);
            put16(&mut ext, 6, self.regen_phase);
            for (i, effect) in self.benefits.into_iter().enumerate() {
                let at = 8 + i * 8;
                put16(&mut ext, at, effect.spell.map_or(0, |s| s as u16));
                put32(&mut ext, at + 2, effect.remaining);
                put16(&mut ext, at + 6, effect.pool);
            }
            for i in 0..11 {
                b[264 + i * 16..272 + i * 16].copy_from_slice(&ext[i * 8..i * 8 + 8]);
            }
        }
        put32(&mut b, 432, self.familiar_remaining);
        for (i, [ce, ve]) in self.friendly_hate.into_iter().enumerate() {
            put16(&mut b, 436 + i * 4, ce);
            put16(&mut b, 438 + i * 4, ve);
        }
        if let Some((r, ce, ve)) = self.opposing_hate {
            encode_recipient(r, &mut b[464..476]);
            put16(&mut b, 476, ce);
            put16(&mut b, 478, ve);
        }
        b[480] = self.dot;
        b[481] = self.dot_power;
        put16(&mut b, 482, self.dot_ticks);
        put16(&mut b, 484, self.gravity);
        for i in 0..8 {
            put16(&mut b, 486 + i * 3, self.stat_ticks[i]);
            b[488 + i * 3] = self.stat_power[i];
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != STATE_SIZE {
            return Err("Unknown PET1 actor extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        let revision = get32(b, 4);
        if &b[..4] != b"PET1"
            || !matches!(revision, 1..=4)
            || get64(b, 8)
                != if revision == 4 {
                    wyvern_identity()
                } else if revision == 3 {
                    threat_identity()
                } else if revision == 2 {
                    familiar_identity()
                } else {
                    identity()
                }
        {
            return Err("Unknown PET1 actor policy/revision".into());
        }
        let mut s = Self {
            kind: if b[16] == 0 {
                None
            } else {
                Some(Kind::decode(b[16])?)
            },
            owner: match b[17] {
                0 => None,
                1 => Some(Owner::Player),
                2 => Some(Owner::Hostile(get32(b, 40))),
                _ => return Err("Unknown pet owner".into()),
            },
            order: Order::decode(b[18])?,
            level: b[19],
            generation: get32(b, 20),
            definition: if get16(b, 24) == 0 {
                None
            } else {
                Some(ProfileReference {
                    id: get16(b, 24),
                    revision: get16(b, 26),
                    fingerprint: get64(b, 32),
                })
            },
            placed: b[28] == 1,
            scene: get64(b, 48),
            population: get64(b, 56),
            source_actor: get32(b, 44),
            native: EnemyReference::decode(&b[64..80])?,
            hp: get16(b, 80),
            mp: get16(b, 82),
            tp: get16(b, 84),
            lifetime: get32(b, 88),
            position: Vec3::new(
                f32::from_bits(get32(b, 92)),
                f32::from_bits(get32(b, 96)),
                f32::from_bits(get32(b, 100)),
            ),
            heading: f32::from_bits(get32(b, 104)),
            target: decode_target(&b[112..128])?,
            recovery: get16(b, 200),
            pulse: get16(b, 202),
            familiar_remaining: if revision >= 2 { get32(b, 432) } else { 0 },
            ..Self::default()
        };
        for (i, n) in s.clocks.iter_mut().enumerate() {
            *n = get32(b, 128 + i * 4);
        }
        if get16(b, 160) != 0 {
            s.pending = Some(Pending {
                action: get16(b, 160),
                windup: get16(b, 162),
                remaining: get16(b, 164),
                paid_mp: get16(b, 166),
                paid_tp: get16(b, 168),
                generation: get32(b, 172),
                scene: get64(b, 176),
                target: decode_target(&b[184..200])?.ok_or("Paid pet action lacks target")?,
            });
        }
        for (i, e) in s.effects.iter_mut().enumerate() {
            *e = Effect {
                ticks: get16(b, 208 + i * 4),
                potency: get16(b, 210 + i * 4),
            };
        }
        for (i, h) in s.hate.iter_mut().enumerate() {
            let at = 256 + i * 16;
            *h = Hate {
                target: get32(b, at),
                ce: get16(b, at + 4),
                ve: get16(b, at + 6),
            };
        }
        if revision >= 3 {
            s.gravity = get16(b, 484);
            s.dot = b[480];
            s.dot_power = b[481];
            s.dot_ticks = get16(b, 482);
            for i in 0..8 {
                s.stat_ticks[i] = get16(b, 486 + i * 3);
                s.stat_power[i] = b[488 + i * 3];
            }
            for (i, h) in s.friendly_hate.iter_mut().enumerate() {
                *h = [get16(b, 436 + i * 4), get16(b, 438 + i * 4)];
            }
            if b[464] != 0 {
                s.opposing_hate = Some((
                    decode_recipient(&b[464..476])?,
                    get16(b, 476),
                    get16(b, 478),
                ));
            }
        }
        if revision == 4 {
            let mut ext = [0u8; 88];
            for i in 0..11 {
                ext[i * 8..i * 8 + 8].copy_from_slice(&b[264 + i * 16..272 + i * 16]);
            }
            if &ext[..4] != b"WYV1" {
                return Err("Unknown PET1 growth/benefit extension".into());
            }
            s.wyvern_xp = get16(&ext, 4);
            s.regen_phase = get16(&ext, 6);
            for (i, effect) in s.benefits.iter_mut().enumerate() {
                let at = 8 + i * 8;
                *effect = Benefit {
                    spell: if get16(&ext, at) == 0 {
                        None
                    } else {
                        Some(crate::spellbook::Spell::decode(get16(&ext, at))?)
                    },
                    remaining: get32(&ext, at + 2),
                    pool: get16(&ext, at + 6),
                };
            }
        }
        s.validate()?;
        if s.encode() != b {
            return Err("Noncanonical PET1 actor padding/flags".into());
        }
        Ok(s)
    }
}
fn dot_definition(kind: u8) -> Option<(crate::spellbook::Spell, u8, u16)> {
    use crate::spellbook::Spell;
    match kind {
        1 => Some((Spell::Dia, 1, 3600)),
        2 => Some((Spell::Bio, 1, 7200)),
        3 => Some((Spell::DiaII, 2, 7200)),
        4 => Some((Spell::BioII, 3, 7200)),
        5 => Some((Spell::DiaIII, 5, 7200)),
        6 => Some((Spell::BioIII, 15, 10800)),
        _ => None,
    }
}
fn familiar_caps(mut caps: Caps, active: bool) -> Caps {
    if active {
        caps.hp =
            (u32::from(caps.hp) * 110 / 100).min(u32::from(crate::resources::MAX_RESOURCE)) as u16;
    }
    caps
}
fn finite_pose(p: Vec3, h: f32) -> bool {
    p.is_finite()
        && h.is_finite()
        && p.abs().max_element() <= 1_000_000.
        && h.abs() <= std::f32::consts::TAU * 1000.
}
fn valid_recipient(r: Recipient) -> bool {
    match r {
        Recipient::Player | Recipient::Companion(_) => true,
        Recipient::PlayerPet { generation } => generation != 0,
        Recipient::HostilePet { owner, generation } => owner != 0 && generation != 0,
    }
}
fn valid_target(t: Target) -> bool {
    match t {
        Target::Enemy(id) => id != 0,
        Target::Friendly(r) => valid_recipient(r),
    }
}
fn encode_target(t: Target, b: &mut [u8]) {
    match t {
        Target::Enemy(id) => {
            b[0] = 1;
            put32(b, 4, id);
        }
        Target::Friendly(r) => {
            b[0] = 2;
            encode_recipient(r, &mut b[1..]);
        }
    }
}
fn decode_target(b: &[u8]) -> Result<Option<Target>, String> {
    match b[0] {
        0 => {
            if b.iter().all(|n| *n == 0) {
                Ok(None)
            } else {
                Err("Invalid empty pet target".into())
            }
        }
        1 => {
            let t = Target::Enemy(get32(b, 4));
            if valid_target(t) {
                Ok(Some(t))
            } else {
                Err("Invalid enemy pet target".into())
            }
        }
        2 => Ok(Some(Target::Friendly(decode_recipient(&b[1..])?))),
        _ => Err("Unknown typed pet target".into()),
    }
}
fn encode_recipient(r: Recipient, b: &mut [u8]) {
    match r {
        Recipient::Player => b[0] = 1,
        Recipient::Companion(m) => {
            b[0] = 2;
            b[1] = m as u8;
        }
        Recipient::PlayerPet { generation } => {
            b[0] = 3;
            put32(b, 3, generation);
        }
        Recipient::HostilePet { owner, generation } => {
            b[0] = 4;
            put32(b, 3, owner);
            put32(b, 7, generation);
        }
    }
}
fn decode_recipient(b: &[u8]) -> Result<Recipient, String> {
    let r = match b[0] {
        1 => Recipient::Player,
        2 => Recipient::Companion(Member::decode(b[1])?),
        3 => Recipient::PlayerPet {
            generation: get32(b, 3),
        },
        4 => Recipient::HostilePet {
            owner: get32(b, 3),
            generation: get32(b, 7),
        },
        _ => return Err("Unknown typed pet recipient".into()),
    };
    if valid_recipient(r) {
        Ok(r)
    } else {
        Err("Invalid typed pet recipient generation".into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CasterBinding {
    pub caster: u32,
    pub spell: u16,
    pub elapsed: u16,
    pub recipient: Recipient,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Field {
    player: State,
    hostile: State,
    casters: [Option<CasterBinding>; CAST_CAPACITY],
}
impl Field {
    pub fn player(&self) -> State {
        self.player
    }
    pub fn player_mut(&mut self) -> &mut State {
        &mut self.player
    }
    pub fn hostile(&self) -> State {
        self.hostile
    }
    pub fn hostile_mut(&mut self) -> &mut State {
        &mut self.hostile
    }
    pub fn used(self) -> bool {
        self != Self::default()
    }
    /// The area's population grew or shrank round living pets (a quest monster
    /// came or left): the pets that stand in it, and a charmed one's source,
    /// keep everything and name the new population.
    pub fn rebind_population(&mut self, scene: u64, before: u64, after: u64) {
        for pet in [&mut self.player, &mut self.hostile] {
            if after != 0 && scene != 0 && pet.scene == scene && pet.population == before {
                pet.population = after;
            }
        }
    }
    pub fn recipient(self, r: Recipient) -> bool {
        match r {
            Recipient::Player | Recipient::Companion(_) => true,
            Recipient::PlayerPet { .. } => self.player.admits(r),
            Recipient::HostilePet { .. } => self.hostile.admits(r),
        }
    }
    pub fn validate(self, c: Career, alive: bool) -> Result<(), String> {
        self.validate_record()?;
        for m in Member::ALL {
            if self.hostile.friendly_hate[m as usize] != [0, 0] && !c.party().is_active(m) {
                return Err("Pet threat retains an inactive companion".into());
            }
        }
        if self.player.present() {
            let k = self.player.kind.unwrap();
            if self.player.owner != Some(Owner::Player)
                || !alive
                || native_level(c, k.job()) == 0
                || k != Kind::Charmed && self.player.level > native_level(c, k.job())
            {
                return Err("Player pet lacks its living earned owner".into());
            }
        }
        Ok(())
    }
    fn validate_record(self) -> Result<(), String> {
        self.player.validate()?;
        self.hostile.validate()?;
        if self.player.present() && self.player.owner != Some(Owner::Player) {
            return Err("Player pet occupies wrong owner slot".into());
        }
        if self.hostile.present()
            && !matches!(self.hostile.owner, Some(Owner::Hostile(id)) if id != 0)
        {
            return Err("Hostile pet lacks hostile owner".into());
        }
        for pet in [self.player, self.hostile] {
            if pet
                .opposing_hate
                .is_some_and(|(r, _, _)| !self.recipient(r))
            {
                return Err("Pet threat retains a stale opposing generation".into());
            }
        }
        let mut previous = 0;
        let mut ended = false;
        for entry in self.casters {
            if let Some(e) = entry {
                if ended
                    || e.caster <= previous
                    || e.spell == 0
                    || !valid_recipient(e.recipient)
                    || !self.recipient(e.recipient)
                {
                    return Err("Invalid saved pet cast recipient".into());
                }
                previous = e.caster;
            } else {
                ended = true;
            }
        }
        Ok(())
    }
    pub fn bind_cast(
        &mut self,
        caster: u32,
        spell: u16,
        elapsed: u16,
        recipient: Recipient,
    ) -> Result<(), String> {
        if caster == 0 || spell == 0 || !self.recipient(recipient) {
            return Err("Pet cast target is not live".into());
        }
        let at = self
            .casters
            .iter()
            .position(|v| v.is_some_and(|e| e.caster == caster))
            .or_else(|| self.casters.iter().position(Option::is_none))
            .ok_or("Pet cast recipient capacity exhausted")?;
        if self.casters[at]
            .is_some_and(|e| e.spell != spell || e.recipient != recipient || elapsed < e.elapsed)
        {
            return Err("Pet cast recipient cannot be overwritten by another paid cast".into());
        }
        self.casters[at] = Some(CasterBinding {
            caster,
            spell,
            elapsed,
            recipient,
        });
        self.sort_casts();
        Ok(())
    }
    pub fn cast_recipient(self, caster: u32, spell: u16) -> Option<Recipient> {
        self.casters
            .into_iter()
            .flatten()
            .find(|e| e.caster == caster && e.spell == spell)
            .map(|e| e.recipient)
    }
    pub fn cast_bindings(self) -> impl Iterator<Item = CasterBinding> {
        self.casters.into_iter().flatten()
    }
    pub fn advance_cast(&mut self, caster: u32, spell: u16, elapsed: u16) -> bool {
        if let Some(e) = self
            .casters
            .iter_mut()
            .flatten()
            .find(|e| e.caster == caster && e.spell == spell)
        {
            if elapsed < e.elapsed {
                return false;
            }
            e.elapsed = elapsed;
            true
        } else {
            false
        }
    }
    pub fn clear_cast(&mut self, caster: u32) -> bool {
        let mut changed = false;
        for e in &mut self.casters {
            if e.is_some_and(|v| v.caster == caster) {
                *e = None;
                changed = true;
            }
        }
        self.sort_casts();
        changed
    }
    pub fn retain_casts(&mut self, casts: &[(u32, u16, u16)]) {
        for e in &mut self.casters {
            if e.is_some_and(|v| {
                !casts
                    .iter()
                    .any(|(a, s, t)| *a == v.caster && *s == v.spell && *t >= v.elapsed)
            }) {
                *e = None;
            }
        }
        self.sort_casts();
    }
    fn sort_casts(&mut self) {
        self.casters
            .sort_by_key(|e| (e.is_none(), e.map_or(0, |e| e.caster)));
    }
    pub fn arrive_local(&mut self) -> Option<Lease> {
        let lease = self.player.arrive_local();
        self.hostile = State::default();
        self.casters = [None; CAST_CAPACITY];
        lease
    }
    pub fn arrive(&mut self) -> Option<Lease> {
        let lease = self.player.arrive();
        self.hostile = State::default();
        self.casters = [None; CAST_CAPACITY];
        lease
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..STATE_SIZE].copy_from_slice(&self.player.encode());
        b[STATE_SIZE..2 * STATE_SIZE].copy_from_slice(&self.hostile.encode());
        if self.casters.iter().any(Option::is_some) {
            let off = 2 * STATE_SIZE;
            b[off..off + 4].copy_from_slice(b"PCR1");
            put32(&mut b, off + 4, 1);
            put64(&mut b, off + 8, identity());
            for (i, e) in self.casters.into_iter().enumerate() {
                if let Some(e) = e {
                    let at = off + 32 + i * 28;
                    put32(&mut b, at, e.caster);
                    put16(&mut b, at + 4, e.spell);
                    put16(&mut b, at + 6, e.elapsed);
                    encode_recipient(e.recipient, &mut b[at + 8..at + 28]);
                }
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown PET1 field extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        let mut f = Self {
            player: State::decode(&b[..STATE_SIZE])?,
            hostile: State::decode(&b[STATE_SIZE..2 * STATE_SIZE])?,
            ..Self::default()
        };
        let off = 2 * STATE_SIZE;
        if b[off..].iter().any(|n| *n != 0) {
            if &b[off..off + 4] != b"PCR1"
                || get32(b, off + 4) != 1
                || get64(b, off + 8) != identity()
            {
                return Err("Unknown pet cast recipient ledger".into());
            }
            for (i, e) in f.casters.iter_mut().enumerate() {
                let at = off + 32 + i * 28;
                if get32(b, at) != 0 {
                    *e = Some(CasterBinding {
                        caster: get32(b, at),
                        spell: get16(b, at + 4),
                        elapsed: get16(b, at + 6),
                        recipient: decode_recipient(&b[at + 8..at + 28])?,
                    });
                }
            }
        }
        f.validate_record()?;
        if f.encode() != b {
            return Err("Noncanonical PET1 field/recipient padding".into());
        }
        Ok(f)
    }
}
fn native_level(c: Career, job: Job) -> u8 {
    let main = if c.main() == Some(job) {
        crate::melee_skills::career_level(c)
    } else {
        0
    };
    let sub = crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.support_level_for_selected(r).ok())
        .flatten()
        .filter(|(j, _)| *j == job)
        .map_or(0, |(_, n)| n);
    main.max(sub)
}
fn put16(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes());
}
fn put32(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes());
}
fn put64(b: &mut [u8], i: usize, n: u64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes());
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

#[cfg(test)]
mod tests {
    use super::*;
    fn called(id: u16) -> State {
        let mut s = State::default();
        assert!(s
            .admit(Admission::called(Owner::Player, id, 25, 10, 20).unwrap())
            .unwrap());
        assert!(s.place(10, 20, Vec3::new(1., 0., 2.), 0.));
        s
    }
    #[test]
    fn dispel_one_benefit_preserves_survivors_paid_work_and_relative_regen_phase() {
        use crate::spellbook::Spell;
        let mut pet = called(2);
        assert!(pet.apply_familiar());
        assert!(pet.pay_clock(0, 1200));
        pet.grant_tp(400);
        assert!(pet.apply_status(Status::Poison, 900, 1));
        for spell in [
            Spell::RegenII,
            Spell::Stoneskin,
            Spell::Haste,
            Spell::ShellII,
            Spell::ProtectII,
        ] {
            assert!(pet.apply_benefit(Benefit {
                spell: Some(spell),
                remaining: if spell == Spell::Stoneskin {
                    18000
                } else {
                    crate::support_magic::duration(spell)
                },
                pool: if spell == Spell::Stoneskin { 37 } else { 0 },
            }));
        }
        for _ in 0..17 {
            pet.tick();
        }
        assert_eq!(pet.regen_phase(), 163);
        assert!(pet.begin_action(1, Target::Enemy(10), 15, 240, 0, 100));
        for (index, spell) in [
            Spell::ProtectII,
            Spell::ShellII,
            Spell::Haste,
            Spell::Stoneskin,
            Spell::RegenII,
        ]
        .into_iter()
        .enumerate()
        {
            let mut expected = pet;
            expected.benefits[index] = Benefit::default();
            if index == 4 {
                expected.regen_phase = 0;
            }
            assert_eq!(pet.dispel_benefit(), Some(spell));
            assert_eq!(pet.encode(), expected.encode());
            assert_eq!(pet, State::decode(&pet.encode()).unwrap());
            assert_eq!(pet.regen_phase(), if index == 4 { 0 } else { 163 });
            if index < 3 {
                assert_eq!(pet.benefit(Spell::Stoneskin).pool, 37);
            }
        }
        let bytes = pet.encode();
        assert_eq!(pet.dispel_benefit(), None);
        assert_eq!(pet.encode(), bytes);
        assert_eq!(pet.benefit(Spell::Stoneskin), Benefit::default());
        assert!(pet.familiar_remaining() > 0);
        assert!(pet.pending().is_some());
        assert!(pet.remaining(Status::Poison) > 0);
        assert!(!pet.apply_benefit(Benefit {
            spell: Some(Spell::Blink),
            remaining: 100,
            pool: 0
        }));
        assert_eq!(pet.encode(), bytes);
    }
    fn charm() -> State {
        let n = crate::enemies::builtin()
            .unwrap()
            .actor(0x01064006)
            .unwrap();
        let mut s = State::default();
        s.admit(Admission {
            owner: Owner::Player,
            kind: Kind::Charmed,
            profile: profile(1).unwrap().reference,
            level: n.level,
            hp: n.hp - 1,
            mp: 0,
            tp: 200,
            scene: 10,
            population: 20,
            source_actor: 0x01064006,
            native: Some(n.reference),
            lifetime: 3,
            position: Vec3::new(1., 0., 2.),
            heading: 0.,
            placed: true,
        })
        .unwrap();
        s
    }
    #[test]
    fn pets_base_policy_and_per_profile_references_do_not_hash_the_whole_future_catalog() {
        validate_definition().unwrap();
        let original = profile(2).unwrap();
        assert_eq!(
            original.reference.fingerprint,
            crate::area::fingerprint(ROWS[1].0.as_bytes())
        );
        assert_ne!(identity(), crate::area::fingerprint(SOURCE.as_bytes()));
        assert_eq!(
            original.reference,
            resolve(original.reference).unwrap().reference
        );
        let mut changed = original.reference;
        changed.revision += 1;
        assert!(resolve(changed).is_err());
        assert_eq!(Field::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
    }
    #[test]
    fn pets_paid_pending_actions_resume_once_and_cancellation_and_reacquisition_do_not_refund() {
        let mut s = called(5);
        assert_eq!(s.grant_tp(1200), 1200);
        let mp = s.mp();
        assert!(s.pay_clock(0, 600));
        assert!(!s.pay_clock(0, 600));
        assert!(s.begin_action(1, Target::Enemy(17), 4, 10, 10, 1000));
        assert_eq!((s.mp(), s.tp()), (mp - 10, 200));
        assert!(!s.begin_action(1, Target::Enemy(17), 4, 10, 0, 0));
        assert!(!s.tick().action_ready);
        let mut continued = State::decode(&s.encode()).unwrap();
        for _ in 0..3 {
            assert_eq!(s.tick(), continued.tick());
        }
        assert_eq!(s, continued);
        let action = s.take_ready_action().unwrap();
        assert_eq!(
            (action.paid_mp, action.paid_tp, action.generation),
            (10, 1000, s.generation())
        );
        assert!(s.take_ready_action().is_none());
        let saved_generation = s.generation();
        let saved_clock = s.recast(0);
        assert!(s.release().is_some());
        assert_eq!(s.recast(0), saved_clock);
        let a = Admission::called(Owner::Player, 5, 25, 10, 20).unwrap();
        assert!(s.admit(a).unwrap());
        assert!(s.generation() > saved_generation);
        assert_ne!(action.generation, s.generation());
        assert!(s.place(10, 20, Vec3::ZERO, 0.));
        assert!(s.begin_action(1, Target::Enemy(17), 4, 10, 10, 0));
        let paid = s.mp();
        assert!(s.cancel_action());
        assert_eq!(s.mp(), paid);
        assert!(s.recovery() > 0);
        assert!(s.validate().is_ok());
    }
    #[test]
    fn pets_charm_uses_actual_source_health_finite_lifetime_and_returns_lease_without_rewards() {
        let mut s = charm();
        let hp = s.hp();
        let source = s.native();
        assert!(!s.place(11, 20, Vec3::ZERO, 0.));
        assert!(!s.tick().expired);
        let saved = s.encode();
        let mut continued = State::decode(&saved).unwrap();
        assert_eq!(s.tick(), continued.tick());
        assert!(s.tick().expired);
        assert!(continued.tick().expired);
        assert_eq!(s, continued);
        let lease = s.release().unwrap();
        assert_eq!(
            (
                lease.scene,
                lease.population,
                lease.actor,
                lease.native,
                lease.hp
            ),
            (10, 20, 0x01064006, source, hp)
        );
        assert!(!s.present());
        s.validate().unwrap();
        let mut forged = Admission {
            owner: Owner::Player,
            kind: Kind::Charmed,
            profile: profile(1).unwrap().reference,
            level: 1,
            hp: 1,
            mp: 0,
            tp: 0,
            scene: 10,
            population: 20,
            source_actor: 0x01064006,
            native: None,
            lifetime: 60,
            position: Vec3::ZERO,
            heading: 0.,
            placed: true,
        };
        assert!(s.admit(forged).is_err());
        forged.native = source;
        forged.level = 75;
        assert!(s.admit(forged).is_err());
    }
    #[test]
    fn pets_character_owned_travel_retains_real_budgets_and_clocks_but_no_old_world_command() {
        let mut f = Field {
            player: called(5),
            hostile: State::default(),
            ..Default::default()
        };
        let p = f.player_mut();
        p.receive_damage(40);
        p.spend_mp(7);
        p.grant_tp(1500);
        p.pay_clock(0, 900);
        p.begin_action(1, Target::Enemy(9), 15, 40, 5, 1000);
        p.enmity_damage(9, 100).unwrap();
        let before = f.player();
        let mut npc = Admission::called(Owner::Hostile(33), 2, 25, 10, 20).unwrap();
        npc.placed = true;
        f.hostile_mut().admit(npc).unwrap();
        f.bind_cast(9, 3, 1, before.recipient().unwrap()).unwrap();
        assert!(f.arrive().is_none());
        let p = f.player();
        assert_eq!(
            (p.hp(), p.mp(), p.tp(), p.generation(), p.recast(0)),
            (
                before.hp(),
                before.mp(),
                before.tp(),
                before.generation(),
                900
            )
        );
        assert!(!p.placed());
        assert_eq!(p.scene(), 0);
        assert_eq!(p.position(), Vec3::ZERO);
        assert!(p.pending().is_none());
        assert!(p.target().is_none());
        assert_eq!(p.enmity_score(9), 0);
        assert!(!f.hostile().used());
        assert!(f.cast_bindings().next().is_none());
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        assert!(f.player_mut().place(11, 21, Vec3::new(3., 0., 4.), 0.));
        assert_eq!(f.player().hp(), before.hp());
        let mut charm_field = Field {
            player: charm(),
            ..Default::default()
        };
        assert_eq!(charm_field.arrive().unwrap().actor, 0x01064006);
        assert!(!charm_field.player().present());
    }
    #[test]
    fn pets_statuses_and_hate_use_actual_bounded_resources_and_do_not_alias_old_actor_seven() {
        let mut s = called(2);
        let hp = s.hp();
        assert!(s.apply_status(Status::Poison, 180, 3));
        assert!(!s.apply_status(Status::Poison, 900, 1));
        for _ in 0..179 {
            assert_eq!(s.tick().poison, 0);
        }
        assert_eq!(s.tick().poison, 3);
        assert_eq!(s.hp(), hp - 3);
        assert_eq!(s.remaining(Status::Poison), 0);
        s.validate().unwrap();
        s.enmity_damage(17, 100).unwrap();
        assert_eq!(s.enmity_score(17), 800);
        s.tick();
        assert_eq!(s.enmity_score(17), 799);
        s.enmity_hurt(17, s.caps().hp);
        assert_eq!(s.enmity_score(17), 599);
        s.apply_status(Status::Sleep, 60, 0);
        assert!(s.blocked());
        s.receive_damage(1);
        assert!(!s.blocked());
        let generation = s.generation();
        assert!(!s.admits(Recipient::PlayerPet {
            generation: generation + 1
        }));
        let remaining_hp = s.hp();
        assert_eq!(s.receive_damage(u16::MAX), remaining_hp);
        assert!(!s.alive());
        assert_eq!(s.heal(100), 0);
        assert_eq!(s.grant_tp(100), 0);
        s.validate().unwrap();
    }
    #[test]
    fn pets_codec_rejects_padding_resource_generation_and_recipient_forgery() {
        let s = called(5);
        let encoded = s.encode();
        assert_eq!(State::decode(&encoded).unwrap(), s);
        for offset in [4, 8, 28, 30, 32, 86, 108, 170, 204, 264, 511] {
            let mut bad = encoded;
            bad[offset] ^= 0x80;
            assert!(State::decode(&bad).is_err(), "accepted actor byte{offset}");
        }
        let mut no_generation = encoded;
        no_generation[20..24].fill(0);
        assert!(State::decode(&no_generation).is_err());
        let mut excess_hp = encoded;
        excess_hp[80..82].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode(&excess_hp).is_err());
        let mut f = Field {
            player: s,
            ..Default::default()
        };
        let recipient = f.player().recipient().unwrap();
        f.bind_cast(9, 3, 10, recipient).unwrap();
        assert!(f.bind_cast(9, 3, 11, Recipient::Player).is_err());
        assert!(f.bind_cast(9, 3, 9, recipient).is_err());
        f.advance_cast(9, 3, 11);
        let encoded = f.encode();
        assert_eq!(Field::decode(&encoded).unwrap(), f);
        for offset in [1024, 1040, 1054, 1066, 1279] {
            let mut bad = encoded;
            bad[offset] ^= 0x80;
            assert!(Field::decode(&bad).is_err(), "accepted field byte{offset}");
        }
        let generation = f.player().generation();
        f.player_mut().retire();
        assert!(Field::decode(&f.encode()).is_err());
        assert!(!f.recipient(Recipient::PlayerPet { generation }));
        assert!(f.clear_cast(9));
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
    }
    #[test]
    fn pets_self_support_is_paid_and_generation_bound_without_allowing_self_autoattack() {
        let mut s = called(5);
        let own = s.recipient().unwrap();
        assert!(!s.set_target(Some(Target::Friendly(own))));
        assert!(!s.set_order(Order::Attack));
        let mp = s.mp();
        assert!(s.begin_action(2, Target::Friendly(own), 2, 4, 12, 0));
        assert_eq!(s.mp(), mp - 12);
        let mut continued = State::decode(&s.encode()).unwrap();
        for _ in 0..2 {
            assert_eq!(s.tick(), continued.tick());
        }
        assert_eq!(s, continued);
        assert_eq!(s.take_ready_action().unwrap().target, Target::Friendly(own));
        assert!(s.take_ready_action().is_none());
        assert_eq!(s.mp(), mp - 12);
        let before = State::default();
        let mut denied = before;
        let mut bad = Admission::called(Owner::Player, 2, 25, 10, 20).unwrap();
        bad.lifetime = 0;
        assert!(denied.admit(bad).is_err());
        assert_eq!(
            denied, before,
            "invalid admission cannot partly publish actor state"
        );
    }
    #[test]
    fn pets_hard_status_interrupts_paid_actions_without_refund_or_recovery_forgery() {
        for status in [Status::Sleep, Status::Stun, Status::Petrify] {
            let mut s = called(5);
            let mp = s.mp();
            assert!(s.begin_action(2, Target::Enemy(17), 15, 20, 12, 0));
            let admitted = s.encode();
            let mut unpaid_recovery = admitted;
            unpaid_recovery[200..202].copy_from_slice(&0u16.to_le_bytes());
            assert!(State::decode(&unpaid_recovery).is_err());
            let mut held_action = admitted;
            let status_offset = 208 + status as usize * 4;
            held_action[status_offset..status_offset + 2].copy_from_slice(&60u16.to_le_bytes());
            assert!(State::decode(&held_action).is_err());

            assert!(s.apply_status(status, 60, 0));
            assert_eq!(s.pending(), None);
            assert_eq!(s.mp(), mp - 12);
            assert_eq!(s.recovery(), 20);
            let mut continued = State::decode(&s.encode()).unwrap();
            for _ in 0..60 {
                assert_eq!(s.tick(), continued.tick());
            }
            assert_eq!(s, continued);
            assert_eq!(s.mp(), mp - 12);
            assert_eq!(s.recovery(), 0);
            assert_eq!(s.take_ready_action(), None);
            s.validate().unwrap();
        }
    }
    #[test]
    fn pets_familiar_active_extension_preserves_exact_revision_one_and_continues() {
        let mut s = called(2);
        let original = s.encode();
        assert_eq!(get32(&original, 4), 1);
        assert_eq!(get64(&original, 8), identity());
        assert!(original[432..].iter().all(|b| *b == 0));
        let reference = s.profile_reference();
        let current = s.hp();
        assert!(s.apply_familiar());
        assert!(!s.apply_familiar(), "a live modifier cannot be refreshed");
        assert_eq!(s.familiar_remaining(), FAMILIAR_DURATION);
        assert_eq!(s.hp(), current, "a larger cap grants no actual HP");
        assert_eq!(s.profile_reference(), reference);
        let mut expected = original;
        put32(&mut expected, 4, 2);
        put64(&mut expected, 8, familiar_identity());
        put32(&mut expected, 432, FAMILIAR_DURATION);
        assert_eq!(s.encode(), expected);
        let field = Field {
            player: s,
            ..Field::default()
        };
        assert_eq!(Field::decode(&field.encode()).unwrap(), field);
        assert!(s.clear_familiar());
        assert!(!s.clear_familiar());
        assert_eq!(s.encode(), original, "an inactive modifier keeps old bytes");

        assert!(s.apply_familiar());
        let mut continued = State::decode(&s.encode()).unwrap();
        for _ in 0..17 {
            assert_eq!(s.tick(), continued.tick());
            assert_eq!(s.encode(), continued.encode());
        }
        assert_eq!(s.familiar_remaining(), FAMILIAR_DURATION - 17);
        assert_eq!(s, continued);
    }
    #[test]
    fn pets_familiar_cap_clamps_on_clear_expiry_travel_ko_and_retirement() {
        let mut s = called(2);
        let base = s.caps();
        assert!(s.pay_clock(0, 600));
        assert_eq!(s.grant_tp(1200), 1200);
        assert!(s.apply_familiar());
        let enhanced = (u32::from(base.hp) * 110 / 100) as u16;
        assert_eq!(
            s.caps(),
            Caps {
                hp: enhanced,
                ..base
            }
        );
        assert_eq!(s.heal(u16::MAX), enhanced - base.hp);
        assert_eq!(s.hp(), enhanced);

        let mut cleared = s;
        assert!(cleared.clear_familiar());
        assert_eq!(cleared.hp(), base.hp);
        assert_eq!(cleared.caps(), base);
        assert_eq!((cleared.tp(), cleared.recast(0)), (1200, 600));

        let mut expired = s;
        expired.familiar_remaining = 1;
        let mut continued = State::decode(&expired.encode()).unwrap();
        assert_eq!(expired.tick(), continued.tick());
        assert_eq!(expired, continued);
        assert_eq!((expired.familiar_remaining(), expired.hp()), (0, base.hp));
        assert_eq!(get32(&expired.encode(), 4), 1);
        assert_eq!((expired.tp(), expired.recast(0)), (1200, 599));

        let mut traveled = s;
        assert!(traveled.begin_action(1, Target::Enemy(17), 2, 4, 0, 100));
        assert!(traveled.arrive().is_none());
        assert_eq!((traveled.familiar_remaining(), traveled.hp()), (0, base.hp));
        assert_eq!(
            (traveled.tp(), traveled.recast(0), traveled.recovery()),
            (1100, 600, 4)
        );
        assert!(traveled.pending().is_none());
        assert!(!traveled.placed());
        traveled.validate().unwrap();

        let mut dead = s;
        assert_eq!(dead.receive_damage(u16::MAX), enhanced);
        assert_eq!((dead.familiar_remaining(), dead.hp()), (0, 0));
        assert_eq!(dead.caps(), base);
        assert!(!dead.apply_familiar());
        dead.validate().unwrap();

        let mut retired = s;
        let generation = retired.generation();
        assert_eq!(retired.retire().unwrap().hp, base.hp);
        assert_eq!(retired.familiar_remaining(), 0);
        assert_eq!(retired.recast(0), 600);
        assert!(retired
            .admit(Admission::called(Owner::Player, 2, 25, 10, 20).unwrap())
            .unwrap());
        assert_eq!(retired.generation(), generation + 1);
        assert_eq!((retired.familiar_remaining(), retired.caps()), (0, base));
        assert_eq!(retired.recast(0), 600);
    }
    #[test]
    fn pets_familiar_charm_source_is_clamped_and_forged_extension_is_rejected() {
        let mut s = charm();
        let base = s.caps();
        let native = s.native();
        assert!(s.apply_familiar());
        assert!(s.heal(u16::MAX) > 0);
        assert!(s.hp() > base.hp);
        let encoded = s.encode();
        assert_eq!(State::decode(&encoded).unwrap(), s);
        assert_eq!(s.lease().unwrap().hp, base.hp);
        assert_eq!(s.lease().unwrap().native, native);
        let mut traveling = s;
        assert_eq!(traveling.arrive().unwrap().hp, base.hp);
        assert!(!traveling.present());
        assert_eq!(traveling.familiar_remaining(), 0);

        for offset in [8, 32, 72, 436, 511] {
            let mut bad = encoded;
            bad[offset] ^= 0x80;
            assert!(
                State::decode(&bad).is_err(),
                "accepted Familiar byte{offset}"
            );
        }
        for duration in [0, FAMILIAR_DURATION + 1] {
            let mut bad = encoded;
            put32(&mut bad, 432, duration);
            assert!(State::decode(&bad).is_err());
        }
        let mut old = encoded;
        put32(&mut old, 4, 1);
        put64(&mut old, 8, identity());
        assert!(
            State::decode(&old).is_err(),
            "old revision cannot admit new padding"
        );
        let mut excess = encoded;
        put16(&mut excess, 80, s.caps().hp + 1);
        assert!(State::decode(&excess).is_err());
        assert!(!called(3).apply_familiar());
        assert!(!called(4).apply_familiar());
        assert!(!called(5).apply_familiar());
        let mut forbidden = called(5);
        forbidden.familiar_remaining = FAMILIAR_DURATION;
        assert!(State::decode(&forbidden.encode()).is_err());
        assert_eq!(
            familiar_caps(
                Caps {
                    hp: 9999,
                    mp: 0,
                    tp: 3000
                },
                true
            )
            .hp,
            crate::resources::MAX_RESOURCE
        );
    }
    #[test]
    fn pets_recipient_threat_is_independent_generation_bound_and_legacy_first_on_ties() {
        let mut pet = State::default();
        pet.admit(Admission::called(Owner::Hostile(9), 3, 25, 10, 20).unwrap())
            .unwrap();
        pet.place(10, 20, Vec3::ZERO, 0.);
        let ally = Recipient::Companion(Member::ALL[0]);
        let own_pet = Recipient::PlayerPet { generation: 1 };
        for r in [Recipient::Player, ally, own_pet] {
            pet.enmity_recipient(r, 100, 100).unwrap();
        }
        assert_eq!(
            pet.recipient_victim(&[Recipient::Player, ally, own_pet]),
            Some(Recipient::Player)
        );
        assert_eq!(
            pet.enmity_score(9),
            0,
            "recipient hate never aliases the native owner"
        );
        pet.enmity_recipient(ally, 1800, 1800).unwrap();
        assert_eq!(
            pet.recipient_victim(&[Recipient::Player, ally, own_pet]),
            Some(ally)
        );
        pet.recipient_hurt_with_cap(ally, 100, 1000);
        assert_eq!(pet.recipient_entry(ally), Some((1720, 1900)));
        pet.tick();
        assert_eq!(pet.recipient_entry(ally), Some((1720, 1899)));
        let newer = Recipient::PlayerPet { generation: 2 };
        let before = pet;
        assert!(pet.enmity_recipient(newer, 1, 1).is_err());
        assert_eq!(pet, before);
        pet.retain_recipients(&[Recipient::Player, ally, newer]);
        assert!(pet.recipient_entry(own_pet).is_none());
        pet.enmity_recipient(newer, 1, 1).unwrap();
        pet.validate().unwrap();
        let mut continued = State::decode(&pet.encode()).unwrap();
        assert_eq!(pet.tick(), continued.tick());
        assert_eq!(pet, continued);
    }
    #[test]
    fn pets_typed_threat_revision_three_preserves_old_revisions_and_rejects_forged_rows() {
        let mut pet = called(2);
        let old = pet.encode();
        let hostile = Recipient::HostilePet {
            owner: 9,
            generation: 1,
        };
        pet.set_enmity(9, 100, 200).unwrap();
        let native = pet.enmity_entry(9);
        pet.enmity_recipient(hostile, 300, 400).unwrap();
        assert_eq!(pet.enmity_entry(9), native);
        assert_eq!(get32(&pet.encode(), 4), 3);
        assert_eq!(State::decode(&pet.encode()).unwrap(), pet);
        let encoded = pet.encode();
        for at in [8, 436, 464, 466, 486, 511] {
            let mut bad = encoded;
            bad[at] ^= 0x80;
            assert!(State::decode(&bad).is_err(), "accepted threat byte{at}");
        }
        let mut bad = encoded;
        put16(&mut bad, 480, 10001);
        assert!(State::decode(&bad).is_err());
        pet.retain_recipients(&[]);
        assert_eq!(get32(&pet.encode(), 4), 1);
        pet.set_enmity(9, 0, 0).unwrap();
        assert_eq!(pet.encode(), old);
        pet.apply_familiar();
        let familiar = pet.encode();
        pet.enmity_recipient(hostile, 1, 0).unwrap();
        assert_eq!(get32(&pet.encode(), 4), 3);
        pet.retain_recipients(&[]);
        assert_eq!(pet.encode(), familiar);
        assert_eq!(get32(&familiar, 4), 2);
        assert!(pet.enmity_recipient(Recipient::Player, 1, 0).is_err());
        pet.enmity_recipient(hostile, 1, 0).unwrap();
        pet.arrive();
        assert!(!pet.typed_threat());
        assert_eq!(pet.familiar_remaining(), 0);
    }
    #[test]
    fn pets_exact_threat_space_prevents_silent_snarl_loss_and_ko_clears_recipients() {
        let mut pet = called(2);
        pet.set_enmity(9, 9990, 9900).unwrap();
        assert_eq!(pet.enmity_space(9).unwrap(), (10, 100));
        let before = pet;
        assert!(pet.set_enmity(9, 10001, 0).is_err());
        assert_eq!(pet, before);
        let opposing = Recipient::HostilePet {
            owner: 9,
            generation: 1,
        };
        pet.set_recipient_enmity(opposing, 9995, 9998).unwrap();
        assert_eq!(pet.recipient_space(opposing).unwrap(), (5, 2));
        pet.enmity_recipient(opposing, 100, 100).unwrap();
        assert_eq!(pet.recipient_entry(opposing), Some((10000, 10000)));
        assert_eq!(pet.enmity_entry(9), Some((9990, 9900)));
        pet.receive_damage(u16::MAX);
        assert!(pet.recipient_entry(opposing).is_none());
        assert!(!pet.typed_threat());
        pet.validate().unwrap();
    }
    #[test]
    fn pets_field_rejects_opposing_threat_after_generation_or_owner_changes() {
        let mut field = Field {
            player: called(2),
            ..Field::default()
        };
        field
            .hostile
            .admit(Admission::called(Owner::Hostile(9), 3, 25, 10, 20).unwrap())
            .unwrap();
        field.hostile.place(10, 20, Vec3::ZERO, 0.);
        let target = field.hostile.recipient().unwrap();
        field.player.enmity_recipient(target, 100, 200).unwrap();
        assert_eq!(Field::decode(&field.encode()).unwrap(), field);
        field.hostile.retire();
        assert!(Field::decode(&field.encode()).is_err());
        field.player.retain_recipients(&[]);
        assert_eq!(Field::decode(&field.encode()).unwrap(), field);
    }
    #[test]
    fn pets_gravity_is_a_distinct_bounded_movement_effect_with_exact_continue() {
        let mut pet = called(2);
        let base = pet.encode();
        let before = pet;
        assert!(!pet.apply_gravity(0));
        assert!(!pet.apply_gravity(MAX_GRAVITY + 1));
        assert_eq!(pet, before);
        assert!(pet.apply_gravity(90));
        assert!(!pet.apply_gravity(30));
        assert_eq!(pet.movement_percent(), 50);
        assert_eq!(pet.remaining(Status::Bind), 0);
        assert_eq!(pet.remaining(Status::Slow), 0);
        assert_eq!(get32(&pet.encode(), 4), 3);
        let mut continued = State::decode(&pet.encode()).unwrap();
        for _ in 0..90 {
            assert_eq!(pet.tick(), continued.tick());
        }
        assert_eq!(pet, continued);
        assert_eq!(pet.gravity_remaining(), 0);
        assert_eq!(pet.movement_percent(), 100);
        assert_eq!(get32(&pet.encode(), 4), 1);
        let mut reset = before;
        assert!(reset.apply_gravity(60));
        assert!(reset.clear_gravity());
        assert_eq!(reset.encode(), base);
        assert!(reset.apply_gravity(60));
        let mut invalid = reset.encode();
        put16(&mut invalid, 484, MAX_GRAVITY + 1);
        assert!(State::decode(&invalid).is_err());
        let mut invalid = reset.encode();
        invalid[486] = 1;
        assert!(State::decode(&invalid).is_err());
        reset.arrive();
        assert_eq!(
            reset.gravity_remaining(),
            60,
            "a retained character pet keeps actual debuffs"
        );
        reset.validate().unwrap();
        reset.receive_damage(u16::MAX);
        assert_eq!(reset.gravity_remaining(), 0);
        assert_eq!(reset.movement_percent(), 100);
        reset.validate().unwrap();
    }
    #[test]
    fn pets_dot_and_absorb_revision3_continue_preserves_cost_free_actual_effects() {
        use crate::{dark_magic::Stat, spellbook::Spell};
        let mut pet = called(2);
        let hp = pet.hp();
        assert!(pet.apply_dot(Spell::BioII, 2));
        assert!(!pet.apply_dot(Spell::Dia, 1));
        assert!(pet.apply_stat_absorb(Stat::Strength, 15, 40));
        assert!(pet.apply_stat_absorb(Stat::Accuracy, 20, 90));
        let mut continued = State::decode(&pet.encode()).unwrap();
        assert_eq!(get32(&pet.encode(), 4), 3);
        let mut damage = 0;
        for _ in 0..3600 {
            let a = pet.tick();
            let b = continued.tick();
            assert_eq!(a, b);
            damage += a.dot;
        }
        assert_eq!(pet, continued);
        assert_eq!(damage, 60);
        assert_eq!(pet.hp(), hp - 60);
        assert_eq!(pet.dot_remaining(), 0);
        assert_eq!(pet.stat_penalty(Stat::Strength), 0);
        assert_eq!(pet.stat_penalty(Stat::Accuracy), 0);
        assert_eq!(get32(&pet.encode(), 4), 1);
        assert!(!pet.apply_stat_absorb(Stat::Mind, 21, 30));
        assert!(!pet.apply_stat_absorb(Stat::Mind, 15, 5401));
    }
    #[test]
    fn pets_modifiers_are_bounded_distinct_and_affect_real_fighter_stats() {
        use crate::dark_magic::Stat;
        let mut pet = called(2);
        assert!(pet.apply_stat_absorb(Stat::Strength, 20, 100));
        assert!(pet.apply_stat_absorb(Stat::Accuracy, 15, 100));
        assert!(pet.apply_gravity(7200));
        let mut f = crate::physical::Fighter {
            level: 25,
            stats: crate::attributes::Values([50; 7]),
            damage: 10,
            rank: 1,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        pet.apply_fighter_modifiers(&mut f);
        assert_eq!(f.stats.0[0], 30);
        assert_eq!(f.attack, 90);
        assert_eq!(f.accuracy, 85);
        assert_eq!(f.evasion, 90);
        for (at, value) in [(482, 10801), (486, 5401)] {
            let mut bad = pet.encode();
            put16(&mut bad, at, value);
            assert!(State::decode(&bad).is_err());
        }
        let mut bad = pet.encode();
        bad[488] = 21;
        assert!(State::decode(&bad).is_err());
        pet.receive_damage(u16::MAX);
        assert_eq!(pet.gravity_remaining(), 0);
        assert_eq!(pet.dot_remaining(), 0);
        assert_eq!(pet.stat_remaining(Stat::Strength), 0);
        pet.validate().unwrap();
    }
    #[test]
    fn pets_rev4_growth_is_canonical_actual_xp_and_never_heals_or_changes_old_actor_bytes() {
        let mut s = called(3);
        let original = s.encode();
        assert_eq!(get32(&original, 4), 1);
        assert!(!s.revision_four_used());
        let hp = s.hp();
        let base = s.caps().hp;
        assert_eq!(s.award_wyvern_xp(199), 199);
        assert_eq!((s.growth_tier(), s.caps().hp, s.hp()), (0, base, hp));
        assert_eq!(get32(&s.encode(), 4), 4);
        s.award_wyvern_xp(1);
        assert_eq!(
            (s.growth_tier(), s.caps().hp, s.hp()),
            (1, base * 105 / 100, hp)
        );
        let mut steps = s;
        for tier in 2..=5 {
            assert_eq!(steps.award_wyvern_xp(200), 200);
            assert_eq!(steps.growth_tier(), tier);
            assert_eq!(steps.growth_percent(), u16::from(tier) * 5);
            assert_eq!(steps.hp(), hp);
            assert_eq!(
                steps.caps().hp,
                (u32::from(base) * (100 + 5 * u32::from(tier)) / 100) as u16
            );
        }
        s.award_wyvern_xp(u32::MAX);
        assert_eq!(
            (s.wyvern_xp(), s.growth_tier(), s.growth_percent()),
            (1000, 5, 25)
        );
        assert_eq!(s.hp(), hp);
        assert_eq!(s.award_wyvern_xp(200), 0);
        let mut f = crate::physical::Fighter {
            level: 25,
            stats: crate::attributes::Values([10; 7]),
            damage: 1,
            rank: 0,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        s.apply_fighter_modifiers(&mut f);
        assert_eq!((f.attack, f.defense, f.accuracy), (125, 125, 110));
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert!(s.clear_wyvern_growth());
        assert_eq!(s.encode(), original);
        assert_eq!(called(2).award_wyvern_xp(1000), 0);
    }
    #[test]
    fn pets_rev4_exact_revision_selection_retains_frozen_familiar_and_threat_codecs() {
        let mut familiar = called(2);
        familiar.apply_familiar();
        let old2 = familiar.encode();
        assert_eq!(get32(&old2, 4), 2);
        assert!(familiar.apply_benefit(Benefit {
            spell: Some(crate::spellbook::Spell::ProtectII),
            remaining: 108000,
            pool: 0
        }));
        assert_eq!(get32(&familiar.encode(), 4), 4);
        familiar.clear_benefits();
        assert_eq!(familiar.encode(), old2);
        let mut hostile = State::default();
        hostile
            .admit(Admission::called(Owner::Hostile(17), 3, 25, 10, 20).unwrap())
            .unwrap();
        hostile.place(10, 20, Vec3::ZERO, 0.);
        hostile.enmity_recipient(Recipient::Player, 5, 9).unwrap();
        let old3 = hostile.encode();
        assert_eq!(get32(&old3, 4), 3);
        assert_eq!(hostile.award_wyvern_xp(1000), 0);
        assert!(hostile.apply_benefit(Benefit {
            spell: Some(crate::spellbook::Spell::Haste),
            remaining: 10800,
            pool: 0
        }));
        assert_eq!(State::decode(&hostile.encode()).unwrap(), hostile);
        hostile.clear_benefits();
        assert_eq!(hostile.encode(), old3);
        for old in [old2, old3] {
            assert_eq!(State::decode(&old).unwrap().encode(), old);
        }
    }
    #[test]
    fn pets_rev4_benefits_use_catalog_potency_real_pool_and_exact_expiry_after_continue() {
        use crate::spellbook::Spell;
        let mut s = called(3);
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::ProtectIV),
            remaining: 2,
            pool: 0
        }));
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::ShellIV),
            remaining: 2,
            pool: 0
        }));
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::Haste),
            remaining: 2,
            pool: 0
        }));
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::Stoneskin),
            remaining: 2,
            pool: 37
        }));
        assert_eq!(s.protect_bonus(), 55);
        assert_eq!(s.magical_damage(1024), 800);
        assert_eq!(s.melee_cycle(200), 170);
        let hp = s.hp();
        assert_eq!(s.receive_damage(20), 0);
        assert_eq!(s.hp(), hp);
        assert_eq!(s.benefit(Spell::Stoneskin).pool, 17);
        let mut continued = State::decode(&s.encode()).unwrap();
        assert_eq!(s.tick(), continued.tick());
        assert_eq!(s.receive_damage(30), 13);
        assert_eq!(continued.receive_damage(30), 13);
        assert_eq!(s.benefit(Spell::Stoneskin), Benefit::default());
        assert_eq!(s.tick(), continued.tick());
        assert_eq!(s, continued);
        assert_eq!(s.benefits(), [Benefit::default(); BENEFIT_COUNT]);
        assert_eq!(get32(&s.encode(), 4), 1);
        assert_eq!(s.magical_damage(1024), 1024);
        assert_eq!(s.melee_cycle(200), 200);
    }
    #[test]
    fn pets_rev4_same_area_transport_preserves_growth_before_clamp_cross_area_resets_without_heal()
    {
        use crate::spellbook::Spell;
        let mut actor = called(3);
        actor.award_wyvern_xp(1000);
        actor.heal(u16::MAX);
        actor.pay_clock(0, 600);
        actor.apply_benefit(Benefit {
            spell: Some(Spell::Protect),
            remaining: 100,
            pool: 0,
        });
        let hp = actor.hp();
        let cap = actor.caps().hp;
        let mut field = Field {
            player: actor,
            ..Field::default()
        };
        field.arrive_local();
        assert_eq!(
            (
                field.player().hp(),
                field.player().caps().hp,
                field.player().wyvern_xp()
            ),
            (hp, cap, 1000)
        );
        assert!(!field.player().placed());
        assert_eq!(field.player().recast(0), 600);
        field.player_mut().place(10, 20, Vec3::ZERO, 0.);
        field.arrive();
        assert_eq!(field.player().wyvern_xp(), 0);
        assert_eq!(field.player().hp(), field.player().caps().hp);
        assert!(field.player().hp() < hp);
        assert_eq!(field.player().benefit(Spell::Protect).remaining, 100);
        assert_eq!(field.player().recast(0), 600);
        field.player_mut().place(11, 21, Vec3::ZERO, 0.);
        field.player_mut().receive_damage(u16::MAX);
        assert_eq!(
            field.player().benefits(),
            [Benefit::default(); BENEFIT_COUNT]
        );
        assert_eq!(field.player().wyvern_xp(), 0);
    }
    #[test]
    fn pets_rev4_rejects_padding_forged_growth_wrong_kind_and_unbounded_benefits() {
        use crate::spellbook::Spell;
        let mut s = called(3);
        s.award_wyvern_xp(1000);
        s.apply_benefit(Benefit {
            spell: Some(Spell::ShellIV),
            remaining: 108000,
            pool: 0,
        });
        let good = s.encode();
        for at in [4, 8, 264, 270, 304, 431] {
            let mut bad = good;
            bad[at] ^= 0x80;
            assert!(State::decode(&bad).is_err(), "accepted PET4 corruption{at}");
        }
        let mut forged = s;
        forged.wyvern_xp = 1001;
        assert!(forged.validate().is_err());
        let mut forged = called(2);
        forged.wyvern_xp = 1;
        assert!(forged.validate().is_err());
        for b in [
            Benefit {
                spell: Some(Spell::Fire),
                remaining: 1,
                pool: 0,
            },
            Benefit {
                spell: Some(Spell::Protect),
                remaining: 108001,
                pool: 0,
            },
            Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 18001,
                pool: 1,
            },
            Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 10,
                pool: 351,
            },
            Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 10,
                pool: 0,
            },
        ] {
            let before = s;
            assert!(!s.apply_benefit(b));
            assert_eq!(s, before);
        }
        let mut forged = s;
        forged.benefits[1].pool = 1;
        assert!(State::decode(&forged.encode()).is_err());
    }
    #[test]
    fn pets_rev4_regen_copies_actual_duration_and_potency_with_persisted_recipient_phase() {
        use crate::spellbook::Spell;
        let mut s = called(3);
        s.receive_damage(50);
        s.grant_tp(900);
        let hp = s.hp();
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::RegenII),
            remaining: 400,
            pool: 0
        }));
        assert_eq!((s.hp(), s.regen_phase()), (hp, 180));
        for _ in 0..179 {
            assert_eq!(s.tick().regen, 0);
        }
        assert_eq!(
            (s.hp(), s.regen_phase(), s.benefit(Spell::RegenII).remaining),
            (hp, 1, 221)
        );
        assert!(!s.apply_benefit(Benefit {
            spell: Some(Spell::Regen),
            remaining: 4500,
            pool: 0
        }));
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::RegenII),
            remaining: 300,
            pool: 0
        }));
        assert_eq!(
            s.regen_phase(),
            1,
            "refresh retains the actual recipient phase"
        );
        let mut continued = State::decode(&s.encode()).unwrap();
        assert_eq!(s.tick().regen, 12);
        assert_eq!(continued.tick().regen, 12);
        assert_eq!(s.hp(), hp + 12);
        for _ in 0..179 {
            assert_eq!(s.tick(), continued.tick());
            assert_eq!(s.hp(), hp + 12);
        }
        assert_eq!(s.tick().regen, 12);
        assert_eq!(continued.tick().regen, 12);
        for _ in 0..119 {
            assert_eq!(s.tick(), continued.tick());
        }
        assert_eq!(s, continued);
        assert_eq!(s.hp(), hp + 24);
        assert_eq!(s.tp(), 900);
        assert_eq!(s.benefit(Spell::RegenII), Benefit::default());
        assert_eq!(s.regen_phase(), 0);
        assert_eq!(get32(&s.encode(), 4), 1);
        s.validate().unwrap();
    }
    #[test]
    fn pets_rev4_regen_reports_only_clamped_hp_and_never_resurrects_or_grants_tp() {
        use crate::spellbook::Spell;
        let mut s = called(3);
        s.receive_damage(3);
        let cap = s.caps().hp;
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::RegenIII),
            remaining: 180,
            pool: 0
        }));
        for _ in 0..179 {
            assert_eq!(s.tick().regen, 0);
        }
        assert_eq!(s.tick().regen, 3);
        assert_eq!((s.hp(), s.tp(), s.regen_phase()), (cap, 0, 0));
        assert_eq!(s.tick().regen, 0);
        assert!(s.apply_benefit(Benefit {
            spell: Some(Spell::RegenIII),
            remaining: 180,
            pool: 0
        }));
        s.receive_damage(u16::MAX);
        for _ in 0..180 {
            assert_eq!(s.tick().regen, 0);
        }
        assert_eq!((s.hp(), s.tp(), s.regen_phase()), (0, 0, 0));
        assert_eq!(s.benefit(Spell::RegenIII), Benefit::default());
        s.validate().unwrap();
    }
    #[test]
    fn pets_rev4_regen_rejects_forged_phase_duration_and_pool_and_preserves_travel_clock() {
        use crate::spellbook::Spell;
        let mut s = called(3);
        s.apply_benefit(Benefit {
            spell: Some(Spell::Regen),
            remaining: 4500,
            pool: 0,
        });
        for _ in 0..17 {
            s.tick();
        }
        let phase = s.regen_phase();
        let remaining = s.benefit(Spell::Regen).remaining;
        let mut travel = s;
        travel.arrive();
        assert_eq!(
            (travel.regen_phase(), travel.benefit(Spell::Regen).remaining),
            (phase, remaining)
        );
        assert_eq!(State::decode(&travel.encode()).unwrap(), travel);
        for phase in [0, 181, u16::MAX] {
            let mut forged = s;
            forged.regen_phase = phase;
            assert!(State::decode(&forged.encode()).is_err());
        }
        let mut forged = s;
        forged.benefits[4].pool = 1;
        assert!(State::decode(&forged.encode()).is_err());
        let mut forged = s;
        forged.benefits[4].remaining = 4501;
        assert!(State::decode(&forged.encode()).is_err());
        let mut forged = s;
        forged.benefits[4].spell = None;
        assert!(State::decode(&forged.encode()).is_err());
        let mut forged = s.encode();
        put16(&mut forged, 270, 181);
        assert!(State::decode(&forged).is_err());
        let mut refreshed = s;
        assert!(refreshed.apply_benefit(Benefit {
            spell: Some(Spell::RegenIII),
            remaining: 1000,
            pool: 0
        }));
        assert_eq!(refreshed.regen_phase(), phase);
        assert_eq!(refreshed.hp(), s.hp());
        refreshed.clear_benefits();
        assert_eq!(refreshed.regen_phase(), 0);
        assert!(!refreshed.revision_four_used());
    }
}
