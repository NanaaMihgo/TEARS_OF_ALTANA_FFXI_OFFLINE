//! In Defiant Challenge: owned materials, a saved quest and an earned cap unlock.
//! Acquisition/drop rates and NPC placement are authored; see provenance.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    storage::Storage,
};
pub mod beyond;
pub mod clouds;
pub mod crests;
pub mod mountains;
pub mod stars;
pub const RECORD_SIZE: usize = 32;
pub const RULUDE: u64 = crate::nation_mission::appointment::RULUDE;
pub const MAAT: u32 = 0x010f3031;
pub const QUEST_ID: u32 = 4;
pub const GARLAIGE: u64 = 0xdf52c41f8cc480f4;
pub const BANISHING_GATE: u32 = 0x010c8159;
/// Offline plate assistance: player plus three living nearby companions. The
/// inner latch always allows a return; positions/assistance are authored staging.
pub fn gate_blocker(
    scene: u64,
    inward: bool,
    player: glam::Vec3,
    career: Career,
    party: crate::party_battle::State,
) -> Option<&'static str> {
    if scene != GARLAIGE || !inward {
        return None;
    }
    let helpers = career
        .party()
        .members()
        .filter(|m| {
            let actor = party.actor(*m);
            actor.hp > 0 && actor.placed && actor.position.distance(player) <= 12.
        })
        .count();
    (helpers < 3)
        .then_some("Three living companions must be nearby to help operate the gate's four plates.")
}
pub fn service_destination(
    scene: u64,
    actor: u32,
    player: glam::Vec3,
    career: Career,
    party: crate::party_battle::State,
) -> Option<Result<glam::Vec3, &'static str>> {
    if scene != GARLAIGE || actor != BANISHING_GATE {
        return None;
    }
    let inward = player.x > -44.;
    Some(match gate_blocker(scene, inward, player, career, party) {
        Some(reason) => Err(reason),
        None => Ok(if inward {
            glam::Vec3::new(-64., 2., 380.)
        } else {
            glam::Vec3::new(-24., 6., 380.)
        }),
    })
}
pub fn service_arrivals(scene: u64, actor: u32) -> Vec<glam::Vec3> {
    if scene == GARLAIGE && actor == BANISHING_GATE {
        vec![
            glam::Vec3::new(-64., 2., 380.),
            glam::Vec3::new(-24., 6., 380.),
        ]
    } else {
        vec![]
    }
}
pub const ITEMS: [Item; 3] = [Item::AncientPapyrus, Item::ExorayMold, Item::BombCoal];
const SOURCE: &str = include_str!("../content/campaign/limit-break.txt");
pub fn identity() -> u64 {
    crate::area::fingerprint(
        SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
            .as_bytes(),
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    stage: u8,
    pub mountains: mountains::Progress,
    pub crests: crests::Progress,
    pub clouds: clouds::Progress,
}
#[cfg(test)]
pub(crate) fn completed_fixture_progress() -> Progress {
    Progress {
        stage: 2,
        mountains: mountains::Progress::from_bytes([2, 7]),
        crests: crests::Progress::unpack([2 | (7 << 2) | (5 << 5), 15, 0, 0, 0, 0]),
        clouds: clouds::Progress::from_header(QUEST_ID | (2 << 8) | (15 << 10))
            .expect("complete Clouds fixture"),
    }
}
/// Gate N4: trusted-tool fixture (the viewer's `--verify-mission level=`
/// and `--probe-fights` paths only; never play): give a cap-50 campaign
/// character of any nation the earned cap `cap` (55, 60, 65 or 70) and the
/// matching completed limit-break record, as if it had finished In Defiant
/// Challenge and the quests after it. EXP is untouched. Returns whether
/// anything changed (already at or above `cap`: nothing to do).
pub fn trusted_earned_cap(
    career: &mut Career,
    progress: &mut Progress,
    cap: u8,
) -> Result<bool, String> {
    let current = crate::job_content::rules_for(*career)?.level_cap();
    if current >= cap {
        return Ok(false);
    }
    if !matches!(cap, 55 | 60 | 65 | 70) {
        return Err(format!("no earned-cap fixture for {cap} (55/60/65/70)"));
    }
    // Gate N5: a character the fixture already raised (a completed record
    // at an earned cap, e.g. rank 5's 55 before rank 6's 60) climbs on from
    // there; otherwise the fixture starts from an unused cap-50 record.
    let fresh = current == 50 && !progress.used();
    let earned = current >= 55 && progress.completed();
    if !fresh && !earned {
        return Err("the earned-cap fixture starts from an unused cap-50 record".into());
    }
    let mut next_career = *career;
    let mut next = if fresh {
        next_career.unlock_first_limit_break()?;
        Progress {
            stage: 2,
            ..Progress::default()
        }
    } else {
        *progress
    };
    if cap >= 60 && current < 60 {
        next_career.unlock_mountains()?;
        next.mountains = mountains::Progress::from_bytes([2, 7]);
    }
    if cap >= 65 && current < 65 {
        next_career.unlock_crests()?;
        next.crests = crests::Progress::unpack([2 | (7 << 2) | (5 << 5), 15, 0, 0, 0, 0]);
    }
    if cap >= 70 && current < 70 {
        next_career.unlock_clouds()?;
        next.clouds = clouds::Progress::from_header(QUEST_ID | (2 << 8) | (15 << 10))?;
    }
    next.validate(next_career)?;
    *career = next_career;
    *progress = next;
    Ok(true)
}
impl Progress {
    pub fn used(self) -> bool {
        self.stage != 0
    }
    pub fn accepted(self) -> bool {
        self.stage == 1
    }
    pub fn completed(self) -> bool {
        self.stage == 2
    }
    pub fn validate(self, career: Career) -> Result<(), String> {
        validate_definition()?;
        let cap = crate::job_content::rules_for(career)?.level_cap();
        if self.stage > 2
            || (self.accepted() && cap != 50)
            || (self.used() && !crate::campaign::nation_play(career.campaign()))
            || (self.completed() != (career.campaign().is_some() && cap >= 55))
        {
            return Err(
                "Limit-break quest and saved character cap disagree; preserve the save.".into(),
            );
        }
        self.mountains.validate(career, self.completed())?;
        self.crests.validate(career, self.mountains.completed())?;
        self.clouds.validate(career, self.crests.completed())?;
        Ok(())
    }
    pub fn validate_context(
        self,
        career: Career,
        bag: Bag,
        storage: Storage,
    ) -> Result<(), String> {
        self.validate(career)?;
        if has_items(bag, storage) && !crate::campaign::nation_play(career.campaign()) {
            return Err("Limit-break items require a campaign character".into());
        }
        if ITEMS
            .iter()
            .any(|i| u32::from(bag.count(*i)) + u32::from(storage.count(*i)) > 1)
        {
            return Err("Limit-break materials must be single-owned across bag and storage".into());
        }
        Ok(())
    }
    pub fn accept(&mut self, career: Career) -> Result<bool, String> {
        self.validate(career)?;
        if self.used() || !crate::campaign::nation_play(career.campaign()) {
            return Ok(false);
        }
        let rules = crate::job_content::rules_for(career)?;
        let Some(job) = career.main() else {
            return Ok(false);
        };
        if rules.level_cap() != 50 || career.progress(job, rules)?.level < 50 {
            return Ok(false);
        }
        self.stage = 1;
        Ok(true)
    }
    pub fn current_quest(self) -> u32 {
        if self.crests.completed() {
            clouds::QUEST_ID
        } else if self.mountains.completed() {
            crests::QUEST_ID
        } else if self.completed() {
            mountains::QUEST_ID
        } else {
            QUEST_ID
        }
    }
    pub fn visit_maat(&mut self, career: &mut Career) -> Result<Option<(u32, bool)>, String> {
        self.visit_maat_with_seed(career, 0)
    }
    pub fn visit_maat_with_seed(
        &mut self,
        career: &mut Career,
        seed: u64,
    ) -> Result<Option<(u32, bool)>, String> {
        self.validate(*career)?;
        if self.crests.completed() {
            if self.clouds.finish(career)? {
                return Ok(Some((clouds::QUEST_ID, true)));
            }
            return Ok(self
                .clouds
                .accept(*career, seed)?
                .then_some((clouds::QUEST_ID, false)));
        }
        if !self.completed() {
            return Ok(self.accept(*career)?.then_some((QUEST_ID, false)));
        }
        if self.mountains.completed() {
            if self.crests.finish(career)? {
                return Ok(Some((crests::QUEST_ID, true)));
            }
            return Ok(self
                .crests
                .accept(*career)?
                .then_some((crests::QUEST_ID, false)));
        }
        if self.mountains.finish(career)? {
            return Ok(Some((mountains::QUEST_ID, true)));
        }
        Ok(self
            .mountains
            .accept(*career)?
            .then_some((mountains::QUEST_ID, false)))
    }
    pub fn hand_in_blocker(self, career: Career, bag: Bag) -> Option<&'static str> {
        if self.validate(career).is_err() {
            return Some("Limit-break progress is incompatible");
        }
        if self.crests.completed() {
            return self.clouds.hand_in_blocker();
        }
        if self.mountains.completed() {
            return self.crests.hand_in_blocker();
        }
        if self.completed() {
            return self.mountains.hand_in_blocker(career);
        }
        if !self.accepted() {
            return Some("Accept In Defiant Challenge from Maat at level 50 first");
        }
        if ITEMS.iter().any(|i| bag.count(*i) != 1) {
            return Some("Bring Ancient Papyrus, Exoray Mold and Bomb Coal in your bag");
        }
        None
    }
    /// Consume all three materials and change only the rules identity atomically.
    pub fn hand_in(&mut self, career: &mut Career, bag: &mut Bag) -> Result<bool, String> {
        if self.crests.completed() {
            return self.clouds.finish(career);
        }
        if self.mountains.completed() {
            return self.crests.finish(career);
        }
        if self.completed() {
            return self.mountains.finish(career);
        }
        if self.hand_in_blocker(*career, *bag).is_some() {
            return Ok(false);
        }
        let (mut next_career, mut next_bag) = (*career, *bag);
        for item in ITEMS {
            if !next_bag.remove(item, 1) {
                return Err("Limit-break materials changed during trade".into());
            }
        }
        next_career.unlock_first_limit_break()?;
        let next = Self {
            stage: 2,
            ..Self::default()
        };
        next.validate(next_career)?;
        *career = next_career;
        *bag = next_bag;
        *self = next;
        Ok(true)
    }
    pub fn pages(self, career: Career, bag: Bag) -> Vec<String> {
        if self.completed() {
            let mut pages=vec!["In Defiant Challenge completed. The first character-wide limit increase was earned without EXP or resource grants.".into()];
            if self.mountains.completed() {
                pages.push(
                    "Atop the Highest Mountains completed; the second earned limit is 60.".into(),
                );
            } else {
                pages.extend(self.mountains.pages(career));
            }
            return pages;
        }
        let mut pages = vec!["In Defiant Challenge: Maat's first test requires a piece of Ancient Papyrus from a Lich in The Eldieme Necropolis, Exoray Mold from an Exoray in Crawlers' Nest, and Bomb Coal from an Explosure in Garlaige Citadel. Return all three to Maat to unlock level 55.".into()];
        if self.accepted() {
            pages.push(format!("Papyrus: {} / 1 | Mold: {} / 1 | Coal: {} / 1. Press G near Maat to trade all three. {}",bag.count(ITEMS[0]),bag.count(ITEMS[1]),bag.count(ITEMS[2]),self.hand_in_blocker(career,bag).unwrap_or("Ready to raise your level limit to 55.")));
        } else {
            pages.push("Speak with Maat while your main job is level 50 to accept. Materials may be collected beforehand. This unlock applies to the character, not just the current job.".into());
        }
        pages
    }
    pub fn pages_at(
        self,
        career: Career,
        bag: Bag,
        clock: crate::clock::WorldClock,
    ) -> Vec<String> {
        let mut pages = self.pages(career, bag);
        if self.mountains.completed() {
            pages.extend(self.crests.pages(clock));
            if self.crests.completed() {
                pages.extend(self.clouds.pages());
            }
        }
        pages
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..8].copy_from_slice(b"FFXILIMT");
        b[8..12].copy_from_slice(
            &(if self.clouds.used() {
                4u32
            } else if self.crests.used() {
                3u32
            } else if self.mountains.used() {
                2u32
            } else {
                1u32
            })
            .to_le_bytes(),
        );
        b[12..16].copy_from_slice(
            &(if self.clouds.used() {
                self.clouds.header()
            } else {
                QUEST_ID
            })
            .to_le_bytes(),
        );
        let fingerprint = if self.clouds.used() {
            identity() ^ mountains::identity() ^ crests::identity() ^ clouds::identity()
        } else if self.crests.used() {
            identity() ^ mountains::identity() ^ crests::identity()
        } else if self.mountains.used() {
            identity() ^ mountains::identity()
        } else {
            identity()
        };
        b[16..24].copy_from_slice(&fingerprint.to_le_bytes());
        b[24] = self.stage;
        if self.crests.used() {
            let m = self.mountains.bytes();
            b[25] = m[0] | (m[1] << 2);
            b[26..32].copy_from_slice(&self.crests.packed());
        } else {
            b[25..27].copy_from_slice(&self.mountains.bytes());
        }
        b
    }
    pub fn decode(b: &[u8], career: Career) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid limit-break record size".into());
        }
        if b == [0; RECORD_SIZE] {
            let p = Self::default();
            p.validate(career)?;
            return Ok(p);
        }
        let version = u32::from_le_bytes(b[8..12].try_into().unwrap());
        let clouds = if version == 4 {
            clouds::Progress::from_header(u32::from_le_bytes(b[12..16].try_into().unwrap()))?
        } else {
            clouds::Progress::default()
        };
        let (fingerprint, mountains, crests) = match version {
            1 if b[25..] == [0; 7] => (
                identity(),
                mountains::Progress::default(),
                crests::Progress::default(),
            ),
            2 if b[27..] == [0; 5] && b[25] != 0 => (
                identity() ^ mountains::identity(),
                mountains::Progress::from_bytes([b[25], b[26]]),
                crests::Progress::default(),
            ),
            3 if b[25] & 0xe0 == 0 && b[26] & 3 != 0 => (
                identity() ^ mountains::identity() ^ crests::identity(),
                mountains::Progress::from_bytes([b[25] & 3, b[25] >> 2]),
                crests::Progress::unpack(b[26..32].try_into().unwrap()),
            ),
            4 if b[25] & 0xe0 == 0 && b[26] & 3 != 0 => (
                identity() ^ mountains::identity() ^ crests::identity() ^ clouds::identity(),
                mountains::Progress::from_bytes([b[25] & 3, b[25] >> 2]),
                crests::Progress::unpack(b[26..32].try_into().unwrap()),
            ),
            _ => return Err("Unknown limit-break definition/schema; preserve the save.".into()),
        };
        if &b[..8] != b"FFXILIMT"
            || (version != 4 && b[12..16] != QUEST_ID.to_le_bytes())
            || b[16..24] != fingerprint.to_le_bytes()
            || b[24] == 0
        {
            return Err("Unknown limit-break definition/schema; preserve the save.".into());
        }
        let p = Self {
            stage: b[24],
            mountains,
            crests,
            clouds,
        };
        p.validate(career)?;
        Ok(p)
    }
}
pub fn has_items(bag: Bag, storage: Storage) -> bool {
    bag.count(Item::KindredSeal) > 0
        || [Item::KindredsCrest, Item::HighKindredsCrest]
            .iter()
            .any(|i| bag.count(*i) > 0 || storage.count(*i) > 0)
        || storage.count(Item::KindredSeal) > 0
        || ITEMS
            .iter()
            .any(|i| bag.count(*i) > 0 || storage.count(*i) > 0)
}
/// Explicit owned population IDs; guaranteed one-item acquisition is an offline
/// approximation. No source role/appearance is inferred from a displayed name.
pub fn drop_for(area: &crate::area::Definition, actor: u32) -> Option<Item> {
    crate::landscapes::VERIFIED
        .iter()
        .find(|d| d.area == area.binding().area_ordinal && d.scene == area.binding().scene)?;
    crate::landscapes::validate(area).ok()?;
    match (area.binding().area_ordinal, actor) {
        (195, 0x010c3056 | 0x010c3059) => Some(Item::AncientPapyrus),
        (197, 0x010c504c | 0x010c504f) => Some(Item::ExorayMold),
        (200, 0x010c8063 | 0x010c8064) => Some(Item::BombCoal),
        _ => None,
    }
}

/// Require a complete, source-bound acquisition pack when any of its dungeons ships.
pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    clouds::validate_pack(areas)?;
    mountains::validate_pack(areas)?;
    crests::validate_pack(areas)?;
    use crate::area::Role;
    if !areas
        .iter()
        .any(|a| [195, 197, 200].contains(&a.binding().area_ordinal))
    {
        return Ok(());
    }
    if !areas.iter().any(|a| {
        a.binding().scene == RULUDE && a.actor(MAAT).is_some_and(|a| a.role == Role::Interactable)
    }) {
        return Err("In Defiant Challenge needs Maat in Ru'Lude Gardens".into());
    }
    for (ordinal, ids) in [
        (195, [0x010c3056, 0x010c3059]),
        (197, [0x010c504c, 0x010c504f]),
        (200, [0x010c8063, 0x010c8064]),
    ] {
        let expected = crate::landscapes::VERIFIED
            .iter()
            .find(|d| d.area == ordinal)
            .ok_or("Limit-break dungeon landscape has not been verified")?;
        let area = areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal && a.binding().scene == expected.scene)
            .ok_or("Limit-break acquisition dungeon missing from pack")?;
        if ordinal == 200
            && area
                .actor(BANISHING_GATE)
                .is_none_or(|a| a.role != Role::Interactable)
        {
            return Err("Garlaige needs its first Banishing Gate service".into());
        }
        if ids
            .iter()
            .any(|id| area.actor(*id).is_none_or(|a| a.role != Role::Hostile))
        {
            return Err(format!(
                "Limit-break material sources missing from area{ordinal}"
            ));
        }
    }
    Ok(())
}

/// Definitions remain immutable by revision; unsupported edits fail recoverably.
pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>();
    if rows
        != [
            "FFXI_LIMIT_BREAK 1",
            "quest 4 1 jeuno.in.defiant.challenge 50 55 6939162fc69bc198 0x010f3031",
            "items 1088 1089 1090",
            "source 195 0x010c3056 1088",
            "source 195 0x010c3059 1088",
            "source 197 0x010c504c 1089",
            "source 197 0x010c504f 1089",
            "source 200 0x010c8063 1090",
            "source 200 0x010c8064 1090",
        ]
    {
        return Err("Unknown In Defiant Challenge content revision".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, Job},
    };
    fn at_fifty(job: Job) -> Career {
        let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                rules,
            )
            .unwrap();
        career
    }
    #[test]
    fn earned_fifty_five_party_can_adopt_and_restart_without_granting_a_default_cap() {
        let mut c = at_fifty(Job::WhiteMage);
        c.unlock_first_limit_break().unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(55)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        let s = crate::party_battle::State::adopt(c).unwrap();
        assert_eq!(s.level(), 55);
        for m in crate::party::Member::ALL {
            assert_eq!(s.actor(m).hp, crate::party_battle::caps(m, 55).hp);
        }
        assert_eq!(
            crate::party_battle::State::decode(&s.encode(), c, None).unwrap(),
            s
        );
        assert!(s.validate(at_fifty(Job::WhiteMage), None).is_err());
        assert_eq!(
            crate::campaign::rules(Campaign::SanDoria)
                .unwrap()
                .level_cap(),
            50
        );
    }
    #[test]
    fn banishing_gate_needs_three_living_nearby_placed_helpers_and_inner_latch_is_free() {
        use glam::Vec3;
        let mut c = at_fifty(Job::Warrior);
        for m in [
            crate::party::Member::SanDoriaHealer,
            crate::party::Member::SanDoriaGuardian,
            crate::party::Member::SanDoriaVanguard,
        ] {
            c.recruit_companion(m).unwrap();
            c.invite_companion(m).unwrap();
        }
        let mut s = crate::party_battle::State::adopt(c).unwrap();
        let p = Vec3::new(-24., 6., 380.);
        assert!(gate_blocker(GARLAIGE, true, p, c, s).is_some());
        let world = std::sync::Arc::new(crate::collision::CollisionWorld::new([
            [[-200., 6., 200.], [200., 6., 600.], [200., 6., 200.]],
            [[-200., 6., 200.], [-200., 6., 600.], [200., 6., 600.]],
        ]));
        s.move_members(
            &world,
            c.party(),
            crate::party_battle::Movement {
                scene: GARLAIGE,
                owner: p,
                enemy: None,
                enemy_reach: crate::monster_size::DEFAULT_REACH,
                asleep: [false; 6],
                engaged: true,
            },
            &[],
            &mut Default::default(),
        );
        assert!(gate_blocker(GARLAIGE, true, p, c, s).is_none());
        assert!(gate_blocker(GARLAIGE, true, p + Vec3::X * 50., c, s).is_some());
        let member = crate::party::Member::SanDoriaHealer;
        s.hurt(member, s.actor(member).hp);
        assert!(gate_blocker(GARLAIGE, true, p, c, s).is_some());
        assert!(gate_blocker(GARLAIGE, false, p, c, s).is_none());
        assert!(gate_blocker(RULUDE, true, p, c, s).is_none());
    }
    #[test]
    fn three_items_trade_once_without_xp_grant_and_unlock_is_character_wide() {
        let mut career = at_fifty(Job::Warrior);
        let mut quest = Progress::default();
        let mut bag = Bag::default();
        assert!(quest.accept(career).unwrap());
        assert!(!quest.accept(career).unwrap());
        for item in &ITEMS[..2] {
            assert!(bag.add(*item, 1));
        }
        let original = (quest, career, bag);
        assert!(!quest.hand_in(&mut career, &mut bag).unwrap());
        assert_eq!((quest, career, bag), original);
        assert!(bag.add(ITEMS[2], 1));
        let before_rules = crate::job_content::rules_for(career).unwrap();
        let xp = Job::ALL.map(|j| career.progress(j, before_rules).unwrap().total_xp);
        assert!(quest.hand_in(&mut career, &mut bag).unwrap());
        let rules = crate::job_content::rules_for(career).unwrap();
        assert_eq!(rules.level_cap(), 55);
        assert_eq!(
            Job::ALL.map(|j| career.progress(j, rules).unwrap().total_xp),
            xp
        );
        assert_eq!(career.progress(Job::Warrior, rules).unwrap().level, 50);
        for item in ITEMS {
            assert_eq!(bag.count(item), 0);
        }
        let completed = (quest, career, bag);
        assert!(!quest.hand_in(&mut career, &mut bag).unwrap());
        assert_eq!((quest, career, bag), completed);
        let restored = Career::decode(&career.encode(rules).unwrap(), rules).unwrap();
        assert_eq!(Progress::decode(&quest.encode(), restored).unwrap(), quest);
        assert!(Progress::default().validate(restored).is_err());
        assert!(crate::campaign::validate_rules_extension(
            Campaign::SanDoria,
            before_rules.identity(),
            rules.identity()
        )
        .is_err());
    }
    #[test]
    fn low_level_unknown_record_and_duplicate_material_are_rejected() {
        let career = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let mut p = Progress::default();
        assert!(!p.accept(career).unwrap());
        let career = at_fifty(Job::WhiteMage);
        assert!(p.accept(career).unwrap());
        assert_eq!(Progress::decode(&p.encode(), career).unwrap(), p);
        let mut record = p.encode();
        record[16] ^= 1;
        assert!(Progress::decode(&record, career).is_err());
        let mut bag = Bag::default();
        assert!(bag.add(Item::BombCoal, 1));
        assert!(!bag.add(Item::BombCoal, 1));
        assert_eq!(
            Bag::decode(&bag.encode(), crate::journey::Journey::Available).unwrap(),
            bag
        );
        let mut record = p.encode();
        record[25] = 1;
        assert!(Progress::decode(&record, career).is_err());
    }
    /// Gate N4: limit breaks are not nation-specific. Every nation's campaign
    /// character accepts and completes In Defiant Challenge from the same
    /// cap-50 rules and climbs the same 55/60/65/70/75 ladder; the save
    /// keeps its nation and round-trips at each cap.
    #[test]
    fn every_nation_climbs_the_same_limit_break_ladder() {
        let caps = [55, 60, 65, 70, 75];
        let mut identities = Vec::new();
        for campaign in Campaign::ALL {
            let mut career = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
            let rules = crate::job_content::rules_for(career).unwrap();
            career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(50)
                        .unwrap(),
                    rules,
                )
                .unwrap();
            let mut quest = Progress::default();
            assert!(quest.accept(career).unwrap(), "{campaign:?} accepts at 50");
            let mut bag = Bag::default();
            for item in ITEMS {
                assert!(bag.add(item, 1));
            }
            assert_eq!(quest.hand_in_blocker(career, bag), None);
            assert!(quest.hand_in(&mut career, &mut bag).unwrap());
            let mut ladder = vec![crate::job_content::rules_for(career).unwrap().level_cap()];
            for step in [
                Career::unlock_mountains,
                Career::unlock_crests,
                Career::unlock_clouds,
                Career::unlock_stars,
            ] {
                step(&mut career).unwrap();
                ladder.push(crate::job_content::rules_for(career).unwrap().level_cap());
            }
            assert_eq!(ladder, caps, "{campaign:?}");
            assert_eq!(career.campaign(), Some(campaign));
            let rules = crate::job_content::rules_for(career).unwrap();
            let restored = Career::decode(&career.encode(rules).unwrap(), rules).unwrap();
            assert_eq!(restored.campaign(), Some(campaign));
            identities.push(rules.identity());
        }
        // One rules identity per cap for every nation.
        assert!(identities.windows(2).all(|w| w[0] == w[1]));
    }
    #[test]
    fn trusted_earned_cap_fixture_matches_the_quest_records_for_every_nation() {
        for campaign in Campaign::ALL {
            for cap in [55, 60, 65, 70] {
                let mut c = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
                let mut p = Progress::default();
                assert!(trusted_earned_cap(&mut c, &mut p, cap).unwrap());
                let rules = crate::job_content::rules_for(c).unwrap();
                assert_eq!(rules.level_cap(), cap);
                p.validate(c).unwrap();
                assert_eq!(Progress::decode(&p.encode(), c).unwrap(), p);
                assert!(!trusted_earned_cap(&mut c, &mut p, cap).unwrap());
            }
        }
        let mut c = Career::start_campaign_encounters(Job::Warrior, Campaign::Bastok).unwrap();
        assert!(trusted_earned_cap(&mut c, &mut Progress::default(), 75).is_err());
        assert!(!trusted_earned_cap(&mut c, &mut Progress::default(), 50).unwrap());
        // Gate N5: the fixture climbs on from a cap it already earned (the
        // walk's rank 5 at 55, then rank 6 at 60, rank 7/8 at 65), with the
        // same records a direct raise gives.
        for campaign in Campaign::ALL {
            let mut c = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
            let mut p = Progress::default();
            for cap in [55, 60, 65, 70] {
                assert!(trusted_earned_cap(&mut c, &mut p, cap).unwrap());
                let mut direct = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
                let mut q = Progress::default();
                trusted_earned_cap(&mut direct, &mut q, cap).unwrap();
                assert_eq!((c, p), (direct, q), "{campaign:?} {cap}");
                p.validate(c).unwrap();
            }
        }
        // An accepted, unfinished record is still refused.
        let mut c = Career::start_campaign_encounters(Job::Warrior, Campaign::Windurst).unwrap();
        let accepted = Progress {
            stage: 1,
            ..Progress::default()
        };
        let mut a = accepted;
        assert!(trusted_earned_cap(&mut c, &mut a, 60).is_err());
    }
}
