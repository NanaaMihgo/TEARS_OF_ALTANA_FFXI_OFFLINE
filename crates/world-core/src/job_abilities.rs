//! Stable engine action identities and shared actor rules. The five timed self
//! abilities are frozen in the640-byte JAB1 extent; instant abilities
//! keep their timers in a separately keyed appended JAB2 block so every older
//! save layout stays byte-exact. These remain real abilities, not a completed
//! job toolkit. Output damage scaling bridges the existing authored damage
//! model until full attack/pDIF is implemented.
use crate::jobs::{Career, Job};
pub const SOURCE: &str = include_str!("../content/campaign/job-abilities.txt");
pub const INSTANT_SOURCE: &str = include_str!("../content/campaign/job-instants.txt");
pub const RESOURCE_SOURCE: &str = include_str!("../content/campaign/job-resource-abilities.txt");
pub const HEALING_SOURCE: &str = include_str!("../content/campaign/job-healing-abilities.txt");
pub const HEALING_COMPANION_SOURCE: &str =
    include_str!("../content/campaign/job-healing-companions.txt");
pub const MOMENTUM_SOURCE: &str = include_str!("../content/campaign/job-momentum.txt");
/// Independent seven-actor momentum state: stored Boost charges plus Chi Blast
/// and Counterstance timers. Never widens the JAB1, JAB2 or JAH1 extents.
pub const MOMENTUM_RECORD_SIZE: usize = 16 + 7 * 12;
/// Independent seven-actor healing seal state; never widen JAB1 or JAB2.
pub const HEALING_RECORD_SIZE: usize = 16 + 7 * 16;
pub const RECORD_SIZE: usize = 640;
/// Appended extent for instant-ability timers. Seven actors need at most seven
/// eight-byte entries after a32-byte header.
pub const EXTENSION_RECORD_SIZE: usize = 32 + 7 * 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    Berserk = 1,
    Defender = 2,
    Aggressor = 3,
    Focus = 4,
    Dodge = 5,
    Chakra = 6,
    Convert = 7,
    DivineSeal = 8,
    Boost = 9,
    ChiBlast = 10,
    Counterstance = 11,
}
impl Ability {
    /// The five timed abilities owned by the frozen JAB1 extent. Never widen
    /// this list; new abilities join `EVERY` and their own record.
    pub const ALL: [Self; 5] = [
        Self::Berserk,
        Self::Defender,
        Self::Aggressor,
        Self::Focus,
        Self::Dodge,
    ];
    /// Instant abilities carried only by the appended JAB2 extent.
    pub const EXTENDED: [Self; 2] = [Self::Chakra, Self::Convert];
    /// JAB3 momentum actions carried only by their own appended block.
    pub const MOMENTUM: [Self; 3] = [Self::Boost, Self::ChiBlast, Self::Counterstance];
    /// Every ability for eligibility, ticking, validation and presentation.
    pub const EVERY: [Self; 11] = [
        Self::Berserk,
        Self::Defender,
        Self::Aggressor,
        Self::Focus,
        Self::Dodge,
        Self::Chakra,
        Self::Convert,
        Self::DivineSeal,
        Self::Boost,
        Self::ChiBlast,
        Self::Counterstance,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown job ability".into())
    }
    pub fn index(self) -> usize {
        self as usize - 1
    }
    pub fn definition(self) -> &'static Definition {
        &catalog()[self.index()]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub ability: Ability,
    pub label: &'static str,
    pub job: Job,
    pub level: u8,
    pub duration: u16,
    pub recast: u16,
    pub attack: i16,
    pub defense: i16,
    pub accuracy: i16,
    pub evasion: i16,
    /// Instant abilities never hold a timed effect; only their recast persists.
    pub instant: bool,
    /// Stored-charge capacity for momentum abilities; zero for every older row.
    pub charges: u8,
}
fn parse(source: &'static str) -> Result<Vec<Definition>, String> {
    let mut rows = Vec::new();
    let mut lines = source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_ABILITIES 1") {
        return Err("Unknown job ability definitions".into());
    }
    for ability in Ability::ALL {
        let f: Vec<_> = lines
            .next()
            .ok_or("Missing ability")?
            .split_whitespace()
            .collect();
        if f.len() != 12 || f[0] != "ability" || f[1].parse::<u8>().ok() != Some(ability as u8) {
            return Err("Invalid ability key/order".into());
        }
        let n = |i: usize| {
            f[i].parse::<u16>()
                .map_err(|_| "Invalid ability timing".to_string())
        };
        let signed = |i: usize| {
            f[i].parse::<i16>()
                .map_err(|_| "Invalid ability modifier".to_string())
        };
        let row = Definition {
            ability,
            label: f[2],
            job: match f[3] {
                "WAR" => Job::Warrior,
                "MNK" => Job::Monk,
                _ => return Err("Unknown ability job".into()),
            },
            level: u8::try_from(n(4)?).map_err(|_| "Invalid ability level")?,
            duration: n(5)?.checked_mul(60).ok_or("Ability duration overflow")?,
            recast: n(6)?.checked_mul(60).ok_or("Ability recast overflow")?,
            attack: signed(7)?,
            defense: signed(8)?,
            accuracy: signed(9)?,
            evasion: signed(10)?,
            instant: false,
            charges: 0,
        };
        // Twelve fields includes an explicit terminal self-target marker.
        if f[11] != "self"
            || !(1..=75).contains(&row.level)
            || row.duration == 0
            || row.recast == 0
            || [row.attack, row.defense, row.accuracy, row.evasion]
                .into_iter()
                .any(|v| !(-100..=100).contains(&v))
        {
            return Err("Invalid ability rule".into());
        }
        rows.push(row);
    }
    if lines.next()!=Some("policy additive-percent minimum0 host-ticks pause-freeze travel-retain death-job-change-clear-effects retain-recasts") || lines.next()!=Some("policy physical-output-approx ordinary-and-weapon-skills defense-existing-model no-magic-amplification no-merits-or-gear-adjustments") || lines.next()!=Some("policy npc-assist-living-placed-idle guardian-defender-aggressor vanguard-focus-dodge one-per-tick no-berserk-ai") || lines.next().is_some() { return Err("Unknown ability policy".into()); }
    Ok(rows)
}
/// Parse the frozen instant-ability catalog. Its IDs continue after the timed
/// table and its rows never carry a duration; only recasts persist.
fn parse_instants(source: &'static str) -> Result<Vec<Definition>, String> {
    let mut rows = Vec::new();
    let mut lines = source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_INSTANTS 1") {
        return Err("Unknown instant ability definitions".into());
    }
    {
        let ability = Ability::Chakra;
        let f: Vec<_> = lines
            .next()
            .ok_or("Missing instant ability")?
            .split_whitespace()
            .collect();
        if f.len() != 13 || f[0] != "ability" || f[1].parse::<u8>().ok() != Some(ability as u8) {
            return Err("Invalid instant ability key/order".into());
        }
        let n = |i: usize| {
            f[i].parse::<u16>()
                .map_err(|_| "Invalid instant ability timing".to_string())
        };
        let signed = |i: usize| {
            f[i].parse::<i16>()
                .map_err(|_| "Invalid instant ability modifier".to_string())
        };
        let row = Definition {
            ability,
            label: f[2],
            job: match f[3] {
                "MNK" => Job::Monk,
                _ => return Err("Unknown instant ability job".into()),
            },
            level: u8::try_from(n(4)?).map_err(|_| "Invalid instant ability level")?,
            duration: 0,
            recast: n(5)?
                .checked_mul(60)
                .ok_or("Instant ability recast overflow")?,
            attack: signed(6)?,
            defense: signed(7)?,
            accuracy: signed(8)?,
            evasion: signed(9)?,
            instant: true,
            charges: 0,
        };
        if f[10] != "self"
            || f[11] != "instant"
            || f[12] != "heal"
            || !(1..=75).contains(&row.level)
            || row.recast == 0
            || [row.attack, row.defense, row.accuracy, row.evasion]
                .into_iter()
                .any(|v| v != 0)
        {
            return Err("Invalid instant ability rule".into());
        }
        rows.push(row);
    }
    let policies: Vec<_> = lines.collect();
    if policies.len() != 4
        || policies[0] != "policy instant-no-duration host-ticks pause-freeze travel-retain death-job-change-clear-effects retain-recast"
        || policies[1] != "policy authored-potency quarter-maximum-hit-points offline-approximation no-vit-scaling no-job-point-scaling no-gear-adjustment"
        || policies[2] != "policy ailment-scope poison-blind-unimplemented no-silence-removal no-paralyze-without-artifact preserve-paid-retry-locks no-sleep-wake"
        || policies[3] != "policy player-only vanguard-mnk-no-instant-selection one-per-tick no-companion-instant-cast"
    {
        return Err("Unknown instant ability policy".into());
    }
    Ok(rows)
}
fn parse_resources(source: &'static str) -> Result<Definition, String> {
    if !source.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_JOB_RESOURCES 1",
        "ability 7 Convert RDM 40 600 self instant exchange-current-hp-mp",
        "policy cap-each-result-at-current-maximum discard-overflow never-change-maxima",
        "policy zero-mp-spends-recast-no-exchange no-self-ko paralysis-spends-recast-no-exchange",
        "policy host-ticks pause-freeze travel-retain death-job-change-retain-recast player-only",
    ]) {
        return Err("Unknown resource-exchange ability policy; preserve save".into());
    }
    Ok(Definition {
        ability: Ability::Convert,
        label: "Convert",
        job: Job::RedMage,
        level: 40,
        duration: 0,
        recast: 600 * 60,
        attack: 0,
        defense: 0,
        accuracy: 0,
        evasion: 0,
        instant: true,
        charges: 0,
    })
}
fn parse_healing(source: &'static str) -> Result<Definition, String> {
    if !source.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_JOB_HEALING 1",
        "ability 8 Divine_Seal WHM 15 60 600 self next-healing-spell",
        "trait Divine_Veil WHM 50 main-only status-removal-area",
        "policy double-cure-curaga no-regen-no-raise-no-nukes no-resource-refill no-merit-adjustment",
        "policy consume-eligible-attempt paid-cast-latch interruption-paralysis-no-refund failed-validation-unchanged",
        "policy host60 pause-freeze travel-retain death-job-change-clear-effects retain-recast permanent-adoption",
        "policy area-radius10 target-centered living-active-party line-of-sight no-outsiders no-companion-auto-selection",
    ]) { return Err("Unknown healing ability policy; preserve save".into()); }
    Ok(Definition {
        ability: Ability::DivineSeal,
        label: "Divine Seal",
        job: Job::WhiteMage,
        level: 15,
        duration: 60 * 60,
        recast: 600 * 60,
        attack: 0,
        defense: 0,
        accuracy: 0,
        evasion: 0,
        instant: false,
        charges: 0,
    })
}
/// JAB3 momentum rows. Exact-line validation keeps the appended block's identity
/// meaningful without touching any frozen parser.
fn parse_momentum(source: &'static str) -> Result<Vec<Definition>, String> {
    let lines: Vec<&str> = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines != [
        "FFXI_JOB_MOMENTUM 1",
        "ability 9 Boost MNK 5 300 60 0 0 10 0 self 3",
        "ability 10 Chi_Blast MNK 41 0 180 0 0 0 0 target 0",
        "ability 11 Counterstance MNK 45 300 300 0 -15 0 0 self 0",
        "policy charges-maximum-three approximate-stored-punches refresh-window-on-each-use",
        "policy chi-blast-spends-all-charges mnd-scaled-direct-damage approximate-coefficient current-target-only",
        "policy counterstance-counter-window defense-penalty-approximation additive-with-existing-modifiers",
        "policy host-ticks pause-freeze travel-retain death-job-change-clear-effects retain-recasts",
        "policy player-only no-companion-momentum-selection one-per-tick separate-JAM1-extent permanent-adoption",
    ] {
        return Err("Unknown job momentum definitions; preserve save".into());
    }
    Ok(vec![
        Definition {
            ability: Ability::Boost,
            label: "Boost",
            job: Job::Monk,
            level: 5,
            duration: 300 * 60,
            recast: 60 * 60,
            attack: 0,
            defense: 0,
            accuracy: 10,
            evasion: 0,
            instant: false,
            charges: 3,
        },
        Definition {
            ability: Ability::ChiBlast,
            label: "Chi Blast",
            job: Job::Monk,
            level: 41,
            duration: 0,
            recast: 180 * 60,
            attack: 0,
            defense: 0,
            accuracy: 0,
            evasion: 0,
            instant: false,
            charges: 0,
        },
        Definition {
            ability: Ability::Counterstance,
            label: "Counterstance",
            job: Job::Monk,
            level: 45,
            duration: 300 * 60,
            recast: 300 * 60,
            attack: 0,
            defense: -15,
            accuracy: 0,
            evasion: 0,
            instant: false,
            charges: 0,
        },
    ])
}
pub fn divine_veil(c: Career) -> bool {
    crate::trait_book::best(c, crate::trait_book::id::DIVINE_VEIL).is_some()
}
/// Shared base Convert effect. The caller pays the ordinary ability recast even
/// when zero MP prevents an exchange, as in the selected historical baseline.
pub fn converted_resources(hp: u16, mp: u16, caps: crate::resources::Caps) -> Option<(u16, u16)> {
    (hp > 0 && mp > 0 && caps.hp > 0 && caps.mp > 0).then_some((mp.min(caps.hp), hp.min(caps.mp)))
}
pub fn catalog() -> &'static [Definition] {
    static C: std::sync::OnceLock<Vec<Definition>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let mut rows = parse(SOURCE).expect("immutable ability rules");
        rows.extend(parse_instants(INSTANT_SOURCE).expect("immutable instant ability rules"));
        rows.push(parse_resources(RESOURCE_SOURCE).expect("immutable resource ability rules"));
        rows.push(parse_healing(HEALING_SOURCE).expect("immutable healing ability rules"));
        rows.extend(parse_momentum(MOMENTUM_SOURCE).expect("immutable momentum ability rules"));
        rows
    })
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE)?;
    parse_instants(INSTANT_SOURCE)?;
    parse_resources(RESOURCE_SOURCE)?;
    parse_healing(HEALING_SOURCE)?;
    parse_momentum(MOMENTUM_SOURCE)?;
    if !HEALING_COMPANION_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_JOB_HEALING_COMPANIONS 1",
            "record JAH1 revision2 same128bytes first-companion-activation permanent-adoption",
            "policy assist living-placed-idle WHM15 combat-only one-action-per-tick no-refills",
            "policy critical-cure35 missing-exceeds-unsealed-potency WHM50-status-two-targets",
            "policy shared-mp-recasts paid-cast-latch paralysis-interruption-no-refund",
            "policy sealed-cure cheapest-sufficient-half-missing same-spell-channel",
            "policy veil selected-center radius10 line-of-sight living-active-party no-outsiders",
        ])
    {
        return Err("Unknown companion healing policy; preserve save".into());
    }
    Ok(())
}
fn companion_healing_identity() -> u64 {
    crate::area::fingerprint(
        &[
            HEALING_SOURCE.as_bytes(),
            HEALING_COMPANION_SOURCE.as_bytes(),
            &crate::companion_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
/// Identity of the frozen timed table only; JAB1 bytes stay migration-free.
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
/// Separate identity for the appended instant-ability extent.
pub fn extension_identity() -> u64 {
    crate::area::fingerprint(INSTANT_SOURCE.as_bytes())
}
fn resource_extension_identity() -> u64 {
    crate::area::fingerprint(&[INSTANT_SOURCE.as_bytes(), RESOURCE_SOURCE.as_bytes()].concat())
}
/// Identity of the appended JAB3 momentum block only.
pub fn momentum_identity() -> u64 {
    crate::area::fingerprint(MOMENTUM_SOURCE.as_bytes())
}
/// Authored reach approximation for the Chi Blast strike; the selected source page
/// states no distance, so this is an approximation rather than a retail value.
pub const CHI_BLAST_RANGE: f32 = 5.5;
/// Chi Blast coefficient: authored approximation, not a dated retail formula. Each
/// stored Boost charge adds one MND-scaled unit on top of the base strike.
pub fn chi_blast_damage(mnd: u16, charges: u8) -> u16 {
    (u32::from(mnd)
        .saturating_mul(u32::from(charges.max(1)))
        .saturating_add(u32::from(mnd) / 2)
        .min(u32::from(u16::MAX))) as u16
}
pub fn eligible(c: Career, a: Ability) -> bool {
    let d = a.definition();
    (c.main() == Some(d.job) && crate::melee_skills::career_level(c) >= d.level)
        || c.support_level_for_selected(crate::job_content::rules_for(c).expect("validated career"))
            .ok()
            .flatten()
            .is_some_and(|(j, l)| j == d.job && l >= d.level)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Actor {
    remaining: [u16; 11],
    recasts: [u16; 11],
    /// Stored Boost punches awaiting Chi Blast; never read by older extents.
    charges: u8,
    sealed_cast: Option<SealedCast>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SealedCast {
    spell: crate::spellbook::Spell,
    area: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    enabled: bool,
    instant_adopted: bool,
    resource_adopted: bool,
    healing_adopted: bool,
    companion_healing_adopted: bool,
    momentum_adopted: bool,
    actors: [Actor; 7],
}
impl State {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        if !crate::campaign::nation_play(c.campaign()) || !ready {
            return Err("Job abilities require the support-magic checkpoint".into());
        }
        if self.enabled {
            return Ok(false);
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn remaining(self, actor: u8, a: Ability) -> u16 {
        self.actors
            .get(actor as usize)
            .map_or(0, |s| s.remaining[a.index()])
    }
    pub fn recast(self, actor: u8, a: Ability) -> u16 {
        self.actors
            .get(actor as usize)
            .map_or(0, |s| s.recasts[a.index()])
    }
    /// Host supplies eligibility from the actor's actual main/support job levels.
    /// A failed transaction never starts a timer or changes another effect.
    pub fn begin(&mut self, actor: u8, a: Ability, eligible: bool) -> bool {
        if !self.enabled
            || !eligible
            || actor > 6
            || a.definition().instant && actor != 0
            || self.recast(actor, a) > 0
        {
            return false;
        }
        if Ability::MOMENTUM.contains(&a) && actor != 0 {
            return false;
        }
        if a == Ability::Boost && self.charges(actor) >= a.definition().charges {
            return false;
        }
        let d = a.definition();
        let s = &mut self.actors[actor as usize];
        s.remaining[a.index()] = d.duration;
        s.recasts[a.index()] = d.recast;
        if Ability::MOMENTUM.contains(&a) {
            self.momentum_adopted = true;
            if a == Ability::Boost {
                s.charges = s.charges.saturating_add(1);
            }
        }
        self.instant_adopted |= d.instant;
        self.resource_adopted |= a == Ability::Convert;
        self.healing_adopted |= a == Ability::DivineSeal;
        self.companion_healing_adopted |= a == Ability::DivineSeal && actor != 0;
        true
    }
    pub fn charges(self, actor: u8) -> u8 {
        self.actors
            .get(actor as usize)
            .map_or(0, |s| s.charges.min(Ability::Boost.definition().charges))
    }
    /// Spend every stored punch on one Chi Blast; returns how many were consumed.
    pub fn spend_charges(&mut self, actor: u8) -> u8 {
        let Some(s) = self.actors.get_mut(actor as usize) else {
            return 0;
        };
        let spent = s.charges;
        s.charges = 0;
        s.remaining[Ability::Boost.index()] = 0;
        spent
    }
    pub fn cancel(&mut self, actor: u8, a: Ability) -> bool {
        if actor > 6 || self.remaining(actor, a) == 0 {
            return false;
        }
        self.actors[actor as usize].remaining[a.index()] = 0;
        true
    }
    pub fn clear_effects(&mut self, actor: u8) {
        if let Some(s) = self.actors.get_mut(actor as usize) {
            s.remaining = [0; 11];
            s.charges = 0;
            s.sealed_cast = None;
        }
    }
    pub fn tick(&mut self) {
        for actor in &mut self.actors {
            for n in actor.remaining.iter_mut().chain(actor.recasts.iter_mut()) {
                *n = n.saturating_sub(1);
            }
        }
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let player = &mut self.actors[0];
        for a in Ability::EVERY {
            // A Divine Seal's recast proves its window and its sealed cast.
            if a == Ability::DivineSeal
                && (player.remaining[a.index()] > 0 || player.sealed_cast.is_some())
            {
                continue;
            }
            crate::ability_wait::cut(&mut player.recasts[a.index()], extra);
        }
    }
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, a: Ability, less: u32) {
        let d = a.definition();
        crate::ability_wait::today(
            &mut self.actors[0].recasts[a.index()],
            d.label,
            d.recast.into(),
            less,
        );
    }
    /// The abilities' waits of today (`crate::ability_wait::today`).
    pub(crate) fn today(&mut self) {
        for a in [Ability::Focus, Ability::Dodge, Ability::Chakra] {
            self.shorten(a, 0);
        }
    }
    /// Divine Seal's recast proves its window, so its merit runs the rest down
    /// faster once the window is over.
    pub(crate) fn shorten_divine_seal(&mut self, less: u32, now: u64) {
        const REST: u32 = 32_400;
        let i = Ability::DivineSeal.index();
        let player = &mut self.actors[0];
        if less > 0
            && less < REST
            && player.remaining[i] == 0
            && player.sealed_cast.is_none()
            && u32::from(player.recasts[i]) <= REST
        {
            let kept = (100 * (REST - less) / REST) as u8;
            crate::ability_wait::cut(
                &mut player.recasts[i],
                crate::ability_wait::extra(kept, now),
            );
        }
    }
    pub fn momentum_adopted(self) -> bool {
        self.momentum_adopted
    }
    /// Journal/save adoption marker for the appended JAM1 extent.
    pub fn momentum_revision(self) -> u32 {
        u32::from(self.momentum_adopted)
    }
    /// JAM1 record: one fixed twelve-byte slot per actor. All-zero means the
    /// profile never used a momentum action, so untouched saves keep their bytes.
    pub fn encode_momentum(self) -> [u8; MOMENTUM_RECORD_SIZE] {
        let mut b = [0; MOMENTUM_RECORD_SIZE];
        if !self.momentum_adopted {
            return b;
        }
        b[..4].copy_from_slice(b"JAM1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&momentum_identity().to_le_bytes());
        for (actor, s) in self.actors.iter().enumerate() {
            let at = 16 + actor * 12;
            b[at..at + 2].copy_from_slice(&s.remaining[Ability::Boost.index()].to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&s.recasts[Ability::Boost.index()].to_le_bytes());
            b[at + 4..at + 6].copy_from_slice(&s.recasts[Ability::ChiBlast.index()].to_le_bytes());
            b[at + 6..at + 8]
                .copy_from_slice(&s.remaining[Ability::Counterstance.index()].to_le_bytes());
            b[at + 8..at + 10]
                .copy_from_slice(&s.recasts[Ability::Counterstance.index()].to_le_bytes());
            b[at + 10] = s.charges;
        }
        b
    }
    pub fn decode_momentum(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != MOMENTUM_RECORD_SIZE {
            return Err("Invalid momentum record length".into());
        }
        if b == [0; MOMENTUM_RECORD_SIZE] {
            return Ok(());
        }
        if &b[..4] != b"JAM1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != momentum_identity().to_le_bytes()
        {
            return Err("Unknown momentum revision/header; preserve save".into());
        }
        let (boost, chi, counter) = (
            Ability::Boost.definition(),
            Ability::ChiBlast.definition(),
            Ability::Counterstance.definition(),
        );
        for actor in 0..7 {
            let e = &b[16 + actor * 12..28 + actor * 12];
            let read = |n: usize| u16::from_le_bytes(e[n..n + 2].try_into().unwrap());
            let (boost_left, boost_recast, chi_recast, counter_left, counter_recast) =
                (read(0), read(2), read(4), read(6), read(8));
            if e[11] != 0
                || e[10] > boost.charges
                || boost_left > boost.duration
                || boost_recast > boost.recast
                || chi_recast > chi.recast
                || counter_left > counter.duration
                || counter_recast > counter.recast
            {
                return Err("Invalid momentum entry; preserve save".into());
            }
            let s = &mut self.actors[actor];
            s.remaining[Ability::Boost.index()] = boost_left;
            s.recasts[Ability::Boost.index()] = boost_recast;
            s.recasts[Ability::ChiBlast.index()] = chi_recast;
            s.remaining[Ability::Counterstance.index()] = counter_left;
            s.recasts[Ability::Counterstance.index()] = counter_recast;
            s.charges = e[10];
        }
        self.momentum_adopted = true;
        Ok(())
    }
    fn modifier(self, actor: u8, pick: impl Fn(&Definition) -> i16) -> i32 {
        Ability::EVERY
            .into_iter()
            .filter(|a| self.remaining(actor, *a) > 0)
            .map(|a| i32::from(pick(a.definition())))
            .sum()
    }
    fn percent(base: u16, change: i32) -> u16 {
        ((u32::from(base) * (100 + change).max(0) as u32) / 100).min(u32::from(u16::MAX)) as u16
    }
    pub fn physical(self, actor: u8, base: u16) -> u16 {
        Self::percent(base, self.modifier(actor, |d| d.attack))
    }
    pub fn defense(self, actor: u8, base: u16) -> u16 {
        Self::percent(base, self.modifier(actor, |d| d.defense))
    }
    pub fn accuracy(self, actor: u8, base: u16) -> u16 {
        (i32::from(base) + self.modifier(actor, |d| d.accuracy)).clamp(0, i32::from(u16::MAX))
            as u16
    }
    pub fn evasion(self, actor: u8, base: u16) -> u16 {
        (i32::from(base) + self.modifier(actor, |d| d.evasion)).clamp(0, i32::from(u16::MAX)) as u16
    }
    pub fn validate(
        self,
        c: Career,
        ready: bool,
        alive: bool,
        party: crate::party_battle::State,
    ) -> Result<(), String> {
        if !self.enabled {
            if self != Self::default() {
                return Err("Disabled abilities retain state".into());
            }
            return Ok(());
        }
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Ability checkpoint prerequisites missing".into());
        }
        if self.resource_adopted && !self.instant_adopted {
            return Err("Resource ability lacks its instant record; preserve save".into());
        }
        if self.companion_healing_adopted && !self.healing_adopted {
            return Err("Companion healing lacks its healing record; preserve save".into());
        }
        for (i, s) in self.actors.iter().enumerate() {
            let seal = Ability::DivineSeal.index();
            if s.remaining[seal] > 0 && s.recasts[seal] != s.remaining[seal] + 32_400
                || s.sealed_cast.is_some_and(|cast| {
                    s.recasts[seal] == 0
                        || s.remaining[seal] > 0
                        || if i == 0 {
                            !alive || !eligible(c, Ability::DivineSeal)
                        } else {
                            let m = crate::party::Member::ALL[i - 1];
                            !c.party().is_active(m)
                                || party.actor(m).hp == 0
                                || crate::party_battle::job(m) != Job::WhiteMage
                                || party.level() < 15
                        }
                        || cast.area
                            && if i == 0 {
                                !divine_veil(c)
                            } else {
                                crate::party_battle::job(crate::party::Member::ALL[i - 1])
                                    != Job::WhiteMage
                                    || party.level() < 50
                            }
                })
            {
                return Err("Invalid healing ability context; preserve save".into());
            }
            for a in Ability::EVERY {
                let d = a.definition();
                if s.remaining[a.index()] > d.duration
                    || s.recasts[a.index()] > d.recast
                    || a == Ability::Convert && s.recasts[a.index()] > 0 && !self.resource_adopted
                    || a == Ability::DivineSeal
                        && (s.recasts[a.index()] > 0 || s.sealed_cast.is_some())
                        && !self.healing_adopted
                    || d.instant && s.recasts[a.index()] > 0 && (!self.instant_adopted || i != 0)
                    || Ability::MOMENTUM.contains(&a)
                        && (s.remaining[a.index()] > 0
                            || s.recasts[a.index()] > 0
                            || a == Ability::Boost && s.charges > 0)
                        && (!self.momentum_adopted || i != 0)
                    || (s.remaining[a.index()] > 0
                        && (if i == 0 {
                            !alive || !eligible(c, a)
                        } else {
                            let m = crate::party::Member::ALL[i - 1];
                            !c.party().is_active(m)
                                || party.actor(m).hp == 0
                                || crate::party_battle::job(m) != d.job
                                || party.level() < d.level
                        }))
                {
                    return Err("Invalid saved job ability timers/context".into());
                }
            }
        }
        Ok(())
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, party: crate::party_battle::State) {
        self.reconcile_player(c, alive);
        for m in crate::party::Member::ALL {
            if !c.party().is_active(m) || party.actor(m).hp == 0 {
                self.clear_effects(m as u8);
            } else {
                for a in Ability::EVERY {
                    let d = a.definition();
                    if crate::party_battle::job(m) != d.job || party.level() < d.level {
                        self.cancel(m as u8, a);
                        if a == Ability::DivineSeal {
                            self.clear_sealed_cast(m as u8);
                        }
                    }
                }
                if party.level() < 50 && self.actors[m as usize].sealed_cast.is_some_and(|s| s.area)
                {
                    self.clear_sealed_cast(m as u8);
                }
            }
        }
    }
    pub fn reconcile_player(&mut self, c: Career, alive: bool) {
        for a in Ability::EVERY {
            if !alive || !eligible(c, a) {
                self.cancel(0, a);
                if a == Ability::DivineSeal {
                    self.clear_sealed_cast(0);
                }
            }
        }
        if !divine_veil(c) && self.actors[0].sealed_cast.is_some_and(|s| s.area) {
            self.clear_sealed_cast(0);
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"JAB1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        let mut count = 0;
        for (actor, s) in self.actors.iter().enumerate() {
            for a in Ability::ALL {
                let r = s.remaining[a.index()];
                let c = s.recasts[a.index()];
                if r == 0 && c == 0 {
                    continue;
                }
                let at = 32 + count * 16;
                b[at] = actor as u8;
                b[at + 1] = a as u8;
                b[at + 2..at + 4].copy_from_slice(&r.to_le_bytes());
                b[at + 4..at + 6].copy_from_slice(&c.to_le_bytes());
                count += 1;
            }
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid job ability record length".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let count = u16::from_le_bytes(b[16..18].try_into().unwrap()) as usize;
        if &b[..4] != b"JAB1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || count > 35
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * 16..].iter().any(|v| *v != 0)
        {
            return Err("Unknown job ability revision/header".into());
        }
        let mut s = Self {
            enabled: true,
            ..Self::default()
        };
        let mut previous = None;
        for e in b[32..32 + count * 16].as_chunks::<16>().0 {
            let actor = e[0];
            let a = Ability::decode(e[1])?;
            let r = u16::from_le_bytes(e[2..4].try_into().unwrap());
            let c = u16::from_le_bytes(e[4..6].try_into().unwrap());
            let key = (actor, a as u8);
            if actor > 6
                || !Ability::ALL.contains(&a)
                || previous.is_some_and(|p| p >= key)
                || (r == 0 && c == 0)
                || r > a.definition().duration
                || c > a.definition().recast
                || e[6..].iter().any(|v| *v != 0)
            {
                return Err("Invalid ability entry".into());
            }
            previous = Some(key);
            s.actors[actor as usize].remaining[a.index()] = r;
            s.actors[actor as usize].recasts[a.index()] = c;
        }
        Ok(s)
    }
    /// First use adopts the separately keyed policy permanently, even after its
    /// recast expires. Untouched profiles retain their historical save bytes.
    pub fn requires_extension_record(self) -> bool {
        self.instant_adopted
    }
    pub fn extension_revision(self) -> u32 {
        if self.resource_adopted {
            2
        } else {
            u32::from(self.instant_adopted)
        }
    }
    pub fn healing_enabled(self) -> bool {
        self.healing_adopted
    }
    pub fn healing_revision(self) -> u32 {
        if self.companion_healing_adopted {
            2
        } else {
            u32::from(self.healing_adopted)
        }
    }
    pub fn sealed_spell(self, actor: u8) -> Option<crate::spellbook::Spell> {
        self.actors
            .get(actor as usize)
            .and_then(|a| a.sealed_cast.map(|s| s.spell))
    }
    /// Bind the consumed effect to the existing paid cast, rather than making
    /// another spell channel or deriving potency from the remaining buff later.
    pub fn begin_sealed_cast(
        &mut self,
        actor: u8,
        spell: crate::spellbook::Spell,
        veil: bool,
    ) -> bool {
        if actor > 6 || self.remaining(actor, Ability::DivineSeal) == 0 {
            return false;
        }
        let area = veil && crate::additional_magic::ailment(spell).is_some();
        if !spell.healing() && !area {
            return false;
        }
        let a = &mut self.actors[actor as usize];
        a.remaining[Ability::DivineSeal.index()] = 0;
        a.sealed_cast = Some(SealedCast { spell, area });
        true
    }
    pub fn clear_sealed_cast(&mut self, actor: u8) {
        if let Some(a) = self.actors.get_mut(actor as usize) {
            a.sealed_cast = None;
        }
    }
    pub fn healing_amount(self, actor: u8, spell: crate::spellbook::Spell, base: u16) -> u16 {
        if self
            .actors
            .get(actor as usize)
            .is_some_and(|a| a.sealed_cast == Some(SealedCast { spell, area: false }))
        {
            base.saturating_mul(2)
        } else {
            base
        }
    }
    pub fn veiled_cast(self, actor: u8, spell: crate::spellbook::Spell) -> bool {
        self.actors
            .get(actor as usize)
            .is_some_and(|a| a.sealed_cast == Some(SealedCast { spell, area: true }))
    }
    pub fn reconcile_casts(
        &mut self,
        real: crate::real_magic::State,
        party: crate::party_battle::State,
    ) {
        for (actor, state) in self.actors.iter_mut().enumerate() {
            let Some(seal) = state.sealed_cast else {
                continue;
            };
            let matches = if actor == 0 {
                real.cast().is_some_and(|c| c.spell == seal.spell)
            } else {
                let a = party.actor(crate::party::Member::ALL[actor - 1]);
                a.cast != u16::MAX && a.spell == seal.spell as u16
            };
            if !matches {
                state.sealed_cast = None;
            }
        }
    }
    pub fn validate_casts(
        self,
        real: crate::real_magic::State,
        party: crate::party_battle::State,
    ) -> Result<(), String> {
        let mut checked = self;
        checked.reconcile_casts(real, party);
        if checked != self {
            return Err("Healing seal lacks its paid cast; preserve save".into());
        }
        Ok(())
    }
    pub fn encode_healing(self) -> [u8; HEALING_RECORD_SIZE] {
        let mut b = [0; HEALING_RECORD_SIZE];
        if !self.healing_adopted {
            return b;
        }
        b[..4].copy_from_slice(b"JAH1");
        b[4..8].copy_from_slice(&self.healing_revision().to_le_bytes());
        b[8..16].copy_from_slice(
            &if self.companion_healing_adopted {
                companion_healing_identity()
            } else {
                crate::area::fingerprint(HEALING_SOURCE.as_bytes())
            }
            .to_le_bytes(),
        );
        for (i, a) in self.actors.iter().enumerate() {
            let e = &mut b[16 + i * 16..32 + i * 16];
            e[0] = i as u8;
            e[1] = a.sealed_cast.map_or(0, |s| if s.area { 2 } else { 1 });
            e[2..4].copy_from_slice(&a.remaining[Ability::DivineSeal.index()].to_le_bytes());
            e[4..6].copy_from_slice(&a.recasts[Ability::DivineSeal.index()].to_le_bytes());
            e[6..8].copy_from_slice(&a.sealed_cast.map_or(0, |s| s.spell as u16).to_le_bytes());
        }
        b
    }
    pub fn decode_healing(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != HEALING_RECORD_SIZE {
            return Err("Invalid healing ability extent; preserve save".into());
        }
        if self.healing_adopted {
            return if self.encode_healing() == b {
                Ok(())
            } else {
                Err("Healing ability state already restored; preserve save".into())
            };
        }
        if b == [0; HEALING_RECORD_SIZE] {
            return Ok(());
        }
        let revision = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let identity = match revision {
            1 => crate::area::fingerprint(HEALING_SOURCE.as_bytes()),
            2 => companion_healing_identity(),
            _ => return Err("Unknown healing ability revision; preserve save".into()),
        };
        if !self.enabled || &b[..4] != b"JAH1" || b[8..16] != identity.to_le_bytes() {
            return Err("Unknown healing ability revision; preserve save".into());
        }
        let mut next = *self;
        next.healing_adopted = true;
        next.companion_healing_adopted = revision == 2;
        for (i, e) in b[16..].as_chunks::<16>().0.iter().enumerate() {
            let r = u16::from_le_bytes(e[2..4].try_into().unwrap());
            let c = u16::from_le_bytes(e[4..6].try_into().unwrap());
            let spell = u16::from_le_bytes(e[6..8].try_into().unwrap());
            if e[0] as usize != i
                || e[8..].iter().any(|v| *v != 0)
                || r > Ability::DivineSeal.definition().duration
                || c > Ability::DivineSeal.definition().recast
                || r > 0 && (c != r + 32_400 || e[1] != 0)
                || e[1] > 2
                || (e[1] == 0) != (spell == 0)
                || spell != 0 && c == 0
            {
                return Err("Invalid healing ability timer/entry; preserve save".into());
            }
            let sealed = if spell == 0 {
                None
            } else {
                let spell = crate::spellbook::Spell::decode(spell)?;
                if e[1] == 1 && !spell.healing()
                    || e[1] == 2 && crate::additional_magic::ailment(spell).is_none()
                {
                    return Err("Invalid sealed spell identity; preserve save".into());
                }
                Some(SealedCast {
                    spell,
                    area: e[1] == 2,
                })
            };
            next.actors[i].remaining[Ability::DivineSeal.index()] = r;
            next.actors[i].recasts[Ability::DivineSeal.index()] = c;
            next.actors[i].sealed_cast = sealed;
        }
        *self = next;
        Ok(())
    }
    pub fn encode_extension(self) -> [u8; EXTENSION_RECORD_SIZE] {
        let mut b = [0; EXTENSION_RECORD_SIZE];
        if !self.enabled || !self.requires_extension_record() {
            return b;
        }
        b[..4].copy_from_slice(b"JAB2");
        b[4..8].copy_from_slice(&self.extension_revision().to_le_bytes());
        b[8..16].copy_from_slice(
            &if self.resource_adopted {
                resource_extension_identity()
            } else {
                extension_identity()
            }
            .to_le_bytes(),
        );
        let mut count = 0u16;
        for (actor, s) in self.actors.iter().enumerate() {
            for a in Ability::EXTENDED {
                let (r, c) = (s.remaining[a.index()], s.recasts[a.index()]);
                if r == 0 && c == 0 {
                    continue;
                }
                let at = 32 + count as usize * 8;
                b[at] = actor as u8;
                b[at + 1] = a as u8;
                b[at + 2..at + 4].copy_from_slice(&r.to_le_bytes());
                b[at + 4..at + 6].copy_from_slice(&c.to_le_bytes());
                count += 1;
            }
        }
        b[16..18].copy_from_slice(&count.to_le_bytes());
        b
    }
    /// An absent (all-zero) extension is legal for every older snapshot and must
    /// find no instant timers. Known revisions fill their slots exactly once.
    pub fn decode_extension(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != EXTENSION_RECORD_SIZE {
            return Err("Invalid instant ability extent".into());
        }
        if b == [0; EXTENSION_RECORD_SIZE] {
            if self.instant_adopted {
                return Err("Instant ability adoption cannot be removed; preserve save".into());
            }
            return Ok(());
        }
        if self.instant_adopted {
            return if self.encode_extension() == b {
                Ok(())
            } else {
                Err("Instant ability state already restored; preserve save".into())
            };
        }
        let count = u16::from_le_bytes(b[16..18].try_into().unwrap()) as usize;
        let version = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let identity = match version {
            1 => extension_identity(),
            2 => resource_extension_identity(),
            _ => return Err("Unknown instant ability revision; preserve save".into()),
        };
        if !self.enabled
            || &b[..4] != b"JAB2"
            || b[8..16] != identity.to_le_bytes()
            || count > 7
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * 8..].iter().any(|v| *v != 0)
        {
            return Err("Unknown instant ability revision/header".into());
        }
        let mut candidate = *self;
        candidate.instant_adopted = true;
        candidate.resource_adopted = version == 2;
        let mut previous = None;
        for e in b[32..32 + count * 8].as_chunks::<8>().0 {
            let actor = e[0];
            let a = Ability::decode(e[1])?;
            let r = u16::from_le_bytes(e[2..4].try_into().unwrap());
            let c = u16::from_le_bytes(e[4..6].try_into().unwrap());
            let key = (actor, a as u8);
            if actor != 0
                || !Ability::EXTENDED.contains(&a)
                || version == 1 && a != Ability::Chakra
                || previous.is_some_and(|p| p >= key)
                || (r == 0 && c == 0)
                || r != 0
                || c > a.definition().recast
                || e[6..].iter().any(|v| *v != 0)
            {
                return Err("Invalid instant ability entry".into());
            }
            previous = Some(key);
            candidate.actors[actor as usize].recasts[a.index()] = c;
        }
        *self = candidate;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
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
    #[test]
    fn unused_divine_seal_expires_or_cancels_without_refunding_cooldown_or_adoption() {
        let c = career(Job::WhiteMage, 50);
        let mut initial = State::default();
        initial.adopt(c, true).unwrap();
        assert!(initial.begin(0, Ability::DivineSeal, true));
        let mut expired = initial;
        for _ in 0..3600 {
            expired.tick();
        }
        assert_eq!(expired.remaining(0, Ability::DivineSeal), 0);
        assert_eq!(expired.recast(0, Ability::DivineSeal), 32_400);
        assert!(expired.healing_enabled());
        let mut cancelled = initial;
        assert!(cancelled.cancel(0, Ability::DivineSeal));
        assert_eq!(cancelled.recast(0, Ability::DivineSeal), 36_000);
        assert!(cancelled.healing_enabled());
        let mut defeated = initial;
        defeated.reconcile_player(c, false);
        assert_eq!(defeated, cancelled);
        let mut changed = initial;
        changed.begin_sealed_cast(0, crate::spellbook::Spell::Cure, false);
        changed.reconcile_player(career(Job::Warrior, 50), true);
        assert_eq!(changed, cancelled);
        changed
            .validate(career(Job::Warrior, 50), true, true, Default::default())
            .unwrap();
    }
    #[test]
    fn healing_revision_two_keeps_player_revision_one_and_rejects_partial_or_unknown_restore() {
        let mut base = State::default();
        base.adopt(career(Job::WhiteMage, 50), true).unwrap();
        let mut old = base;
        old.begin(0, Ability::DivineSeal, true);
        let original = old.encode_healing();
        assert_eq!(original[4..8], 1u32.to_le_bytes());
        let mut latest = old;
        latest.begin(
            crate::party::Member::SanDoriaHealer as u8,
            Ability::DivineSeal,
            true,
        );
        let upgraded = latest.encode_healing();
        assert_eq!(upgraded.len(), original.len());
        assert_eq!(upgraded[4..8], 2u32.to_le_bytes());
        assert_eq!(latest.encode(), old.encode());
        assert_eq!(latest.encode_extension(), old.encode_extension());
        for (bytes, expected) in [(original, old), (upgraded, latest)] {
            let mut restored = base;
            restored.decode_healing(&bytes).unwrap();
            assert_eq!(restored, expected);
            restored.decode_healing(&bytes).unwrap();
            assert!(restored.decode_healing(&[0; HEALING_RECORD_SIZE]).is_err());
        }
        for offset in [4, 8, 16, 17, 127] {
            let mut bytes = upgraded;
            bytes[offset] ^= 128;
            let mut restored = base;
            assert!(restored.decode_healing(&bytes).is_err());
            assert_eq!(restored, base);
        }
        for _ in 0..36_000 {
            latest.tick();
        }
        assert_eq!(latest.healing_revision(), 2);
        assert_eq!(old.encode_healing(), original);
    }
    #[test]
    fn losing_divine_veil_clears_only_the_committed_area_effect_and_keeps_payment() {
        use crate::spellbook::Spell;
        let mut base = State::default();
        base.adopt(career(Job::WhiteMage, 50), true).unwrap();
        base.begin(0, Ability::DivineSeal, true);
        let mut area = base;
        area.begin_sealed_cast(0, Spell::Paralyna, true);
        area.reconcile_player(career(Job::WhiteMage, 49), true);
        assert_eq!(area.sealed_spell(0), None);
        assert_eq!(area.recast(0, Ability::DivineSeal), 36_000);
        let mut cure = base;
        cure.begin_sealed_cast(0, Spell::Cure, true);
        cure.reconcile_player(career(Job::WhiteMage, 49), true);
        assert_eq!(cure.sealed_spell(0), Some(Spell::Cure));
        assert_eq!(cure.healing_amount(0, Spell::Cure, 30), 60);
        base.reconcile_player(career(Job::WhiteMage, 49), true);
        assert_eq!(base.remaining(0, Ability::DivineSeal), 3600);
    }
    #[test]
    fn divine_seal_and_divine_veil_use_earned_support_levels() {
        assert!(!eligible(career(Job::WhiteMage, 14), Ability::DivineSeal));
        assert!(eligible(career(Job::WhiteMage, 15), Ability::DivineSeal));
        assert!(!divine_veil(career(Job::WhiteMage, 49)));
        assert!(divine_veil(career(Job::WhiteMage, 50)));
        let mut c = career(Job::WhiteMage, 18);
        c.accept_elder_memories().unwrap();
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            bag.add(item, 1);
            c.trade_elder_memories(&mut bag);
        }
        c.observe_support_zone();
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(
            Job::Warrior,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(14)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.select_support(Some(Job::WhiteMage), context).unwrap();
        assert!(!eligible(c, Ability::DivineSeal));
        let rules = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::Warrior, rules).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(15)
                .unwrap()
                - xp,
            rules,
        )
        .unwrap();
        assert!(eligible(c, Ability::DivineSeal));
        assert!(!divine_veil(c), "a White Mage support of 15");
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.set_solo_trial(true).unwrap();
        assert!(!eligible(c, Ability::DivineSeal));
    }
    #[test]
    fn healing_record_preserves_jab1_jab2_and_rejects_unknown_or_partial_restore() {
        use crate::spellbook::Spell;
        let mut state = State::default();
        state.adopt(career(Job::WhiteMage, 50), true).unwrap();
        state.begin(0, Ability::Chakra, true);
        state.begin(0, Ability::Convert, true);
        let prefix = state;
        let old = (state.encode(), state.encode_extension());
        assert!(state.begin(0, Ability::DivineSeal, true));
        assert_eq!((state.encode(), state.encode_extension()), old);
        for _ in 0..37 {
            state.tick();
        }
        let bytes = state.encode_healing();
        let mut restored = State::decode(&state.encode()).unwrap();
        restored
            .decode_extension(&state.encode_extension())
            .unwrap();
        restored.decode_healing(&bytes).unwrap();
        assert_eq!(restored, state);
        restored.decode_healing(&bytes).unwrap();
        assert!(restored.decode_healing(&[0; HEALING_RECORD_SIZE]).is_err());
        assert_eq!(restored, state);
        for at in [0, 4, 8, 16, 17, 18, 20, 22, 24, 112, 127] {
            let mut bad = bytes;
            bad[at] ^= 128;
            let mut unchanged = prefix;
            assert!(unchanged.decode_healing(&bad).is_err(), "offset {at}");
            assert_eq!(unchanged, prefix);
        }
        assert!(!state.begin_sealed_cast(0, Spell::Regen, true));
        assert!(!state.begin_sealed_cast(0, Spell::Raise, true));
        assert_eq!(state.encode_healing(), bytes);
        assert!(state.begin_sealed_cast(0, Spell::Cure, false));
        assert_eq!(state.remaining(0, Ability::DivineSeal), 0);
        assert_eq!(state.healing_amount(0, Spell::Cure, 30), 60);
        assert_eq!(state.healing_amount(0, Spell::CureII, 90), 90);
        let mut resumed = prefix;
        resumed.decode_healing(&state.encode_healing()).unwrap();
        assert_eq!(resumed.sealed_spell(0), Some(Spell::Cure));
        resumed.reconcile_casts(Default::default(), Default::default());
        assert_eq!(resumed.sealed_spell(0), None);
        assert_eq!(resumed.remaining(0, Ability::DivineSeal), 0);
        assert_eq!(resumed.recast(0, Ability::DivineSeal), 35_963);
        for _ in 37..36_000 {
            resumed.tick();
        }
        assert!(resumed.healing_enabled());
        assert_eq!(resumed.recast(0, Ability::DivineSeal), 0);
        let mut expired = prefix;
        expired.decode_healing(&resumed.encode_healing()).unwrap();
        assert!(expired.healing_enabled());
    }
    #[test]
    fn convert_uses_current_resources_and_caps_without_creating_resources() {
        use crate::resources::Caps;
        validate_definition().unwrap();
        assert!(!eligible(career(Job::RedMage, 39), Ability::Convert));
        assert!(eligible(career(Job::RedMage, 40), Ability::Convert));
        assert!(!eligible(career(Job::BlackMage, 50), Ability::Convert));
        assert_eq!(Ability::Convert.definition().recast, 36_000);
        assert_eq!(Ability::Convert.definition().duration, 0);
        let caps = Caps { hp: 800, mp: 300 };
        for (hp, mp, expected) in [
            (700, 120, Some((120, 300))),
            (120, 280, Some((280, 120))),
            (1, 1, Some((1, 1))),
            (500, 0, None),
            (0, 100, None),
        ] {
            let exchanged = converted_resources(hp, mp, caps);
            assert_eq!(exchanged, expected);
            if let Some((new_hp, new_mp)) = exchanged {
                assert!(u32::from(new_hp) + u32::from(new_mp) <= u32::from(hp) + u32::from(mp));
            }
        }
        assert_eq!(
            converted_resources(200, 700, Caps { hp: 300, mp: 800 }),
            Some((300, 200))
        );
    }
    #[test]
    fn convert_revision_preserves_chakra_bytes_and_rejects_downgrades_atomically() {
        let mut state = State::default();
        state.adopt(career(Job::RedMage, 40), true).unwrap();
        let empty = state;
        let frozen = state.encode();
        assert!(state.begin(0, Ability::Chakra, true));
        let old = state.encode_extension();
        assert_eq!(old[4..8], 1u32.to_le_bytes());
        assert_eq!(old[8..16], extension_identity().to_le_bytes());
        let mut previous = empty;
        previous.decode_extension(&old).unwrap();
        assert_eq!(previous.encode_extension(), old);
        assert!(!state.begin(1, Ability::Convert, true));
        assert!(!state.begin(0, Ability::Convert, false));
        assert_eq!(state.encode_extension(), old);
        assert!(state.begin(0, Ability::Convert, true));
        let current = state.encode_extension();
        assert_eq!(state.encode(), frozen);
        assert_eq!(state.extension_revision(), 2);
        assert_eq!(current[32..40], old[32..40]);
        assert_eq!(state.recast(0, Ability::Chakra), 18_000);
        assert_eq!(state.recast(0, Ability::Convert), 36_000);
        let mut restored = empty;
        restored.decode_extension(&current).unwrap();
        restored.decode_extension(&current).unwrap();
        assert_eq!(restored, state);
        assert!(restored.decode_extension(&old).is_err());
        assert_eq!(restored, state);
        let mut disguised = current;
        disguised[4..8].copy_from_slice(&1u32.to_le_bytes());
        disguised[8..16].copy_from_slice(&extension_identity().to_le_bytes());
        let mut untouched = empty;
        assert!(untouched.decode_extension(&disguised).is_err());
        assert_eq!(
            untouched, empty,
            "late invalid entry must not apply Chakra first"
        );
        let mut excessive = current;
        excessive[44..46].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(untouched.decode_extension(&excessive).is_err());
        assert_eq!(untouched, empty);
        for at in [4, 8, 16, 40, 41, 42, 46, 48, 87] {
            let mut bad = current;
            bad[at] ^= 128;
            let mut unchanged = empty;
            assert!(unchanged.decode_extension(&bad).is_err(), "offset {at}");
            assert_eq!(unchanged, empty);
        }
        for _ in 0..36_000 {
            restored.tick();
        }
        assert_eq!(restored.recast(0, Ability::Convert), 0);
        assert_eq!(restored.extension_revision(), 2);
        let mut expired = empty;
        expired
            .decode_extension(&restored.encode_extension())
            .unwrap();
        assert_eq!(expired, restored);
    }
    #[test]
    fn chakra_pays_historical_recast_without_duration_and_preserves_frozen_jab1() {
        validate_definition().unwrap();
        assert!(parse_instants("FFXI_JOB_INSTANTS 2").is_err());
        assert!(!eligible(career(Job::Monk, 34), Ability::Chakra));
        assert!(eligible(career(Job::Monk, 35), Ability::Chakra));
        assert!(!eligible(career(Job::Warrior, 50), Ability::Chakra));
        assert_eq!(Ability::Chakra.definition().recast, 300 * 60);
        let mut state = State::default();
        state.adopt(career(Job::Monk, 35), true).unwrap();
        let frozen = state.encode();
        assert!(!state.requires_extension_record());
        assert!(!state.begin(1, Ability::Chakra, true));
        assert!(!state.begin(0, Ability::Chakra, false));
        assert!(state.begin(0, Ability::Chakra, true));
        assert_eq!(state.remaining(0, Ability::Chakra), 0);
        assert_eq!(state.recast(0, Ability::Chakra), 18_000);
        assert!(!state.cancel(0, Ability::Chakra));
        assert!(!state.begin(0, Ability::Chakra, true));
        assert_eq!(state.encode(), frozen);
        for _ in 0..37 {
            state.tick();
        }
        let extension = state.encode_extension();
        let mut restored = State::decode(&frozen).unwrap();
        restored.decode_extension(&extension).unwrap();
        assert_eq!(restored, state);
        restored.reconcile_player(career(Job::Warrior, 50), false);
        assert_eq!(restored, state);
        restored.decode_extension(&extension).unwrap();
        assert_eq!(restored, state);
        assert!(restored
            .decode_extension(&[0; EXTENSION_RECORD_SIZE])
            .is_err());
        assert_eq!(restored, state);
        for _ in 37..18_000 {
            restored.tick();
        }
        assert_eq!(restored.recast(0, Ability::Chakra), 0);
        assert!(restored.requires_extension_record());
        let mut expired = State::decode(&frozen).unwrap();
        expired
            .decode_extension(&restored.encode_extension())
            .unwrap();
        assert_eq!(expired, restored);
    }
    #[test]
    fn instant_extension_rejects_corruption_atomically_and_cannot_hide_in_jab1() {
        let mut state = State::default();
        state.adopt(career(Job::Monk, 35), true).unwrap();
        let empty = state;
        state.begin(0, Ability::Chakra, true);
        let extension = state.encode_extension();
        for at in [0, 4, 8, 16, 18, 31, 32, 33, 34, 36, 38, 40, 87] {
            let mut bad = extension;
            bad[at] ^= 128;
            let mut candidate = empty;
            assert!(candidate.decode_extension(&bad).is_err(), "offset {at}");
            assert_eq!(candidate, empty);
        }
        assert!(State::default().decode_extension(&extension).is_err());
        let mut duplicate = extension;
        duplicate[16..18].copy_from_slice(&2u16.to_le_bytes());
        duplicate[40..48].copy_from_slice(&extension[32..40]);
        let mut unchanged = empty;
        assert!(unchanged.decode_extension(&duplicate).is_err());
        assert_eq!(
            unchanged, empty,
            "a later invalid entry partially restored state"
        );
        assert!(state.decode_extension(&extension[..87]).is_err());
        let mut timed = empty;
        timed.begin(0, Ability::Focus, true);
        let mut bad = timed.encode();
        bad[33] = Ability::Chakra as u8;
        bad[34..36].copy_from_slice(&0u16.to_le_bytes());
        bad[36..38].copy_from_slice(&18_000u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut absent = empty;
        absent
            .decode_extension(&[0; EXTENSION_RECORD_SIZE])
            .unwrap();
        assert_eq!(absent, empty);
    }
    #[test]
    fn chakra_support_needs_earned_monk35_and_is_disabled_during_solo_trials() {
        let mut c = career(Job::Monk, 35);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            bag.add(item, 1);
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        c.observe_support_zone();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(
            Job::Warrior,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(34)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.select_support(Some(Job::Monk), context).unwrap();
        assert!(!eligible(c, Ability::Chakra));
        let rules = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::Warrior, rules).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(35)
                .unwrap()
                - xp,
            rules,
        )
        .unwrap();
        assert!(eligible(c, Ability::Chakra));
        c.set_solo_trial(true).unwrap();
        assert!(!eligible(c, Ability::Chakra));
        c.set_solo_trial(false).unwrap();
        c.select_support(None, context).unwrap();
        c.change_main(
            Job::RedMage,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(40)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(eligible(c, Ability::Convert));
        c.change_main(
            Job::Warrior,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.unlock_stars().unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::Warrior, rules).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap()
                - xp,
            rules,
        )
        .unwrap();
        c.select_support(Some(Job::RedMage), context).unwrap();
        assert_eq!(
            c.support_level_for_selected(rules).unwrap(),
            Some((Job::RedMage, 40))
        );
        assert!(
            eligible(c, Ability::Convert),
            "a support Red Mage 40 has Convert"
        );
    }
    #[test]
    fn acquired_levels_modifiers_stack_additively_and_cancellation_keeps_recast() {
        validate_definition().unwrap();
        let c = career(Job::Warrior, 50);
        let mut s = State::default();
        s.adopt(c, true).unwrap();
        assert!(eligible(c, Ability::Berserk));
        assert!(!eligible(career(Job::Warrior, 14), Ability::Berserk));
        assert!(!eligible(c, Ability::Focus));
        assert!(s.begin(0, Ability::Berserk, true));
        assert_eq!(s.physical(0, 100), 125);
        assert_eq!(s.defense(0, 100), 75);
        let before = s;
        assert!(!s.begin(0, Ability::Berserk, true));
        assert_eq!(s, before);
        assert!(!s.begin(0, Ability::Focus, false));
        assert_eq!(s, before);
        assert!(s.begin(0, Ability::Defender, true));
        assert_eq!(s.physical(0, 100), 100);
        assert_eq!(s.defense(0, 100), 100);
        assert!(s.begin(0, Ability::Aggressor, true));
        assert_eq!(s.accuracy(0, 100), 125);
        assert_eq!(s.evasion(0, 100), 75);
        assert_eq!(s.evasion(0, 5), 0);
        assert!(s.cancel(0, Ability::Berserk));
        assert_eq!(s.physical(0, 100), 75);
        assert_eq!(s.recast(0, Ability::Berserk), 18000);
        s.clear_effects(0);
        assert_eq!(s.recast(0, Ability::Defender), 10800);
        assert_eq!(s.defense(0, 100), 100);
        for _ in 0..10800 {
            s.tick();
        }
        assert_eq!(s.recast(0, Ability::Defender), 0);
        assert_eq!(s.recast(0, Ability::Berserk), 7200);
        let m = career(Job::Monk, 25);
        assert!(eligible(m, Ability::Focus));
        assert!(s.begin(0, Ability::Focus, true));
        assert!(s.begin(0, Ability::Dodge, true));
        assert_eq!(s.accuracy(0, 100), 120);
        assert_eq!(s.evasion(0, 100), 120);
        assert_eq!(s.remaining(0, Ability::Focus), 7200);
    }
    #[test]
    fn keyed_codec_rejects_unknown_versions_duplicates_padding_and_preserves_exact_phase() {
        let mut s = State::default();
        s.adopt(career(Job::Warrior, 50), true).unwrap();
        s.begin(0, Ability::Berserk, true);
        s.begin(2, Ability::Defender, true);
        for _ in 0..37 {
            s.tick();
        }
        let b = s.encode();
        assert_eq!(State::decode(&b).unwrap(), s);
        for offset in [0, 4, 8, 16, 18, 31, 32, 33, 34, 36, 38, 48, 49, 54, 639] {
            let mut bad = b;
            bad[offset] ^= 128;
            assert!(State::decode(&bad).is_err(), "{offset}");
        }
        let mut bad = b;
        bad[48..64].copy_from_slice(&b[32..48]);
        assert!(State::decode(&bad).is_err());
        assert!(State::decode(&b[..639]).is_err());
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        let mut restored = State::decode(&b).unwrap();
        s.tick();
        restored.tick();
        assert_eq!(s, restored);
    }
    #[test]
    fn support_is_held_to_the_main_level_whatever_the_other_job_earned() {
        let mut c = career(Job::Warrior, 50);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            bag.add(item, 1);
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(
            Job::WhiteMage,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(44)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::Warrior), context).unwrap());
        assert!(eligible(c, Ability::Berserk));
        assert!(eligible(c, Ability::Defender));
        assert!(!eligible(c, Ability::Aggressor));
    }
}
