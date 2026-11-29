//! Explicit authored first-area plan, never inferred from retail actor names.
//! One plan per area; acceptance binds the current job. Eligible victories while
//! that job is active count, including new encounters after normal respawn.
use crate::{
    area::{fingerprint, Definition as Area, Role},
    jobs::{Career, Job},
    practice::Opponent,
};
pub const MAX_BYTES: usize = 48 + crate::area::MAX_ACTORS * 4;
pub const RECORD_SIZE: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    population: u64,
    giver: u32,
    targets: Vec<u32>,
    required: u16,
    reward: u32,
    identity: u64,
    equipment_reward: bool,
}
impl Definition {
    pub fn new(
        area: &Area,
        giver: u32,
        mut targets: Vec<u32>,
        required: u16,
        reward: u32,
    ) -> Result<Self, String> {
        targets.sort_unstable();
        if area
            .actor(giver)
            .is_none_or(|a| a.role != Role::Interactable)
            || targets.is_empty()
            || targets.len() > crate::area::MAX_ACTORS
            || targets.windows(2).any(|w| w[0] == w[1])
            || targets
                .iter()
                .any(|id| area.actor(*id).is_none_or(|a| a.role != Role::Hostile))
            || !(1..=99).contains(&required)
            || !(1..=1000).contains(&reward)
        {
            return Err("Invalid authored objective giver/targets/count/reward.".into());
        }
        let mut result = Self {
            population: area.identity(),
            giver,
            targets,
            required,
            reward,
            identity: 0,
            equipment_reward: false,
        };
        result.identity = fingerprint(&result.payload());
        if result.identity == 0 {
            return Err("Reserved zero objective identity.".into());
        }
        Ok(result)
    }
    /// Explicit authored extension; original EXP/count/actor terms stay frozen.
    pub fn with_equipment_reward(mut self) -> Result<Self, String> {
        crate::equipment_upgrades::validate()?;
        self.equipment_reward = true;
        self.identity = fingerprint(&self.payload());
        if self.identity == 0 {
            return Err("Reserved zero objective identity.".into());
        }
        Ok(self)
    }
    pub fn equipment_reward(&self) -> bool {
        self.equipment_reward
    }
    fn legacy(&self) -> Self {
        let mut old = self.clone();
        old.equipment_reward = false;
        old.identity = fingerprint(&old.payload());
        old
    }
    pub fn rebind(&self, area: &Area) -> Result<Self, String> {
        let next = Self::new(
            area,
            self.giver,
            self.targets.clone(),
            self.required,
            self.reward,
        )?;
        if self.equipment_reward {
            next.with_equipment_reward()
        } else {
            Ok(next)
        }
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn population(&self) -> u64 {
        self.population
    }
    pub fn giver(&self) -> u32 {
        self.giver
    }
    pub fn targets(&self) -> &[u32] {
        &self.targets
    }
    pub fn required(&self) -> u16 {
        self.required
    }
    pub fn reward(&self) -> u32 {
        self.reward
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        if self.population != area.identity() || {
            let base = Self::new(
                area,
                self.giver,
                self.targets.clone(),
                self.required,
                self.reward,
            )?;
            if self.equipment_reward {
                base.with_equipment_reward()?
            } else {
                base
            }
        } != *self
        {
            return Err("Objective definition differs from its loaded population.".into());
        }
        Ok(())
    }
    fn payload(&self) -> Vec<u8> {
        let mut b = vec![0; 40];
        b[..8].copy_from_slice(b"FFXIOBJV");
        b[8..12].copy_from_slice(&(if self.equipment_reward { 2u32 } else { 1 }).to_le_bytes());
        b[12..14].copy_from_slice(&(self.targets.len() as u16).to_le_bytes());
        b[14..16].copy_from_slice(&self.required.to_le_bytes());
        b[16..24].copy_from_slice(&self.population.to_le_bytes());
        b[24..28].copy_from_slice(&self.giver.to_le_bytes());
        b[28..32].copy_from_slice(&self.reward.to_le_bytes());
        b[32..40].copy_from_slice(
            &(if self.equipment_reward {
                equipment_rules_identity()
            } else {
                rules_identity()
            })
            .to_le_bytes(),
        );
        for id in &self.targets {
            b.extend(id.to_le_bytes());
        }
        b
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = self.payload();
        b.extend(self.identity.to_le_bytes());
        b
    }
    pub fn decode(bytes: &[u8], area: &Area) -> Result<Self, String> {
        if !(52..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..8] != b"FFXIOBJV"
            || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1 | 2)
            || u64::from_le_bytes(bytes[32..40].try_into().unwrap())
                != if bytes[8] == 2 {
                    equipment_rules_identity()
                } else {
                    rules_identity()
                }
        {
            return Err("Invalid objective definition extent/header/rules.".into());
        }
        let count = u16::from_le_bytes(bytes[12..14].try_into().unwrap()) as usize;
        if count == 0 || count > crate::area::MAX_ACTORS || bytes.len() != 48 + count * 4 {
            return Err("Invalid objective target extent.".into());
        }
        let identity = u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap());
        if fingerprint(&bytes[..bytes.len() - 8]) != identity
            || u64::from_le_bytes(bytes[16..24].try_into().unwrap()) != area.identity()
        {
            return Err("Objective checksum/population mismatch.".into());
        }
        let targets = bytes[40..bytes.len() - 8]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|r| u32::from_le_bytes(*r))
            .collect();
        let mut result = Self::new(
            area,
            u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            targets,
            u16::from_le_bytes(bytes[14..16].try_into().unwrap()),
            u32::from_le_bytes(bytes[28..32].try_into().unwrap()),
        )?;
        if bytes[8] == 2 {
            result = result.with_equipment_reward()?;
        }
        if result.encode() != bytes {
            return Err("Objective targets are not in canonical order.".into());
        }
        Ok(result)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Available = 0,
    Active = 1,
    Ready = 2,
    Claimed = 3,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    population: u64,
    definition: u64,
    phase: Phase,
    kills: u16,
    required: u16,
    reward: u32,
    job: Option<Job>,
    baseline_wins: u32,
    equipment_enabled: bool,
    equipment: Option<crate::inventory::Item>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talk {
    Status,
    Accepted,
    Claimed { xp: u32, job: Job },
}
impl Progress {
    pub fn migrate_population(
        self,
        before: &Definition,
        after: &Definition,
        wins: u32,
        career: Career,
    ) -> Result<Self, String> {
        self.validate_definition(before, wins, career)?;
        if before.giver != after.giver
            || before.targets != after.targets
            || before.required != after.required
            || before.reward != after.reward
            || before.equipment_reward != after.equipment_reward
        {
            return Err("Population migration changed objective requirements or rewards.".into());
        }
        let next = Self {
            population: after.population,
            definition: after.identity,
            ..self
        };
        next.validate_definition(after, wins, career)?;
        Ok(next)
    }
    pub fn new(def: &Definition) -> Self {
        Self {
            population: def.population,
            definition: def.identity,
            required: def.required,
            reward: def.reward,
            equipment_enabled: def.equipment_reward,
            ..Self::default()
        }
    }
    pub fn enabled(self) -> bool {
        self.definition != 0
    }
    pub fn equipment_enabled(self) -> bool {
        self.equipment_enabled
    }
    pub fn equipment_claimed(self) -> Option<crate::inventory::Item> {
        self.equipment
    }
    pub fn equipment_offer(self) -> Option<crate::inventory::Item> {
        self.job.filter(|_| self.equipment_enabled).and_then(|job| {
            crate::inventory::Item::decode(crate::equipment_upgrades::for_job(job).item_id).ok()
        })
    }
    /// Adopt only the EXP-identical v1 predecessor, without granting anything.
    pub fn prepare(self, def: &Definition, wins: u32, career: Career) -> Result<Self, String> {
        let mut next = self;
        if def.equipment_reward && !self.equipment_enabled {
            self.validate_definition(&def.legacy(), wins, career)?;
            next.definition = def.identity;
            next.equipment_enabled = true;
        }
        next.validate_definition(def, wins, career)?;
        Ok(next)
    }
    pub(crate) fn claim_equipment(
        &mut self,
        def: &Definition,
        career: &mut Career,
        bag: &mut crate::inventory::Bag,
        item: crate::inventory::Item,
        wins: u32,
        journey: crate::journey::Journey,
    ) -> Result<bool, String> {
        self.validate_definition(def, wins, *career)?;
        bag.validate(journey)?;
        crate::job_content::strike_damage(
            *career,
            *bag,
            Default::default(),
            crate::roles::Role::Medic,
        )?;
        if !def.equipment_reward
            || self.phase != Phase::Claimed
            || self.equipment.is_some()
            || self.job != career.main()
            || self.equipment_offer() != Some(item)
        {
            return Ok(false);
        }
        let (mut next, mut next_career, mut next_bag) = (*self, *career, *bag);
        if !next_career.upgrades_enabled()
            && !next_career.adopt_upgrade_rules(crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            })?
        {
            return Ok(false);
        }
        if !next_bag.add(item, 1) {
            return Ok(false);
        }
        next.equipment = Some(item);
        next_bag.validate(journey)?;
        crate::job_content::strike_damage(
            next_career,
            next_bag,
            Default::default(),
            crate::roles::Role::Medic,
        )?;
        next.validate_definition(def, wins, next_career)?;
        (*self, *career, *bag) = (next, next_career, next_bag);
        Ok(true)
    }
    pub fn identity(self) -> u64 {
        self.definition
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn kills(self) -> u16 {
        self.kills
    }
    pub fn job(self) -> Option<Job> {
        self.job
    }
    pub fn required(self) -> u16 {
        self.required
    }
    pub fn validate(self, population: u64, wins: u32, career: Career) -> Result<(), String> {
        if !self.enabled() {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled objective contains progress.".into())
            };
        }
        if population == 0
            || self.population != population
            || !(1..=99).contains(&self.required)
            || !(1..=1000).contains(&self.reward)
            || self.kills > self.required
        {
            return Err("Invalid objective population/count/reward.".into());
        }
        if self.equipment.is_some_and(|item| {
            !self.equipment_enabled
                || self.phase != Phase::Claimed
                || self.equipment_offer() != Some(item)
                || !career.upgrades_enabled()
        }) {
            return Err("Invalid claimed area equipment reward context.".into());
        }
        if self.phase == Phase::Available {
            if self.kills != 0 || self.job.is_some() || self.baseline_wins != 0 {
                return Err("Unaccepted objective contains progress.".into());
            }
        } else {
            let mut minimum = crate::progression::Progress {
                wins: self.baseline_wins,
            };
            minimum.validate()?;
            for _ in 0..self.kills {
                minimum.win();
            }
            if self.job.is_none()
                || !career.resources_enabled()
                || career.main().is_none()
                || minimum.wins > wins
                || (self.phase == Phase::Active && self.kills >= self.required)
                || (matches!(self.phase, Phase::Ready | Phase::Claimed)
                    && self.kills != self.required)
            {
                return Err("Invalid accepted objective job/outcome/win context.".into());
            }
        }
        Ok(())
    }
    pub fn validate_definition(
        self,
        def: &Definition,
        wins: u32,
        career: Career,
    ) -> Result<(), String> {
        self.validate(def.population, wins, career)?;
        if self.definition != def.identity
            || self.required != def.required
            || self.reward != def.reward
            || self.equipment_enabled != def.equipment_reward
        {
            return Err("Saved objective definition has changed.".into());
        }
        Ok(())
    }
    /// The claim at the default (100%) rate; tests use it.
    #[cfg(test)]
    pub(crate) fn talk(
        &mut self,
        def: &Definition,
        career: &mut Career,
        wins: u32,
    ) -> Result<Talk, String> {
        self.talk_rated(def, career, wins, &crate::session_rules::Rules::default())
    }
    /// re788: the claim's EXP takes the Settings experience rate.
    pub(crate) fn talk_rated(
        &mut self,
        def: &Definition,
        career: &mut Career,
        wins: u32,
        rate: &crate::session_rules::Rules,
    ) -> Result<Talk, String> {
        self.validate_definition(def, wins, *career)?;
        let mut next = *self;
        let mut next_career = *career;
        let outcome = match self.phase {
            Phase::Available if career.resources_enabled() && career.main().is_some() => {
                next.phase = Phase::Active;
                next.job = career.main();
                next.baseline_wins = wins;
                Talk::Accepted
            }
            Phase::Ready if career.main() == self.job => {
                let xp = next_career.award(
                    rate.experience(self.reward),
                    crate::job_content::rules_for(*career)?,
                )?;
                next.phase = Phase::Claimed;
                Talk::Claimed {
                    xp,
                    job: self.job.unwrap(),
                }
            }
            _ => Talk::Status,
        };
        next.validate_definition(def, wins, next_career)?;
        *self = next;
        *career = next_career;
        Ok(outcome)
    }
    /// Called exactly once by the host's accepted victory transition.
    pub(crate) fn victory(
        &mut self,
        def: &Definition,
        opponent: Opponent,
        career: Career,
        wins: u32,
    ) -> Result<bool, String> {
        self.validate_definition(def, wins, career)?;
        if self.phase != Phase::Active
            || career.main() != self.job
            || !matches!(opponent,Opponent::Area(id) if def.targets.contains(&id))
        {
            return Ok(false);
        }
        let mut next = *self;
        next.kills += 1;
        if next.kills == next.required {
            next.phase = Phase::Ready;
        }
        next.validate_definition(def, wins, career)?;
        *self = next;
        Ok(true)
    }
    pub fn pages(self, def: &Definition, area: &Area) -> Vec<String> {
        let labels: std::collections::BTreeSet<_> = def
            .targets
            .iter()
            .filter_map(|id| area.actor(*id).map(|a| a.name.as_str()))
            .collect();
        let labels = labels.into_iter().collect::<Vec<_>>().join(", ");
        let mut pages = vec![match self.phase {
            Phase::Available=>format!("Field Practice: defeat {} designated enemies ({labels}), then return here. Accept with a starting job to earn {} job EXP.",def.required,def.reward),
            Phase::Active=>format!("Field Practice accepted for {}. Progress: {}/{} ({labels}). Return when complete.",self.job.unwrap().label(),self.kills,def.required),
            Phase::Ready=>format!("Field Practice complete: {}/{}. Return as {} to claim {} job EXP.",self.kills,def.required,self.job.unwrap().label(),def.reward),
            Phase::Claimed=>"Field Practice reward claimed. You can keep exploring and fighting; this plan's reward is granted once.".into(),
        }];
        if def.equipment_reward {
            let line = match self.equipment {
                Some(item) => format!("Equipment reward claimed: {}. This plan grants it once; use Inventory to equip it.", item.label()),
                None if self.phase == Phase::Claimed => format!("Equipment reward available: {}. Return as {} and make a bag space, then claim it here. Claiming keeps your current weapon equipped.",self.equipment_offer().unwrap().label(),self.job.unwrap().label()),
                None => "Report this plan to receive one weapon upgrade for your accepted job.".into(),
            };
            pages[0].push(' ');
            pages[0].push_str(&line);
        }
        pages
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled() {
            b[..4].copy_from_slice(if self.equipment_enabled {
                b"OPR2"
            } else {
                b"OPR1"
            });
            b[4] = self.phase as u8;
            b[6..8].copy_from_slice(&self.kills.to_le_bytes());
            b[8..10].copy_from_slice(&self.required.to_le_bytes());
            b[10] = self.job.map_or(0, |j| j as u8);
            b[12..16].copy_from_slice(&self.reward.to_le_bytes());
            b[16..24].copy_from_slice(&self.population.to_le_bytes());
            b[24..32].copy_from_slice(&self.definition.to_le_bytes());
            b[32..36].copy_from_slice(&self.baseline_wins.to_le_bytes());
            b[36..40].copy_from_slice(&self.equipment.map_or(0, |i| i as u32).to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8], population: u64, wins: u32, career: Career) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid objective record extent.".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if (&b[..4] != b"OPR1" && &b[..4] != b"OPR2")
            || b[5] != 0
            || b[11] != 0
            || (&b[..4] == b"OPR1" && b[36..] != [0; 4])
        {
            return Err("Invalid objective record header/reserved bytes.".into());
        }
        let result = Self {
            phase: match b[4] {
                0 => Phase::Available,
                1 => Phase::Active,
                2 => Phase::Ready,
                3 => Phase::Claimed,
                _ => return Err("Unknown objective phase.".into()),
            },
            kills: u16::from_le_bytes(b[6..8].try_into().unwrap()),
            required: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            job: if b[10] == 0 {
                None
            } else {
                Some(Job::decode(b[10])?)
            },
            reward: u32::from_le_bytes(b[12..16].try_into().unwrap()),
            population: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            definition: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            baseline_wins: u32::from_le_bytes(b[32..36].try_into().unwrap()),
            equipment_enabled: &b[..4] == b"OPR2",
            equipment: match u32::from_le_bytes(b[36..40].try_into().unwrap()) {
                0 => None,
                id => Some(crate::inventory::Item::decode(id)?),
            },
        };
        result.validate(population, wins, career)?;
        Ok(result)
    }
}
pub fn rules_identity() -> u64 {
    fingerprint(b"own-field-practice-v1:explicit-giver-interactable:explicit-targets-hostile:required1..99:reward1..1000-job-exp:current-accepted-job:after-accept-victories-only:relative-world-record:report-at-giver:claim-once:no-items-gil-tabs")
}

fn equipment_rules_identity() -> u64 {
    let mut bytes = b"own-area-equipment-v1:reported-accepted-job:once-per-plan:explicit-dialogue-claim:atomic-bag:unequipped:v1-exp-identical-migration".to_vec();
    bytes.extend(rules_identity().to_le_bytes());
    bytes.extend(crate::equipment_upgrades::identity().to_le_bytes());
    fingerprint(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Area {
        use crate::area::{Actor, Binding};
        Area::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [
                (11, Role::Hostile),
                (12, Role::Hostile),
                (592, Role::Interactable),
            ]
            .map(|(row, role)| Actor {
                id: 0x106e000 + row,
                source_row: row,
                name: format!("Fixture {row}"),
                home: glam::Vec3::new(row as f32, 0., 0.),
                radius: 0.3,
                height: 1.8,
                role,
            })
            .to_vec(),
        )
        .unwrap()
    }
    fn plan() -> Definition {
        Definition::new(&area(), 0x106e250, vec![0x106e00c, 0x106e00b], 2, 75).unwrap()
    }
    fn reseal(b: &mut [u8]) {
        let end = b.len() - 8;
        let hash = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&hash.to_le_bytes());
    }
    #[test]
    fn equipment_extension_migrates_only_identical_terms_without_grants() {
        let old = plan();
        let def = old.clone().with_equipment_reward().unwrap();
        assert_ne!(old.identity(), def.identity());
        assert_eq!(Definition::decode(&old.encode(), &area()).unwrap(), old);
        assert_eq!(Definition::decode(&def.encode(), &area()).unwrap(), def);
        let mut career = Career::start_timed(Job::Warrior).unwrap();
        let mut progress = Progress::new(&old);
        for stage in 0..4 {
            let original = progress;
            let migrated = progress.prepare(&def, 2, career).unwrap();
            assert_eq!(
                (
                    migrated.phase,
                    migrated.kills,
                    migrated.job,
                    migrated.baseline_wins
                ),
                (
                    original.phase,
                    original.kills,
                    original.job,
                    original.baseline_wins
                )
            );
            assert!(migrated.equipment_enabled());
            assert_eq!(migrated.equipment_claimed(), None);
            assert!(migrated.prepare(&old, 2, career).is_err());
            assert_eq!(
                Progress::decode(&migrated.encode(), def.population(), 2, career).unwrap(),
                migrated
            );
            match stage {
                0 => {
                    progress.talk(&old, &mut career, 0).unwrap();
                }
                1 => {
                    for (i, id) in old.targets().iter().enumerate() {
                        progress
                            .victory(&old, Opponent::Area(*id), career, i as u32 + 1)
                            .unwrap();
                    }
                }
                2 => {
                    progress.talk(&old, &mut career, 2).unwrap();
                }
                _ => {}
            }
        }
        let changed = Definition::new(&area(), old.giver(), old.targets().to_vec(), 2, 76)
            .unwrap()
            .with_equipment_reward()
            .unwrap();
        assert!(progress.prepare(&changed, 2, career).is_err());
        let migrated = progress.prepare(&def, 2, career).unwrap();
        let xp = career;
        let mut reported = migrated;
        assert_eq!(reported.talk(&def, &mut career, 2).unwrap(), Talk::Status);
        assert_eq!(career, xp);
    }
    /// re788: the claimed objective EXP takes the Settings experience rate.
    #[test]
    fn objective_experience_takes_the_settings_rate() {
        let def = plan();
        for (rate, expected) in [(100, 75), (200, 150), (50, 37)] {
            let rules = crate::session_rules::Rules::new(rate, 100, 100, 100, 100, 100, 100);
            let mut career = Career::start_timed(Job::Warrior).unwrap();
            let mut p = Progress::new(&def);
            p.talk_rated(&def, &mut career, 0, &rules).unwrap();
            for (i, id) in def.targets().iter().enumerate() {
                p.victory(&def, Opponent::Area(*id), career, i as u32 + 1)
                    .unwrap();
            }
            assert!(matches!(
                p.talk_rated(&def, &mut career, 2, &rules).unwrap(),
                Talk::Claimed { .. }
            ));
            let xp = career
                .progress(Job::Warrior, crate::job_content::rules_for(career).unwrap())
                .unwrap()
                .total_xp;
            assert_eq!(xp, expected, "rate {rate}");
        }
    }
    #[test]
    fn equipment_claim_is_atomic_once_for_all_accepted_jobs() {
        use crate::inventory::{Bag, Item};
        use crate::journey::Journey;
        let def = plan().with_equipment_reward().unwrap();
        for job in Job::ALL {
            let mut career = Career::start_timed(job).unwrap();
            let mut bag = Bag::default();
            bag.add(crate::equipment::starter(job), 1);
            let mut p = Progress::new(&def);
            let item = Item::decode(crate::equipment_upgrades::for_job(job).item_id).unwrap();
            let original = (p, career, bag);
            assert!(!p
                .claim_equipment(&def, &mut career, &mut bag, item, 0, Journey::Available)
                .unwrap());
            assert_eq!((p, career, bag), original);
            p.talk(&def, &mut career, 0).unwrap();
            for (i, id) in def.targets().iter().enumerate() {
                p.victory(&def, Opponent::Area(*id), career, i as u32 + 1)
                    .unwrap();
            }
            p.talk(&def, &mut career, 2).unwrap();
            let before = (p, career, bag);
            assert!(!p
                .claim_equipment(
                    &def,
                    &mut career,
                    &mut bag,
                    Item::OnionSword,
                    2,
                    Journey::Available
                )
                .unwrap());
            assert_eq!((p, career, bag), before);
            assert!(p
                .claim_equipment(&def, &mut career, &mut bag, item, 2, Journey::Available)
                .unwrap());
            assert_eq!(bag.count(item), 1);
            assert_eq!(bag.weapon, before.2.weapon);
            assert_eq!(p.equipment_claimed(), Some(item));
            assert!(career.upgrades_enabled());
            assert!(crate::equipment::allowed(career, item));
            assert_eq!(
                career
                    .progress(job, crate::job_content::rules_for(career).unwrap())
                    .unwrap()
                    .total_xp,
                75
            );
            let claimed = (p, career, bag);
            assert!(!p
                .claim_equipment(&def, &mut career, &mut bag, item, 2, Journey::Available)
                .unwrap());
            assert_eq!((p, career, bag), claimed);
            assert!(bag.remove(item, 1));
            assert!(!p
                .claim_equipment(&def, &mut career, &mut bag, item, 2, Journey::Available)
                .unwrap());
            assert_eq!(bag.count(item), 0);
            assert_eq!(
                Progress::decode(&p.encode(), def.population(), 2, career).unwrap(),
                p
            );
            let mut forged = p.encode();
            forged[36..40].copy_from_slice(&(Item::CureScroll as u32).to_le_bytes());
            assert!(Progress::decode(&forged, def.population(), 2, career).is_err());
        }
        let mut career = Career::start_timed(Job::Warrior).unwrap();
        let mut p = Progress::new(&def);
        p.talk(&def, &mut career, 0).unwrap();
        for (i, id) in def.targets().iter().enumerate() {
            p.victory(&def, Opponent::Area(*id), career, i as u32 + 1)
                .unwrap();
        }
        p.talk(&def, &mut career, 2).unwrap();
        let mut full = Bag::default();
        for item in [
            Item::BronzeKnife,
            Item::OnionDagger,
            Item::OnionSword,
            Item::OnionRod,
            Item::OnionStaff,
            Item::CureScroll,
            Item::StoneScroll,
        ] {
            assert!(full.add(item, 1));
        }
        let before = (p, career, full);
        assert!(!p
            .claim_equipment(
                &def,
                &mut career,
                &mut full,
                Item::BronzeSword,
                2,
                Journey::Available
            )
            .unwrap());
        assert_eq!((p, career, full), before);
        assert!(full.remove(Item::StoneScroll, 1));
        assert!(p
            .claim_equipment(
                &def,
                &mut career,
                &mut full,
                Item::BronzeSword,
                2,
                Journey::Available
            )
            .unwrap());
    }
    #[test]
    fn definition_is_explicit_bounded_canonical_and_population_bound() {
        let area = area();
        let def = plan();
        let bytes = def.encode();
        assert_eq!(bytes.len(), 56);
        assert_eq!(def.targets(), &[0x106e00b, 0x106e00c]);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        for end in 0..bytes.len() {
            assert!(Definition::decode(&bytes[..end], &area).is_err());
        }
        for (at, data) in [
            (8, 2u32.to_le_bytes()),
            (12, [0; 4]),
            (14, [0; 4]),
            (24, 0x106e00bu32.to_le_bytes()),
            (28, 1001u32.to_le_bytes()),
            (32, [0; 4]),
            (40, 0x106e250u32.to_le_bytes()),
        ] {
            let mut bad = bytes.clone();
            bad[at..at + 4].copy_from_slice(&data);
            reseal(&mut bad);
            assert!(Definition::decode(&bad, &area).is_err(), "offset {at}");
        }
        let mut reversed = bytes.clone();
        reversed[40..44].copy_from_slice(&bytes[44..48]);
        reversed[44..48].copy_from_slice(&bytes[40..44]);
        reseal(&mut reversed);
        assert!(Definition::decode(&reversed, &area).is_err());
        let mut duplicate = bytes.clone();
        duplicate[44..48].copy_from_slice(&bytes[40..44]);
        reseal(&mut duplicate);
        assert!(Definition::decode(&duplicate, &area).is_err());
        let mut binding = area.binding();
        binding.entity_source += 1;
        let changed = Area::new(binding, area.actors().to_vec()).unwrap();
        assert!(Definition::decode(&bytes, &changed).is_err());
        for (giver, targets, required, reward) in [
            (0x106e250, vec![], 2, 75),
            (0x106e250, vec![0x106e00b; 129], 2, 75),
            (0x106e00b, vec![0x106e00c], 2, 75),
            (0x106e250, vec![0x106e00b], 100, 75),
            (0x106e250, vec![0x106e00b], 1, 0),
        ] {
            assert!(Definition::new(&area, giver, targets, required, reward).is_err());
        }
    }
    #[test]
    fn only_post_accept_eligible_job_victories_count_and_report_awards_once() {
        let def = plan();
        let mut p = Progress::new(&def);
        let mut career = Career::start_timed(Job::Warrior).unwrap();
        assert!(!p
            .victory(&def, Opponent::Area(0x106e00b), career, 1)
            .unwrap());
        assert_eq!(p.talk(&def, &mut career, 1).unwrap(), Talk::Accepted);
        assert_eq!(p.talk(&def, &mut career, 1).unwrap(), Talk::Status);
        assert!(!p.victory(&def, Opponent::Scout, career, 2).unwrap());
        assert!(!p
            .victory(&def, Opponent::Area(0x106e00d), career, 3)
            .unwrap());
        let other_job = Career::start_timed(Job::Monk).unwrap();
        assert!(!p
            .victory(&def, Opponent::Area(0x106e00b), other_job, 4)
            .unwrap());
        assert!(p
            .victory(&def, Opponent::Area(0x106e00b), career, 5)
            .unwrap());
        assert_eq!(p.kills(), 1);
        let partial = Progress::decode(&p.encode(), def.population(), 5, career).unwrap();
        assert_eq!(partial, p);
        assert!(p
            .victory(&def, Opponent::Area(0x106e00c), career, 6)
            .unwrap());
        assert_eq!(p.phase(), Phase::Ready);
        assert!(!p
            .victory(&def, Opponent::Area(0x106e00c), career, 7)
            .unwrap());
        let mut wrong_job = other_job;
        assert_eq!(p.talk(&def, &mut wrong_job, 7).unwrap(), Talk::Status);
        assert_eq!(p.phase(), Phase::Ready);
        assert_eq!(
            p.talk(&def, &mut career, 7).unwrap(),
            Talk::Claimed {
                xp: 75,
                job: Job::Warrior
            }
        );
        let claimed = p;
        let rewarded = career;
        assert_eq!(p.talk(&def, &mut career, 7).unwrap(), Talk::Status);
        assert_eq!(p, claimed);
        assert_eq!(career, rewarded);
        assert_eq!(
            Progress::decode(&p.encode(), def.population(), 7, career).unwrap(),
            p
        );
        assert!(p.pages(&def, &area())[0].contains("reward claimed"));
    }
    #[test]
    fn record_rejects_invalid_phases_reserved_fields_and_win_job_context() {
        let def = plan();
        let mut p = Progress::new(&def);
        let mut career = Career::start_timed(Job::Warrior).unwrap();
        p.talk(&def, &mut career, 10).unwrap();
        p.victory(&def, Opponent::Area(0x106e00b), career, 11)
            .unwrap();
        let bytes = p.encode();
        for (at, value) in [
            (0, 0),
            (4, 4),
            (5, 1),
            (6, 2),
            (8, 0),
            (10, 0),
            (11, 1),
            (12, 0),
            (36, 1),
            (39, 1),
        ] {
            let mut bad = bytes;
            bad[at] = value;
            assert!(
                Progress::decode(&bad, def.population(), 11, career).is_err(),
                "offset {at}"
            );
        }
        let mut zero_identity = bytes;
        zero_identity[24..32].fill(0);
        assert!(Progress::decode(&zero_identity, def.population(), 11, career).is_err());
        assert!(Progress::decode(&bytes[..39], def.population(), 11, career).is_err());
        assert!(Progress::decode(&bytes, def.population() + 1, 11, career).is_err());
        assert!(Progress::decode(&bytes, def.population(), 10, career).is_err());
        assert!(Progress::decode(&bytes, def.population(), 11, Career::default()).is_err());
        let changed = Definition::new(&area(), def.giver(), def.targets().to_vec(), 2, 76).unwrap();
        let before = p;
        assert!(p.talk(&changed, &mut career, 11).is_err());
        assert_eq!(p, before);
        assert_eq!(
            Progress::decode(&[0; 40], 0, 0, Career::default()).unwrap(),
            Progress::default()
        );
    }
    #[test]
    fn capped_experience_claim_still_completes_once_and_legacy_training_cannot_accept() {
        let def = plan();
        let mut p = Progress::new(&def);
        assert_eq!(
            p.talk(&def, &mut Career::default(), 0).unwrap(),
            Talk::Status
        );
        let mut career = Career::start_timed(Job::Warrior).unwrap();
        career
            .award(u32::MAX, crate::job_content::rules_for(career).unwrap())
            .unwrap();
        p.talk(&def, &mut career, 1_000_000).unwrap();
        p.victory(&def, Opponent::Area(0x106e00b), career, 1_000_000)
            .unwrap();
        p.victory(&def, Opponent::Area(0x106e00b), career, 1_000_000)
            .unwrap();
        let before = career;
        assert_eq!(
            p.talk(&def, &mut career, 1_000_000).unwrap(),
            Talk::Claimed {
                xp: 0,
                job: Job::Warrior
            }
        );
        assert_eq!(career, before);
        assert_eq!(p.phase(), Phase::Claimed);
        assert_eq!(p.talk(&def, &mut career, 1_000_000).unwrap(), Talk::Status);
    }
}
