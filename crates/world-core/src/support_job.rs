//! Elder Memories and support selection. Behavioral references are in provenance.
//! HP/MP contributions remain authored integration balance, not retail race stats.
use crate::{
    inventory::{Bag, Item},
    jobs::Job,
};
pub const QUEST_ID: u32 = 3;
pub const SELBINA: u64 = 0x553c9e55254afb90;
pub const DUNES: u64 = 0x687abf25c0e09539;
pub const ISACIO: u32 = 0x010f8022;
/// Who gives The Old Lady, the other support job quest (Mhaura).
pub const VERA: u32 = 0x010f_9024;
/// The two quests in the quest log (LandSandBoat's Other Areas log and ids).
pub const ELDER_MEMORIES: (u8, u16) = (4, 24);
pub const THE_OLD_LADY: (u8, u16) = (4, 10);
/// The main job level both ask for.
pub const LEVEL: u8 = 18;
pub const SNIPPER: u32 = 0x0106702b;
pub const GHOUL: u32 = 0x01067022;
pub const DAMSELFLY: u32 = 0x0106701a;
pub const ITEMS: [Item; 3] = [Item::DamselflyWorm, Item::MagickedSkull, Item::CrabApron];
/// Extended support selection is appended to save119; the frozen career byte
/// retains only the six original job selections.
pub const EXTENSION_SIZE: usize = 24;
const SOURCE: &str = include_str!("../content/campaign/support-job.txt");
pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect::<Vec<_>>();
    if rows
        != [
            "FFXI_SUPPORT_JOB 1",
            "quest 3 1 sandoria.elder.memories 18 553c9e55254afb90 0x010f8022 537 538 539 20 4",
        ]
    {
        return Err("Unknown support quest definition revision".into());
    }
    Ok(())
}
/// Check the services and drop sources required by this campaign content pack.
pub fn validate_area(area: &crate::area::Definition) -> Result<(), String> {
    use crate::area::Role;
    let required: &[(u32, Role)] = match area.binding().scene {
        SELBINA if area.binding().area_ordinal == 248 => &[(ISACIO, Role::Interactable)],
        DUNES if area.binding().area_ordinal == 103 => &[
            (DAMSELFLY, Role::Hostile),
            (SNIPPER, Role::Hostile),
            (GHOUL, Role::Hostile),
        ],
        SELBINA | DUNES => return Err("Support quest area ordinal mismatch".into()),
        _ => return Ok(()),
    };
    for &(id, role) in required {
        if area.actor(id).is_none_or(|a| a.role != role) {
            return Err(format!(
                "Elder Memories requires actor {id:#010x} with role {role:?}"
            ));
        }
    }
    Ok(())
}
/// The rules identity every save stores. Its text still says half level: the
/// support level is derived from the two jobs and never saved, so the rule
/// changed without changing what a save means.
pub fn identity(upgrades: bool) -> u64 {
    static IDS: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    IDS.get_or_init(|| [false,true].map(|upgrade| {
        let mut bytes=b"support-jobs-v1:half-level-floor-min1:main-only-xp:half-authored-hp-mp:learn-on-main:main-only-sp:monk-trait".to_vec();
        bytes.extend(crate::campaign_timing::identity(upgrade).to_le_bytes());
        for row in SOURCE.lines().filter(|s| !s.is_empty() && !s.starts_with('#')) { bytes.extend(row.as_bytes()); }
        crate::area::fingerprint(&bytes)
    }))[usize::from(upgrades)]
}
pub fn baseline(identity: u64) -> u64 {
    if identity == self::identity(false) {
        crate::campaign_timing::identity(false)
    } else if identity == self::identity(true) {
        crate::campaign_timing::identity(true)
    } else {
        identity
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    stage: u8,
    unlocked: bool,
    selected: Option<Job>,
}
impl Progress {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn accepted(self) -> bool {
        self.stage > 0 && !self.unlocked
    }
    pub fn unlocked(self) -> bool {
        self.unlocked
    }
    pub fn pending_zone(self) -> bool {
        self.unlocked && self.stage == 3
    }
    pub fn ready(self) -> bool {
        self.unlocked && self.stage == 0
    }
    pub fn selected(self) -> Option<Job> {
        self.selected
    }
    pub fn requested(self) -> Option<Item> {
        self.accepted().then(|| ITEMS[usize::from(self.stage - 1)])
    }
    pub fn accept(&mut self, level: u8) -> bool {
        if level < 18 || self.used() {
            return false;
        }
        self.stage = 1;
        true
    }
    pub fn trade(&mut self, bag: &mut Bag) -> Option<Item> {
        let item = self.requested()?;
        if !bag.remove(item, 1) {
            return None;
        }
        if self.stage == 3 {
            self.unlocked = true;
        } else {
            self.stage += 1;
        }
        Some(item)
    }
    /// Unlocked without Isacio's items: ready at once. Elder Memories, if
    /// under way, ends with it.
    pub fn unlock(&mut self) -> bool {
        if self.unlocked {
            return false;
        }
        (self.stage, self.unlocked) = (0, true);
        true
    }
    /// How many of Elder Memories' four steps (accepted, the three items)
    /// are done.
    pub fn elder_steps(self) -> usize {
        match (self.accepted(), self.pending_zone()) {
            (true, _) => usize::from(self.stage),
            (_, true) => 4,
            _ => 0,
        }
    }
    pub fn observe_zone(&mut self) -> bool {
        if !self.pending_zone() {
            return false;
        }
        self.stage = 0;
        true
    }
    pub fn choose(&mut self, job: Option<Job>, main: Job) -> bool {
        if !self.ready()
            || job.is_some_and(|job| !crate::job_access::enabled(job))
            || job == Some(main)
            || self.selected == job
        {
            return false;
        }
        self.selected = job;
        true
    }
    pub fn main_changed(&mut self, main: Job) {
        if self.selected == Some(main) {
            self.selected = None;
        }
    }
    pub fn validate(self, main: Option<Job>) -> Result<(), String> {
        if self.stage > 3
            || self.unlocked && ![0, 3].contains(&self.stage)
            || self.selected.is_some() && (!self.ready() || self.selected == main)
        {
            return Err("Invalid support quest/job progress".into());
        }
        Ok(())
    }
    pub fn packed(self) -> u8 {
        self.stage
            | (u8::from(self.unlocked) << 2)
            | (self
                .selected
                .filter(|j| j.frozen().is_some())
                .map_or(0, |j| j as u8)
                << 3)
    }
    pub fn extended(self) -> bool {
        self.selected.is_some_and(|job| job.frozen().is_none())
    }
    pub fn encode_extension(self) -> [u8; EXTENSION_SIZE] {
        let mut bytes = [0; EXTENSION_SIZE];
        bytes[..4].copy_from_slice(b"SJB1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(
            &crate::area::fingerprint(b"extended-support-jobs-7-through-20-v1").to_le_bytes(),
        );
        bytes[16] = self
            .selected
            .filter(|j| j.frozen().is_none())
            .map_or(0, |j| j as u8);
        bytes
    }
    pub fn restore_extension(&mut self, bytes: &[u8], main: Option<Job>) -> Result<(), String> {
        let canonical = Self::default().encode_extension();
        if bytes.len() != EXTENSION_SIZE
            || bytes[..16] != canonical[..16]
            || bytes[17..].iter().any(|b| *b != 0)
        {
            return Err("Invalid extended support record".into());
        }
        if bytes[16] == 0 {
            return Ok(());
        }
        let job = Job::decode(bytes[16])?;
        if job.frozen().is_some() || self.selected.is_some() {
            return Err("Extended support conflicts with legacy selection".into());
        }
        let mut next = *self;
        next.selected = Some(job);
        next.validate(main)?;
        *self = next;
        Ok(())
    }
    pub fn decode(value: u8, main: Option<Job>) -> Result<Self, String> {
        if value > 63 {
            return Err("Invalid support progress flags".into());
        }
        let p = Self {
            stage: value & 3,
            unlocked: value & 4 != 0,
            selected: if value >> 3 == 0 {
                None
            } else {
                Some(Job::decode(value >> 3)?)
            },
        };
        p.validate(main)?;
        Ok(p)
    }
    pub fn pages(self, level: u8, bag: Bag) -> Vec<String> {
        if self.ready() {
            vec!["Support jobs are unlocked. You may now choose a support job at the San d'Oria home job service. It works at its own level, up to your main job's, and only your main job earns EXP.".into()]
        } else if self.pending_zone() {
            vec!["You have proven your resolve. Support jobs are unlocked. Leave Selbina through the Dunes entrance before selecting one at your home job service.".into()]
        } else if let Some(item) = self.requested() {
            vec![format!("Elder Memories: bring me one {}. Trade each item separately in the order Damselfly Worm, Magicked Skull, then Crab Apron.",item.label()),format!("{}: {}/1 in your bag. G or Trade items delivers this step. Worms come from Damselflies, skulls from night Ghouls, and aprons from Snippers in Valkurm Dunes.",item.label(),bag.count(item))]
        } else if level < 18 {
            vec![format!("To learn the skills of a support job, return with a main job at level 18 or higher. Your current level is {level}. The creatures in the Dunes may yield the items you will need.")]
        } else {
            vec!["Elder Memories: prove your experience by bringing a Damselfly Worm, a Magicked Skull, and a Crab Apron, one at a time in that order. I will teach you to use a support job.".into()]
        }
    }
}
/// ENGINE: a support job works at its own earned level, up to the main job's
/// (99/99 at most), not at half of it as the original's does.
pub fn effective_level(earned: u8, main: u8) -> u8 {
    earned.min(main.max(1))
}
pub fn ghoul_night(clock: crate::clock::WorldClock) -> bool {
    let minute = clock.calendar().game_minute;
    !(4 * 60..20 * 60).contains(&minute)
}
pub fn drop_for(scene: u64, actor: u32) -> Option<Item> {
    if scene != DUNES {
        return None;
    }
    match actor {
        DAMSELFLY => Some(Item::DamselflyWorm),
        SNIPPER => Some(Item::CrabApron),
        // Visibility/engagement enforces the night population. An opponent
        // already fighting at dawn retains its ordinary victory reward.
        GHOUL => Some(Item::MagickedSkull),
        _ => None,
    }
}
pub fn has_item(bag: Bag, storage: crate::storage::Storage) -> bool {
    ITEMS.iter().any(|i| bag.count(*i) + storage.count(*i) > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, ChangeContext, SpellId},
    };
    #[test]
    fn extended_support_keeps_every_roster_identity_without_aliasing_legacy_bits() {
        for job in Job::ROSTER {
            let main = if job == Job::Warrior {
                Job::Monk
            } else {
                Job::Warrior
            };
            let original = Progress {
                stage: 0,
                unlocked: true,
                selected: Some(job),
            };
            let legacy = original.packed();
            assert!(legacy <= 63);
            let mut restored = Progress::decode(legacy, Some(main)).unwrap();
            restored
                .restore_extension(&original.encode_extension(), Some(main))
                .unwrap();
            assert_eq!(restored, original, "{job:?} must not alias another job");
            if job.frozen().is_none() {
                assert_eq!(legacy, 4, "extended job is absent from frozen job bits");
                let mut bad = original.encode_extension();
                bad[16] = Job::WhiteMage as u8;
                assert!(Progress::decode(legacy, Some(main))
                    .unwrap()
                    .restore_extension(&bad, Some(main))
                    .is_err());
            }
        }
        let mut progress = Progress {
            stage: 0,
            unlocked: true,
            selected: None,
        };
        // No roster job is gated any more: refusals are the main job itself
        // and re-choosing the selected job.
        assert!(!progress.choose(Some(Job::Warrior), Job::Warrior));
        assert_eq!(progress.selected(), None);
        assert!(progress.choose(Some(Job::Bard), Job::Warrior));
        assert_eq!(progress.selected(), Some(Job::Bard));
        assert!(!progress.choose(Some(Job::Bard), Job::Warrior));
        assert!(progress.choose(Some(Job::Beastmaster), Job::Warrior));
        assert_eq!(progress.selected(), Some(Job::Beastmaster));
        assert!(progress.choose(Some(Job::Dragoon), Job::Warrior));
        assert_eq!(progress.selected(), Some(Job::Dragoon));
        assert!(progress.choose(Some(Job::Puppetmaster), Job::Warrior));
        assert_eq!(progress.selected(), Some(Job::Puppetmaster));
    }
    fn context() -> ChangeContext {
        ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        }
    }
    #[test]
    fn ordered_trades_zone_gate_and_support_levels_keep_job_experience_separate() {
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        assert!(!career.accept_elder_memories().unwrap());
        career.award(39750, rules).unwrap();
        assert!(career.accept_elder_memories().unwrap());
        assert!(!career.accept_elder_memories().unwrap());
        let mut bag = Bag::default();
        bag.add(Item::CrabApron, 1);
        let before = (career, bag);
        assert_eq!(career.trade_elder_memories(&mut bag), None);
        assert_eq!((career, bag), before);
        assert!(!bag.add(Item::CrabApron, 1));
        bag.add(Item::DamselflyWorm, 1);
        bag.add(Item::MagickedSkull, 1);
        for item in ITEMS {
            assert_eq!(career.support().requested(), Some(item));
            assert_eq!(career.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(career.support().pending_zone());
        assert!(!career
            .select_support(Some(Job::WhiteMage), context())
            .unwrap());
        let bytes = career.encode(rules).unwrap();
        assert_eq!(&bytes[..4], &18u32.to_le_bytes());
        assert_eq!(
            Career::decode(
                &bytes,
                crate::job_content::rules_for_record(&bytes).unwrap()
            )
            .unwrap(),
            career
        );
        assert!(career.observe_support_zone());
        assert!(!career.observe_support_zone());
        assert!(career
            .change_main(Job::WhiteMage, context(), rules)
            .unwrap());
        career.award(500, rules).unwrap();
        assert!(career.learn(SpellId::new(1).unwrap(), rules).unwrap());
        assert!(career.change_main(Job::Warrior, context(), rules).unwrap());
        assert!(career
            .select_support(Some(Job::WhiteMage), context())
            .unwrap());
        assert_eq!(
            career.support_level_for_selected(rules).unwrap(),
            Some((Job::WhiteMage, 2))
        );
        assert!(career.can_cast(SpellId::new(1).unwrap(), rules).unwrap());
        assert!(!career.begin_benediction());
        assert!(!career.begin_manafont());
        let old_sub = career.progress(Job::WhiteMage, rules).unwrap().total_xp;
        career.award(100, rules).unwrap();
        assert_eq!(
            career.progress(Job::WhiteMage, rules).unwrap().total_xp,
            old_sub
        );
        assert!(crate::resources::caps(career).mp > 0);
        assert!(career.select_support(Some(Job::Monk), context()).unwrap());
        assert_eq!(
            crate::campaign_timing::cycle(career, Bag::default()),
            Some(400)
        );
        assert_eq!(crate::campaign_timing::hands(career, Bag::default()), 2);
        assert_eq!(crate::resources::caps(career).mp, 0);
        assert!(!career.can_cast(SpellId::new(1).unwrap(), rules).unwrap());
        let encoded = career.encode(rules).unwrap();
        assert_eq!(Career::decode(&encoded, rules).unwrap(), career);
        let mut corrupt = encoded.clone();
        corrupt[182] = 0xfc;
        assert!(Career::decode(&corrupt, rules).is_err());
        let mut downgrade = encoded;
        downgrade[..4].copy_from_slice(&17u32.to_le_bytes());
        assert!(Career::decode(&downgrade, rules).is_err());
        for (main, earned, want) in [
            (1, 20, 1),
            (18, 20, 18),
            (19, 20, 19),
            (20, 3, 3),
            (75, 75, 75),
            (99, 99, 99),
        ] {
            assert_eq!(effective_level(earned, main), want);
        }
    }
    #[test]
    fn ghoul_window_and_drop_identity_are_independent_of_quest_acceptance() {
        for (minute, night) in [
            (1199, false),
            (1200, true),
            (1439, true),
            (0, true),
            (239, true),
            (240, false),
        ] {
            let clock = crate::clock::WorldClock::decode(minute * 144).unwrap();
            assert_eq!(ghoul_night(clock), night);
            assert_eq!(drop_for(DUNES, GHOUL), Some(Item::MagickedSkull));
        }
        assert_eq!(drop_for(DUNES, SNIPPER), Some(Item::CrabApron));
        assert_eq!(drop_for(1, SNIPPER), None);
    }
}
