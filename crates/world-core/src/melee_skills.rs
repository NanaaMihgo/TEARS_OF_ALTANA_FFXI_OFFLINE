//! Character-owned combat proficiency and saved host randomness. Published
//! legacy counters remain intact; this is an explicit new melee policy.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
};
pub const RECORD_SIZE: usize = 256;
pub const RANGED_RECORD_SIZE: usize = crate::ranged_skills::RECORD_SIZE;
pub const DEFENSE_RECORD_SIZE: usize = crate::defensive_skills::RECORD_SIZE;
pub const EXTENSION_RECORD_SIZE: usize = crate::extra_skills::RECORD_SIZE;
pub const SOURCE: &str = include_str!("../content/campaign/melee-skills.txt");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Skill {
    HandToHand = 1,
    Dagger = 2,
    Sword = 3,
    GreatSword = 4,
    Axe = 5,
    GreatAxe = 6,
    Scythe = 7,
    Polearm = 8,
    Katana = 9,
    GreatKatana = 10,
    Club = 11,
    Staff = 12,
    Archery = 25,
    Marksmanship = 26,
    Throwing = 27,
    Guard = 28,
    Evasion = 29,
    Shield = 30,
    Parry = 31,
}
impl Skill {
    /// Frozen six-skill SKL1 domain. New skills live only in SKX1.
    pub const ALL: [Self; 6] = [
        Self::HandToHand,
        Self::Dagger,
        Self::Sword,
        Self::Club,
        Self::Staff,
        Self::Evasion,
    ];
    pub const EXTENDED: [Self; 5] = [
        Self::GreatSword,
        Self::Axe,
        Self::GreatAxe,
        Self::Scythe,
        Self::Polearm,
    ];
    pub const DEFENSIVE: [Self; 3] = [Self::Guard, Self::Shield, Self::Parry];
    pub const RANGED: [Self; 3] = [Self::Archery, Self::Marksmanship, Self::Throwing];
    /// The seventeen pre-blade indices remain the RRK1/frozen consumer domain.
    pub const LEGACY: [Self; 17] = [
        Self::HandToHand,
        Self::Dagger,
        Self::Sword,
        Self::Club,
        Self::Staff,
        Self::Evasion,
        Self::GreatSword,
        Self::Axe,
        Self::GreatAxe,
        Self::Scythe,
        Self::Polearm,
        Self::Guard,
        Self::Shield,
        Self::Parry,
        Self::Archery,
        Self::Marksmanship,
        Self::Throwing,
    ];
    pub const EVERY: [Self; 19] = {
        let mut skills = [Self::Katana; 19];
        let mut index = 0;
        while index < Self::LEGACY.len() {
            skills[index] = Self::LEGACY[index];
            index += 1;
        }
        skills[17] = Self::Katana;
        skills[18] = Self::GreatKatana;
        skills
    };
    pub fn index(self) -> usize {
        Self::EVERY.iter().position(|s| *s == self).unwrap()
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::HandToHand => "Hand-to-Hand",
            Self::Dagger => "Dagger",
            Self::Sword => "Sword",
            Self::GreatSword => "Great Sword",
            Self::Axe => "Axe",
            Self::GreatAxe => "Great Axe",
            Self::Scythe => "Scythe",
            Self::Polearm => "Polearm",
            Self::Katana => "Katana",
            Self::GreatKatana => "Great Katana",
            Self::Club => "Club",
            Self::Staff => "Staff",
            Self::Evasion => "Evasion",
            Self::Archery => "Archery",
            Self::Marksmanship => "Marksmanship",
            Self::Throwing => "Throwing",
            Self::Guard => "Guard",
            Self::Shield => "Shield",
            Self::Parry => "Parrying",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::HandToHand => "h2h",
            Self::Dagger => "dagger",
            Self::Sword => "sword",
            Self::GreatSword => "greatsword",
            Self::Axe => "axe",
            Self::GreatAxe => "greataxe",
            Self::Scythe => "scythe",
            Self::Polearm => "polearm",
            Self::Katana => "katana",
            Self::GreatKatana => "greatkatana",
            Self::Club => "club",
            Self::Staff => "staff",
            Self::Evasion => "evasion",
            Self::Archery => "archery",
            Self::Marksmanship => "marksmanship",
            Self::Throwing => "throwing",
            Self::Guard => "guard",
            Self::Shield => "shield",
            Self::Parry => "parry",
        }
    }
}
struct Catalog {
    ranks: [[Option<usize>; 6]; 6],
    caps: [[u16; 75]; 9],
}
pub const RANKS: [&str; 9] = ["A+", "A-", "B+", "B", "B-", "C+", "C", "D", "E"];
fn catalog() -> &'static Catalog {
    static C: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
    C.get_or_init(|| parse(SOURCE).expect("immutable skill caps"))
}
fn parse(s: &str) -> Result<Catalog, String> {
    let mut c = Catalog {
        ranks: [[None; 6]; 6],
        caps: [[0; 75]; 9],
    };
    let mut skills = 0u8;
    let mut caps = 0u16;
    let mut policy = 0u8;
    let mut lines = s.lines().filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_MELEE_SKILLS 1") {
        return Err("Unknown melee definitions".into());
    }
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("skill") if f.len() == 8 => {
                let i = Skill::ALL
                    .iter()
                    .position(|s| s.key() == f[1])
                    .ok_or("Unknown skill key")?;
                if skills & (1 << i) != 0 {
                    return Err("Repeated skill".into());
                }
                skills |= 1 << i;
                for (j, rank) in f[2..].iter().enumerate() {
                    c.ranks[i][j] = if *rank == "--" {
                        None
                    } else {
                        Some(
                            RANKS
                                .iter()
                                .position(|r| r == rank)
                                .ok_or("Unknown skill rank")?,
                        )
                    };
                }
            }
            Some("cap") if f.len() == 77 => {
                let i = RANKS
                    .iter()
                    .position(|r| *r == f[1])
                    .ok_or("Unknown cap rank")?;
                if caps & (1 << i) != 0 {
                    return Err("Repeated cap rank".into());
                }
                caps |= 1 << i;
                for (j, v) in f[2..].iter().enumerate() {
                    c.caps[i][j] = v.parse().map_err(|_| "Invalid skill cap")?;
                }
                if c.caps[i][0] == 0
                    || c.caps[i][74] > 276
                    || c.caps[i].windows(2).any(|w| w[0] >= w[1])
                {
                    return Err("Invalid cap sequence".into());
                }
            }
            Some("policy") if line == "policy hit75 difference-half positive-level-penalty2 clamp20-95 gain-half-chance-0.1-to-0.5 target-job-cap rng-xorshift64 saved-stream" && policy & 1 == 0 => policy |= 1,
            Some("policy") if line == "policy tp-pre2014 scaled10 incoming-physical-third enemy-delay240 h2h-half-round no-haste-reduction; weaponskill-hit75 difference-half positive-level-penalty2 clamp20-95 per-hit saved-stream" && policy & 2 == 0 => policy |= 2,
            _ => return Err("Invalid skill row".into()),
        }
    }
    if skills != 63 || caps != 511 || policy != 3 {
        return Err("Missing skill ranks/caps".into());
    }
    Ok(c)
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}
/// Shared frozen grade table, also used by earned magic skills.
pub fn grade_cap(rank: &str, level: u8) -> u16 {
    RANKS.iter().position(|r| *r == rank).map_or(0, |r| {
        crate::post75::continue_cap(
            catalog().caps[r][usize::from(level.clamp(1, 75)) - 1],
            level,
        )
    })
}
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    if crate::blade_skills::index(skill).is_some() {
        return crate::blade_skills::cap(job, level, skill);
    }
    // A roster-only job is graded in exactly one place: the appended roster table.
    // Its ranks must never fall through to the encoded tables, which are frozen and
    // hold no column for it.
    if job.frozen().is_none() {
        let grade = crate::roster_ranks::grade(job, skill);
        // Bard's sword and, from re795, the expansion jobs' C- grades.
        if grade == Some("C-") {
            return crate::defensive_skills::grade_cap("C-", level);
        }
        return grade
            .and_then(|grade| RANKS.iter().position(|candidate| *candidate == grade))
            .map_or(0, |rank| {
                crate::post75::continue_cap(
                    catalog().caps[rank][usize::from(level.clamp(1, 75)) - 1],
                    level,
                )
            });
    }
    if Skill::RANGED.contains(&skill) {
        return crate::ranged_skills::cap(job, level, skill);
    }
    if Skill::DEFENSIVE.contains(&skill) {
        return crate::defensive_skills::cap(job, level, skill);
    }
    if Skill::EXTENDED.contains(&skill) {
        return crate::extra_skills::cap(job, level, skill);
    }
    catalog().ranks[skill.index()][job as usize - 1].map_or(0, |r| {
        crate::post75::continue_cap(
            catalog().caps[r][usize::from(level.clamp(1, 75)) - 1],
            level,
        )
    })
}
pub fn career_level(c: Career) -> u8 {
    c.main()
        .and_then(|j| c.progress(j, crate::job_content::rules_for(c).ok()?).ok())
        .map_or(1, |p| p.level)
}
/// The level a career has `job` at: its main job's, or its support job's; 0
/// for a job it has as neither.
pub fn job_level(c: Career, job: Job) -> u8 {
    if c.main() == Some(job) {
        return career_level(c);
    }
    crate::job_content::rules_for(c)
        .ok()
        .and_then(|rules| c.support_level_for_selected(rules).ok().flatten())
        .filter(|(sub, _)| *sub == job)
        .map_or(0, |(_, level)| level)
}
pub fn active_cap(c: Career, s: Skill) -> u16 {
    let main = c.main().map_or(0, |j| cap(j, career_level(c), s));
    let sub = c
        .support_level_for_selected(crate::job_content::rules_for(c).expect("validated career"))
        .ok()
        .flatten()
        .map_or(0, |(j, l)| cap(j, l, s));
    main.max(sub)
}
pub fn weapon(b: Bag) -> Skill {
    if b.weapon.is_some_and(|item| item as u32 == 16766) {
        return Skill::Dagger;
    }
    if let Some(family) = b.weapon.and_then(crate::artifact_gear::skill) {
        return family;
    }
    // The kept Assault and Vigil weapons (LandSandBoat's skill).
    if let Some(family) = b.weapon.and_then(crate::kept_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::blue_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::ninja_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::gear_extensions::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::blade_gear::family) {
        return family;
    }
    // re816: the Sowilo Claymore is a great sword.
    if b.weapon == Some(crate::inventory::Item::SowiloClaymore) {
        return Skill::GreatSword;
    }
    if let Some(family) = b.weapon.and_then(crate::summoner_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::dragoon_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::beastmaster_gear::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::samurai_rewards::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::dark_knight_rewards::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::paladin_rewards::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::artifact_chains::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::family_weapons::family) {
        return family;
    }
    if let Some(family) = b.weapon.and_then(crate::progression_weapons::family) {
        return family;
    }
    match b.weapon {
        Some(i) if crate::midgame::dagger(i) => Skill::Dagger,
        Some(i) if crate::midgame::staff(i) => Skill::Staff,
        Some(i) if crate::midgame::club(i) => Skill::Club,
        Some(i) if crate::midgame::is_hand_to_hand(i) => Skill::HandToHand,
        Some(Item::OnionSword | Item::BronzeSword | Item::Longsword | Item::MythrilDegen) => {
            Skill::Sword
        }
        _ => Skill::HandToHand,
    }
}
pub fn npc_weapon(job: Job) -> Skill {
    match job {
        Job::Warrior | Job::RedMage => Skill::Sword,
        Job::Monk => Skill::HandToHand,
        Job::WhiteMage => Skill::Club,
        Job::BlackMage => Skill::Staff,
        Job::Thief => Skill::Dagger,
        Job::Ninja => Skill::Katana,
        Job::Samurai => Skill::GreatKatana,
        // Roster-only jobs gain their authored NPC weapon with their own pack;
        // until then an NPC of that job fights unarmed rather than guessing.
        _ => Skill::HandToHand,
    }
}
/// Authored stat contribution until racial/job DEX/AGI and gear modifiers land.
fn base_stat(level: u8) -> u16 {
    (6 + u16::from(level) / 2) / 2
}
fn skill_accuracy(s: u16) -> u16 {
    s.min(200) + s.saturating_sub(200) * 9 / 10
}
pub fn npc_accuracy(job: Job, level: u8) -> u16 {
    skill_accuracy(cap(job, level, npc_weapon(job))) + base_stat(level)
}
pub fn npc_evasion(job: Job, level: u8) -> u16 {
    skill_accuracy(cap(job, level, Skill::Evasion)) + base_stat(level)
}
pub fn enemy_stat(level: u8) -> u16 {
    skill_accuracy(crate::post75::continue_cap(
        catalog().caps[0][usize::from(level.clamp(1, 75)) - 1],
        level,
    )) + base_stat(level)
}
pub fn hit_rate(acc: u16, eva: u16, attacker: u8, defender: u8) -> u8 {
    let difference = i32::from(acc) - i32::from(eva);
    (75 + difference.div_euclid(2) - 2 * (i32::from(defender) - i32::from(attacker)).max(0))
        .clamp(20, 95) as u8
}
/// Pre2014 TP in the retained0..3000 display; rational integer arithmetic floors
/// to one tenth of the old display, rather than using the post2014 formula.
pub fn tp_for_delay(delay: u16) -> u16 {
    let d = i32::from(delay);
    let v = match d {
        ..=180 => 50 + ((d - 180) * 15).div_euclid(180),
        181..=450 => 50 + (d - 180) * 65 / 270,
        451..=480 => 115 + (d - 450) * 15 / 30,
        481..=530 => 130 + (d - 480) * 15 / 50,
        _ => 145 + (d - 530) * 35 / 470,
    };
    v.clamp(1, 3000) as u16
}
pub fn player_delay(c: Career, b: Bag) -> u16 {
    let delay = crate::weapon_timing::cycle(c, b);
    if crate::campaign_timing::hands(c, b) == 2 {
        delay / 2
    } else {
        delay
    }
}
pub fn project_studies(c: &mut crate::authority::Checkpoint) {
    if !c.tactical.skills.enabled() {
        return;
    }
    c.sword_study =
        crate::sword_study::Study::from_skill_projection(c.tactical.skills.raw(Skill::Sword) / 10);
    c.staff_study =
        crate::staff_study::Study::from_skill_projection(c.tactical.skills.raw(Skill::Staff) / 10);
    c.dagger_study = crate::dagger_study::Study::from_skill_projection(
        c.tactical.skills.raw(Skill::Dagger) / 10,
    );
    c.hand_study = crate::hand_study::Study::from_skill_projection(
        c.tactical.skills.raw(Skill::HandToHand) / 10,
    );
}
/// The old bounded study records are compatibility projections, never a second
/// source of numeric skill progress in an adopted campaign.
pub fn validate_studies(c: &crate::authority::Checkpoint) -> Result<(), String> {
    validate_projection(
        c.tactical.skills,
        c.party_battle,
        [
            (c.sword_study.enabled(), c.sword_study.proficiency()),
            (c.staff_study.enabled(), c.staff_study.proficiency()),
            (c.dagger_study.enabled(), c.dagger_study.proficiency()),
            (c.hand_study.enabled(), c.hand_study.proficiency()),
        ],
    )
}
pub fn validate_projection(
    skills: State,
    party: crate::party_battle::State,
    studies: [(bool, u16); 4],
) -> Result<(), String> {
    if !skills.enabled() {
        return Ok(());
    }
    if !party.tiered_magic() {
        return Err("Combat skills require the companion-magic checkpoint".into());
    }
    let expected = [Skill::Sword, Skill::Staff, Skill::Dagger, Skill::HandToHand]
        .map(|s| (true, (skills.raw(s) / 10).min(5)));
    if expected != studies {
        return Err("Legacy study projection differs from numeric combat skills".into());
    }
    Ok(())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
fn legacy_identity() -> u64 {
    crate::area::fingerprint(SOURCE.replace(
        "policy tp-pre2014 scaled10 incoming-physical-third enemy-delay240 h2h-half-round no-haste-reduction; weaponskill-hit75 difference-half positive-level-penalty2 clamp20-95 per-hit saved-stream",
        "policy tp-pre2014 scaled10 incoming-physical-third enemy-delay240 h2h-half-round no-haste-reduction no-weapon-skill-skillups",
    ).as_bytes())
}
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    enabled: bool,
    values: [u16; 6],
    rng: u64,
    extension: crate::extra_skills::Progress,
    defense: crate::defensive_skills::Progress,
    ranged: crate::ranged_skills::Progress,
    blades: crate::blade_skills::Progress,
    /// re760: the session's skill-up rate, percent
    /// ([`State::adopt_skill_up_percent`]; 0 = not adopted, read as 100).
    /// Transient: never encoded, never compared.
    skill_up_percent: u16,
}
/// re760: the skill-up rate is transient session configuration: two records
/// are the same progress whatever rate either adopted.
impl PartialEq for State {
    fn eq(&self, o: &Self) -> bool {
        self.enabled == o.enabled
            && self.values == o.values
            && self.rng == o.rng
            && self.extension == o.extension
            && self.defense == o.defense
            && self.ranged == o.ranged
            && self.blades == o.blades
    }
}
impl Eq for State {}
/// re760: the skill-up rate's range, percent (0.5x to 10x).
pub const SKILL_UP_RANGE: (u16, u16) = crate::session_rules::RATE_RANGE;
impl State {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn raw(self, s: Skill) -> u16 {
        if crate::blade_skills::index(s).is_some() {
            self.blades.raw(s)
        } else if let Some(i) = Skill::RANGED.iter().position(|v| *v == s) {
            self.ranged.values[i]
        } else if let Some(i) = Skill::EXTENDED.iter().position(|v| *v == s) {
            self.extension.values[i]
        } else if let Some(i) = Skill::DEFENSIVE.iter().position(|v| *v == s) {
            self.defense.values[i]
        } else {
            self.values[s.index()]
        }
    }
    pub fn extension_enabled(self) -> bool {
        self.extension.enabled
    }
    pub fn adopt_extension(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        crate::extra_skills::validate_definition()?;
        self.validate(c)?;
        if !ready || !self.enabled || !crate::campaign::nation_play(c.campaign()) {
            return Err("Extended combat requires complete campaign SKL1/ATS1/MEL1".into());
        }
        if self.extension.enabled {
            return Ok(false);
        }
        self.extension.enabled = true;
        Ok(true)
    }
    pub fn encode_extension(self) -> [u8; EXTENSION_RECORD_SIZE] {
        self.extension.encode()
    }
    pub fn restore_extension(&mut self, b: &[u8], c: Career) -> Result<(), String> {
        let next = crate::extra_skills::Progress::decode(b, c, self.enabled)?;
        let mut staged = *self;
        staged.extension = next;
        staged.validate(c)?;
        *self = staged;
        Ok(())
    }
    pub fn validate_extension_context(
        &self,
        c: Career,
        bag: Bag,
        storage: crate::storage::Storage,
        attrs: bool,
        physical: bool,
    ) -> Result<(), String> {
        self.extension.validate(c, self.enabled)?;
        if self.extension.enabled && (!attrs || !physical) {
            return Err("SKX1 requires adopted ATS1/MEL1".into());
        }
        let has_new = bag
            .weapon
            .into_iter()
            .chain(bag.stacks.iter().filter_map(|s| s.item))
            .chain(storage.slots().iter().filter_map(|s| s.item))
            .any(|i| {
                crate::family_weapons::family(i).is_some()
                    || crate::gear_extensions::requires_families(i)
            });
        if has_new && !self.extension.enabled {
            return Err("New-family gear requires extended combat adoption".into());
        }
        Ok(())
    }
    pub fn defense_enabled(self) -> bool {
        self.defense.enabled
    }
    pub fn adopt_defense(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        self.validate(c)?;
        crate::defensive_skills::validate_definition()?;
        if !ready
            || !self.enabled
            || !self.extension.enabled
            || !crate::campaign::nation_play(c.campaign())
        {
            return Err("Defenses require complete campaign SKL1/ATS1/MEL1/SKX1".into());
        }
        if self.defense.enabled {
            return Ok(false);
        }
        self.defense.enabled = true;
        Ok(true)
    }
    pub fn encode_defense(self) -> [u8; DEFENSE_RECORD_SIZE] {
        self.defense.encode()
    }
    pub fn restore_defense(&mut self, bytes: &[u8], c: Career) -> Result<(), String> {
        let next = crate::defensive_skills::Progress::decode(
            bytes,
            c,
            self.enabled && self.extension.enabled,
        )?;
        let mut staged = *self;
        staged.defense = next;
        staged.validate(c)?;
        *self = staged;
        Ok(())
    }
    pub fn validate_defense_context(
        &self,
        c: Career,
        bag: Bag,
        storage: crate::storage::Storage,
        attributes: bool,
        physical: bool,
    ) -> Result<(), String> {
        self.defense
            .validate(c, self.enabled && self.extension.enabled)?;
        self.ranged.validate(
            c,
            self.enabled && self.extension.enabled && self.defense.enabled,
        )?;
        if self.defense.enabled && (!attributes || !physical) {
            return Err("DEF1 requires ATS1/MEL1/SKX1".into());
        }
        if !self.defense.enabled && crate::shield_gear::owned(bag, storage) {
            return Err("New shield equipment requires DEF1".into());
        }
        Ok(())
    }
    pub fn ranged_enabled(self) -> bool {
        self.ranged.enabled
    }
    pub fn adopt_ranged(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        self.validate(c)?;
        crate::ranged_skills::validate_definition()?;
        if !ready
            || !self.enabled
            || !self.extension.enabled
            || !self.defense.enabled
            || !crate::campaign::nation_play(c.campaign())
        {
            return Err("Ranged requires SKL1/ATS1/MEL1/SKX1/DEF1".into());
        }
        if self.ranged.enabled {
            return Ok(false);
        }
        self.ranged.enabled = true;
        Ok(true)
    }
    pub fn encode_ranged(self) -> [u8; RANGED_RECORD_SIZE] {
        self.ranged.encode()
    }
    pub fn restore_ranged(&mut self, b: &[u8], c: Career) -> Result<(), String> {
        let next = crate::ranged_skills::Progress::decode(
            b,
            c,
            self.enabled && self.extension.enabled && self.defense.enabled,
        )?;
        self.ranged = next;
        Ok(())
    }
    pub fn validate_ranged_context(
        &self,
        c: Career,
        b: Bag,
        storage: crate::storage::Storage,
        attributes: bool,
        physical: bool,
    ) -> Result<(), String> {
        self.ranged.validate(
            c,
            self.enabled && self.extension.enabled && self.defense.enabled,
        )?;
        if self.ranged.enabled && (!attributes || !physical) {
            return Err("RSK1 requires ATS1/MEL1".into());
        }
        if !self.ranged.enabled && crate::ranged_gear::owned(b, storage) {
            return Err("Ranged equipment requires RSK1".into());
        }
        Ok(())
    }
    pub fn effective(self, c: Career, s: Skill) -> u16 {
        (self.raw(s) / 10).min(active_cap(c, s))
    }
    pub fn blades_enabled(self) -> bool {
        self.blades.enabled()
    }
    /// Explicit zero-progress adoption. New grades do not enable a future job.
    pub fn adopt_blades(&mut self, career: Career, ready: bool) -> Result<bool, String> {
        crate::blade_skills::validate_definition()?;
        self.validate(career)?;
        if !ready
            || !self.enabled
            || !self.extension.enabled
            || !crate::campaign::nation_play(career.campaign())
        {
            return Err(
                "Blade progression requires adopted SKL1/SKX1 and validated content".into(),
            );
        }
        if self.blades.enabled {
            return Ok(false);
        }
        self.blades.enabled = true;
        Ok(true)
    }
    pub fn encode_blades(self) -> [u8; crate::blade_skills::RECORD_SIZE] {
        self.blades.encode()
    }
    pub fn restore_blades(&mut self, bytes: &[u8], career: Career) -> Result<(), String> {
        let progress = crate::blade_skills::Progress::decode(
            bytes,
            career,
            self.enabled && self.extension.enabled,
        )?;
        let mut staged = *self;
        staged.blades = progress;
        staged.validate(career)?;
        *self = staged;
        Ok(())
    }
    pub fn validate_blades_context(
        &self,
        career: Career,
        bag: Bag,
        storage: crate::storage::Storage,
        attributes: bool,
        physical: bool,
    ) -> Result<(), String> {
        self.blades
            .validate(career, self.enabled && self.extension.enabled)?;
        if self.blades.enabled && (!attributes || !physical) {
            return Err("BSK1 requires ATS1/MEL1".into());
        }
        if crate::blade_gear::owned(bag, storage) && !self.blades.enabled {
            return Err("Blade equipment requires BSK1 adoption".into());
        }
        Ok(())
    }
    pub fn accuracy(self, c: Career, b: Bag) -> u16 {
        skill_accuracy(self.effective(c, weapon(b))) + base_stat(career_level(c))
    }
    pub fn evasion(self, c: Career) -> u16 {
        skill_accuracy(self.effective(c, Skill::Evasion)) + base_stat(career_level(c))
    }
    pub fn adopt(&mut self, c: Career, studies: [u16; 4]) -> Result<bool, String> {
        if self.enabled {
            return Ok(false);
        }
        if !crate::campaign::nation_play(c.campaign()) {
            return Err("Melee progression requires campaign rules".into());
        }
        self.enabled = true;
        self.rng = 0xd19c_b84a_7802_5f13;
        for (s, v) in [Skill::Sword, Skill::Staff, Skill::Dagger, Skill::HandToHand]
            .into_iter()
            .zip(studies)
        {
            self.values[s.index()] = v.min(5) * 10;
        }
        self.validate(c)?;
        Ok(true)
    }
    pub(crate) fn sample_below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0);
        self.random() % bound
    }
    pub(crate) fn percentile(&mut self) -> u8 {
        (self.random() % 100) as u8
    }
    fn random(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 32) as u32
    }
    pub fn roll(&mut self, chance: u8) -> bool {
        self.random() % 100 < u32::from(chance)
    }
    /// re760: adopt the session's skill-up rate (`session_rules`), clamped
    /// to 0.5x-10x, and as many times more as the Rhapsodies' key items give
    /// (`crate::rhapsodies::skill_rate`). Transient: the saved record and its equality ignore it.
    pub fn adopt_skill_up_percent(&mut self, percent: u16) {
        self.skill_up_percent = percent.clamp(
            SKILL_UP_RANGE.0,
            SKILL_UP_RANGE.1 * crate::rhapsodies::MOST_SKILL_RATE,
        );
    }
    /// re760: the adopted skill-up rate, percent (100 until one is adopted).
    pub fn skill_up_percent(self) -> u16 {
        if self.skill_up_percent == 0 {
            100
        } else {
            self.skill_up_percent
        }
    }
    /// re760: the skill-up chance (percent) at the adopted rate: today's 50
    /// at 1x, `50 * rate` up to certain at 2x and above.
    pub(crate) fn skill_up_chance(self) -> u8 {
        match self.skill_up_percent() {
            100 => 50,
            p => (u32::from(p) / 2).min(100) as u8,
        }
    }
    /// re760: a skill-up's gain (tenths) at the adopted rate: above 2x the
    /// certain skill-up grows by `rate / 2x`, so the expected gain per
    /// attempt follows the rate across the whole range.
    pub(crate) fn skill_up_gain(self, gain: u16) -> u16 {
        match self.skill_up_percent() {
            p if p > 200 => (u32::from(gain) * u32::from(p) / 200) as u16,
            _ => gain,
        }
    }
    pub fn train(&mut self, c: Career, s: Skill, target_level: u8) -> u16 {
        if !self.enabled
            || c.main().is_none()
            || crate::blade_skills::index(s).is_some() && !self.blades.enabled
        {
            return 0;
        }
        if Skill::RANGED.contains(&s) && !self.ranged.enabled {
            return 0;
        }
        if Skill::DEFENSIVE.contains(&s) && !self.defense.enabled {
            return 0;
        }
        if Skill::EXTENDED.contains(&s) && !self.extension.enabled {
            return 0;
        }
        let main = c.main().unwrap();
        let own = active_cap(c, s);
        let target = cap(main, target_level, s).max(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .ok()
                .flatten()
                .map_or(0, |(j, l)| cap(j, target_level.min(l), s)),
        );
        let max = own.min(target) * 10;
        let before = self.raw(s);
        if before >= max || !self.roll(self.skill_up_chance()) {
            return 0;
        }
        let gain = self.skill_up_gain(((self.random() % 5) + 1) as u16);
        let value = max.min(before + gain);
        if let Some(i) = crate::blade_skills::index(s) {
            self.blades.values[i] = value;
        } else if let Some(i) = Skill::RANGED.iter().position(|v| *v == s) {
            self.ranged.values[i] = value;
        } else if let Some(i) = Skill::EXTENDED.iter().position(|v| *v == s) {
            self.extension.values[i] = value;
        } else if let Some(i) = Skill::DEFENSIVE.iter().position(|v| *v == s) {
            self.defense.values[i] = value;
        } else {
            self.values[s.index()] = value;
        }
        value - before
    }
    pub fn validate(self, c: Career) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unused skill progress contains data".into())
            };
        }
        if self.rng == 0 || !crate::campaign::nation_play(c.campaign()) {
            return Err("Unknown skill context/random stream".into());
        }
        for s in Skill::ALL {
            let max = Job::ROSTER
                .into_iter()
                .map(|j| {
                    c.progress(j, crate::job_content::rules_for(c).unwrap())
                        .map(|p| cap(j, p.level, s))
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(0)
                * 10;
            if self.raw(s) > max {
                return Err("Saved skill exceeds earned job caps".into());
            }
        }
        self.extension.validate(c, self.enabled)?;
        self.defense
            .validate(c, self.enabled && self.extension.enabled)?;
        self.ranged.validate(
            c,
            self.enabled && self.extension.enabled && self.defense.enabled,
        )?;
        self.blades
            .validate(c, self.enabled && self.extension.enabled)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"SKL1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.rng.to_le_bytes());
        let mut count = 0usize;
        for skill in Skill::ALL {
            let value = self.raw(skill);
            if value == 0 {
                continue;
            }
            let at = 32 + count * 4;
            b[at..at + 2].copy_from_slice(&(skill as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&value.to_le_bytes());
            count += 1;
        }
        b[24..26].copy_from_slice(&(count as u16).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8], c: Career) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid skill extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(b[24..26].try_into().unwrap()));
        if &b[..4] != b"SKL1"
            || b[4..8] != 1u32.to_le_bytes()
            || ![identity(), legacy_identity()]
                .contains(&u64::from_le_bytes(b[8..16].try_into().unwrap()))
            || count > 32
            || b[26..32].iter().any(|v| *v != 0)
            || b[32 + count * 4..].iter().any(|v| *v != 0)
        {
            return Err("Unknown skill revision or malformed keyed entries".into());
        }
        let mut s = Self {
            enabled: true,
            rng: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            values: [0; 6],
            extension: Default::default(),
            defense: Default::default(),
            ranged: Default::default(),
            blades: Default::default(),
            skill_up_percent: 0,
        };
        let mut prior = 0;
        for i in 0..count {
            let at = 32 + i * 4;
            let id = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            let value = u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap());
            if id <= prior || value == 0 {
                return Err("Unsorted/repeated/empty skill entry".into());
            }
            prior = id;
            let skill = Skill::ALL
                .into_iter()
                .find(|v| *v as u16 == id)
                .ok_or("Unknown saved skill ID")?;
            s.values[skill.index()] = value;
        }
        s.validate(c)?;
        Ok(s)
    }
}

pub(crate) fn foe_level(r: crate::practice::Round) -> u8 {
    let level = r
        .enemy_reference()
        .and_then(|v| {
            crate::enemies::builtin()
                .ok()?
                .resolve(v)
                .ok()
                .map(|d| d.level)
        })
        .unwrap_or(1);
    // re791: above 75 a high-tier creature fights at its scaled level.
    let level = crate::post75::scaled_level(level, r.encounter_level());
    // Gate N4: a battlefield boss may fight below its catalog level.
    crate::shadow_battle::combat_level(r.opponent.npc_id(), level)
}
/// Paired hand impacts must share both timing and accuracy checks.
pub(crate) fn enemy_hands(s: &crate::authority::State, id: u32) -> u8 {
    if let Some(hands) = s.puppetmaster_trial_owner_hands(id) {
        return hands;
    }
    if s.maat_opponent(id) && s.maat.job() == Some(Job::Monk)
        || s.marauder.active() && id == crate::nation_mission::rank_seven::MARAUDER
    {
        2
    } else {
        1
    }
}
fn circuits_flash(s: &crate::authority::State, target: crate::pets::Target) -> bool {
    s.puppetmaster_circuits.adopted()
        && s.puppetmaster_feedback
            .expanded(&s.mixed.feedback)
            .key(target)
            .is_some_and(|key| {
                s.puppetmaster_circuits
                    .expanded(&s.mixed.circuits)
                    .flash(key)
                    > 0
            })
}
pub(crate) fn enemy_check(
    s: &mut crate::authority::State,
    r: crate::practice::Round,
    target: Option<crate::party::Member>,
    reachable: bool,
    casting: bool,
) -> bool {
    let id = r.opponent.npc_id();
    let flashed = circuits_flash(s, crate::pets::Target::Enemy(id));
    let trion = s.party_battle.physical.enabled() && s.finale.trion_target(r.opponent.npc_id());
    if !trion
        && s.special
            .actor(target.map_or(0, |m| m as u8))
            .dodges_melee()
    {
        return false;
    }
    let paired = enemy_hands(s, r.opponent.npc_id()) == 2 && r.enemy_swing == Some(20);
    if !s.tactical.skills.enabled() && !flashed
        || r.enemy_swing != Some(14) && !paired
        || !reachable
        || casting
    {
        return true;
    }
    if s.native_asleep(id) {
        return false;
    }
    if s.circuits_slow_pause(id) {
        return true;
    }
    if s.tactical.skills.enabled()
        && s.battle_group.controls.paralyzed(id)
        && s.tactical.skills.roll(20)
    {
        return false;
    }
    let level = foe_level(r);
    let owner_level = career_level(s.career);
    let eva = target.map_or_else(
        || s.tactical.abilities.evasion(0, s.player_evasion()),
        |m| {
            s.tactical.abilities.evasion(
                m as u8,
                npc_evasion(crate::party_battle::job(m), s.party_battle.level()),
            )
        },
    );
    let chance = if let Some(p) = crate::physical::duel(s, r, target) {
        hit_rate(
            p.enemy.accuracy,
            p.recipient.evasion,
            p.enemy.level,
            p.recipient.level,
        )
    } else {
        hit_rate(
            s.circuits_accuracy(
                crate::pets::Target::Enemy(id),
                s.battle_group.controls.accuracy(id, enemy_stat(level)),
            ),
            eva,
            level,
            owner_level,
        )
    };
    let asleep = !trion && target.map_or_else(|| s.player_asleep(), |m| s.friendly_asleep(m as u8));
    let hit = asleep || s.circuits_roll_accuracy(crate::pets::Target::Enemy(id), chance);
    let gain = if !trion && target.is_none() && !asleep {
        s.tactical.skills.train(s.career, Skill::Evasion, level)
    } else {
        0
    };
    if gain > 0 {
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::SkillUp {
                skill: Skill::Evasion,
                total: s.tactical.skills.raw(Skill::Evasion),
                gain,
            },
        );
    }
    hit
}
pub(crate) fn player_checks(
    s: &mut crate::authority::State,
    r: crate::practice::Round,
    reachable: bool,
) -> [bool; 2] {
    if s.party_battle.physical.enabled()
        && (r.barrier() == crate::shadow_battle::Barrier::Physical
            || crate::physical::enemy(s, r).immune)
    {
        return [false; 2];
    }
    if s.maat_opponent(r.opponent.npc_id()) && s.maat.special().dodges_melee() {
        return [false; 2];
    }
    let mut checks = [true; 2];
    if !s.tactical.skills.enabled()
        && !circuits_flash(
            s,
            crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        )
        || !reachable
    {
        return checks;
    }
    let level = foe_level(r);
    let chance = if s.party_battle.physical.enabled() {
        crate::physical::player_hit_rate(s, r)
    } else {
        hit_rate(
            s.circuits_accuracy(
                crate::pets::Target::Friendly(crate::pets::Recipient::Player),
                s.afflictions.accuracy(
                    0,
                    s.tactical
                        .abilities
                        .accuracy(0, s.tactical.skills.accuracy(s.career, s.inventory)),
                ),
            ),
            s.battle_group
                .controls
                .evasion(r.opponent.npc_id(), enemy_stat(level))
                // re768: a monster's Evasion Boost on the older path.
                .saturating_add(
                    s.monster_statuses
                        .evasion_points(r.opponent.npc_id(), s.clock.ticks()),
                ),
            career_level(s.career),
            level,
        )
    };
    // Ambush is an authored positional accuracy bonus: it only applies from behind.
    let chance = chance
        .saturating_add(s.thf_ambush_bonus(r.opponent.npc_id()))
        .saturating_add(s.merit_hand_to_hand_accuracy());
    if r.player_swing == Some(14) {
        checks[0] = s.circuits_roll_accuracy(
            crate::pets::Target::Friendly(crate::pets::Recipient::Player),
            chance,
        );
    }
    if r.hands() == 2 && r.player_swing == Some(20) {
        checks[1] = s.circuits_roll_accuracy(
            crate::pets::Target::Friendly(crate::pets::Recipient::Player),
            chance,
        );
    }
    checks
}
pub(crate) fn party_checks(
    s: &mut crate::authority::State,
    reachable: [bool; 6],
) -> Option<crate::party_battle::MeleeRules> {
    let skilled = s.tactical.skills.enabled();
    let flashed = crate::party::Member::ALL.map(|member| {
        circuits_flash(
            s,
            crate::pets::Target::Friendly(crate::pets::Recipient::Companion(member)),
        )
    });
    if !skilled
        && !s
            .career
            .party()
            .members()
            .any(|member| flashed[member as usize - 1])
    {
        return None;
    }
    let mut hits = [true; 6];
    let mut tp = [0; 6];
    let level = s.party_battle.level();
    for m in s.career.party().members() {
        let i = m as usize - 1;
        let a = s.party_battle.actor(m);
        tp[i] = if skilled {
            tp_for_delay(s.party_battle.melee_delay(m, s.real_magic.effects))
        } else {
            100
        };
        if s.party_battle.order() != crate::party_battle::Order::Assist
            || a.hp == 0
            || !a.placed
            || s.medicine.locked(m as u8)
            || (s.friendly_asleep(m as u8)
                || s.circuits_stunned(crate::pets::Recipient::Companion(m)))
            || !reachable[i]
            || !skilled && !flashed[i]
        {
            continue;
        }
        if matches!(a.swing, 14 | 20) {
            if let Some(r) = s.practice.filter(|r| r.active()) {
                if s.party_battle.physical.enabled()
                    && (r.barrier() == crate::shadow_battle::Barrier::Physical
                        || crate::physical::enemy(s, r).immune)
                {
                    hits[i] = false;
                    continue;
                }
                let foe = foe_level(r);
                let chance = if s.party_battle.physical.enabled() {
                    let a = crate::physical::companion(s, m);
                    let d = crate::physical::enemy(s, r);
                    hit_rate(a.accuracy, d.evasion, a.level, d.level)
                } else {
                    hit_rate(
                        s.circuits_accuracy(
                            crate::pets::Target::Friendly(crate::pets::Recipient::Companion(m)),
                            s.afflictions.accuracy(
                                m as u8,
                                s.tactical.abilities.accuracy(
                                    m as u8,
                                    npc_accuracy(crate::party_battle::job(m), level),
                                ),
                            ),
                        ),
                        s.battle_group
                            .controls
                            .evasion(r.opponent.npc_id(), enemy_stat(foe)),
                        level,
                        foe,
                    )
                };
                hits[i] = s.circuits_roll_accuracy(
                    crate::pets::Target::Friendly(crate::pets::Recipient::Companion(m)),
                    chance,
                );
            }
        }
    }
    Some(crate::party_battle::MeleeRules {
        physical: if skilled {
            crate::physical::party(s)
        } else {
            None
        },
        hits,
        tp,
        cycle_percent: [100; 6],
        physical_percent: std::array::from_fn(|i| {
            if !skilled {
                return 100;
            }
            s.battle_group.controls.incoming(
                s.practice.map_or(0, |r| r.opponent.npc_id()),
                s.tactical.abilities.physical(i as u8 + 1, 100),
            )
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn circuits_state() -> crate::authority::State {
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let authority = crate::authority::Authority::new(world, glam::Vec2::ZERO).unwrap();
        let mut s = authority.state().clone();
        s.career =
            Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        s.puppetmaster_feedback.adopt();
        s.puppetmaster_feedback.scene = 1;
        s.puppetmaster_feedback.population = 1;
        s.puppetmaster_circuits.adopt();
        s.puppetmaster_circuits.scene = 1;
        s.puppetmaster_circuits.population = 1;
        s
    }
    fn flash(s: &mut crate::authority::State, target: crate::pets::Target) {
        let key = s.puppetmaster_feedback.allocate(target).unwrap();
        let cell = s.puppetmaster_circuits.allocate_cell(key).unwrap();
        cell.flash_remaining = 300;
        cell.flash_power = 40;
    }
    /// Force both target stores through their real checked allocators. These
    /// catalog identities qualify capacity only: no simultaneous encounter,
    /// automaton attachment acquisition or Flash producer is asserted here.
    /// Flash is an analytical already-landed status for the actual melee reader.
    fn overflow_flash(s: &mut crate::authority::State, target: crate::pets::Target) {
        use crate::pets::Target;
        let ids: std::collections::BTreeSet<_> = include_str!("../content/campaign/enemies.txt")
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "spawn" {
                    return None;
                }
                words.next()?;
                u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
            })
            .collect();
        for id in ids
            .into_iter()
            .filter(|id| Target::Enemy(*id) != target)
            .take(32)
        {
            crate::enemies::builtin().unwrap().actor(id).unwrap();
            let key = s
                .puppetmaster_feedback
                .expanded_mut(&mut s.mixed.feedback)
                .allocate(Target::Enemy(id))
                .unwrap();
            let pfd = s.puppetmaster_feedback.expanded(&s.mixed.feedback);
            s.puppetmaster_circuits
                .expanded_mut(&mut s.mixed.circuits)
                .ensure_cell(&pfd, key)
                .unwrap();
        }
        let key = s
            .puppetmaster_feedback
            .expanded_mut(&mut s.mixed.feedback)
            .allocate(target)
            .unwrap();
        let pfd = s.puppetmaster_feedback.expanded(&s.mixed.feedback);
        assert!(s.puppetmaster_feedback.key(target).is_none());
        assert_eq!(pfd.key(target), Some(key));
        assert!(s.puppetmaster_circuits.find(key).is_none());
        s.puppetmaster_circuits
            .expanded_mut(&mut s.mixed.circuits)
            .update_cell(&pfd, key, |cell| {
                cell.flash_remaining = 300;
                cell.flash_power = 40;
                Ok(())
            })
            .unwrap();
        s.puppetmaster_circuits
            .expanded(&s.mixed.circuits)
            .validate(&pfd)
            .unwrap();
        assert_eq!(s.mixed.feedback.len(), 1);
        assert_eq!(s.mixed.circuits.len(), 1);
        assert_eq!(s.puppetmaster_circuits.flash(key), 0);
        assert_eq!(
            s.puppetmaster_circuits
                .expanded(&s.mixed.circuits)
                .flash(key),
            40
        );
    }
    #[test]
    fn puppetmaster_circuits_overflow_enemy_flash_matches_legacy_hit_and_original_rng() {
        use crate::pets::Target;
        let mut expanded = circuits_state();
        let mut legacy = circuits_state();
        let mut unflashed = circuits_state();
        let mut round = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(0x01064006),
            100,
            expanded.career,
        )
        .unwrap();
        round.enemy_swing = Some(14);
        let target = Target::Enemy(round.opponent.npc_id());
        overflow_flash(&mut expanded, target);
        flash(&mut legacy, target);
        let skills = expanded.tactical.skills;
        let mut expected = expanded.puppetmaster_circuits;
        let level = foe_level(round);
        let evasion = expanded
            .tactical
            .abilities
            .evasion(0, expanded.player_evasion());
        let chance = hit_rate(
            enemy_stat(level).saturating_sub(40),
            evasion,
            level,
            career_level(expanded.career),
        );
        assert!(
            chance
                < hit_rate(
                    enemy_stat(level),
                    evasion,
                    level,
                    career_level(expanded.career)
                )
        );
        let unchanged = (unflashed.tactical.skills, unflashed.puppetmaster_circuits);
        assert!(enemy_check(&mut unflashed, round, None, true, false));
        assert_eq!(
            (unflashed.tactical.skills, unflashed.puppetmaster_circuits),
            unchanged
        );
        let domains = (
            expanded.mixed.feedback.clone(),
            expanded.mixed.circuits.clone(),
        );
        let mut misses = 0;
        for _ in 0..64 {
            let expected_hit = expected.roll_accuracy(chance);
            assert_eq!(
                enemy_check(&mut expanded, round, None, true, false),
                expected_hit
            );
            assert_eq!(
                enemy_check(&mut legacy, round, None, true, false),
                expected_hit
            );
            misses += usize::from(!expected_hit);
        }
        assert!(misses > 0 && misses < 64);
        assert_eq!(expanded.puppetmaster_circuits, expected);
        assert_eq!(
            expanded.tactical.skills, skills,
            "unadopted skill stream remains untouched"
        );
        assert_eq!(legacy.tactical.skills, skills);
        assert_eq!(
            (
                expanded.mixed.feedback.clone(),
                expanded.mixed.circuits.clone()
            ),
            domains
        );
    }
    #[test]
    fn puppetmaster_circuits_overflow_player_flash_uses_selected_existing_rng_once() {
        use crate::pets::{Recipient, Target};
        for skilled in [false, true] {
            let mut expanded = circuits_state();
            let mut legacy = circuits_state();
            if skilled {
                expanded
                    .tactical
                    .skills
                    .adopt(expanded.career, [0; 4])
                    .unwrap();
                legacy.tactical.skills.adopt(legacy.career, [0; 4]).unwrap();
            }
            let mut round = crate::practice::Round::for_career(
                crate::practice::Opponent::Area(0x01064006),
                100,
                expanded.career,
            )
            .unwrap();
            round.player_swing = Some(14);
            let target = Target::Friendly(Recipient::Player);
            overflow_flash(&mut expanded, target);
            flash(&mut legacy, target);
            let mut expected_skills = expanded.tactical.skills;
            let mut expected_circuits = expanded.puppetmaster_circuits;
            let accuracy = expanded.afflictions.accuracy(
                0,
                expanded.tactical.abilities.accuracy(
                    0,
                    expected_skills.accuracy(expanded.career, expanded.inventory),
                ),
            );
            let chance = hit_rate(
                accuracy.saturating_sub(40),
                enemy_stat(foe_level(round)),
                career_level(expanded.career),
                foe_level(round),
            );
            assert!(
                chance
                    < hit_rate(
                        accuracy,
                        enemy_stat(foe_level(round)),
                        career_level(expanded.career),
                        foe_level(round)
                    )
            );
            assert!(!expanded.party_battle.physical.enabled());
            let mut misses = 0;
            for _ in 0..64 {
                let hit = if skilled {
                    expected_skills.roll(chance)
                } else {
                    expected_circuits.roll_accuracy(chance)
                };
                assert_eq!(player_checks(&mut expanded, round, true), [hit, true]);
                assert_eq!(player_checks(&mut legacy, round, true), [hit, true]);
                misses += usize::from(!hit);
            }
            assert!(misses > 0 && misses < 64);
            assert_eq!(expanded.tactical.skills, expected_skills);
            assert_eq!(legacy.tactical.skills, expected_skills);
            assert_eq!(expanded.puppetmaster_circuits, expected_circuits);
            assert_eq!(
                expanded
                    .puppetmaster_feedback
                    .expanded(&expanded.mixed.feedback)
                    .key(target)
                    .map(|key| expanded
                        .puppetmaster_circuits
                        .expanded(&expanded.mixed.circuits)
                        .flash(key)),
                Some(40)
            );
        }
    }
    #[test]
    fn puppetmaster_circuits_no_flash_preserves_unadopted_returns_and_randomness() {
        let mut s = circuits_state();
        let mut r = crate::practice::Round::default();
        r.player_swing = Some(14);
        r.enemy_swing = Some(14);
        let before = (s.tactical.skills, s.puppetmaster_circuits);
        assert!(enemy_check(&mut s, r, None, true, false));
        assert_eq!(player_checks(&mut s, r, true), [true; 2]);
        assert!(party_checks(&mut s, [true; 6]).is_none());
        assert_eq!((s.tactical.skills, s.puppetmaster_circuits), before);
    }
    #[test]
    fn puppetmaster_circuits_unadopted_npc_flash_uses_independent_real_accuracy_stream() {
        let mut s = circuits_state();
        let mut r = crate::practice::Round::default();
        r.enemy_swing = Some(14);
        flash(&mut s, crate::pets::Target::Enemy(r.opponent.npc_id()));
        let skills = s.tactical.skills;
        let mut expected = s.puppetmaster_circuits;
        assert!(enemy_check(&mut s, r, None, false, false));
        assert_eq!(s.puppetmaster_circuits, expected);
        let level = foe_level(r);
        let chance = hit_rate(
            s.battle_group
                .controls
                .accuracy(r.opponent.npc_id(), enemy_stat(level))
                .saturating_sub(40),
            s.tactical.abilities.evasion(0, s.player_evasion()),
            level,
            career_level(s.career),
        );
        let mut misses = 0;
        for _ in 0..64 {
            let hit = enemy_check(&mut s, r, None, true, false);
            assert_eq!(hit, expected.roll_accuracy(chance));
            misses += usize::from(!hit);
        }
        assert!(misses > 0 && misses < 64);
        assert_eq!(s.puppetmaster_circuits, expected);
        assert_eq!(s.tactical.skills, skills);
        s.tactical.skills.validate(s.career).unwrap();
    }
    #[test]
    fn puppetmaster_circuits_player_flash_uses_skill_stream_without_physical_adoption() {
        let mut s = circuits_state();
        s.tactical.skills.adopt(s.career, [0; 4]).unwrap();
        let mut r = crate::practice::Round::default();
        r.player_swing = Some(14);
        flash(
            &mut s,
            crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        );
        let circuits = s.puppetmaster_circuits;
        let mut expected = s.tactical.skills;
        let chance = hit_rate(
            s.afflictions
                .accuracy(
                    0,
                    s.tactical
                        .abilities
                        .accuracy(0, expected.accuracy(s.career, s.inventory)),
                )
                .saturating_sub(40),
            s.battle_group
                .controls
                .evasion(r.opponent.npc_id(), enemy_stat(foe_level(r))),
            career_level(s.career),
            foe_level(r),
        );
        for _ in 0..64 {
            assert_eq!(player_checks(&mut s, r, true)[0], expected.roll(chance));
        }
        assert_eq!(s.tactical.skills, expected);
        assert_eq!(s.puppetmaster_circuits, circuits);
        assert!(!s.party_battle.physical.enabled());
    }
    #[test]
    fn puppetmaster_circuits_unadopted_party_flash_keeps_legacy_payload_and_other_hits() {
        use crate::party::Member;
        use crate::pets::{Recipient, Target};
        let mut s = circuits_state();
        for member in [Member::SanDoriaHealer, Member::SanDoriaGuardian] {
            s.career.recruit_companion(member).unwrap();
        }
        s.career.invite_companion(Member::SanDoriaGuardian).unwrap();
        s.party_battle = crate::party_battle::State::adopt(s.career).unwrap();
        s.party_battle.set_order(crate::party_battle::Order::Assist);
        let collision = s.collision.clone();
        s.party_battle.move_members(
            &collision,
            s.career.party(),
            crate::party_battle::Movement {
                scene: 1,
                owner: glam::Vec3::ZERO,
                enemy: Some(glam::Vec3::X),
                enemy_reach: crate::monster_size::DEFAULT_REACH,
                asleep: [false; 6],
                engaged: true,
            },
            &[],
            &mut Default::default(),
        );
        let mut round = crate::practice::Round::default();
        let mut hp = 100;
        for _ in 0..100 {
            if s.party_battle.actor(Member::SanDoriaGuardian).swing == 14 {
                break;
            }
            s.party_battle.tick(
                s.career.party(),
                Some(&mut round),
                [true; 6],
                [[true; 7]; 6],
                &mut hp,
                100,
            );
        }
        assert_eq!(s.party_battle.actor(Member::SanDoriaGuardian).swing, 14);
        s.practice = Some(round);
        flash(
            &mut s,
            Target::Friendly(Recipient::Companion(Member::SanDoriaGuardian)),
        );
        let skills = s.tactical.skills;
        let mut expected = s.puppetmaster_circuits;
        let level = s.party_battle.level();
        let chance = hit_rate(
            npc_accuracy(crate::party_battle::job(Member::SanDoriaGuardian), level)
                .saturating_sub(40),
            enemy_stat(foe_level(round)),
            level,
            foe_level(round),
        );
        for _ in 0..64 {
            let rules = party_checks(&mut s, [true; 6]).unwrap();
            assert!(rules.physical.is_none());
            assert_eq!(rules.physical_percent, [100; 6]);
            assert_eq!(rules.tp[Member::SanDoriaGuardian as usize - 1], 100);
            assert_eq!(
                rules.hits[Member::SanDoriaGuardian as usize - 1],
                expected.roll_accuracy(chance)
            );
            for member in Member::ALL {
                if member != Member::SanDoriaGuardian {
                    assert!(rules.hits[member as usize - 1]);
                }
            }
        }
        assert_eq!(s.puppetmaster_circuits, expected);
        assert_eq!(s.tactical.skills, skills);
    }
    #[test]
    fn shared_earned_skill_survives_job_change_but_effective_skill_is_capped() {
        let mut c =
            Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(5)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut s = State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.values[Skill::Sword.index()] = 100; // private earned-progress fixture
        s.validate(c).unwrap();
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(
            Job::Thief,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert_eq!(s.raw(Skill::Sword), 100);
        assert_eq!(s.effective(c, Skill::Sword), 4);
        s.validate(c).unwrap();
        c.change_main(
            Job::Warrior,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert_eq!(s.effective(c, Skill::Sword), 10);
    }
    #[test]
    fn keyed_skill_records_reject_duplicate_unknown_empty_unsorted_and_padding() {
        let c = Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        let mut skills = State::default();
        skills.adopt(c, [4, 3, 2, 1]).unwrap();
        let bytes = skills.encode();
        for at in [26, 31, 255] {
            let mut b = bytes;
            b[at] = 1;
            assert!(State::decode(&b, c).is_err());
        }
        for id in [0u16, 99, 2] {
            // unknown or duplicates the next keyed entry
            let mut b = bytes;
            b[32..34].copy_from_slice(&id.to_le_bytes());
            assert!(State::decode(&b, c).is_err());
        }
        let mut empty = bytes;
        empty[34..36].fill(0);
        assert!(State::decode(&empty, c).is_err());
        let mut rng = bytes;
        rng[16..24].fill(0);
        assert!(State::decode(&rng, c).is_err());
        let mut above = bytes;
        above[34..36].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode(&above, c).is_err());
    }
    #[test]
    fn historical_caps_and_delay_tp_boundaries() {
        validate_definition().unwrap();
        assert_eq!(cap(Job::Thief, 75, Skill::Dagger), 269);
        assert_eq!(cap(Job::WhiteMage, 75, Skill::Club), 256);
        assert_eq!(cap(Job::Monk, 75, Skill::HandToHand), 276);
        assert_eq!(cap(Job::BlackMage, 75, Skill::Staff), 240);
        assert_eq!(cap(Job::RedMage, 75, Skill::Sword), 250);
        assert_eq!(cap(Job::Warrior, 75, Skill::Evasion), 225);
        assert_eq!(
            [180, 240, 450, 480, 530].map(tp_for_delay),
            [50, 64, 115, 130, 145]
        );
        assert_eq!(tp_for_delay(150), 47);
        assert_eq!(hit_rate(100, 100, 50, 50), 75);
        assert_eq!(hit_rate(100, 100, 45, 50), 65);
        assert_eq!(hit_rate(0, 500, 1, 75), 20);
        assert_eq!(hit_rate(500, 0, 75, 1), 95);
    }
    #[test]
    fn training_caps_saved_random_stream_and_future_records() {
        let c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let mut s = State::default();
        s.adopt(c, [0; 4]).unwrap();
        for _ in 0..1000 {
            s.train(c, Skill::Sword, 75);
        }
        assert_eq!(s.raw(Skill::Sword), 50);
        let mut other = State::decode(&s.encode(), c).unwrap();
        assert_eq!(s, other);
        let mut legacy = s.encode();
        legacy[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(State::decode(&legacy, c).unwrap(), s);
        assert_eq!(
            u64::from_le_bytes(
                State::decode(&legacy, c).unwrap().encode()[8..16]
                    .try_into()
                    .unwrap()
            ),
            identity()
        );
        for _ in 0..20 {
            assert_eq!(s.roll(50), other.roll(50));
        }
        let mut bad = s.encode();
        bad[4] = 2;
        assert!(State::decode(&bad, c).is_err());
    }

    #[test]
    fn skill_up_rate_is_transient_and_today_at_1x() {
        // re760: the session's skill-up rate scales the chance (then the
        // gain above 2x); at 1x every roll and gain is today's, and the rate
        // never reaches the record or its equality.
        let c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let fresh = |warm: usize, percent: Option<u16>| {
            let mut s = State::default();
            s.adopt(c, [0; 4]).unwrap();
            for _ in 0..warm {
                s.roll(50);
            }
            if let Some(p) = percent {
                s.adopt_skill_up_percent(p);
            }
            s
        };
        for warm in 0..50 {
            let mut today = fresh(warm, None);
            let mut one = fresh(warm, Some(100));
            assert_eq!(one.skill_up_percent(), 100);
            for _ in 0..60 {
                assert_eq!(
                    today.train(c, Skill::Sword, 75),
                    one.train(c, Skill::Sword, 75)
                );
                assert_eq!(today.encode(), one.encode());
            }
        }
        // The rate is never encoded nor compared, and clamps to 0.5x-40x (the
        // setting's 10x and the Rhapsodies' 4x).
        let mut fast = fresh(0, Some(5000));
        assert_eq!(fast.skill_up_percent(), 4000);
        fast.adopt_skill_up_percent(1000);
        assert_eq!(fast, fresh(0, None));
        assert_eq!(fast.encode(), fresh(0, None).encode());
        assert_eq!(
            State::decode(&fast.encode(), c).unwrap().skill_up_percent(),
            100
        );
        assert_eq!(fresh(0, Some(1)).skill_up_percent(), 50);
        // 10x: every attempt below the cap rises by at least 0.5.
        let gain = fast.train(c, Skill::Sword, 75);
        assert!((5..=25).contains(&gain), "{gain}");
        // Skill-ups over the first attempts, summed over many streams.
        let total = |p: Option<u16>| -> (u32, u32) {
            let (mut ups, mut tenths) = (0, 0);
            for warm in 0..400 {
                let mut s = fresh(warm, p);
                for _ in 0..4 {
                    let g = s.train(c, Skill::Sword, 75);
                    ups += u32::from(g > 0);
                    tenths += u32::from(g);
                }
            }
            (ups, tenths)
        };
        let (base_ups, base) = total(None);
        let (half_ups, _) = total(Some(50));
        let (double_ups, double) = total(Some(200));
        let (_, five) = total(Some(500));
        assert!((750..850).contains(&base_ups), "{base_ups}");
        assert!((350..450).contains(&half_ups), "{half_ups}");
        assert_eq!(double_ups, 1600, "certain at 2x");
        assert!(double > base * 18 / 10, "{double} vs {base}");
        assert!(five > double * 2, "{five} vs {double}");
        // Caps still hold at any rate.
        let mut capped = fresh(0, Some(1000));
        for _ in 0..100 {
            capped.train(c, Skill::Sword, 75);
        }
        assert_eq!(capped.raw(Skill::Sword), 50);
    }
}
