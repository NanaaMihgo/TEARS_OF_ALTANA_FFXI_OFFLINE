//! Documented Journey Abroad branches; mining guarantees and marker placements
//! are offline authoring choices. Mission key items are persistent event stages.
use super::{Id, Progress};
use crate::inventory::{Bag, Item};
pub const CHATEAU: u64 = 0x0d12fc6a4be1b29e;
pub const METALWORKS: u64 = 0x3746dc82fd448003;
pub const WOODS: u64 = 0xb282724e22d97505;
pub const TOWER: u64 = 0x663cdef31c570459;
pub const GIDDEUS: u64 = 0x821dac2c5cbe1c49;
pub const PALBOROUGH: u64 = 0x52b6393be503bd2d;
pub const WAUGHROON: u64 = 0x03e8c227488672ed;
pub const BALGA: u64 = 0x294e4a17fa8580c9;
pub const HALVER: u32 = 0x010e9007;
pub const SAVAE: u32 = 0x010ed00c;
pub const PIUS: u32 = 0x010ed01a;
pub const GROHM: u32 = 0x010ed028;
pub const MOURICES: u32 = 0x010f1025;
pub const KUPIPI: u32 = 0x010f2012;
pub const UU_ZHOUMO: u32 = 0x010911c7;
pub const ZHUU_BUXU: u32 = 0x01091007;
pub const SEAM: u32 = 0x0108f190;
pub const LID: u32 = 0x0108f199;
pub const UPPER_LEVER: u32 = 0x0108f197;
pub const LOWER_LEVER: u32 = 0x0108f198;
pub const DARK_CIRCLE: u32 = 0x010902db;
pub const BLACK_CIRCLE: u32 = 0x01092241;
pub const DARK_ENEMIES: [u32; 2] = [0x01090001, 0x01090002];
pub const BLACK_ENEMIES: [u32; 2] = [0x01092001, 0x01092002];
/// Once a pack includes Journey Abroad, either nation order needs all eight
/// locations. A partial catalog must not pass by omitting its missing dungeons.
pub fn validate_locations(scenes: &[u64]) -> Result<(), String> {
    let required = [
        (CHATEAU, "Chateau d'Oraguille"),
        (METALWORKS, "Metalworks"),
        (WOODS, "Windurst Woods"),
        (TOWER, "Heavens Tower"),
        (GIDDEUS, "Giddeus"),
        (PALBOROUGH, "Palborough Mines"),
        (WAUGHROON, "Waughroon Shrine"),
        (BALGA, "Balga's Dais"),
    ];
    if !required.iter().any(|(scene, _)| scenes.contains(scene)) {
        return Ok(());
    }
    let missing = required
        .iter()
        .filter(|(scene, _)| !scenes.contains(scene))
        .map(|(_, name)| *name)
        .collect::<Vec<_>>();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Journey Abroad is missing required locations: {}",
            missing.join(", ")
        ))
    }
}
impl Progress {
    pub fn journey_used(self) -> bool {
        self.active == Some(Id::JourneyAbroad) || self.completed(Id::JourneyAbroad)
    }
    pub fn validate_journey_battle(
        self,
        group: crate::battle_group::Group,
        scene: u64,
    ) -> Result<(), String> {
        let battling = self.active == Some(Id::JourneyAbroad) && (11..=13).contains(&self.stage);
        let journey_group = group.active() && matches!(group.formation_id(), Some(2 | 3));
        if battling != journey_group
            || journey_group
                && (self.journey_route == 1 && (scene != BALGA || group.formation_id() != Some(3))
                    || self.journey_route == 2
                        && (scene != WAUGHROON || group.formation_id() != Some(2)))
        {
            return Err("Journey Abroad battlefield progress/formation mismatch".into());
        }
        Ok(())
    }
    pub fn journey_route(self) -> u8 {
        self.journey_route
    }
    pub fn journey_objective(self) -> &'static str {
        match (self.stage, self.journey_route) {
            (0, _) => "Speak with Halver in Chateau d'Oraguille for the Letter to the Consuls.",
            (1, _) => "Choose your first nation: Savae E Paleade in Metalworks, or Mourices in Windurst Woods.",
            (2, 1) | (8, 2) => "Speak with Pius in Metalworks.",
            (3, 1) | (9, 2) => "Speak with Grohm in Metalworks.",
            (4, 1) => "Mine Gravel: trade a Pickaxe to the Palborough Mythril Seam; trade gravel to the Refiner Lid, use its upper then lower lever. Trade Mythril Sand to Savae E Paleade.",
            (5, 1) => "Operate the upper Refiner Lever in Palborough Mines.",
            (6, 1) => "Operate the lower Refiner Lever to collect Mythril Sand. Make bag space; trade the sand to Savae E Paleade.",
            (2, 2) => "Speak with Kupipi in Heavens Tower for the Shield Offering.",
            (3, 2) => "Deliver the Shield Offering to Uu Zhoumo in Giddeus.",
            (4, 2) => "Defeat Zhuu Buxu the Silent twice for two Parana Shields; trade both to Mourices in Windurst Woods.",
            (7, 1) => "Visit Mourices in Windurst Woods for your second nation assignment.",
            (7, 2) => "Visit Savae E Paleade in Metalworks for your second nation assignment.",
            (8, 1) => "Speak with Kupipi in Heavens Tower to receive the Dark Key.",
            (10, 1) => "Enter Balga's Dais through Giddeus and challenge Black Dragon and Searcher at the Burning Circle.",
            (10, 2) => "Enter Waughroon Shrine through Palborough Mines and challenge Dark Dragon and Seeker at the Burning Circle.",
            (11..=13, _) => "Defeat both battlefield opponents within fifteen minutes. Defeat/retreat/timeout resets this attempt.",
            (14, 1) => "Report the battlefield victory to Mourices in Windurst Woods.",
            (14, 2) => "Report the battlefield victory to Savae E Paleade in Metalworks.",
            (15, _) => "Return to Halver in Chateau d'Oraguille. G reports the Kindred Report for Rank 3 and 3,000 gil.",
            _ => "Journey Abroad is complete. You are a Certified Adventurer.",
        }
    }
    pub fn journey_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        let relevant = matches!(
            (scene, actor),
            (CHATEAU, HALVER)
                | (METALWORKS, SAVAE | PIUS | GROHM)
                | (WOODS, MOURICES)
                | (TOWER, KUPIPI)
                | (GIDDEUS, UU_ZHOUMO)
                | (PALBOROUGH, SEAM | LID | UPPER_LEVER | LOWER_LEVER)
                | (WAUGHROON, DARK_CIRCLE)
                | (BALGA, BLACK_CIRCLE)
        );
        relevant.then(|| vec![if self.active == Some(Id::JourneyAbroad) {
            format!("Journey Abroad: {}", self.journey_objective())
        } else if self.completed(Id::JourneyAbroad) {
            "Your Kindred Report is recorded. You are San d'Oria Rank 3, a Certified Adventurer.".into()
        } else { "The consuls cooperate with San d'Oria. Obtain Journey Abroad from Endracion, then speak with Halver before visiting either nation.".into() }])
    }
    /// Called only by a validated nearby ordinary interaction.
    pub fn visit_journey(&mut self, scene: u64, actor: u32, bag: &mut Bag) -> bool {
        if self.active != Some(Id::JourneyAbroad) {
            return false;
        }
        let next = match (self.stage, self.journey_route, scene, actor) {
            (0, 0, CHATEAU, HALVER) => 1,
            (1, 0, METALWORKS, SAVAE) => {
                self.journey_route = 1;
                2
            }
            (1, 0, WOODS, MOURICES) => {
                self.journey_route = 2;
                2
            }
            (2, 1, METALWORKS, PIUS) => 3,
            (3, 1, METALWORKS, GROHM) if bag.add(Item::Pickaxe, 3) => 4,
            (5, 1, PALBOROUGH, UPPER_LEVER) => 6,
            (6, 1, PALBOROUGH, LOWER_LEVER)
                if bag.count(Item::MythrilSand) == 0 && bag.add(Item::MythrilSand, 1) =>
            {
                4
            }
            (2, 2, TOWER, KUPIPI) => 3,
            (3, 2, GIDDEUS, UU_ZHOUMO) => 4,
            (7, 1, WOODS, MOURICES) | (7, 2, METALWORKS, SAVAE) => 8,
            (8, 1, TOWER, KUPIPI) => 10,
            (8, 2, METALWORKS, PIUS) => 9,
            (9, 2, METALWORKS, GROHM) => 10,
            (14, 1, WOODS, MOURICES) | (14, 2, METALWORKS, SAVAE) => 15,
            _ => return false,
        };
        self.stage = next;
        true
    }
    pub fn journey_trade_blocker(self, scene: u64, actor: u32, bag: Bag) -> Option<&'static str> {
        if self.active != Some(Id::JourneyAbroad) {
            return Some("Accept Journey Abroad and speak with Halver first");
        }
        match (self.stage, self.journey_route, scene, actor) {
            (4, 1, PALBOROUGH, SEAM) if bag.count(Item::Pickaxe) == 0 => {
                Some("Bring a Pickaxe from Grohm or a merchant")
            }
            (4, 1, PALBOROUGH, SEAM) if bag.count(Item::MineGravel) > 0 => {
                Some("Refine your existing Mine Gravel first")
            }
            (4, 1, PALBOROUGH, SEAM) => {
                let mut next = bag;
                next.remove(Item::Pickaxe, 1);
                (!next.add(Item::MineGravel, 1)).then_some("Make bag space for Mine Gravel")
            }
            (4, 1, PALBOROUGH, LID) if bag.count(Item::MineGravel) == 0 => {
                Some("Bring one Mine Gravel")
            }
            (4, 1, PALBOROUGH, LID) => None,
            (4, 1, METALWORKS, SAVAE) if bag.count(Item::MythrilSand) == 0 => {
                Some("Bring one Mythril Sand after Grohm's briefing")
            }
            (4, 1, METALWORKS, SAVAE) => None,
            (4, 2, WOODS, MOURICES) if bag.count(Item::ParanaShield) < 2 => {
                Some("Bring two Parana Shields after delivering the Shield Offering")
            }
            (4, 2, WOODS, MOURICES) => None,
            (15, _, CHATEAU, HALVER) => None,
            _ => Some(self.journey_objective()),
        }
    }
    pub fn trade_journey(
        &mut self,
        scene: u64,
        actor: u32,
        bag: &mut Bag,
        wallet: &mut crate::currency::Wallet,
    ) -> bool {
        if self.journey_trade_blocker(scene, actor, *bag).is_some() {
            return false;
        }
        let mut next_bag = *bag;
        let mut next_wallet = *wallet;
        let next_stage = match (self.stage, self.journey_route, scene, actor) {
            (4, 1, PALBOROUGH, SEAM) => {
                if !next_bag.remove(Item::Pickaxe, 1) || !next_bag.add(Item::MineGravel, 1) {
                    return false;
                }
                4
            }
            (4, 1, PALBOROUGH, LID) => {
                if !next_bag.remove(Item::MineGravel, 1) {
                    return false;
                }
                5
            }
            (4, 1, METALWORKS, SAVAE) => {
                if !next_bag.remove(Item::MythrilSand, 1) {
                    return false;
                }
                7
            }
            (4, 2, WOODS, MOURICES) => {
                if !next_bag.remove(Item::ParanaShield, 2) {
                    return false;
                }
                7
            }
            (15, _, CHATEAU, HALVER) => {
                if self.rank_points == u16::MAX || !next_wallet.credit(3000) {
                    return false;
                }
                self.completed |= 1 << (Id::JourneyAbroad as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                0
            }
            _ => return false,
        };
        self.stage = next_stage;
        *bag = next_bag;
        *wallet = next_wallet;
        true
    }
    pub fn journey_formation(self) -> Option<u32> {
        if self.active != Some(Id::JourneyAbroad) || self.stage != 10 {
            return None;
        }
        match self.journey_route {
            1 => Some(3),
            2 => Some(2),
            _ => None,
        }
    }
    pub fn enter_journey_battle(&mut self) -> bool {
        if self.journey_formation().is_none() {
            return false;
        }
        self.stage = 11;
        true
    }
    pub fn journey_victory(&mut self, actor: u32) -> bool {
        if self.active != Some(Id::JourneyAbroad) || !(11..=13).contains(&self.stage) {
            return false;
        }
        let enemies = if self.journey_route == 1 {
            BLACK_ENEMIES
        } else {
            DARK_ENEMIES
        };
        let Some(i) = enemies.iter().position(|id| *id == actor) else {
            return false;
        };
        let bit = 1 << i;
        let mask = self.stage - 11;
        if mask & bit != 0 {
            return false;
        }
        self.stage = 11 + (mask | bit);
        true
    }
    pub fn fail_journey_battle(&mut self) {
        if self.active == Some(Id::JourneyAbroad) && (11..=13).contains(&self.stage) {
            self.stage = 10;
        }
    }
    /// Retail loaded gravel is lost on zoning, but remains across logout.
    pub fn journey_departure(&mut self, scene: u64) {
        if scene == PALBOROUGH
            && self.active == Some(Id::JourneyAbroad)
            && self.journey_route == 1
            && (5..=6).contains(&self.stage)
        {
            self.stage = 4;
        }
    }
    pub fn journey_drop(self, area: u16, actor: u32) -> Option<Item> {
        (self.active == Some(Id::JourneyAbroad)
            && self.journey_route == 2
            && (3..=4).contains(&self.stage)
            && area == 145
            && actor == ZHUU_BUXU)
            .then_some(Item::ParanaShield)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_journey_pack_cannot_hide_missing_battlefield_locations() {
        assert!(validate_locations(&[super::super::NORTHERN_SCENE]).is_ok());
        let error = validate_locations(&[CHATEAU, METALWORKS, WOODS, TOWER, GIDDEUS, PALBOROUGH])
            .unwrap_err();
        assert!(error.contains("Waughroon Shrine") && error.contains("Balga's Dais"));
        assert!(validate_locations(&[
            CHATEAU, METALWORKS, WOODS, TOWER, GIDDEUS, PALBOROUGH, WAUGHROON, BALGA
        ])
        .is_ok());
    }
    fn mission() -> (Progress, Bag, crate::currency::Wallet) {
        let mut p = Progress {
            completed: 31,
            rank_points: 5,
            ..Default::default()
        };
        assert!(p.accept(Id::JourneyAbroad));
        (
            p,
            Bag::default(),
            crate::currency::Wallet::default().prepare(),
        )
    }
    fn visit(p: &mut Progress, b: &mut Bag, s: u64, a: u32) {
        assert!(p.visit_journey(s, a, b));
        *p = Progress::decode(&p.encode()).unwrap();
    }
    #[test]
    fn bastok_first_refines_gravel_then_black_battle_and_pays_halver_once() {
        let (mut p, mut b, mut w) = mission();
        assert!(!p.visit_journey(METALWORKS, SAVAE, &mut b));
        visit(&mut p, &mut b, CHATEAU, HALVER);
        visit(&mut p, &mut b, METALWORKS, SAVAE);
        assert!(!p.visit_journey(WOODS, MOURICES, &mut b));
        visit(&mut p, &mut b, METALWORKS, PIUS);
        visit(&mut p, &mut b, METALWORKS, GROHM);
        assert_eq!(b.count(Item::Pickaxe), 3);
        assert!(!p.visit_journey(METALWORKS, GROHM, &mut b));
        assert!(p.trade_journey(PALBOROUGH, SEAM, &mut b, &mut w));
        assert_eq!(b.count(Item::Pickaxe), 2);
        assert!(!p.trade_journey(PALBOROUGH, SEAM, &mut b, &mut w));
        assert!(p.trade_journey(PALBOROUGH, LID, &mut b, &mut w));
        let loaded = p;
        let mut zoned = p;
        zoned.journey_departure(PALBOROUGH);
        assert_eq!(zoned.stage, 4);
        assert_eq!(
            Progress::decode(&loaded.encode()).unwrap().stage,
            5,
            "logout retains loaded gravel"
        );
        visit(&mut p, &mut b, PALBOROUGH, UPPER_LEVER);
        visit(&mut p, &mut b, PALBOROUGH, LOWER_LEVER);
        assert_eq!(b.count(Item::MythrilSand), 1);
        assert!(!b.add(Item::MythrilSand, 1));
        assert!(p.trade_journey(METALWORKS, SAVAE, &mut b, &mut w));
        assert!(!p.trade_journey(METALWORKS, SAVAE, &mut b, &mut w));
        visit(&mut p, &mut b, WOODS, MOURICES);
        assert!(!p.enter_journey_battle());
        visit(&mut p, &mut b, TOWER, KUPIPI);
        assert_eq!(p.journey_formation(), Some(3));
        assert!(p.enter_journey_battle());
        assert!(!p.journey_victory(DARK_ENEMIES[0]));
        assert!(p.journey_victory(BLACK_ENEMIES[1]));
        assert!(!p.journey_victory(BLACK_ENEMIES[1]));
        assert!(!p.visit_journey(WOODS, MOURICES, &mut b));
        p = Progress::decode(&p.encode()).unwrap();
        assert!(p.journey_victory(BLACK_ENEMIES[0]));
        visit(&mut p, &mut b, WOODS, MOURICES);
        assert!(!p.trade_journey(METALWORKS, SAVAE, &mut b, &mut w));
        assert!(p.trade_journey(CHATEAU, HALVER, &mut b, &mut w));
        assert_eq!(p.rank(), 3);
        assert_eq!(w.gil(), 3000);
        assert!(!p.trade_journey(CHATEAU, HALVER, &mut b, &mut w));
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
    }
    #[test]
    fn windurst_first_delivers_offering_and_two_shields_before_dark_battle() {
        let (mut p, mut b, mut w) = mission();
        visit(&mut p, &mut b, CHATEAU, HALVER);
        visit(&mut p, &mut b, WOODS, MOURICES);
        visit(&mut p, &mut b, TOWER, KUPIPI);
        assert_eq!(p.journey_drop(145, ZHUU_BUXU), Some(Item::ParanaShield));
        b.add(Item::ParanaShield, 2);
        assert!(
            !p.trade_journey(WOODS, MOURICES, &mut b, &mut w),
            "offering is mandatory"
        );
        visit(&mut p, &mut b, GIDDEUS, UU_ZHOUMO);
        assert!(p.trade_journey(WOODS, MOURICES, &mut b, &mut w));
        assert_eq!(b.count(Item::ParanaShield), 0);
        visit(&mut p, &mut b, METALWORKS, SAVAE);
        visit(&mut p, &mut b, METALWORKS, PIUS);
        visit(&mut p, &mut b, METALWORKS, GROHM);
        assert_eq!(
            b.count(Item::Pickaxe),
            0,
            "no mining gift in second Bastok leg"
        );
        assert_eq!(p.journey_formation(), Some(2));
        p.enter_journey_battle();
        p.journey_victory(DARK_ENEMIES[0]);
        p.fail_journey_battle();
        assert_eq!(p.stage, 10);
        assert!(p.enter_journey_battle());
        assert!(p.journey_victory(DARK_ENEMIES[0]));
        assert!(p.journey_victory(DARK_ENEMIES[1]));
        visit(&mut p, &mut b, METALWORKS, SAVAE);
        assert!(p.trade_journey(CHATEAU, HALVER, &mut b, &mut w));
        assert_eq!(p.rank(), 3);
        assert_eq!(w.gil(), 3000);
    }
    #[test]
    fn unknown_routes_older_schemas_and_full_bag_preserve_original_progress() {
        let (mut p, mut b, _) = mission();
        let mut corrupt = p.encode();
        corrupt[23] = 1;
        assert!(Progress::decode(&corrupt).is_err());
        corrupt = p.encode();
        corrupt[8..12].copy_from_slice(&4u32.to_le_bytes());
        assert!(Progress::decode(&corrupt).is_err());
        visit(&mut p, &mut b, CHATEAU, HALVER);
        visit(&mut p, &mut b, METALWORKS, SAVAE);
        visit(&mut p, &mut b, METALWORKS, PIUS);
        for i in [
            Item::BatWing,
            Item::BatFang,
            Item::RabbitHide,
            Item::BombAsh,
            Item::BirdFeather,
            Item::InsectWing,
            Item::LizardSkin,
        ] {
            assert!(b.add(i, 1));
        }
        let saved = (p, b);
        assert!(!p.visit_journey(METALWORKS, GROHM, &mut b));
        assert_eq!((p, b), saved);
    }
}
