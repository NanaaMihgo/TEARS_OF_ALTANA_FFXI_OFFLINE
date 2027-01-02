//! San d'Oria nation-story progress, independent of job EXP and field practice.
//! Stable mission IDs follow story order; stage transitions use owned actor/item
//! identities but do not infer behavior from their client names.
use crate::inventory::{Bag, Item};

pub mod appointment;
pub mod crystal_spring;
pub mod feiyin;
pub mod finale;
pub mod journey;
pub mod magicite;
pub mod rank_seven;
pub mod rank_three;
pub mod royal;
pub mod shadow_lord;
pub mod spots;

pub const RECORD_SIZE: usize = 24;
pub const ENDRACION: u32 = 0x010e6061;
/// The other gate guards, who give, take and repeat every mission Endracion
/// does: Ambrotien at the other gate of Southern San d'Oria and Grilau in
/// Northern San d'Oria. They stand there as residents (`lsb_npcs`).
pub const AMBROTIEN: u32 = 0x010e6062;
pub const GRILAU: u32 = 0x010e7022;
pub fn gate_guard(id: u32) -> bool {
    [ENDRACION, AMBROTIEN, GRILAU].contains(&id)
}
/// `actor` of area `ordinal` as the mission rules know them: every gate guard
/// is Endracion's.
pub fn as_gate_guard(ordinal: u16, actor: u32) -> (u16, u32) {
    if gate_guard(actor) {
        (230, ENDRACION)
    } else {
        (ordinal, actor)
    }
}
pub const ORCISH_FODDER: [u32; 2] = [0x01064046, 0x01064057];
pub const TOMB_SCENE: u64 = 0xa2b942d067711050;
pub const TOMB_BATS: [u32; 2] = [0x010be001, 0x010be002];
pub const TOMBSTONE: u32 = 0x010be1d9;
pub const NORTHERN_SCENE: u64 = 0x572c254b7c1962fe;
pub const GHELSBA_SCENE: u64 = 0xd72976f6a6d43419;
pub const ARNAU: u32 = 0x010e700e;
pub const HUT_DOOR: u32 = 0x0108c126;
pub const RESCUE_BOSSES: [u32; 3] = [0x0108c006, 0x0108c007, 0x0108c008];
pub const LATHEINE_SCENE: u64 = 0x0665d6aeb5ff364f;
pub const ORDELLE_SCENE: u64 = 0xf8952d4519207742;
pub const DAVOI_SCENE: u64 = 0x5b81d2fa1503f56c;
pub const VICORPASSE: u32 = 0x0106625f;
pub const RUILLONT: u32 = 0x010c11aa;
/// Deaufrain, Equesobillot and Galaihaurat.
pub const SWORD_KEEPERS: [u32; 3] = [0x01066258, 0x01066257, 0x0106625e];
/// The stages of The Rescue Drill after Galaihaurat's, Equesobillot's and
/// Deaufrain's briefings. They come before stage 1, which older saves reached
/// from Vicorpasse alone.
const GALAIHAURAT_TOLD: u8 = 6;
const EQUESOBILLOT_TOLD: u8 = 7;
const DEAUFRAIN_TOLD: u8 = 8;
pub const ZANTAVIAT: u32 = 0x010951e5;
/// The fourth of Davoi's `!` marks, at (211, -104), where LandSandBoat's 2-2
/// has the document. (It was the first one until the marks stood at their
/// retail spots; saves hold no mark's id.)
pub const LOST_DOCUMENT: u32 = 0x010951e9;
/// The mark every released Davoi holds.
const FIRST_MARK: u32 = 0x010951e6;
pub const PAPAL_CHAMBERS: u32 = 0x010e709c;
const RESCUE_WINS: u8 = 0b11100;

/// Required event actors in the rank-two content pack. Placement and appearance
/// remain authored, but a landscape alone cannot satisfy a mission dependency.
pub fn validate_rank_two_area(area: &crate::area::Definition) -> Result<(), String> {
    use crate::area::Role;
    let (ordinal, actors): (u16, &[u32]) = match area.binding().scene {
        LATHEINE_SCENE => (
            102,
            &[
                VICORPASSE,
                SWORD_KEEPERS[0],
                SWORD_KEEPERS[1],
                SWORD_KEEPERS[2],
            ],
        ),
        ORDELLE_SCENE => (193, &[RUILLONT]),
        DAVOI_SCENE => (149, &[ZANTAVIAT, FIRST_MARK]),
        NORTHERN_SCENE => (231, &[PAPAL_CHAMBERS]),
        journey::CHATEAU => (233, &[journey::HALVER]),
        journey::METALWORKS => (237, &[journey::SAVAE, journey::PIUS, journey::GROHM]),
        journey::WOODS => (241, &[journey::MOURICES]),
        journey::TOWER => (242, &[journey::KUPIPI]),
        journey::GIDDEUS => (145, &[journey::UU_ZHOUMO]),
        journey::PALBOROUGH => (
            143,
            &[
                journey::SEAM,
                journey::LID,
                journey::UPPER_LEVER,
                journey::LOWER_LEVER,
            ],
        ),
        journey::WAUGHROON => (144, &[journey::DARK_CIRCLE]),
        journey::BALGA => (146, &[journey::BLACK_CIRCLE]),
        _ => return Ok(()),
    };
    if area.binding().area_ordinal != ordinal {
        return Err("Rank-two mission area ordinal mismatch".into());
    }
    for &id in actors {
        if area
            .actor(id)
            .is_none_or(|actor| actor.role != Role::Interactable)
        {
            return Err(format!(
                "Rank-two mission requires interactable actor {id:#010x}"
            ));
        }
    }
    Ok(())
}

pub fn has_mission_drop(area: u16, actor: u32) -> bool {
    if crate::limit_break::stars::maat_job(area, actor).is_some()
        || crate::limit_break::stars::SOURCES
            .iter()
            .any(|s| s.ordinal == area && s.actor == actor)
    {
        return true;
    }
    area == 100 && ORCISH_FODDER.contains(&actor)
        || area == 190 && TOMB_BATS.contains(&actor)
        || area == 158 && actor == appointment::PORPHYRION
        || area == 147 && [magicite::HEADHUNTER, magicite::GASCON].contains(&actor)
        // Royal guardians award a persistent quest claim, not an inventory drop.
        || area == 190 && royal::SKELETONS.contains(&actor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Id {
    SmashTheOrcishScouts = 1,
    BatHunt = 2,
    SaveTheChildren = 3,
    RescueDrill = 4,
    DavoiReport = 5,
    JourneyAbroad = 6,
    InfiltrateDavoi = 7,
    CrystalSpring = 8,
    AppointmentToJeuno = 9,
    Magicite = 10,
    RuinsOfFeiYin = 11,
    ShadowLord = 12,
}

impl Id {
    pub fn turn_in_item(self) -> Option<Item> {
        match self {
            Self::AppointmentToJeuno | Self::Magicite | Self::RuinsOfFeiYin | Self::ShadowLord => {
                None
            }
            Self::CrystalSpring => Some(Item::CrystalBass),
            Self::SmashTheOrcishScouts => Some(Item::OrcishAxe),
            Self::BatHunt => Some(Item::OrcishMailScales),
            Self::SaveTheChildren
            | Self::RescueDrill
            | Self::DavoiReport
            | Self::JourneyAbroad
            | Self::InfiltrateDavoi => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::AppointmentToJeuno => "Appointment to Jeuno",
            Self::Magicite => "Magicite",
            Self::RuinsOfFeiYin => "The Ruins of Fei'Yin",
            Self::ShadowLord => "The Shadow Lord",
            Self::CrystalSpring => "The Crystal Spring",
            Self::SmashTheOrcishScouts => "Smash the Orcish Scouts",
            Self::BatHunt => "Bat Hunt",
            Self::SaveTheChildren => "Save the Children",
            Self::RescueDrill => "The Rescue Drill",
            Self::DavoiReport => "The Davoi Report",
            Self::JourneyAbroad => "Journey Abroad",
            Self::InfiltrateDavoi => "Infiltrate Davoi",
        }
    }

    fn decode(value: u8) -> Result<Self, String> {
        match value {
            1 => Ok(Self::SmashTheOrcishScouts),
            2 => Ok(Self::BatHunt),
            3 => Ok(Self::SaveTheChildren),
            4 => Ok(Self::RescueDrill),
            5 => Ok(Self::DavoiReport),
            6 => Ok(Self::JourneyAbroad),
            7 => Ok(Self::InfiltrateDavoi),
            8 => Ok(Self::CrystalSpring),
            9 => Ok(Self::AppointmentToJeuno),
            10 => Ok(Self::Magicite),
            11 => Ok(Self::RuinsOfFeiYin),
            12 => Ok(Self::ShadowLord),
            _ => Err("Unknown San d'Oria mission ID".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    completed: u32,
    active: Option<Id>,
    /// 1-1: Axe possession. 1-2: bit0 Tombstone examined, bit1 Scales carried.
    stage: u8,
    rank_points: u16,
    drill_keeper: u8,
    davoi_repeats: u16,
    journey_route: u8,
    crystal_repeats: u16,
    delkfutt_access: bool,
    magicite_flags: u16,
    magicites: u8,
    shadow_flags: u8,
}

impl Progress {
    pub fn rank_two_used(self) -> bool {
        self.journey_used()
            || self.completed & !7 != 0
            || matches!(self.active, Some(Id::RescueDrill | Id::DavoiReport))
    }
    pub fn davoi_completions(self) -> u16 {
        u16::from(self.completed(Id::DavoiReport)) + self.davoi_repeats
    }
    pub fn drill_objective(self) -> &'static str {
        match self.stage {
            0 => "Speak with Galaihaurat, the knight at the drill on La Theine Plateau.",
            GALAIHAURAT_TOLD => "Speak with Equesobillot on La Theine Plateau. Ruillont in Ordelle's Caves would answer you already.",
            EQUESOBILLOT_TOLD => "Speak with Deaufrain on La Theine Plateau.",
            DEAUFRAIN_TOLD => "Speak with Vicorpasse on La Theine Plateau.",
            1 => "Enter Ordelle's Caves from La Theine and speak with Ruillont by the entrance pond.",
            2 => "Return to the canyon knights. One of Deaufrain, Equesobillot or Galaihaurat has Ruillont's Bronze Sword. Make bag space.",
            3 => "Return to Ruillont in Ordelle's Caves and trade one Bronze Sword. Unequip it before trading.",
            4 => "Speak with Vicorpasse in La Theine for the Rescue Training Certificate.",
            _ => "Return to Endracion and report The Rescue Drill with G during dialogue.",
        }
    }
    pub fn davoi_objective(self) -> &'static str {
        match self.stage {
            0 => "Walk through La Theine and Jugner Forest to Davoi. Speak with Zantaviat near its entrance.",
            1 => "Find the ! mark due south of Zantaviat, at (211, -104), and retrieve the Lost Document.",
            2 => "Return the Lost Document to Zantaviat to receive the Temple Knights' Davoi Report.",
            _ if self.completed(Id::DavoiReport) => "Return to Endracion and report this repeat reconnaissance assignment with G during dialogue.",
            _ => "Return to Northern San d'Oria and examine Door:Papal Chambers at the Cathedral. The gate guard cannot finish this first report.",
        }
    }
    pub fn accept_with_seed(&mut self, mission: Id, seed: u64) -> bool {
        if !self.accept(mission) {
            return false;
        }
        if mission == Id::RescueDrill {
            self.drill_keeper = 1 + (seed % 3) as u8;
        }
        true
    }
    fn finish_rank_two(&mut self, mission: Id) -> bool {
        if self.active != Some(mission) || self.rank_points == u16::MAX {
            return false;
        }
        if self.completed(mission) {
            self.davoi_repeats += 1;
        }
        self.completed |= 1 << (mission as u8 - 1);
        self.rank_points += 1;
        self.active = None;
        self.stage = 0;
        self.drill_keeper = 0;
        true
    }
    /// Character-wide mission stages; callers verify an ordinary nearby interaction.
    pub fn visit_rank_two(&mut self, scene: u64, actor: u32, bag: &mut Bag) -> Option<Id> {
        match self.active {
            Some(Id::RescueDrill) => {
                let next = match (self.stage, scene, actor) {
                    (0, LATHEINE_SCENE, id) if id == SWORD_KEEPERS[2] => GALAIHAURAT_TOLD,
                    (GALAIHAURAT_TOLD, LATHEINE_SCENE, id) if id == SWORD_KEEPERS[1] => {
                        EQUESOBILLOT_TOLD
                    }
                    (EQUESOBILLOT_TOLD, LATHEINE_SCENE, id) if id == SWORD_KEEPERS[0] => {
                        DEAUFRAIN_TOLD
                    }
                    (DEAUFRAIN_TOLD, LATHEINE_SCENE, VICORPASSE) => 1,
                    // Ruillont answers whoever has heard of the drill.
                    (1 | GALAIHAURAT_TOLD..=DEAUFRAIN_TOLD, ORDELLE_SCENE, RUILLONT) => 2,
                    (2, LATHEINE_SCENE, id)
                        if self.drill_keeper > 0
                            && id == SWORD_KEEPERS[usize::from(self.drill_keeper - 1)]
                            && bag.add(Item::BronzeSword, 1) =>
                    {
                        3
                    }
                    (4, LATHEINE_SCENE, VICORPASSE) => 5,
                    _ => return None,
                };
                self.stage = next;
                Some(Id::RescueDrill)
            }
            Some(Id::DavoiReport) => {
                let next = match (self.stage, scene, actor) {
                    (0, DAVOI_SCENE, ZANTAVIAT) => 1,
                    (1, DAVOI_SCENE, LOST_DOCUMENT) => 2,
                    (2, DAVOI_SCENE, ZANTAVIAT) => 3,
                    (3, NORTHERN_SCENE, PAPAL_CHAMBERS) => {
                        return self
                            .finish_rank_two(Id::DavoiReport)
                            .then_some(Id::DavoiReport);
                    }
                    _ => return None,
                };
                self.stage = next;
                Some(Id::DavoiReport)
            }
            _ => None,
        }
    }
    pub fn drill_trade_blocker(self, bag: Bag) -> Option<&'static str> {
        if self.active != Some(Id::RescueDrill) || self.stage != 3 {
            Some("Receive Ruillont's sword from a canyon knight first")
        } else if bag.weapon == Some(Item::BronzeSword) && bag.count(Item::BronzeSword) == 1 {
            Some("Unequip the Bronze Sword before trading")
        } else if bag.count(Item::BronzeSword) == 0 {
            Some("Bring one Bronze Sword; a replacement from a merchant is accepted after the knight's delivery")
        } else {
            None
        }
    }
    pub fn trade_drill_sword(&mut self, bag: &mut Bag) -> bool {
        if self.drill_trade_blocker(*bag).is_some() || !bag.remove(Item::BronzeSword, 1) {
            return false;
        }
        self.stage = 4;
        true
    }
    pub fn rank_two_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        if scene == LATHEINE_SCENE && (actor == VICORPASSE || SWORD_KEEPERS.contains(&actor))
            || scene == ORDELLE_SCENE && actor == RUILLONT
        {
            return Some(vec![if self.active == Some(Id::RescueDrill) {
                format!("The Rescue Drill: {}", self.drill_objective())
            } else {
                "The Temple Knights conduct a rescue drill in La Theine and Ordelle's Caves. Ask a San d'Oria gate guard for the assignment.".into()
            }]);
        }
        if scene == DAVOI_SCENE && [ZANTAVIAT, LOST_DOCUMENT].contains(&actor)
            || scene == NORTHERN_SCENE && actor == PAPAL_CHAMBERS
        {
            return Some(vec![if self.active == Some(Id::DavoiReport) {
                format!("The Davoi Report: {}", self.davoi_objective())
            } else {
                "Temple Knights' intelligence is delivered to the Cathedral. Ask a San d'Oria gate guard about The Davoi Report.".into()
            }]);
        }
        None
    }
    /// What the people, doors and places of San d'Oria's missions say, and
    /// `None` for anyone else. A character of another nation (`own` false) is
    /// told nothing of those missions: only the ways that open for everyone
    /// keep their words, the others answer with an empty list.
    pub fn mission_pages(self, scene: u64, actor: u32, bag: Bag, own: bool) -> Option<Vec<String>> {
        let pages = self
            .shadow_pages(scene, actor)
            .or_else(|| self.feiyin_pages(scene, actor))
            .or_else(|| self.appointment_pages(scene, actor, bag))
            .or_else(|| self.crystal_pages(scene, actor))
            .or_else(|| self.rank_three_pages(scene, actor))
            .or_else(|| self.journey_pages(scene, actor))
            .or_else(|| self.rank_two_pages(scene, actor))?;
        let way = feiyin::door_destination(scene, actor).is_some()
            || shadow_lord::door_destination(scene, actor).is_some()
            || appointment::way(scene, actor);
        Some(if own || way { pages } else { Vec::new() })
    }
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    pub fn validate_campaign(self, career: crate::jobs::Career) -> Result<(), String> {
        self.validate()?;
        // The Delkfutt key and Jeuno's key items (the Crest of Davoi, the
        // Yagudo Torch, the Tenshodo's) are any nation's; the rest is the
        // progress of San d'Oria's own missions.
        let own = Self {
            delkfutt_access: false,
            magicite_flags: 0,
            ..self
        };
        if !own.is_empty() && career.campaign() != Some(crate::campaign::Campaign::SanDoria) {
            return Err("San d'Oria mission progress requires its campaign".into());
        }
        Ok(())
    }

    pub fn validate_context(
        self,
        career: crate::jobs::Career,
        bag: Bag,
        storage: crate::storage::Storage,
    ) -> Result<(), String> {
        self.validate_campaign(career)?;
        for (item, limit) in [
            (Item::DelkfuttKey, 1),
            (Item::QuadavCharm, 1),
            (Item::QuadavAuguryShell, 1),
            (Item::TenshodoInvite, 1),
            (Item::MineGravel, 1),
            (Item::MythrilSand, 1),
            // Ordinary wares: as many as there is room for.
            (Item::ParanaShield, u16::MAX),
            (Item::Pickaxe, u16::MAX),
        ] {
            let count = bag.count(item) + storage.count(item);
            if count > limit || count > 0 && !crate::campaign::nation_play(career.campaign()) {
                return Err(
                    "Journey Abroad item ownership exceeds supported campaign policy".into(),
                );
            }
        }
        let axes = bag.count(Item::OrcishAxe) + storage.count(Item::OrcishAxe);
        let scales = bag.count(Item::OrcishMailScales) + storage.count(Item::OrcishMailScales);
        if axes > 1
            || scales > 1
            || (axes > 0 || scales > 0) && !crate::campaign::nation_play(career.campaign())
        {
            return Err(
                "Mission items require single campaign ownership across bag and storage".into(),
            );
        }
        Ok(())
    }

    pub fn pages(self, bag: Bag) -> Vec<String> {
        if self.active == Some(Id::ShadowLord) {
            return vec![format!("The Shadow Lord: {}", self.shadow_objective())];
        }
        if self.completed(Id::ShadowLord) {
            return self
                .shadow_pages(journey::CHATEAU, journey::HALVER)
                .unwrap();
        }
        if self.active == Some(Id::RuinsOfFeiYin) {
            return vec![
                format!("The Ruins of Fei'Yin: {}", self.feiyin_objective()),
                format!("Key items: {}", self.feiyin_keys().join(", ")),
            ];
        }
        if self.completed(Id::RuinsOfFeiYin) && self.active.is_none() {
            return vec!["The Ruins of Fei'Yin is recorded. Speak again for The Shadow Lord, then visit Halver and Prince Trion's room.".into()];
        }
        if self.active == Some(Id::Magicite) {
            return vec![
                format!("Magicite: {}", self.magicite_objective()),
                format!("Access key items: {}", self.magicite_keys().join(", ")),
                format!("Magicite recovered: {}/3", self.magicites.count_ones()),
            ];
        }
        if self.completed(Id::Magicite) && self.active.is_none() {
            return vec!["Magicite complete. You are San d'Oria Rank 5. Speak with Endracion for The Ruins of Fei'Yin, then obtain a seal from Halver.".into()];
        }
        if self.active == Some(Id::AppointmentToJeuno) {
            let mut pages = vec![format!(
                "Appointment to Jeuno: {}",
                self.appointment_objective()
            )];
            let keys = self.appointment_keys();
            if !keys.is_empty() {
                pages.push(format!("Key items: {}", keys.join(", ")));
            }
            return pages;
        }
        if self.completed(Id::AppointmentToJeuno) && self.active.is_none() {
            return vec!["You are San d'Oria Rank 4. Your appointment is recorded; Speak with Nelcabrit in Ru'Lude Gardens for Magicite.".into()];
        }
        if self.active == Some(Id::CrystalSpring) {
            return vec![format!("The Crystal Spring: {}", self.crystal_objective())];
        }
        if self.active.is_none() && self.completed(Id::CrystalSpring) {
            return vec!["The Crystal Spring investigation is recorded. U near Endracion before E accepts another fish delivery. Speak again for Appointment to Jeuno, then report to Halver.".into()];
        }
        if self.active == Some(Id::InfiltrateDavoi) {
            let mut pages = vec![format!("Infiltrate Davoi: {}", self.infiltrate_objective())];
            let keys = self.infiltrate_keys();
            if !keys.is_empty() {
                pages.push(format!("Key items: {}", keys.join(", ")));
            }
            return pages;
        }
        if self.active.is_none() && self.completed(Id::InfiltrateDavoi) {
            return vec!["Infiltrate Davoi is recorded. Y near Endracion before E accepts a repeat three-code reconnaissance assignment. Speak again for The Crystal Spring; bring a Crystal Bass from Graegham's Selbina fishing supply service.".into()];
        }
        if self.active == Some(Id::JourneyAbroad) {
            return vec![format!("Journey Abroad: {}", self.journey_objective())];
        }
        if self.active.is_none() && self.completed(Id::JourneyAbroad) {
            return vec!["You are a Certified Adventurer, San d'Oria Rank 3. Speak again for Infiltrate Davoi, then visit Prince Trion's room in Chateau d'Oraguille.".into()];
        }
        if self.active == Some(Id::RescueDrill) {
            return vec![format!("The Rescue Drill: {}", self.drill_objective())];
        }
        if self.active == Some(Id::DavoiReport) {
            return vec![format!("The Davoi Report: {}", self.davoi_objective())];
        }
        if self.completed(Id::DavoiReport) {
            return vec!["Your Davoi report has been delivered to the Cathedral. Speak again for Journey Abroad, then visit Halver in Chateau d'Oraguille. To repeat Davoi instead, press L near Endracion before speaking.".into()];
        }
        if self.completed(Id::RescueDrill) {
            return vec![
                "The rescue certificate has been recorded. Speak with me for The Davoi Report."
                    .into(),
            ];
        }
        if self.active == Some(Id::SaveTheChildren) {
            return vec![format!("Save the Children: {}", self.rescue_objective())];
        }
        if self.completed(Id::SaveTheChildren) {
            return vec!["The children are safe. Your service has earned San d'Oria Rank 2 and 1,000 gil. Speak again for The Rescue Drill in La Theine and Ordelle's Caves.".into()];
        }
        if self.active == Some(Id::BatHunt) {
            return vec![if let Some(reason) = self.hand_in_blocker(bag) {
                format!("Bat Hunt: go through East Ronfaure to King Ranperre's Tomb. Hunt Ding Bats from 18:00 to 06:00 and investigate the Tombstone. {reason}")
            } else {
                "Your investigation is complete. Press G to trade the Orcish Mail Scales and report Bat Hunt.".into()
            }];
        }
        if self.completed(Id::BatHunt) {
            return vec!["Your report on King Ranperre's Tomb has been recorded. Speak with me for Save the Children, then see Arnau in the Northern San d'Oria Cathedral.".into()];
        }
        if self.completed(Id::SmashTheOrcishScouts) {
            return vec!["Your service against the scouts has been recorded. Speak with me for Bat Hunt, an investigation of King Ranperre's Tomb.".into()];
        }
        if self.active == Some(Id::SmashTheOrcishScouts) {
            if bag.count(Item::OrcishAxe) > 0 {
                vec![
                    "You brought an Orcish Axe. Press G to trade one axe and report your mission."
                        .into(),
                ]
            } else {
                vec!["Smash the Orcish Scouts: defeat Orcish Fodder in West Ronfaure and bring me an Orcish Axe. The scouts are south of the Field Manual camp.".into()]
            }
        } else {
            vec!["The Orcish scouts are testing our defenses. Speak with me to accept Smash the Orcish Scouts.".into()]
        }
    }

    pub fn tombstone_pages(self) -> Vec<String> {
        if self.examined_tombstone() {
            vec!["You investigate King Ranperre's resting place and record signs of Orcish activity. Return to Endracion with the Orcish Mail Scales.".into()]
        } else if self.active == Some(Id::BatHunt) {
            vec![
                "King Ranperre's Tombstone. Examine this resting place for your investigation."
                    .into(),
            ]
        } else {
            vec!["Here rests King Ranperre, remembered for his service to San d'Oria.".into()]
        }
    }

    pub fn rescue_objective(self) -> &'static str {
        if self.stage & 1 == 0 {
            "Speak with Arnau in Northern San d'Oria's Cathedral."
        } else if self.stage & 2 == 0 {
            "Travel through West Ronfaure to Ghelsba Outpost. Examine the Hut Door and enter the rescue battle."
        } else if self.stage & RESCUE_WINS != RESCUE_WINS {
            "Defeat all three Orcs in the rescue battle. They attack together; C attacks the selected enemy."
        } else if self.stage & 32 == 0 {
            "Orcish hut key obtained. Examine the Hut Door to free the children."
        } else {
            "Return to Endracion and report: G during dialogue earns Rank 2 and 1,000 gil."
        }
    }
    pub fn visit_arnau(&mut self) -> bool {
        if self.active != Some(Id::SaveTheChildren) || self.stage & 1 != 0 {
            return false;
        }
        self.stage |= 1;
        true
    }
    pub fn rescue_entry_blocker(self) -> Option<&'static str> {
        if self.active != Some(Id::SaveTheChildren) {
            Some("Accept Save the Children from Endracion")
        } else if self.stage & 1 == 0 {
            Some("Speak with Arnau in the Cathedral first")
        } else if self.stage & 2 != 0 {
            Some("The rescue battle has already begun")
        } else {
            None
        }
    }
    pub fn enter_rescue(&mut self) -> bool {
        if self.rescue_entry_blocker().is_some() {
            return false;
        }
        self.stage = 3;
        true
    }
    pub fn rescue_victory(&mut self, actor: u32) -> bool {
        if self.active != Some(Id::SaveTheChildren) || self.stage & 2 == 0 {
            return false;
        }
        let Some(index) = RESCUE_BOSSES.iter().position(|id| *id == actor) else {
            return false;
        };
        let bit = 1 << (index + 2);
        let changed = self.stage & bit == 0;
        self.stage |= bit;
        changed
    }
    pub fn fail_rescue(&mut self) {
        if self.active == Some(Id::SaveTheChildren) && self.stage & 2 != 0 && self.stage & 32 == 0 {
            self.stage = 1;
        }
    }
    pub fn visit_hut(&mut self) -> bool {
        if self.active != Some(Id::SaveTheChildren)
            || self.stage & RESCUE_WINS != RESCUE_WINS
            || self.stage & 32 != 0
        {
            return false;
        }
        self.stage |= 32;
        true
    }
    pub fn arnau_pages(self) -> Vec<String> {
        if self.active == Some(Id::SaveTheChildren) && self.stage & 1 != 0 {
            vec!["Children have been taken to Ghelsba Outpost. Approach through West Ronfaure and find the Hut Door. Defeat their captors, then use the hut key to free the children.".into()]
        } else {
            vec!["Welcome to the Cathedral. We pray for the children of San d'Oria and for those who keep them safe.".into()]
        }
    }
    pub fn hut_pages(self) -> Vec<String> {
        if self.active == Some(Id::SaveTheChildren) {
            vec![format!("Hut Door: {}", self.rescue_objective())]
        } else {
            vec!["The hut is guarded. A rescue assignment from San d'Oria's gate guard is required to challenge the captors.".into()]
        }
    }
    pub fn report(&mut self, bag: &mut Bag, wallet: &mut crate::currency::Wallet) -> Option<Id> {
        if self.active == Some(Id::CrystalSpring) {
            return self.trade_crystal(bag).then_some(Id::CrystalSpring);
        }
        if self.active == Some(Id::InfiltrateDavoi)
            && self.completed(Id::InfiltrateDavoi)
            && self.stage == 9
        {
            return self.finish_infiltrate().then_some(Id::InfiltrateDavoi);
        }
        if self.active == Some(Id::RescueDrill) && self.stage == 5 {
            return self
                .finish_rank_two(Id::RescueDrill)
                .then_some(Id::RescueDrill);
        }
        if self.active == Some(Id::DavoiReport)
            && self.stage == 3
            && self.completed(Id::DavoiReport)
        {
            return self
                .finish_rank_two(Id::DavoiReport)
                .then_some(Id::DavoiReport);
        }
        if self.active != Some(Id::SaveTheChildren) {
            return self.hand_in(bag);
        }
        if self.hand_in_blocker(*bag).is_some() {
            return None;
        }
        let mut next = *wallet;
        if !next.credit(1000) {
            return None;
        }
        self.completed |= 4;
        self.active = None;
        self.stage = 0;
        self.rank_points += 1;
        *wallet = next;
        Some(Id::SaveTheChildren)
    }

    pub fn active(self) -> Option<Id> {
        self.active
    }

    pub fn stage(self) -> u8 {
        self.stage
    }

    pub fn completed(self, mission: Id) -> bool {
        self.completed & (1 << (mission as u8 - 1)) != 0
    }

    pub fn rank(self) -> u8 {
        if self.completed(Id::ShadowLord) {
            6
        } else if self.completed(Id::Magicite) {
            5
        } else if self.completed(Id::AppointmentToJeuno) {
            4
        } else if self.completed(Id::JourneyAbroad) {
            3
        } else if self.completed(Id::SaveTheChildren) {
            2
        } else {
            1
        }
    }

    pub fn rank_points(self) -> u16 {
        self.rank_points
    }

    pub fn available(self) -> Option<Id> {
        if self.active.is_some() {
            None
        } else if !self.completed(Id::SmashTheOrcishScouts) {
            Some(Id::SmashTheOrcishScouts)
        } else if !self.completed(Id::BatHunt) {
            Some(Id::BatHunt)
        } else if !self.completed(Id::SaveTheChildren) {
            Some(Id::SaveTheChildren)
        } else if !self.completed(Id::RescueDrill) {
            Some(Id::RescueDrill)
        } else if !self.completed(Id::DavoiReport) {
            Some(Id::DavoiReport)
        } else if !self.completed(Id::JourneyAbroad) {
            Some(Id::JourneyAbroad)
        } else if !self.completed(Id::InfiltrateDavoi) {
            Some(Id::InfiltrateDavoi)
        } else if !self.completed(Id::CrystalSpring) {
            Some(Id::CrystalSpring)
        } else if !self.completed(Id::AppointmentToJeuno) {
            Some(Id::AppointmentToJeuno)
        } else if !self.completed(Id::Magicite) {
            Some(Id::Magicite)
        } else if !self.completed(Id::RuinsOfFeiYin) {
            Some(Id::RuinsOfFeiYin)
        } else if !self.completed(Id::ShadowLord) {
            Some(Id::ShadowLord)
        } else {
            None
        }
    }

    pub fn accept(&mut self, mission: Id) -> bool {
        if self.available() != Some(mission)
            && !(matches!(
                mission,
                Id::DavoiReport | Id::InfiltrateDavoi | Id::CrystalSpring
            ) && self.completed(mission)
                && self.active.is_none())
        {
            return false;
        }
        self.active = Some(mission);
        self.stage = 0;
        self.drill_keeper = u8::from(mission == Id::RescueDrill);
        true
    }

    /// re777: the owned offer event ended on the decline answer: undo an
    /// acceptance nothing has advanced yet (the mission is offered again).
    /// A mission already carried further, or another mission, is kept.
    pub fn withdraw(&mut self, mission: Id) -> bool {
        if self.active != Some(mission) || self.stage != 0 {
            return false;
        }
        self.active = None;
        self.drill_keeper = 0;
        true
    }

    /// The authored 1-1 drop is a tangible item. Possession alone never
    /// completes the mission; the player must return it to a gate guard.
    pub fn observe_bag(&mut self, bag: Bag) {
        if self.active == Some(Id::SmashTheOrcishScouts) {
            self.stage = u8::from(bag.count(Item::OrcishAxe) > 0);
        } else if self.active == Some(Id::BatHunt) {
            self.stage = (self.stage & 1) | (u8::from(bag.count(Item::OrcishMailScales) > 0) << 1);
        }
    }

    pub fn examined_tombstone(self) -> bool {
        self.active == Some(Id::BatHunt) && self.stage & 1 != 0
    }

    pub fn visit_tombstone(&mut self) -> bool {
        if self.active != Some(Id::BatHunt) || self.examined_tombstone() {
            return false;
        }
        self.stage |= 1;
        true
    }

    pub fn drop_for_victory(
        self,
        area: u16,
        actor: u32,
        clock: crate::clock::WorldClock,
    ) -> Option<Item> {
        if area == 147 && actor == magicite::HEADHUNTER {
            return Some(Item::QuadavCharm);
        }
        if area == 147 && actor == magicite::GASCON {
            return Some(Item::QuadavAuguryShell);
        }
        if area == 158 && actor == appointment::PORPHYRION && !self.delkfutt_access {
            return Some(Item::DelkfuttKey);
        }
        if let Some(item) = self.journey_drop(area, actor) {
            return Some(item);
        }
        match self.active {
            Some(Id::SmashTheOrcishScouts) if area == 100 && ORCISH_FODDER.contains(&actor) => {
                Some(Item::OrcishAxe)
            }
            Some(Id::BatHunt)
                if area == 190
                    && TOMB_BATS.contains(&actor)
                    && (clock.calendar().game_minute < 360
                        || clock.calendar().game_minute >= 1080) =>
            {
                Some(Item::OrcishMailScales)
            }
            _ => None,
        }
    }

    pub fn hand_in_blocker(self, bag: Bag) -> Option<&'static str> {
        match self.active {
            Some(Id::SmashTheOrcishScouts) if bag.count(Item::OrcishAxe) == 1 => None,
            Some(Id::SmashTheOrcishScouts) => Some("Bring an Orcish Axe from West Ronfaure"),
            Some(Id::BatHunt) if bag.count(Item::OrcishMailScales) != 1 => {
                Some("Bring Orcish Mail Scales from a night-time Ding Bat")
            }
            Some(Id::BatHunt) if !self.examined_tombstone() => {
                Some("Examine the Tombstone before reporting")
            }
            Some(Id::BatHunt) => None,
            Some(Id::CrystalSpring)
                if self.stage == 0
                    && bag.count(Item::CrystalBass) > 0
                    && self.rank_points < u16::MAX =>
            {
                None
            }
            Some(Id::CrystalSpring) if self.stage == 0 => {
                Some("Bring one Crystal Bass from Graegham's fishing supply service in Selbina")
            }
            Some(Id::CrystalSpring) => Some(self.crystal_objective()),
            Some(Id::AppointmentToJeuno) => Some(self.appointment_objective()),
            Some(Id::Magicite) => Some(self.magicite_objective()),
            Some(Id::RuinsOfFeiYin) => Some(self.feiyin_objective()),
            Some(Id::JourneyAbroad) => Some(self.journey_objective()),
            Some(Id::InfiltrateDavoi)
                if self.completed(Id::InfiltrateDavoi)
                    && self.stage == 9
                    && self.rank_points < u16::MAX =>
            {
                None
            }
            Some(Id::InfiltrateDavoi) => Some(self.infiltrate_objective()),
            Some(Id::RescueDrill) if self.stage == 5 => None,
            Some(Id::RescueDrill) => Some(self.drill_objective()),
            Some(Id::DavoiReport)
                if self.stage == 3
                    && self.completed(Id::DavoiReport)
                    && self.rank_points < u16::MAX =>
            {
                None
            }
            Some(Id::DavoiReport) => Some(self.davoi_objective()),
            Some(Id::SaveTheChildren) if self.stage & 32 != 0 => None,
            Some(Id::SaveTheChildren) => Some(self.rescue_objective()),
            _ => Some("Accept an available mission from Endracion first"),
        }
    }

    pub fn hand_in(&mut self, bag: &mut Bag) -> Option<Id> {
        if self.active == Some(Id::CrystalSpring) {
            return None;
        }
        if self.hand_in_blocker(*bag).is_some() {
            return None;
        }
        let mission = self.active?;
        if !bag.remove(mission.turn_in_item()?, 1) {
            return None;
        }
        self.completed |= 1 << (mission as u8 - 1);
        self.active = None;
        self.stage = 0;
        self.rank_points = self.rank_points.saturating_add(1);
        Some(mission)
    }

    pub fn hand_in_orcish_axe(&mut self, bag: &mut Bag) -> bool {
        if self.active != Some(Id::SmashTheOrcishScouts) {
            return false;
        }
        self.hand_in(bag) == Some(Id::SmashTheOrcishScouts)
    }

    pub fn validate(self) -> Result<(), String> {
        if self.completed & !0xfff != 0
            || !self.validate_shadow()
            || self.feiyin_used() && !self.completed(Id::Magicite)
            || !self.validate_magicite()
            || (self.active == Some(Id::Magicite) || self.completed(Id::Magicite))
                && !self.completed(Id::AppointmentToJeuno)
            || self.completed & 0b110 != 0 && self.completed & 1 == 0
            || self.completed & 0b100 != 0 && self.completed & 0b10 == 0
            || self.completed(Id::RescueDrill) && !self.completed(Id::SaveTheChildren)
            || self.completed(Id::DavoiReport) && !self.completed(Id::RescueDrill)
            || self.journey_used() && !self.completed(Id::DavoiReport)
            || self.rank_three_used() && !self.completed(Id::JourneyAbroad)
            || (self.active == Some(Id::AppointmentToJeuno)
                || self.completed(Id::AppointmentToJeuno))
                && !self.completed(Id::CrystalSpring)
            || self.crystal_spring_used() && !self.completed(Id::InfiltrateDavoi)
            || self.completed(Id::AppointmentToJeuno) && !self.delkfutt_access
            || self.crystal_repeats > 0 && !self.completed(Id::CrystalSpring)
            || self.journey_route > 2
            || !self.journey_used() && self.journey_route != 0
            || self.completed(Id::JourneyAbroad) && self.journey_route == 0
            || self.active == Some(Id::JourneyAbroad)
                && ((self.stage <= 1) != (self.journey_route == 0))
            || self.active == Some(Id::JourneyAbroad)
                && self.journey_route == 2
                && (5..=6).contains(&self.stage)
            || self.active.is_some_and(|id| {
                self.completed(id)
                    && !matches!(
                        id,
                        Id::DavoiReport | Id::InfiltrateDavoi | Id::CrystalSpring
                    )
            })
            || self.active == Some(Id::RescueDrill)
                && (!self.completed(Id::SaveTheChildren) || !(1..=3).contains(&self.drill_keeper))
            || self.active == Some(Id::DavoiReport) && !self.completed(Id::RescueDrill)
            || self.active != Some(Id::RescueDrill) && self.drill_keeper != 0
            || self.davoi_repeats > 0 && !self.completed(Id::DavoiReport)
            || self.active == Some(Id::BatHunt) && !self.completed(Id::SmashTheOrcishScouts)
            || self.active == Some(Id::SaveTheChildren) && !self.completed(Id::BatHunt)
            || match self.active {
                Some(Id::ShadowLord) => self.stage > 5,
                Some(Id::RuinsOfFeiYin) => self.stage > 4,
                Some(Id::Magicite) => {
                    self.stage > 4
                        || self.stage >= 3 && !self.has_tenshodo_membership()
                        || self.stage == 4
                            && (!self.has_airship_pass() || self.collected_magicites() != 7)
                }
                Some(Id::AppointmentToJeuno) => {
                    self.stage > 4 || self.stage == 4 && !self.delkfutt_access
                }
                Some(Id::CrystalSpring) => {
                    self.stage
                        > if self.completed(Id::CrystalSpring) {
                            0
                        } else {
                            2
                        }
                }
                Some(Id::InfiltrateDavoi) => {
                    self.stage
                        > if self.completed(Id::InfiltrateDavoi) {
                            9
                        } else {
                            2
                        }
                }
                Some(Id::JourneyAbroad) => self.stage > 15,
                Some(Id::RescueDrill) => self.stage > DEAUFRAIN_TOLD,
                Some(Id::DavoiReport) => self.stage > 3,
                Some(Id::SmashTheOrcishScouts) => self.stage > 1,
                Some(Id::BatHunt) => self.stage > 3,
                Some(Id::SaveTheChildren) => {
                    self.stage > 63
                        || self.stage & !1 != 0 && self.stage & 1 == 0
                        || self.stage & RESCUE_WINS != 0 && self.stage & 2 == 0
                        || self.stage & 32 != 0 && self.stage & RESCUE_WINS != RESCUE_WINS
                }
                _ => self.stage != 0,
            }
            || u32::from(self.rank_points)
                < self.completed.count_ones()
                    + u32::from(self.davoi_repeats)
                    + u32::from(self.crystal_repeats)
            || !self.completed(Id::InfiltrateDavoi)
                && u32::from(self.rank_points)
                    != self.completed.count_ones()
                        + u32::from(self.davoi_repeats)
                        + u32::from(self.crystal_repeats)
        {
            return Err("Invalid San d'Oria mission progress".into());
        }
        Ok(())
    }

    pub fn encode(self) -> Vec<u8> {
        let mut out = vec![
            0;
            if self.crystal_spring_used() || self.appointment_used() || self.magicite_used() {
                RECORD_SIZE + crystal_spring::EXTENSION_SIZE
            } else {
                RECORD_SIZE
            }
        ];
        out[..8].copy_from_slice(b"FFXIMISS");
        let schema = if self.shadow_used() {
            11u32
        } else if self.feiyin_used() {
            10u32
        } else if self.magicite_used() {
            9u32
        } else if self.appointment_used() {
            8u32
        } else if self.crystal_spring_used() {
            7u32
        } else if self.rank_three_used() {
            6u32
        } else if self.journey_used() {
            5u32
        } else if self.rank_two_used() {
            4u32
        } else if self.active == Some(Id::SaveTheChildren) || self.completed(Id::SaveTheChildren) {
            3u32
        } else if self.active == Some(Id::BatHunt) || self.completed(Id::BatHunt) {
            2u32
        } else {
            1
        };
        out[8..12].copy_from_slice(&schema.to_le_bytes());
        out[12..16].copy_from_slice(&self.completed.to_le_bytes());
        out[16] = self.active.map_or(0, |id| id as u8);
        out[17] = self.stage;
        out[18..20].copy_from_slice(&self.rank_points.to_le_bytes());
        if self.rank_two_used() {
            out[20] = self.drill_keeper;
            out[21..23].copy_from_slice(&self.davoi_repeats.to_le_bytes());
        }
        out[23] = self.journey_route;
        if self.crystal_spring_used() {
            out[24..26].copy_from_slice(&self.crystal_repeats.to_le_bytes());
        }
        if self.appointment_used() {
            out[26] = u8::from(self.delkfutt_access);
        }
        if self.magicite_used() {
            out[27..29].copy_from_slice(&self.magicite_flags.to_le_bytes());
            out[29] = self.magicites;
        }
        if self.shadow_used() {
            out[30] = self.shadow_flags;
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if ![RECORD_SIZE, RECORD_SIZE + crystal_spring::EXTENSION_SIZE].contains(&bytes.len())
            || &bytes[..8] != b"FFXIMISS"
            || ![
                1u32.to_le_bytes(),
                2u32.to_le_bytes(),
                3u32.to_le_bytes(),
                4u32.to_le_bytes(),
                5u32.to_le_bytes(),
                6u32.to_le_bytes(),
                7u32.to_le_bytes(),
                8u32.to_le_bytes(),
                9u32.to_le_bytes(),
                10u32.to_le_bytes(),
                11u32.to_le_bytes(),
            ]
            .contains(&bytes[8..12].try_into().unwrap())
        {
            return Err("Unknown San d'Oria mission record".into());
        }
        let shadow = bytes[8..12] == 11u32.to_le_bytes();
        let feiyin = shadow || bytes[8..12] == 10u32.to_le_bytes();
        let magicite = feiyin || bytes[8..12] == 9u32.to_le_bytes();
        let appointment = magicite || bytes[8..12] == 8u32.to_le_bytes();
        let crystal = appointment || bytes[8..12] == 7u32.to_le_bytes();
        if crystal != (bytes.len() == RECORD_SIZE + crystal_spring::EXTENSION_SIZE)
            || crystal
                && ((if shadow {
                    bytes[30] > 3 || bytes[31] != 0
                } else if magicite {
                    bytes[30..32] != [0; 2]
                } else {
                    bytes[27..32] != [0; 5]
                }) || if appointment {
                    bytes[26] > 1
                } else {
                    bytes[26] != 0
                })
        {
            return Err("Crystal Spring mission extent/padding mismatch".into());
        }
        let rank_three = crystal || bytes[8..12] == 6u32.to_le_bytes();
        let journey = rank_three || bytes[8..12] == 5u32.to_le_bytes();
        let extended = journey || bytes[8..12] == 4u32.to_le_bytes();
        if (!extended && bytes[20..24] != [0; 4]) || !journey && bytes[23] != 0 {
            return Err("Corrupt San d'Oria mission record".into());
        }
        let progress = Self {
            completed: u32::from_le_bytes(bytes[12..16].try_into().unwrap()),
            active: if bytes[16] == 0 {
                None
            } else {
                Some(Id::decode(bytes[16])?)
            },
            stage: bytes[17],
            rank_points: u16::from_le_bytes(bytes[18..20].try_into().unwrap()),
            drill_keeper: bytes[20],
            davoi_repeats: u16::from_le_bytes(bytes[21..23].try_into().unwrap()),
            journey_route: bytes[23],
            delkfutt_access: appointment && bytes[26] == 1,
            magicite_flags: if magicite {
                u16::from_le_bytes(bytes[27..29].try_into().unwrap())
            } else {
                0
            },
            magicites: if magicite { bytes[29] } else { 0 },
            shadow_flags: if shadow { bytes[30] } else { 0 },
            crystal_repeats: if crystal {
                u16::from_le_bytes(bytes[24..26].try_into().unwrap())
            } else {
                0
            },
        };
        progress.validate()?;
        if shadow != progress.shadow_used() {
            return Err("Shadow Lord progress requires mission schema11".into());
        }
        if feiyin != progress.feiyin_used() {
            return Err("Fei'Yin progress requires mission schema10".into());
        }
        if magicite != progress.magicite_used() {
            return Err("Magicite access requires mission schema9".into());
        }
        if !magicite && appointment != progress.appointment_used() {
            return Err("Appointment/key access requires mission schema8".into());
        }
        if !magicite && !appointment && crystal != progress.crystal_spring_used() {
            return Err("Crystal Spring events require schema7".into());
        }
        if !magicite && !appointment && rank_three != progress.rank_three_used() {
            return Err("Infiltrate Davoi events require schema6".into());
        }
        if !magicite && !appointment && journey != progress.journey_used() {
            return Err("Journey Abroad events require schema5".into());
        }
        if !magicite && !appointment && extended != progress.rank_two_used() {
            return Err("Rank-two mission events require schema4".into());
        }
        if bytes[8..12] == 1u32.to_le_bytes()
            && (progress.completed(Id::BatHunt)
                || progress.active == Some(Id::BatHunt) && progress.stage != 0)
        {
            return Err("Bat Hunt event flags require mission schema2".into());
        }
        if !extended
            && bytes[8..12] != 3u32.to_le_bytes()
            && (progress.completed(Id::SaveTheChildren)
                || progress.active == Some(Id::SaveTheChildren) && progress.stage != 0)
        {
            return Err("Rescue event flags require mission schema3".into());
        }
        Ok(progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank_two_fixture() -> (Progress, Bag, crate::currency::Wallet) {
        let mut p = Progress::default();
        let mut bag = Bag::default();
        let mut wallet = crate::currency::Wallet::default().prepare();
        assert!(p.accept(Id::SmashTheOrcishScouts));
        bag.add(Item::OrcishAxe, 1);
        p.report(&mut bag, &mut wallet).unwrap();
        assert!(p.accept(Id::BatHunt));
        p.visit_tombstone();
        bag.add(Item::OrcishMailScales, 1);
        p.report(&mut bag, &mut wallet).unwrap();
        assert!(p.accept(Id::SaveTheChildren));
        p.visit_arnau();
        p.enter_rescue();
        for id in RESCUE_BOSSES {
            p.rescue_victory(id);
        }
        p.visit_hut();
        p.report(&mut bag, &mut wallet).unwrap();
        (p, bag, wallet)
    }
    #[test]
    fn rescue_drill_requires_briefing_issued_sword_certificate_and_once_only_report() {
        let (mut p, mut bag, mut wallet) = rank_two_fixture();
        assert!(p.accept_with_seed(Id::RescueDrill, 2));
        bag.add(Item::BronzeSword, 1);
        assert!(
            !p.trade_drill_sword(&mut bag),
            "a bought sword cannot skip the knight's issue"
        );
        assert_eq!(p.visit_rank_two(ORDELLE_SCENE, RUILLONT, &mut bag), None);
        // Ruillont answers from the first briefing on, and a save from
        // before the others counted goes on from Vicorpasse's.
        for told in 6..=8 {
            let mut early = p;
            early.stage = told;
            early.validate().unwrap();
            assert!(early
                .visit_rank_two(ORDELLE_SCENE, RUILLONT, &mut bag)
                .is_some());
            assert_eq!(early.stage(), 2);
        }
        assert_eq!(p.visit_rank_two(LATHEINE_SCENE, VICORPASSE, &mut bag), None);
        for (scene, actor, stage) in [
            (LATHEINE_SCENE, SWORD_KEEPERS[2], 6),
            (LATHEINE_SCENE, SWORD_KEEPERS[1], 7),
            (LATHEINE_SCENE, SWORD_KEEPERS[0], 8),
            (LATHEINE_SCENE, VICORPASSE, 1),
            (ORDELLE_SCENE, RUILLONT, 2),
        ] {
            assert_eq!(
                p.visit_rank_two(scene, actor, &mut bag),
                Some(Id::RescueDrill)
            );
            assert_eq!(p.stage(), stage);
            p = Progress::decode(&p.encode()).unwrap();
        }
        assert_eq!(
            p.visit_rank_two(LATHEINE_SCENE, SWORD_KEEPERS[0], &mut bag),
            None
        );
        assert_eq!(
            p.visit_rank_two(LATHEINE_SCENE, SWORD_KEEPERS[2], &mut bag),
            Some(Id::RescueDrill)
        );
        assert_eq!(bag.count(Item::BronzeSword), 2);
        p = Progress::decode(&p.encode()).unwrap();
        assert_eq!(
            p.visit_rank_two(LATHEINE_SCENE, SWORD_KEEPERS[2], &mut bag),
            None
        );
        bag.weapon = Some(Item::BronzeSword);
        assert!(
            p.trade_drill_sword(&mut bag),
            "an unequipped spare copy can be traded"
        );
        assert_eq!(bag.weapon, Some(Item::BronzeSword));
        bag.weapon = None;
        assert_eq!(bag.count(Item::BronzeSword), 1);
        assert!(!p.trade_drill_sword(&mut bag));
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert_eq!(
            p.visit_rank_two(LATHEINE_SCENE, VICORPASSE, &mut bag),
            Some(Id::RescueDrill)
        );
        let before = wallet;
        assert_eq!(p.report(&mut bag, &mut wallet), Some(Id::RescueDrill));
        assert_eq!(wallet, before);
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert_eq!(p.available(), Some(Id::DavoiReport));
        assert_eq!(p.rank(), 2);
        assert_eq!(p.rank_points(), 4);
        let mut old = p.encode();
        old[8..12].copy_from_slice(&3u32.to_le_bytes());
        assert!(Progress::decode(&old).is_err());
    }
    #[test]
    fn davoi_first_report_requires_cathedral_and_repeats_report_once_at_guard() {
        let (mut p, mut bag, mut wallet) = rank_two_fixture();
        p.completed |= 8;
        p.rank_points += 1;
        assert!(p.accept(Id::DavoiReport));
        assert_eq!(p.visit_rank_two(DAVOI_SCENE, LOST_DOCUMENT, &mut bag), None);
        for actor in [ZANTAVIAT, LOST_DOCUMENT, ZANTAVIAT] {
            assert_eq!(
                p.visit_rank_two(DAVOI_SCENE, actor, &mut bag),
                Some(Id::DavoiReport)
            );
            p = Progress::decode(&p.encode()).unwrap();
        }
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert_eq!(
            p.visit_rank_two(NORTHERN_SCENE, PAPAL_CHAMBERS, &mut bag),
            Some(Id::DavoiReport)
        );
        assert_eq!(
            p.visit_rank_two(NORTHERN_SCENE, PAPAL_CHAMBERS, &mut bag),
            None
        );
        assert_eq!(p.davoi_completions(), 1);
        assert_eq!(p.rank_points(), 5);
        assert!(p.accept(Id::DavoiReport));
        for actor in [ZANTAVIAT, LOST_DOCUMENT, ZANTAVIAT] {
            p.visit_rank_two(DAVOI_SCENE, actor, &mut bag).unwrap();
        }
        assert_eq!(p.report(&mut bag, &mut wallet), Some(Id::DavoiReport));
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert_eq!(p.davoi_completions(), 2);
        assert_eq!(p.rank_points(), 6);
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        let mut bad = p.encode();
        bad[20] = 1;
        assert!(Progress::decode(&bad).is_err());
    }

    #[test]
    fn first_nation_mission_requires_accepted_axe_and_turn_in_once() {
        let mut progress = Progress::default();
        let mut bag = Bag::default();
        assert_eq!(progress.available(), Some(Id::SmashTheOrcishScouts));
        assert!(!progress.hand_in_orcish_axe(&mut bag));
        assert!(bag.add(Item::OrcishAxe, 1));
        progress.observe_bag(bag);
        assert_eq!(progress.stage(), 0);
        assert!(progress.accept(Id::SmashTheOrcishScouts));
        progress.observe_bag(bag);
        assert_eq!(progress.stage(), 1);
        assert!(progress.hand_in_orcish_axe(&mut bag));
        assert_eq!(bag.count(Item::OrcishAxe), 0);
        assert!(progress.completed(Id::SmashTheOrcishScouts));
        assert_eq!(progress.available(), Some(Id::BatHunt));
        assert_eq!(progress.rank_points(), 1);
        assert!(!progress.hand_in_orcish_axe(&mut bag));
        assert_eq!(Progress::decode(&progress.encode()).unwrap(), progress);
    }

    #[test]
    fn bat_hunt_records_investigation_and_consumes_scales_exactly_once() {
        let mut progress = Progress::default();
        let mut bag = Bag::default();
        assert!(!progress.accept(Id::BatHunt));
        assert!(!progress.visit_tombstone());
        assert!(progress.accept(Id::SmashTheOrcishScouts));
        bag.add(Item::OrcishAxe, 1);
        assert_eq!(progress.hand_in(&mut bag), Some(Id::SmashTheOrcishScouts));
        let old = progress.encode();
        assert_eq!(&old[8..12], &1u32.to_le_bytes());
        progress = Progress::decode(&old).unwrap();
        assert!(progress.accept(Id::BatHunt));
        assert!(bag.add(Item::OrcishMailScales, 1));
        assert!(!bag.add(Item::OrcishMailScales, 1));
        progress.observe_bag(bag);
        assert_eq!(progress.hand_in(&mut bag), None);
        assert!(progress.visit_tombstone());
        assert!(!progress.visit_tombstone());
        let saved = progress.encode();
        assert_eq!(&saved[8..12], &2u32.to_le_bytes());
        progress = Progress::decode(&saved).unwrap();
        assert_eq!(progress.hand_in(&mut bag), Some(Id::BatHunt));
        assert_eq!(bag.count(Item::OrcishMailScales), 0);
        assert_eq!(progress.rank_points(), 2);
        assert_eq!(progress.available(), Some(Id::SaveTheChildren));
        assert_eq!(progress.hand_in(&mut bag), None);
        let mut wrong_schema = saved;
        wrong_schema[8..12].copy_from_slice(&1u32.to_le_bytes());
        assert!(Progress::decode(&wrong_schema).is_err());
    }

    #[test]
    fn bat_hunt_uses_night_clock_actor_and_area_and_accepts_either_event_order() {
        let mut progress = Progress::default();
        let mut bag = Bag::default();
        progress.accept(Id::SmashTheOrcishScouts);
        bag.add(Item::OrcishAxe, 1);
        progress.hand_in(&mut bag);
        progress.accept(Id::BatHunt);
        assert!(progress.visit_tombstone());
        for (minute, night) in [
            (0, true),
            (359, true),
            (360, false),
            (1079, false),
            (1080, true),
            (1439, true),
        ] {
            let clock = crate::clock::WorldClock::decode(minute * 144).unwrap();
            assert_eq!(
                progress.drop_for_victory(190, TOMB_BATS[0], clock),
                night.then_some(Item::OrcishMailScales)
            );
            assert_eq!(progress.drop_for_victory(101, TOMB_BATS[0], clock), None);
            assert_eq!(
                progress.drop_for_victory(190, ORCISH_FODDER[0], clock),
                None
            );
        }
        bag.add(Item::OrcishMailScales, 1);
        progress.observe_bag(bag);
        assert!(progress.examined_tombstone());
        assert_eq!(progress.hand_in(&mut bag), Some(Id::BatHunt));
    }

    #[test]
    fn rescue_requires_briefing_all_captors_and_hut_before_atomic_rank_reward() {
        let (mut p, mut bag, mut wallet) = (
            Progress::default(),
            Bag::default(),
            crate::currency::Wallet::default().prepare(),
        );
        p.accept(Id::SmashTheOrcishScouts);
        bag.add(Item::OrcishAxe, 1);
        p.hand_in(&mut bag);
        p.accept(Id::BatHunt);
        bag.add(Item::OrcishMailScales, 1);
        p.visit_tombstone();
        p.hand_in(&mut bag);
        p.accept(Id::SaveTheChildren);
        assert!(!p.enter_rescue());
        assert!(p.visit_arnau());
        assert!(!p.visit_hut());
        assert!(p.enter_rescue());
        assert!(!p.enter_rescue());
        p.rescue_victory(RESCUE_BOSSES[0]);
        p.fail_rescue();
        assert_eq!(p.stage(), 1);
        assert!(p.enter_rescue());
        for id in RESCUE_BOSSES {
            assert!(p.rescue_victory(id));
            assert!(!p.rescue_victory(id));
        }
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert!(p.visit_hut());
        let saved = p.encode();
        assert_eq!(&saved[8..12], &3u32.to_le_bytes());
        p = Progress::decode(&saved).unwrap();
        wallet.credit(crate::currency::MAX_GIL - 999);
        let before = (p, bag, wallet);
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        assert_eq!((p, bag, wallet), before);
        wallet.debit(1000);
        assert_eq!(p.report(&mut bag, &mut wallet), Some(Id::SaveTheChildren));
        assert_eq!(p.rank(), 2);
        assert_eq!(p.report(&mut bag, &mut wallet), None);
        let mut bad = saved;
        bad[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert!(Progress::decode(&bad).is_err());
    }

    #[test]
    fn unknown_and_corrupt_mission_state_is_recoverable() {
        let mut bytes = Progress::default().encode();
        bytes[16] = 255;
        assert!(Progress::decode(&bytes).is_err());
        let mut bytes = Progress::default().encode();
        bytes[12] = 1;
        assert!(Progress::decode(&bytes).is_err());
    }
}
