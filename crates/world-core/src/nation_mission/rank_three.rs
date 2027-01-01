//! Infiltrate Davoi: first royal report and repeat three-code reconnaissance.
//! NPC/event IDs verified against owned names. Code-marker associations authored.
use super::{journey, Id, Progress, DAVOI_SCENE, ZANTAVIAT};
pub const PRINCE_DOOR: u32 = 0x010e9028;
pub const QUEMARICOND: u32 = 0x010951d6;
/// The three `!` marks with the Orcs' codes, in the order of their bits in a
/// saved stage. The third bit was the mark the Lost Document lies at now: who
/// had read it has read this one.
pub const BLOCK_CODES: [u32; 3] = [0x010951e7, 0x010951e8, 0x010951e6];

impl Progress {
    pub fn rank_three_used(self) -> bool {
        self.active == Some(Id::InfiltrateDavoi) || self.completed(Id::InfiltrateDavoi)
    }
    pub fn infiltrate_completions(self) -> u16 {
        if !self.completed(Id::InfiltrateDavoi) {
            return 0;
        }
        // Schema6's additional rank points count this mission's repeats. No old
        // Davoi repeat counter or Journey route is repurposed or overwritten.
        self.rank_points
            - self.completed.count_ones() as u16
            - self.davoi_repeats
            - self.crystal_repeats
            + 1
    }
    pub fn infiltrate_objective(self) -> &'static str {
        if self.completed(Id::InfiltrateDavoi) {
            match self.stage {
                0 => "Speak with Zantaviat in Davoi for the repeat reconnaissance briefing.",
                1..=7 => "Check the three ! markers for East, South and North Block Codes, then return to Zantaviat. F4 lists collected codes.",
                8 => "All three block codes recovered. Speak with Zantaviat in Davoi.",
                _ => "Return to Endracion and press G during dialogue to report Infiltrate Davoi.",
            }
        } else {
            match self.stage {
                0 => "Visit Door:Prince Royal's Rm in Chateau d'Oraguille for Prince Trion's briefing.",
                1 => "Walk through Jugner to Davoi. Speak with Quemaricond near the bridge to receive the Royal Knights' Davoi Report.",
                _ => "Return to Door:Prince Royal's Rm and deliver the Royal Knights' Davoi Report to Prince Trion.",
            }
        }
    }
    pub fn infiltrate_keys(self) -> Vec<&'static str> {
        if self.active != Some(Id::InfiltrateDavoi) {
            return vec![];
        }
        if !self.completed(Id::InfiltrateDavoi) {
            return if self.stage == 2 {
                vec!["Royal Knights' Davoi Report"]
            } else {
                vec![]
            };
        }
        let mask = if self.stage == 9 {
            7
        } else {
            self.stage.saturating_sub(1)
        };
        ["East Block Code", "South Block Code", "North Block Code"]
            .into_iter()
            .enumerate()
            .filter_map(|(i, name)| (mask & (1 << i) != 0).then_some(name))
            .collect()
    }
    pub fn rank_three_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        let relevant = scene == journey::CHATEAU && actor == PRINCE_DOOR
            || scene == DAVOI_SCENE
                && (actor == QUEMARICOND
                    || BLOCK_CODES.contains(&actor)
                    || actor == ZANTAVIAT && self.active == Some(Id::InfiltrateDavoi));
        relevant.then(|| if self.active == Some(Id::InfiltrateDavoi) {
            let mut pages = vec![format!("Infiltrate Davoi: {}", self.infiltrate_objective())];
            let keys = self.infiltrate_keys();
            if !keys.is_empty() { pages.push(format!("Key items: {}", keys.join(", "))); }
            pages
        } else if self.completed(Id::InfiltrateDavoi) {
            vec!["Your royal reconnaissance report is recorded. Press Y near Endracion before speaking to accept another three-code reconnaissance assignment.".into()]
        } else {
            vec!["Prince Trion needs intelligence from Davoi. Complete Journey Abroad and accept Infiltrate Davoi from Endracion before approaching the scout.".into()]
        })
    }
    pub fn visit_rank_three(&mut self, scene: u64, actor: u32) -> Option<Id> {
        if self.active != Some(Id::InfiltrateDavoi) {
            return None;
        }
        if !self.completed(Id::InfiltrateDavoi) {
            self.stage = match (self.stage, scene, actor) {
                (0, journey::CHATEAU, PRINCE_DOOR) => 1,
                (1, DAVOI_SCENE, QUEMARICOND) => 2,
                (2, journey::CHATEAU, PRINCE_DOOR) => {
                    return self.finish_infiltrate().then_some(Id::InfiltrateDavoi);
                }
                _ => return None,
            };
        } else if (self.stage, scene, actor) == (0, DAVOI_SCENE, ZANTAVIAT) {
            self.stage = 1;
        } else if scene == DAVOI_SCENE && (1..=8).contains(&self.stage) {
            if let Some(index) = BLOCK_CODES.iter().position(|id| *id == actor) {
                let mask = self.stage - 1;
                let next = mask | (1 << index);
                if next == mask {
                    return None;
                }
                self.stage = next + 1;
            } else if self.stage == 8 && actor == ZANTAVIAT {
                self.stage = 9;
            } else {
                return None;
            }
        } else {
            return None;
        }
        Some(Id::InfiltrateDavoi)
    }
    pub(super) fn finish_infiltrate(&mut self) -> bool {
        if self.active != Some(Id::InfiltrateDavoi) || self.rank_points == u16::MAX {
            return false;
        }
        self.completed |= 1 << (Id::InfiltrateDavoi as u8 - 1);
        self.rank_points += 1;
        self.active = None;
        self.stage = 0;
        true
    }
    pub fn validate_rank_three_areas(areas: &[crate::area::Definition]) -> Result<(), String> {
        let required = [
            (journey::CHATEAU, vec![PRINCE_DOOR]),
            (
                DAVOI_SCENE,
                vec![QUEMARICOND, BLOCK_CODES[0], BLOCK_CODES[1], BLOCK_CODES[2]],
            ),
        ];
        if !required.iter().any(|(scene, ids)| {
            areas
                .iter()
                .any(|a| a.binding().scene == *scene && ids.iter().any(|id| a.actor(*id).is_some()))
        }) {
            return Ok(());
        }
        for (scene, ids) in required {
            let area = areas
                .iter()
                .find(|a| a.binding().scene == scene)
                .ok_or("Infiltrate Davoi is missing a required area")?;
            for id in ids {
                if area
                    .actor(id)
                    .is_none_or(|a| a.role != crate::area::Role::Interactable)
                {
                    return Err(format!(
                        "Infiltrate Davoi requires interactable actor {id:#010x}"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Progress {
        Progress {
            completed: 63,
            rank_points: 6,
            journey_route: 1,
            ..Default::default()
        }
    }
    #[test]
    fn older_repeat_remains_visible_after_newer_story_completion() {
        let mut p = Progress {
            completed: 127,
            rank_points: 7,
            ..ready()
        };
        assert!(p.accept(Id::DavoiReport));
        assert!(p.pages(Default::default())[0].starts_with("The Davoi Report:"));
        assert_eq!(p.infiltrate_completions(), 1);
        let mut after_journey = ready();
        assert!(after_journey.accept(Id::DavoiReport));
        assert!(after_journey.pages(Default::default())[0].starts_with("The Davoi Report:"));
    }

    #[test]
    fn partial_story_pack_cannot_omit_scout_or_repeat_markers() {
        use crate::area::{Actor, Binding, Definition, Role};
        let make = |scene, ordinal, ids: &[u32]| {
            Definition::new(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 6720 + u32::from(ordinal),
                    entity_source: 1,
                    area_source: 2,
                },
                ids.iter()
                    .enumerate()
                    .map(|(row, id)| Actor {
                        id: *id,
                        source_row: row as u32 + 1,
                        name: "Event".into(),
                        role: Role::Interactable,
                        home: glam::Vec3::ZERO,
                        radius: 0.1,
                        height: 0.4,
                    })
                    .collect(),
            )
            .unwrap()
        };
        let chateau = make(journey::CHATEAU, 233, &[PRINCE_DOOR]);
        assert!(Progress::validate_rank_three_areas(&[]).is_ok());
        assert!(Progress::validate_rank_three_areas(std::slice::from_ref(&chateau)).is_err());
        let missing = make(DAVOI_SCENE, 149, &[QUEMARICOND]);
        assert!(Progress::validate_rank_three_areas(&[chateau.clone(), missing]).is_err());
        let complete = make(
            DAVOI_SCENE,
            149,
            &[QUEMARICOND, BLOCK_CODES[0], BLOCK_CODES[1], BLOCK_CODES[2]],
        );
        assert!(Progress::validate_rank_three_areas(&[chateau, complete]).is_ok());
    }

    #[test]
    fn first_report_requires_royal_briefing_scout_and_royal_return() {
        let mut p = ready();
        assert!(p.accept(Id::InfiltrateDavoi));
        assert_eq!(p.visit_rank_three(DAVOI_SCENE, QUEMARICOND), None);
        assert_eq!(
            p.visit_rank_three(journey::CHATEAU, PRINCE_DOOR),
            Some(Id::InfiltrateDavoi)
        );
        assert_eq!(p.visit_rank_three(journey::CHATEAU, PRINCE_DOOR), None);
        assert_eq!(
            p.visit_rank_three(DAVOI_SCENE, QUEMARICOND),
            Some(Id::InfiltrateDavoi)
        );
        assert_eq!(p.infiltrate_keys(), vec!["Royal Knights' Davoi Report"]);
        p = Progress::decode(&p.encode()).unwrap();
        assert_eq!(
            p.report(&mut Default::default(), &mut Default::default()),
            None
        );
        assert_eq!(
            p.visit_rank_three(journey::CHATEAU, PRINCE_DOOR),
            Some(Id::InfiltrateDavoi)
        );
        assert_eq!(p.infiltrate_completions(), 1);
        assert_eq!(p.visit_rank_three(journey::CHATEAU, PRINCE_DOOR), None);
        assert!(p.infiltrate_keys().is_empty());
        assert_eq!(p.journey_route(), 1);
    }
    #[test]
    fn repeat_codes_are_order_independent_persistent_and_cannot_duplicate_rewards() {
        let mut p = Progress {
            completed: 127,
            rank_points: 7,
            ..ready()
        };
        assert!(p.accept(Id::InfiltrateDavoi));
        assert_eq!(p.visit_rank_three(DAVOI_SCENE, BLOCK_CODES[0]), None);
        p.visit_rank_three(DAVOI_SCENE, ZANTAVIAT).unwrap();
        for id in [BLOCK_CODES[2], BLOCK_CODES[0], BLOCK_CODES[1]] {
            p.visit_rank_three(DAVOI_SCENE, id).unwrap();
            assert_eq!(p.visit_rank_three(DAVOI_SCENE, id), None);
            p = Progress::decode(&p.encode()).unwrap();
        }
        assert_eq!(p.infiltrate_keys().len(), 3);
        assert_eq!(
            p.report(&mut Default::default(), &mut Default::default()),
            None
        );
        p.visit_rank_three(DAVOI_SCENE, ZANTAVIAT).unwrap();
        assert_eq!(
            p.report(&mut Default::default(), &mut Default::default()),
            Some(Id::InfiltrateDavoi)
        );
        assert_eq!(p.infiltrate_completions(), 2);
        assert_eq!(p.davoi_completions(), 1);
        assert_eq!(
            p.report(&mut Default::default(), &mut Default::default()),
            None
        );
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        let mut downgraded = p.encode();
        downgraded[8..12].copy_from_slice(&5u32.to_le_bytes());
        assert!(Progress::decode(&downgraded).is_err());
    }
}
