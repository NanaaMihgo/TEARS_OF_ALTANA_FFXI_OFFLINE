//! Crystal Bass delivery followed by the castle incident and gardener report.
//! Purchased fish is supported; full fishing/guild-stock simulation is separate.
use super::{journey, Id, Progress};
use crate::inventory::{Bag, Item};
pub const CHALVATOT: u32 = 0x010e900e;
pub const GRAEGHAM: u32 = 0x010f800e;
pub const SELBINA: u64 = crate::support_job::SELBINA;
pub const EXTENSION_SIZE: usize = 8;
impl Progress {
    pub fn crystal_spring_used(self) -> bool {
        self.active == Some(Id::CrystalSpring) || self.completed(Id::CrystalSpring)
    }
    pub fn crystal_completions(self) -> u16 {
        u16::from(self.completed(Id::CrystalSpring)) + self.crystal_repeats
    }
    pub fn crystal_objective(self) -> &'static str {
        match self.stage {
            0 => "Buy a Crystal Bass from Graegham's fishing supply service in Selbina, then trade one to Endracion with G during dialogue.",
            1 => "Visit Halver in Chateau d'Oraguille for the report on the intrusion into the queen's chambers.",
            _ => "Speak with the royal gardener Chalvatot in Chateau d'Oraguille to complete the investigation.",
        }
    }
    pub fn crystal_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        if scene == journey::CHATEAU
            && (actor == CHALVATOT
                || actor == journey::HALVER && self.active == Some(Id::CrystalSpring))
        {
            return Some(vec![if self.active == Some(Id::CrystalSpring) {
                format!("The Crystal Spring: {}", self.crystal_objective())
            } else {
                "The gardener witnessed an intrusion into the queen's chambers. Ask Endracion about The Crystal Spring after completing Infiltrate Davoi.".into()
            }]);
        }
        None
    }
    pub fn trade_crystal(&mut self, bag: &mut Bag) -> bool {
        if self.active != Some(Id::CrystalSpring)
            || self.stage != 0
            || self.rank_points == u16::MAX
            || self.completed(Id::CrystalSpring) && self.crystal_repeats == u16::MAX
        {
            return false;
        }
        let mut next = *bag;
        if !next.remove(Item::CrystalBass, 1) {
            return false;
        }
        if self.completed(Id::CrystalSpring) {
            self.crystal_repeats += 1;
            self.rank_points += 1;
            self.active = None;
        } else {
            self.stage = 1;
        }
        *bag = next;
        true
    }
    pub fn visit_crystal(&mut self, scene: u64, actor: u32) -> Option<Id> {
        if self.active != Some(Id::CrystalSpring) || scene != journey::CHATEAU {
            return None;
        }
        match (self.stage, actor) {
            (1, journey::HALVER) => self.stage = 2,
            (2, CHALVATOT) if self.rank_points < u16::MAX => {
                self.completed |= 1 << (Id::CrystalSpring as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                self.stage = 0;
            }
            _ => return None,
        }
        Some(Id::CrystalSpring)
    }
}
pub fn guild_hours(
    scene: u64,
    actor: u32,
    clock: crate::clock::WorldClock,
) -> Option<&'static str> {
    if scene == SELBINA && actor == GRAEGHAM && !(180..1080).contains(&clock.calendar().game_minute)
    {
        Some("Fishing supply service opens 03:00–18:00 Vana'diel time")
    } else {
        None
    }
}
pub fn validate_pack(
    areas: &[crate::area::Definition],
    shops: &[(u64, crate::area_shop::Definition)],
) -> Result<(), String> {
    let declared = areas.iter().any(|a| {
        a.binding().scene == journey::CHATEAU && a.actor(CHALVATOT).is_some()
            || a.binding().scene == SELBINA && a.actor(GRAEGHAM).is_some()
    });
    if !declared {
        return Ok(());
    }
    for (scene, actor) in [
        (journey::CHATEAU, journey::HALVER),
        (journey::CHATEAU, CHALVATOT),
        (SELBINA, GRAEGHAM),
    ] {
        if !areas.iter().any(|a| {
            a.binding().scene == scene
                && a.actor(actor)
                    .is_some_and(|n| n.role == crate::area::Role::Interactable)
        }) {
            return Err(format!(
                "Crystal Spring requires interactable actor {actor:#010x}"
            ));
        }
    }
    if !shops.iter().any(|(scene, shop)| {
        *scene == SELBINA
            && shop.actor() == GRAEGHAM
            && shop
                .offer(Item::CrystalBass)
                .is_some_and(|offer| offer.buy > 0 && offer.sell == 0)
    }) {
        return Err("Crystal Spring lacks its accessible Crystal Bass supply service".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Progress {
        Progress {
            completed: 127,
            rank_points: 7,
            journey_route: 1,
            ..Default::default()
        }
    }
    #[test]
    fn first_fish_requires_trade_incident_and_gardener_without_extra_consumption() {
        let mut p = ready();
        let mut bag = Bag::default();
        assert!(p.accept(Id::CrystalSpring));
        assert_eq!(p.visit_crystal(journey::CHATEAU, CHALVATOT), None);
        assert!(!p.trade_crystal(&mut bag));
        assert!(bag.add(Item::CrystalBass, 2));
        assert!(p.trade_crystal(&mut bag));
        assert_eq!(bag.count(Item::CrystalBass), 1);
        assert!(!p.trade_crystal(&mut bag));
        p = Progress::decode(&p.encode()).unwrap();
        assert_eq!(p.visit_crystal(journey::CHATEAU, CHALVATOT), None);
        p.visit_crystal(journey::CHATEAU, journey::HALVER).unwrap();
        p.visit_crystal(journey::CHATEAU, CHALVATOT).unwrap();
        assert_eq!(p.crystal_completions(), 1);
        assert_eq!(p.infiltrate_completions(), 1);
        assert_eq!(p.visit_crystal(journey::CHATEAU, CHALVATOT), None);
        assert!(p.accept(Id::CrystalSpring));
        assert!(p.trade_crystal(&mut bag));
        assert_eq!(p.crystal_completions(), 2);
        assert_eq!(p.infiltrate_completions(), 1);
        assert_eq!(p.davoi_completions(), 1);
        assert_eq!(p.journey_route(), 1);
        assert_eq!(bag.count(Item::CrystalBass), 0);
        assert!(!p.trade_crystal(&mut bag));
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        let mut corrupt = p.encode();
        corrupt[26] = 1;
        assert!(Progress::decode(&corrupt).is_err());
        assert!(Progress::decode(&p.encode()[..24]).is_err());
    }
    #[test]
    fn guild_hours_follow_the_existing_fixed_clock() {
        for (minute, open) in [(179, false), (180, true), (1079, true), (1080, false)] {
            let c = crate::clock::WorldClock::decode(minute * 144).unwrap();
            assert_eq!(guild_hours(SELBINA, GRAEGHAM, c).is_none(), open);
        }
    }
}
