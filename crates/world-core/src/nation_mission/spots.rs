//! Where the steps of San d'Oria's missions are done that their journal text
//! alone does not show: it names somebody who is not meant ("due south of
//! Zantaviat"), a mission called after an area ("Infiltrate Davoi"), what
//! comes only later, or no name at all. `quest_guide` leads to these entities;
//! for every other step it reads the text.
use super::shadow_lord::GREAT_HALL;
use super::{appointment, finale, journey, rank_seven, rank_three, royal, Id, Progress};
use super::{ENDRACION, LOST_DOCUMENT};
use crate::inventory::{Bag, Item};

/// The area entity `id` belongs to.
pub fn area(id: u32) -> u16 {
    (id >> 12 & 0xfff) as u16
}

/// The next entities of the step under way or on offer, the first one first
/// (more than one: in any order); empty where the text says it.
pub fn spots(
    nation: Progress,
    royal: royal::Progress,
    rank_seven: rank_seven::Progress,
    finale: finale::Progress,
    bag: Bag,
) -> Vec<u32> {
    // Between two missions: who hands out the next one.
    if royal.available(nation).is_some()
        || rank_seven.available(royal, nation).is_some()
        || finale.available(rank_seven).is_some()
    {
        return vec![ENDRACION];
    }
    if finale.active().is_some() || finale.completed(finale::Mission::ComingOfAge) {
        return finale.spots();
    }
    if let Some(mission) = rank_seven.active() {
        return rank_seven_spots(mission, rank_seven.stage());
    }
    if let Some(mission) = royal.active() {
        return royal_spots(mission, royal.stage());
    }
    nation.own_spots(bag)
}

fn royal_spots(mission: royal::Mission, stage: u8) -> Vec<u32> {
    use royal::Mission::*;
    match (mission, stage) {
        (LeautesLastWishes, 0 | 2 | 6) => vec![journey::HALVER],
        (LeautesLastWishes, 1) => vec![GREAT_HALL[0]],
        (LeautesLastWishes, 3 | 5) => vec![royal::DREAMROSE],
        (LeautesLastWishes, 4) => vec![royal::SABOTENDER],
        (LeautesLastWishes, _) => vec![royal::GARDENER],
        // The door answers, not the prince behind it.
        (RanperresFinalRest, 0 | 6) => vec![rank_three::PRINCE_DOOR],
        (RanperresFinalRest, 1 | 3 | 7) => vec![royal::STONE_DOOR],
        (RanperresFinalRest, 2) => royal::SKELETONS.to_vec(),
        // (The tomb has two Tombstones.)
        (RanperresFinalRest, 4) => vec![royal::TOMB],
        (RanperresFinalRest, _) => vec![ENDRACION],
    }
}

fn rank_seven_spots(mission: rank_seven::Mission, stage: u8) -> Vec<u32> {
    use rank_seven::Mission::*;
    match (mission, stage) {
        (PrestigeOfThePapsque, 0 | 4) => vec![super::PAPAL_CHAMBERS],
        (PrestigeOfThePapsque, 2) => vec![rank_seven::MARAUDER],
        (PrestigeOfThePapsque, _) => vec![rank_seven::FIELD_TRIGGER],
        (TheSecretWeapon, 0) => vec![royal::GARDENER],
        (TheSecretWeapon, 2) => vec![rank_seven::CIRCLE],
        (TheSecretWeapon, 3) => rank_seven::ORCS.to_vec(),
        (TheSecretWeapon, _) => vec![ENDRACION],
    }
}

impl Progress {
    fn own_spots(self, bag: Bag) -> Vec<u32> {
        let has = |item: Item, count: u16| bag.count(item) >= count;
        let Some(mission) = self.active else {
            return match self.available() {
                Some(Id::JourneyAbroad) => vec![ENDRACION],
                _ => Vec::new(),
            };
        };
        match (mission, self.stage) {
            (Id::DavoiReport, 1) => vec![LOST_DOCUMENT],
            (Id::JourneyAbroad, stage) => match (stage, self.journey_route) {
                (4, 1) if has(Item::MythrilSand, 1) => vec![journey::SAVAE],
                (4, 1) if has(Item::MineGravel, 1) => vec![journey::LID],
                (4, 1) => vec![journey::SEAM],
                (5, 1) => vec![journey::UPPER_LEVER],
                (6, 1) => vec![journey::LOWER_LEVER],
                (4, 2) if has(Item::ParanaShield, 2) => vec![journey::MOURICES],
                (4, 2) => vec![journey::ZHUU_BUXU],
                _ => Vec::new(),
            },
            (Id::InfiltrateDavoi, stage) if self.completed(mission) => match stage {
                1..=7 => (rank_three::BLOCK_CODES.iter().enumerate())
                    .filter(|(i, _)| (stage - 1) & (1 << i) == 0)
                    .map(|(_, id)| *id)
                    .collect(),
                _ => Vec::new(),
            },
            (Id::InfiltrateDavoi, 2) => vec![rank_three::PRINCE_DOOR],
            (Id::CrystalSpring, 0) if has(Item::CrystalBass, 1) => vec![ENDRACION],
            (Id::AppointmentToJeuno, 3) if self.delkfutt_access || has(Item::DelkfuttKey, 1) => {
                vec![appointment::BASEMENT_DOOR]
            }
            (Id::AppointmentToJeuno, 3) => vec![appointment::PORPHYRION],
            (Id::Magicite, _) => self.magicite_spots(bag),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nation_mission::magicite;

    #[test]
    fn a_step_s_spot_is_of_the_area_its_text_sends_to() {
        let at = |id, stage, route| Progress::at_stage(id, stage, route).own_spots(Bag::default());
        for (spots, areas) in [
            (at(Id::DavoiReport, 1, 0), vec![149]),
            (at(Id::JourneyAbroad, 4, 1), vec![143]),
            (at(Id::JourneyAbroad, 5, 1), vec![143]),
            (at(Id::JourneyAbroad, 6, 1), vec![143]),
            (at(Id::JourneyAbroad, 4, 2), vec![145]),
            (at(Id::InfiltrateDavoi, 2, 0), vec![233]),
            (at(Id::AppointmentToJeuno, 3, 0), vec![158]),
            (at(Id::Magicite, 2, 0), vec![245]),
            (at(Id::Magicite, 3, 0), vec![244, 245, 244]),
            (at(Id::DavoiReport, 0, 0), vec![]),
            (at(Id::BatHunt, 0, 0), vec![]),
        ] {
            assert_eq!(spots.iter().map(|id| area(*id)).collect::<Vec<_>>(), areas);
        }
    }

    /// The areas a step leads to are those its text names.
    #[test]
    fn ranks_six_and_seven_lead_where_their_text_sends() {
        use rank_seven::Mission::*;
        use royal::Mission::*;
        let areas = |spots: Vec<u32>| spots.into_iter().map(area).collect::<Vec<_>>();
        for (mission, towards) in [
            (LeautesLastWishes, [233, 233, 233, 125, 125, 125, 233, 233]),
            (RanperresFinalRest, [233, 190, 190, 190, 190, 230, 233, 190]),
        ] {
            for (stage, zone) in towards.into_iter().enumerate() {
                let found = areas(royal_spots(mission, stage as u8));
                assert!(!found.is_empty() && found.iter().all(|z| *z == zone));
            }
        }
        for (mission, towards) in [
            (PrestigeOfThePapsque, [231, 100, 100, 100, 231]),
            (TheSecretWeapon, [233, 230, 139, 139, 230]),
        ] {
            for (stage, zone) in towards.into_iter().enumerate() {
                let found = areas(rank_seven_spots(mission, stage as u8));
                assert!(!found.is_empty() && found.iter().all(|z| *z == zone));
            }
        }
        // The prince's door answers, not the prince; the inner Tombstone.
        let rest = |stage| royal_spots(RanperresFinalRest, stage);
        assert_eq!(rest(0), [rank_three::PRINCE_DOOR]);
        assert_eq!(rest(4), [royal::TOMB]);
        assert_eq!(rest(8), [ENDRACION]);
    }

    #[test]
    fn what_is_in_the_bag_decides_where_it_goes() {
        let mut bag = Bag::default();
        let journey = Progress::at_stage(Id::JourneyAbroad, 4, 1);
        assert!(bag.add(Item::MineGravel, 1));
        assert_eq!(journey.own_spots(bag), [journey::LID]);
        assert!(bag.add(Item::MythrilSand, 1));
        assert_eq!(journey.own_spots(bag), [journey::SAVAE]);
        let shields = Progress::at_stage(Id::JourneyAbroad, 4, 2);
        assert!(bag.add(Item::ParanaShield, 1));
        assert_eq!(shields.own_spots(bag), [journey::ZHUU_BUXU]);
        assert!(bag.add(Item::ParanaShield, 1));
        assert_eq!(shields.own_spots(bag), [journey::MOURICES]);
        let tower = Progress::at_stage(Id::AppointmentToJeuno, 3, 0);
        assert!(bag.add(Item::DelkfuttKey, 1));
        assert_eq!(tower.own_spots(bag), [appointment::BASEMENT_DOOR]);
    }

    #[test]
    fn the_codes_still_missing_are_the_ones_shown() {
        let mut codes = Progress::at_stage(Id::InfiltrateDavoi, 1, 0);
        codes.completed = 1 << (Id::InfiltrateDavoi as u8 - 1);
        assert_eq!(codes.own_spots(Bag::default()), rank_three::BLOCK_CODES);
        let scene = super::super::DAVOI_SCENE;
        for (i, id) in rank_three::BLOCK_CODES.into_iter().enumerate() {
            assert!(codes.visit_rank_three(scene, id).is_some());
            let left = &rank_three::BLOCK_CODES[i + 1..];
            assert_eq!(codes.own_spots(Bag::default()), left);
        }
    }

    #[test]
    fn the_last_ranks_lead_to_the_great_hall_and_the_figures() {
        use finale::Mission::*;
        let at = |m, stage| finale::Progress::at_stage(m, stage).spots();
        assert_eq!(at(Lightbringer, 0), [GREAT_HALL[0]]);
        assert_eq!(at(Lightbringer, 1), [finale::RAHAL]);
        assert_eq!(at(Lightbringer, 6), finale::FRAGMENTS);
        let figures: Vec<u16> = at(BreakingBarriers, 1).into_iter().map(area).collect();
        assert_eq!(figures, [128, 112, 105]);
        assert_eq!(at(HeirToTheLight, 5), [finale::CIRCLE]);
    }

    /// The membership, the permits, then the stones.
    #[test]
    fn magicite_goes_by_its_permits() {
        let mut bag = Bag::default();
        let mut wallet = crate::currency::Wallet::default();
        let mut p = Progress::at_stage(Id::Magicite, 2, 0);
        let mut seen = Vec::new();
        for _ in 0..40 {
            let spots = p.own_spots(bag);
            let Some(&next) = spots.first() else { break };
            seen.push(next);
            for (who, item) in [
                (magicite::BAUDIN, Item::CoeurlMeat),
                (magicite::HEADHUNTER, Item::QuadavCharm),
                (magicite::GASCON, Item::QuadavAuguryShell),
            ] {
                if next == who && bag.count(item) == 0 {
                    assert!(bag.add(item, 1));
                }
            }
            let scene = crate::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == area(next))
                .unwrap()
                .scene;
            if p.visit_magicite(scene, next, &mut bag, &mut wallet)
                .is_none()
            {
                // (The two who drop what Sattal-Mansal asks for.)
                assert!([magicite::HEADHUNTER, magicite::GASCON].contains(&next));
            }
        }
        assert_eq!(p.collected_magicites(), 7, "{seen:x?}");
        for id in magicite::MAGICITES.map(|m| m.1) {
            assert!(seen.contains(&id));
        }
    }
}
