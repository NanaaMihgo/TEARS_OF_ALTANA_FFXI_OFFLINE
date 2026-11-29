//! The Ruins of Fei'Yin: seal delivery, northern briefing and Archlich victory.
//! Key items are mission stages; no physical bag slot or development grant.
use super::{journey, Id, Progress};

pub const RANGUEMONT: u64 = 0x13e8808e6d7c751e;
pub const DOOR_SOUTH: u32 = 0x010a60b9;
pub const DOOR_NORTH: u32 = 0x010a60ba;
/// Local door traversal stages the owned doorway without inventing a world warp.
pub fn door_destination(scene: u64, actor: u32) -> Option<glam::Vec3> {
    if scene != RANGUEMONT {
        return None;
    }
    match actor {
        DOOR_SOUTH => Some(glam::Vec3::new(-180., -4., -156.)),
        DOOR_NORTH => Some(glam::Vec3::new(-180., -5., -172.)),
        _ => None,
    }
}
pub const FEIYIN: u64 = 0xbc63a66ff9af8d4f;
pub const QUBIA: u64 = 0x0a378f9139dca421;
pub const ZEID: u32 = 0x010cc17c;
pub const CIRCLE: u32 = 0x010ce252;
pub const ARCHLICH: u32 = 0x010ce001;
pub const ENEMIES: [u32; 7] = [
    ARCHLICH, 0x010ce002, 0x010ce003, 0x010ce004, 0x010ce005, 0x010ce006, 0x010ce007,
];
pub const FORMATION: u32 = 4;

impl Progress {
    pub fn feiyin_used(self) -> bool {
        self.active == Some(Id::RuinsOfFeiYin) || self.completed(Id::RuinsOfFeiYin)
    }
    pub fn feiyin_objective(self) -> &'static str {
        match self.stage {
            0 => "Speak with Halver in Chateau d'Oraguille for the New Fei'Yin Seal.",
            1 => "Walk through East Ronfaure, Ranguemont Pass and Beaucedine Glacier to Fei'Yin. Speak with Zeid at the entrance.",
            2 => "Enter Qu'Bia Arena from Fei'Yin. Speak at the Burning Circle and enter The Rank 5 Mission.",
            3 => "Defeat Archlich Taber'quoan within fifteen minutes. Its skeleton attendants need not all be defeated. Defeat, retreat or timeout resets only this attempt; your seal and briefing remain available for a retry.",
            _ => "Burnt Seal obtained. Return to Halver in Chateau d'Oraguille to report The Ruins of Fei'Yin.",
        }
    }
    pub fn feiyin_keys(self) -> Vec<&'static str> {
        if self.active != Some(Id::RuinsOfFeiYin) {
            return Vec::new();
        }
        match self.stage {
            1..=3 => vec!["New Fei'Yin Seal"],
            4 => vec!["Burnt Seal"],
            _ => Vec::new(),
        }
    }
    pub fn visit_feiyin(&mut self, scene: u64, actor: u32) -> Option<Id> {
        if self.active != Some(Id::RuinsOfFeiYin) {
            return None;
        }
        match (self.stage, scene, actor) {
            (0, journey::CHATEAU, journey::HALVER) => self.stage = 1,
            (1, FEIYIN, ZEID) => self.stage = 2,
            (4, journey::CHATEAU, journey::HALVER) if self.rank_points < u16::MAX => {
                self.completed |= 1 << (Id::RuinsOfFeiYin as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                self.stage = 0;
            }
            _ => return None,
        }
        Some(Id::RuinsOfFeiYin)
    }
    pub fn feiyin_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        if door_destination(scene, actor).is_some() {
            return Some(vec![
                "Granite Door: open the passage through Ranguemont Pass.".into(),
            ]);
        }
        let relevant = scene == journey::CHATEAU && actor == journey::HALVER && self.feiyin_used()
            || scene == FEIYIN && actor == ZEID
            || scene == QUBIA && actor == CIRCLE;
        relevant.then(|| {
            if self.active == Some(Id::RuinsOfFeiYin) {
                let mut pages = vec![format!("The Ruins of Fei'Yin: {}", self.feiyin_objective())];
                let keys = self.feiyin_keys();
                if !keys.is_empty() { pages.push(format!("Key items: {}", keys.join(", "))); }
                pages
            } else if self.completed(Id::RuinsOfFeiYin) {
                vec!["Your report from Fei'Yin is recorded. The northern seal was already broken. San d'Oria remains Rank 5; the next assignment is The Shadow Lord.".into()]
            } else {
                vec!["Complete Magicite and accept The Ruins of Fei'Yin from Endracion, then obtain a seal from Halver.".into()]
            }
        })
    }
    pub fn feiyin_entry_blocker(self) -> Option<&'static str> {
        if self.active != Some(Id::RuinsOfFeiYin) {
            Some("Accept The Ruins of Fei'Yin from Endracion after Magicite")
        } else if self.stage == 0 {
            Some("Obtain a New Fei'Yin Seal from Halver")
        } else if self.stage == 1 {
            Some("Speak with Zeid in Fei'Yin first")
        } else if self.stage != 2 {
            Some(self.feiyin_objective())
        } else {
            None
        }
    }
    pub fn enter_feiyin_battle(&mut self) -> bool {
        if self.feiyin_entry_blocker().is_some() {
            return false;
        }
        self.stage = 3;
        true
    }
    pub fn feiyin_victory(&mut self, actor: u32) -> bool {
        if self.active != Some(Id::RuinsOfFeiYin) || self.stage != 3 || actor != ARCHLICH {
            return false;
        }
        self.stage = 4;
        true
    }
    pub fn fail_feiyin_battle(&mut self) {
        if self.active == Some(Id::RuinsOfFeiYin) && self.stage == 3 {
            self.stage = 2;
        }
    }
    pub fn validate_feiyin_battle(
        self,
        group: crate::battle_group::Group,
        scene: u64,
    ) -> Result<(), String> {
        let battling = self.active == Some(Id::RuinsOfFeiYin) && self.stage == 3;
        let feiyin_group = group.active() && group.formation_id() == Some(FORMATION);
        if battling != feiyin_group || feiyin_group && scene != QUBIA {
            return Err(
                "Fei'Yin battlefield progress/formation mismatch; preserve the save".into(),
            );
        }
        Ok(())
    }
}

/// A declared Fei'Yin pack needs both mission locations and owned actor IDs.
pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    use crate::area::Role;
    if !areas
        .iter()
        .any(|a| [FEIYIN, QUBIA].contains(&a.binding().scene))
    {
        return Ok(());
    }
    for (ordinal, name) in [
        (101, "East Ronfaure"),
        (166, "Ranguemont Pass"),
        (111, "Beaucedine Glacier"),
    ] {
        if !areas.iter().any(|a| a.binding().area_ordinal == ordinal) {
            return Err(format!("Fei'Yin needs its walking route through {name}"));
        }
    }
    let mut required = vec![
        (journey::CHATEAU, 233, journey::HALVER, Role::Interactable),
        (RANGUEMONT, 166, DOOR_SOUTH, Role::Interactable),
        (RANGUEMONT, 166, DOOR_NORTH, Role::Interactable),
        (FEIYIN, 204, ZEID, Role::Interactable),
        (QUBIA, 206, CIRCLE, Role::Interactable),
    ];
    required.extend(ENEMIES.map(|id| (QUBIA, 206, id, Role::Hostile)));
    for (scene, ordinal, actor, role) in required {
        if !areas.iter().any(|a| {
            a.binding().scene == scene
                && a.binding().area_ordinal == ordinal
                && a.actor(actor).is_some_and(|a| a.role == role)
        }) {
            return Err(format!(
                "Fei'Yin requires actor {actor:#010x} in its source-bound area"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Progress {
        Progress {
            completed: 0x3ff,
            rank_points: 10,
            journey_route: 1,
            delkfutt_access: true,
            magicite_flags: 512 | 1024 | 1 | 2 | 4 | 8 | 16 | 32 | 64,
            magicites: 7,
            ..Progress::default()
        }
    }
    fn roundtrip(p: &mut Progress) {
        *p = Progress::decode(&p.encode()).unwrap();
    }
    #[test]
    fn seal_briefing_boss_and_halver_are_required_and_report_cannot_replay() {
        let mut p = ready();
        p.validate().unwrap();
        assert_eq!(p.available(), Some(Id::RuinsOfFeiYin));
        assert!(p.accept(Id::RuinsOfFeiYin));
        roundtrip(&mut p);
        assert!(!p.enter_feiyin_battle());
        assert_eq!(p.visit_feiyin(FEIYIN, ZEID), None);
        assert_eq!(
            p.visit_feiyin(journey::CHATEAU, journey::HALVER),
            Some(Id::RuinsOfFeiYin)
        );
        roundtrip(&mut p);
        assert_eq!(p.feiyin_keys(), vec!["New Fei'Yin Seal"]);
        assert!(!p.enter_feiyin_battle());
        assert!(p.visit_feiyin(FEIYIN, ZEID).is_some());
        assert!(p.enter_feiyin_battle());
        roundtrip(&mut p);
        assert!(!p.feiyin_victory(ENEMIES[1]));
        assert_eq!(p.visit_feiyin(journey::CHATEAU, journey::HALVER), None);
        assert!(p.feiyin_victory(ARCHLICH));
        roundtrip(&mut p);
        assert!(!p.feiyin_victory(ARCHLICH));
        assert_eq!(p.feiyin_keys(), vec!["Burnt Seal"]);
        p.fail_feiyin_battle();
        assert_eq!(p.stage(), 4);
        assert!(p.visit_feiyin(journey::CHATEAU, journey::HALVER).is_some());
        roundtrip(&mut p);
        assert_eq!(p.rank(), 5);
        assert_eq!(p.rank_points(), 11);
        assert!(p.feiyin_keys().is_empty());
        assert_eq!(p.visit_feiyin(journey::CHATEAU, journey::HALVER), None);
        assert!(!p.accept(Id::RuinsOfFeiYin));
    }
    #[test]
    fn failed_attempt_keeps_seal_briefing_and_earned_access_for_retry() {
        let mut p = ready();
        p.accept(Id::RuinsOfFeiYin);
        p.visit_feiyin(journey::CHATEAU, journey::HALVER);
        p.visit_feiyin(FEIYIN, ZEID);
        p.enter_feiyin_battle();
        p.fail_feiyin_battle();
        roundtrip(&mut p);
        assert_eq!(p.stage(), 2);
        assert_eq!(p.feiyin_keys(), vec!["New Fei'Yin Seal"]);
        assert!(p.has_airship_pass() && p.has_tenshodo_membership() && p.delkfutt_access());
        assert!(p.enter_feiyin_battle());
    }
    #[test]
    fn future_progress_requires_new_schema_and_valid_dependencies() {
        let mut p = ready();
        let old = p.encode();
        assert_eq!(Progress::decode(&old).unwrap(), p);
        p.accept(Id::RuinsOfFeiYin);
        let mut b = p.encode();
        assert_eq!(&b[8..12], &10u32.to_le_bytes());
        b[8..12].copy_from_slice(&9u32.to_le_bytes());
        assert!(Progress::decode(&b).is_err());
        let mut b = p.encode();
        b[17] = 5;
        assert!(Progress::decode(&b).is_err());
        let mut b = p.encode();
        b[12..16].copy_from_slice(&0x1ffu32.to_le_bytes());
        assert!(Progress::decode(&b).is_err());
    }
}
