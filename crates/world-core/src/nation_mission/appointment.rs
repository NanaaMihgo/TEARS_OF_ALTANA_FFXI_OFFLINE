//! Appointment to Jeuno: royal letter, embassy briefing, tower key and rescue.
//! Owned actor/item identities are verified separately from authored staging.
use super::{journey, Id, Progress};
use crate::inventory::{Bag, Item};
pub const RULUDE: u64 = 0x6939162fc69bc198;
pub const LOWER: u64 = 0x9eb3f377f2980432;
pub const MIDDLE: u64 = 0xad294b53e22c3eeb;
pub const UPPER: u64 = 0x8e6ea40c46459e62;
pub const GREAT_HALL: u32 = 0x010e902c;
pub const NELCABRIT: u32 = 0x010f3001;
pub const EMBASSY: u32 = 0x010f308c;
pub const PORPHYRION: u32 = 0x0109e02d;
pub const ELEVATOR: u32 = 0x0109e0a5;
/// The Cermet Door the ambassador is behind (`_541`), which the authority
/// places (`nation_events::area_npcs`).
pub const BASEMENT_DOOR: u32 = 0x010b8118;
/// The door of the ground floor the area plan holds (`_545`), once taken for
/// the ambassador's. It belongs to the saved population and opens nothing.
pub const PLANNED_DOOR: u32 = 0x010b8117;
pub const SHORTCUT_DOOR: u32 = 0x010b8114;
/// The doors the three nations' ambassadors are behind: San d'Oria's, Bastok's
/// and Windurst's (`nation_events`).
pub const AMBASSADORS_DOORS: [u32; 3] = [BASEMENT_DOOR, 0x010b_811a, 0x010b_811c];
/// Where the shortcut door stands along X (the ground floor's ring is west of
/// it, the way down to the basement east).
const SHORTCUT_X: f32 = 349.651;
/// Whether `actor` is the tower's elevator or one of the doors its key opens.
pub fn way(scene: u64, actor: u32) -> bool {
    scene == UPPER && actor == ELEVATOR
        || scene == LOWER && (actor == SHORTCUT_DOOR || AMBASSADORS_DOORS.contains(&actor))
}
impl Progress {
    pub fn appointment_used(self) -> bool {
        self.delkfutt_access
            || self.active == Some(Id::AppointmentToJeuno)
            || self.completed(Id::AppointmentToJeuno)
    }
    pub fn delkfutt_access(self) -> bool {
        self.delkfutt_access
    }
    pub fn appointment_objective(self) -> &'static str {
        match self.stage {
            0 => "Speak with Halver in Chateau d'Oraguille about your Jeuno appointment.",
            1 => "Examine Door:Great Hall in Chateau d'Oraguille to receive the Letter to the Ambassador.",
            2 => "Walk to Jeuno and speak with Nelcabrit at the San d'Orian Embassy in Ru'Lude Gardens.",
            3 if self.delkfutt_access => "Enter Delkfutt's basement and examine the San d'Orian Cermet Door to rescue the ambassador.",
            3 => "Climb Delkfutt's Tower from Qufim, defeat Porphyrion on floor ten and obtain a Delkfutt Key. Make bag space; trade the key at the elevator or basement door.",
            _ => "Return to Door:San d'Orian Emb. in Ru'Lude Gardens for Rank 4 and 5,000 gil.",
        }
    }
    /// A mission at a stage, for the tests of what a stage means.
    #[cfg(test)]
    pub(crate) fn at_stage(active: Id, stage: u8, journey_route: u8) -> Self {
        Self {
            active: Some(active),
            stage,
            journey_route,
            ..Self::default()
        }
    }
    /// Every lasting access key item held, for the same tests.
    #[cfg(test)]
    pub(crate) fn with_every_access() -> Self {
        Self {
            delkfutt_access: true,
            magicite_flags: u16::MAX,
            shadow_flags: u8::MAX,
            ..Self::default()
        }
    }
    pub fn appointment_keys(self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        if self.delkfutt_access {
            keys.push("Delkfutt key");
        }
        if self.active == Some(Id::AppointmentToJeuno) && self.stage >= 2 {
            keys.push("Letter to the Ambassador");
        }
        keys
    }
    pub fn appointment_pages(self, scene: u64, actor: u32, bag: Bag) -> Option<Vec<String>> {
        let relevant = scene == journey::CHATEAU
            && (actor == GREAT_HALL
                || actor == journey::HALVER && self.active == Some(Id::AppointmentToJeuno))
            || scene == RULUDE && [NELCABRIT, EMBASSY].contains(&actor)
            || scene == LOWER && [BASEMENT_DOOR, SHORTCUT_DOOR].contains(&actor)
            || scene == UPPER && actor == ELEVATOR;
        relevant.then(|| {
            let locked = [ELEVATOR, SHORTCUT_DOOR].contains(&actor);
            let mut pages = vec![if self.active == Some(Id::AppointmentToJeuno) {
                format!("Appointment to Jeuno: {}", self.appointment_objective())
            } else if locked && self.delkfutt_access {
                "The Delkfutt key opens this way.".into()
            } else if locked && bag.count(Item::DelkfuttKey) > 0 {
                "The Delkfutt Key you carry opens this way.".into()
            } else if locked {
                "This way is locked. A Delkfutt Key opens it; Porphyrion on the tenth floor of the tower carries one.".into()
            } else if actor == BASEMENT_DOOR {
                "The door is firmly shut.".into()
            } else if self.completed(Id::AppointmentToJeuno) {
                "Your appointment is recorded. You are San d'Oria Rank 4.".into()
            } else {
                "The San d'Orian ambassador in Jeuno needs assistance. Complete The Crystal Spring and accept Appointment to Jeuno from Endracion.".into()
            }];
            let keys = self.appointment_keys();
            if !keys.is_empty() { pages.push(format!("Key items: {}", keys.join(", "))); }
            pages
        })
    }
    /// Only a nearby validated tower key service can exchange the physical item.
    pub fn exchange_delkfutt_key(&mut self, scene: u64, actor: u32, bag: &mut Bag) -> bool {
        if self.delkfutt_access || !way(scene, actor) {
            return false;
        }
        let mut next = *bag;
        if !next.remove(Item::DelkfuttKey, 1) {
            return false;
        }
        self.delkfutt_access = true;
        *bag = next;
        true
    }
    pub fn visit_appointment(
        &mut self,
        scene: u64,
        actor: u32,
        wallet: &mut crate::currency::Wallet,
    ) -> Option<Id> {
        if self.active != Some(Id::AppointmentToJeuno) {
            return None;
        }
        match (self.stage, scene, actor) {
            (0, journey::CHATEAU, journey::HALVER) => self.stage = 1,
            (1, journey::CHATEAU, GREAT_HALL) => self.stage = 2,
            (2, RULUDE, NELCABRIT) => self.stage = 3,
            (3, LOWER, BASEMENT_DOOR) if self.delkfutt_access => self.stage = 4,
            (4, RULUDE, EMBASSY) if self.rank_points < u16::MAX => {
                let mut next = *wallet;
                if !next.credit(5000) {
                    return None;
                }
                self.completed |= 1 << (Id::AppointmentToJeuno as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                self.stage = 0;
                *wallet = next;
            }
            _ => return None,
        }
        Some(Id::AppointmentToJeuno)
    }
}
/// Where the tower's key takes whoever stands at `from`, and which way they
/// face: as the client's own scenes leave the player. The elevator of the tenth
/// floor (158/6) goes down to the stairs that lead to the basement; the ground
/// floor's Cermet Door (184/16) is passed from either side.
pub fn service_destination(scene: u64, actor: u32, from: glam::Vec3) -> Option<(glam::Vec3, f32)> {
    use std::f32::consts::FRAC_PI_2;
    match (scene, actor) {
        (UPPER, ELEVATOR) => Some((glam::Vec3::new(-311.3, 116.13, 22.7), -1.23)),
        (LOWER, SHORTCUT_DOOR) if from.x < SHORTCUT_X => {
            Some((glam::Vec3::new(354., 0., 19.9), FRAC_PI_2))
        }
        (LOWER, SHORTCUT_DOOR) => Some((glam::Vec3::new(345., 0., 19.9), -FRAC_PI_2)),
        _ => None,
    }
}

pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    use crate::area::Role;
    let declared = areas.iter().any(|a| {
        a.actor(GREAT_HALL).is_some() || [RULUDE, LOWER, MIDDLE, UPPER].contains(&a.binding().scene)
    });
    if !declared {
        return Ok(());
    }
    for (scene, ordinal, actor, role) in [
        (journey::CHATEAU, 233, GREAT_HALL, Role::Interactable),
        (RULUDE, 243, NELCABRIT, Role::Interactable),
        (RULUDE, 243, EMBASSY, Role::Interactable),
        (LOWER, 184, SHORTCUT_DOOR, Role::Interactable),
        (LOWER, 184, PLANNED_DOOR, Role::Interactable),
        (UPPER, 158, ELEVATOR, Role::Interactable),
        (UPPER, 158, PORPHYRION, Role::Hostile),
    ] {
        if !areas.iter().any(|a| {
            a.binding().scene == scene
                && a.binding().area_ordinal == ordinal
                && a.actor(actor).is_some_and(|a| a.role == role)
        }) {
            return Err(format!(
                "Appointment requires actor {actor:#010x} in its verified area"
            ));
        }
    }
    if !areas
        .iter()
        .any(|a| a.binding().scene == MIDDLE && a.binding().area_ordinal == 157)
    {
        return Err("Appointment needs Middle Delkfutt's Tower and its connected climb".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Progress {
        Progress {
            completed: 255,
            rank_points: 13,
            davoi_repeats: 1,
            crystal_repeats: 2,
            journey_route: 1,
            ..Default::default()
        }
    }
    #[test]
    fn letter_briefing_key_rescue_and_embassy_reward_are_ordered_and_once_only() {
        let mut p = ready();
        p.validate().unwrap();
        let old = p.encode();
        assert_eq!(Progress::decode(&old).unwrap(), p);
        let repeats = p.infiltrate_completions();
        let mut bag = Bag::default();
        let mut wallet = crate::currency::Wallet::default().prepare();
        assert!(p.accept(Id::AppointmentToJeuno));
        assert_eq!(p.visit_appointment(RULUDE, EMBASSY, &mut wallet), None);
        assert_eq!(
            p.visit_appointment(journey::CHATEAU, GREAT_HALL, &mut wallet),
            None
        );
        for (scene, actor) in [
            (journey::CHATEAU, journey::HALVER),
            (journey::CHATEAU, GREAT_HALL),
            (RULUDE, NELCABRIT),
        ] {
            assert_eq!(
                p.visit_appointment(scene, actor, &mut wallet),
                Some(Id::AppointmentToJeuno)
            );
            p = Progress::decode(&p.encode()).unwrap();
        }
        assert_eq!(p.visit_appointment(LOWER, BASEMENT_DOOR, &mut wallet), None);
        assert!(!p.exchange_delkfutt_key(UPPER, ELEVATOR, &mut bag));
        assert!(bag.add(Item::DelkfuttKey, 1));
        assert!(!p.exchange_delkfutt_key(RULUDE, ELEVATOR, &mut bag));
        assert_eq!(bag.count(Item::DelkfuttKey), 1);
        assert!(p.exchange_delkfutt_key(UPPER, ELEVATOR, &mut bag));
        assert_eq!(bag.count(Item::DelkfuttKey), 0);
        assert_eq!(p.visit_appointment(RULUDE, EMBASSY, &mut wallet), None);
        assert_eq!(
            p.visit_appointment(LOWER, BASEMENT_DOOR, &mut wallet),
            Some(Id::AppointmentToJeuno)
        );
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        let before = p;
        assert!(wallet.credit(crate::currency::MAX_GIL));
        assert_eq!(p.visit_appointment(RULUDE, EMBASSY, &mut wallet), None);
        assert_eq!(p, before);
        wallet = crate::currency::Wallet::default().prepare();
        assert_eq!(
            p.visit_appointment(RULUDE, EMBASSY, &mut wallet),
            Some(Id::AppointmentToJeuno)
        );
        assert_eq!(wallet.gil(), 5000);
        assert_eq!(p.rank(), 4);
        assert_eq!(p.infiltrate_completions(), repeats);
        assert_eq!(p.davoi_repeats, 1);
        assert_eq!(p.crystal_repeats, 2);
        assert_eq!(p.journey_route, 1);
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        assert_eq!(p.visit_appointment(RULUDE, EMBASSY, &mut wallet), None);
        assert!(!p.accept(Id::AppointmentToJeuno));
        assert_eq!(wallet.gil(), 5000);
    }
    #[test]
    fn early_key_access_does_not_grant_letter_or_skip_mission_prerequisites() {
        let mut p = Progress::default();
        let mut bag = Bag::default();
        assert_eq!(
            p.drop_for_victory(158, PORPHYRION, Default::default()),
            Some(Item::DelkfuttKey)
        );
        assert!(bag.add(Item::DelkfuttKey, 1));
        assert!(p.exchange_delkfutt_key(LOWER, SHORTCUT_DOOR, &mut bag));
        assert_eq!(p.available(), Some(Id::SmashTheOrcishScouts));
        assert!(!p.accept(Id::AppointmentToJeuno));
        assert_eq!(p.rank(), 1);
        let b = p.encode();
        assert_eq!(b.len(), 32);
        assert_eq!(b[26], 1);
        assert_eq!(Progress::decode(&b).unwrap(), p);
        for (index, value) in [(26, 2), (27, 1), (31, 1)] {
            let mut corrupt = b.clone();
            corrupt[index] = value;
            assert!(Progress::decode(&corrupt).is_err());
        }
        let mut downgraded = b;
        downgraded[8..12].copy_from_slice(&7u32.to_le_bytes());
        assert!(Progress::decode(&downgraded).is_err());
        assert_eq!(
            p.drop_for_victory(158, PORPHYRION, Default::default()),
            None
        );
    }
}
