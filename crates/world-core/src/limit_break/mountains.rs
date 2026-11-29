//! Atop the Highest Mountains: three logical key items, no bag-space shortcut.
use crate::jobs::Career;
pub const QUEST_ID: u32 = 5;
pub const XARCABARD: u64 = 0x437e817dc1e85fd4;
pub const GUARDIANS: [u32; 3] = [0x010700ec, 0x010700eb, 0x010700ea];
pub const POINTS: [u32; 3] = [0x01070153, 0x01070154, 0x01070155];
pub const NAMES: [&str; 3] = [
    "Round Frigicite",
    "Square Frigicite",
    "Triangular Frigicite",
];
const SOURCE: &str = include_str!("../../content/campaign/mountains.txt");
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
pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>();
    if rows
        != [
            "FFXI_MOUNTAINS 1",
            "quest 5 1 jeuno.atop.the.highest.mountains 51 60 6939162fc69bc198 0x010f3031",
            "area 112 437e817dc1e85fd4",
            "frigicite 1 round 0x01070153 0x010700ec",
            "frigicite 2 square 0x01070154 0x010700eb",
            "frigicite 4 triangular 0x01070155 0x010700ea",
        ]
    {
        return Err("Unknown Atop the Highest Mountains revision; preserve the save".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    stage: u8,
    pieces: u8,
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
    pub fn has(self, i: usize) -> bool {
        i < 3 && self.pieces & (1 << i) != 0
    }
    pub fn validate(self, c: Career, first: bool) -> Result<(), String> {
        validate_definition()?;
        let cap = crate::job_content::rules_for(c)?.level_cap();
        if self.stage > 2
            || self.pieces > 7
            || !self.used() && self.pieces != 0
            || self.used() && !first
            || self.completed() && self.pieces != 7
            || self.accepted() && cap != 55
            || self.completed() != (cap >= 60)
        {
            return Err("Mountain quest and character limit disagree; preserve the save".into());
        }
        Ok(())
    }
    pub fn accept(&mut self, c: Career) -> Result<bool, String> {
        if self.used() || crate::job_content::rules_for(c)?.level_cap() != 55 {
            return Ok(false);
        }
        let Some(job) = c.main() else {
            return Ok(false);
        };
        if c.progress(job, crate::job_content::rules_for(c)?)?.level < 51 {
            return Ok(false);
        }
        self.stage = 1;
        Ok(true)
    }
    pub fn collect(&mut self, area: &crate::area::Definition, actor: u32) -> Option<usize> {
        if !self.accepted()
            || area.binding().scene != XARCABARD
            || area.binding().area_ordinal != 112
            || crate::landscapes::validate(area).is_err()
            || area
                .actor(actor)
                .is_none_or(|a| a.role != crate::area::Role::Interactable)
        {
            return None;
        }
        let index = POINTS.iter().position(|id| *id == actor)?;
        if self.has(index) {
            return None;
        }
        self.pieces |= 1 << index;
        Some(index)
    }
    pub fn hand_in_blocker(self, c: Career) -> Option<&'static str> {
        if crate::job_content::rules_for(c).is_err() {
            return Some("Incompatible campaign rules");
        }
        if self.completed() {
            Some("Atop the Highest Mountains is already completed")
        } else if !self.accepted() {
            Some("Speak with Maat at level 51 or higher to accept Atop the Highest Mountains")
        } else if self.pieces != 7 {
            Some("Examine all three frigicite points in Xarcabard before reporting to Maat")
        } else {
            None
        }
    }
    pub fn finish(&mut self, c: &mut Career) -> Result<bool, String> {
        if self.hand_in_blocker(*c).is_some() {
            return Ok(false);
        }
        let mut next = *c;
        next.unlock_mountains()?;
        let p = Self {
            stage: 2,
            pieces: 7,
        };
        p.validate(next, true)?;
        *self = p;
        *c = next;
        Ok(true)
    }
    pub fn pages(self, c: Career) -> Vec<String> {
        if self.completed() {
            return vec!["Atop the Highest Mountains completed. The character's level limit is 60 for all starting jobs. No EXP or resources were granted. Whence Blows the Wind is next; it is not offered yet.".into()];
        }
        let mut pages=vec!["Atop the Highest Mountains: speak with Maat at main level 51 or higher after In Defiant Challenge. In Xarcabard, examine the ice points near Boreal Tiger for Round Frigicite, Boreal Coeurl for Square Frigicite and Boreal Hound for Triangular Frigicite. Return to Maat with all three key items.".into()];
        if self.accepted() {
            pages.push(
                NAMES
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        format!(
                            "{name}: {}",
                            if self.has(i) { "Obtained" } else { "Missing" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            pages.push(
                self.hand_in_blocker(c)
                    .unwrap_or(
                        "All three frigicites obtained. Speak with Maat to raise your limit to 60.",
                    )
                    .into(),
            );
        }
        pages
    }
    pub fn point_pages(self, actor: u32) -> Option<Vec<String>> {
        let i = POINTS.iter().position(|id| *id == actor)?;
        Some(vec![format!(
            "An unusual piece of ice: {}. {}",
            NAMES[i],
            if self.completed() {
                "Maat has already accepted your frigicites."
            } else if self.has(i) {
                "Key item obtained. Return to Maat after finding all three."
            } else if self.accepted() {
                "Examine this point to collect the frigicite. The nearby Boreal guardian may attack."
            } else {
                "Speak with Maat at level 51 or higher after completing In Defiant Challenge."
            }
        )])
    }
    pub(super) fn bytes(self) -> [u8; 2] {
        [self.stage, self.pieces]
    }
    pub(super) fn from_bytes(b: [u8; 2]) -> Self {
        Self {
            stage: b[0],
            pieces: b[1],
        }
    }
}

/// Add exactly this quest's three guardians and three examination points while
/// preserving the predecessor. No loot is fabricated to satisfy a migration API.
pub fn validate_expansion(
    before: &crate::area::Definition,
    after: &crate::area::Definition,
) -> Result<(), String> {
    use crate::area::Role;
    before.validate_extension(after)?;
    crate::landscapes::validate(after)?;
    if after.binding().scene != XARCABARD
        || after.binding().area_ordinal != 112
        || after
            .actors()
            .iter()
            .filter(|a| before.actor(a.id).is_none())
            .count()
            != 6
        || GUARDIANS.iter().any(|id| {
            before.actor(*id).is_some() || after.actor(*id).is_none_or(|a| a.role != Role::Hostile)
        })
        || POINTS.iter().any(|id| {
            before.actor(*id).is_some()
                || after
                    .actor(*id)
                    .is_none_or(|a| a.role != Role::Interactable)
        })
    {
        return Err("Mountain expansion requires exactly the three Boreal guardians and frigicite points in verified Xarcabard".into());
    }
    crate::enemies::builtin()?.validate_area(after)?;
    Ok(())
}

pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    use crate::area::Role;
    if !areas.iter().any(|a| {
        a.binding().scene == XARCABARD
            && GUARDIANS
                .iter()
                .chain(POINTS.iter())
                .any(|id| a.actor(*id).is_some())
    }) {
        return Ok(());
    }
    let area = areas
        .iter()
        .find(|a| a.binding().scene == XARCABARD)
        .ok_or("Missing mountain area")?;
    crate::landscapes::validate(area)?;
    if GUARDIANS
        .iter()
        .any(|id| area.actor(*id).is_none_or(|a| a.role != Role::Hostile))
        || POINTS
            .iter()
            .any(|id| area.actor(*id).is_none_or(|a| a.role != Role::Interactable))
        || !areas.iter().any(|a| {
            a.binding().scene == super::RULUDE
                && a.actor(super::MAAT)
                    .is_some_and(|a| a.role == Role::Interactable)
        })
    {
        return Err("Atop the Highest Mountains needs Maat, all three Boreal guardians and all three frigicite points".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        campaign::Campaign,
        jobs::{Career, Job},
        limit_break::Progress as Limits,
    };
    fn fixture_area() -> Definition {
        Definition::new(
            Binding {
                scene: XARCABARD,
                area_ordinal: 112,
                entity_slot: 6832,
                entity_source: 1,
                area_source: 2,
            },
            POINTS
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: "???".into(),
                    home: glam::Vec3::new(i as f32 * 4., 0., 0.),
                    radius: 0.3,
                    height: 1.,
                    role: Role::Interactable,
                })
                .collect(),
        )
        .unwrap()
    }
    #[test]
    fn second_quest_keeps_legacy_bytes_and_earns_sixty_once_without_reinterpreting_xp() {
        let mut c = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let default_rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            default_rules,
        )
        .unwrap();
        let mut q = Limits::default();
        let mut bag = crate::inventory::Bag::default();
        assert!(q.accept(c).unwrap());
        for item in crate::limit_break::ITEMS {
            bag.add(item, 1);
        }
        assert!(q.hand_in(&mut c, &mut bag).unwrap());
        let legacy = q.encode();
        assert_eq!(&legacy[8..12], &1u32.to_le_bytes());
        assert_eq!(Limits::decode(&legacy, c).unwrap().encode(), legacy);
        assert_eq!(q.visit_maat(&mut c).unwrap(), None);
        let rules = crate::job_content::rules_for(c).unwrap();
        let total = c.progress(Job::WhiteMage, rules).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(51)
                .unwrap()
                - total,
            rules,
        )
        .unwrap();
        assert_eq!(q.visit_maat(&mut c).unwrap(), Some((QUEST_ID, false)));
        assert_eq!(&q.encode()[8..12], &2u32.to_le_bytes());
        assert!(!q.hand_in(&mut c, &mut bag).unwrap());
        let area = fixture_area();
        for (index, id) in POINTS.into_iter().enumerate() {
            assert_eq!(q.mountains.collect(&area, id), Some(index));
            assert_eq!(q.mountains.collect(&area, id), None);
            q = Limits::decode(&q.encode(), c).unwrap();
        }
        let before = c.encode(rules).unwrap();
        let inventory = bag;
        assert_eq!(q.visit_maat(&mut c).unwrap(), Some((QUEST_ID, true)));
        let earned = crate::job_content::rules_for(c).unwrap();
        assert_eq!(earned.level_cap(), 60);
        let after = c.encode(earned).unwrap();
        assert_eq!(&before[..8], &after[..8]);
        assert_eq!(&before[16..], &after[16..]);
        assert_eq!(bag, inventory);
        assert_eq!(q.visit_maat(&mut c).unwrap(), None);
        assert!(!q.hand_in(&mut c, &mut bag).unwrap());
        assert_eq!(Limits::decode(&q.encode(), c).unwrap(), q);
        assert!(Limits::decode(&legacy, c).is_err());
        assert!(crate::campaign::validate_rules_extension(
            Campaign::SanDoria,
            rules.identity(),
            earned.identity()
        )
        .is_err());
        for index in [16, 26, 27] {
            let mut b = q.encode();
            b[index] ^= 128;
            assert!(Limits::decode(&b, c).is_err());
        }
        let total = c.progress(Job::WhiteMage, earned).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(60)
                .unwrap()
                - total,
            earned,
        )
        .unwrap();
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        let s = crate::party_battle::State::adopt(c).unwrap();
        assert_eq!(s.level(), 60);
        assert_eq!(
            crate::party_battle::State::decode(&s.encode(), c, None).unwrap(),
            s
        );
        assert_eq!(
            crate::campaign::rules(Campaign::SanDoria)
                .unwrap()
                .level_cap(),
            50
        );
    }
    #[test]
    fn collection_requires_acceptance_and_the_verified_area_and_selected_id() {
        let area = fixture_area();
        let mut p = Progress::default();
        assert_eq!(p.collect(&area, POINTS[0]), None);
        p.stage = 1;
        assert_eq!(p.collect(&area, 42), None);
        let mut binding = area.binding();
        binding.scene ^= 1;
        let wrong = Definition::new(binding, area.actors().to_vec()).unwrap();
        assert_eq!(p.collect(&wrong, POINTS[0]), None);
        assert_eq!(p.collect(&area, POINTS[0]), Some(0));
        assert!(!p.has(1));
        for id in GUARDIANS {
            assert_eq!(crate::area_combat::respawn_ticks(id), 18000);
        }
    }
}
