//! Rank6 mission rules. Not exposed until the complete source-bound world pack
//! and backed-up save adoption are integrated. No player command grants stages.
//! Three-skeleton requirement and120s deciphering are explicit offline adaptations.
use crate::currency::Wallet;
pub const SOURCE: &str = include_str!("../../content/campaign/royal-missions.txt");
pub const RECORD_SIZE: usize = 64;
pub const DREAMROSE: u32 = 0x0107d21c;
pub const SABOTENDER: u32 = 0x0107d1b5;
pub const STONE_DOOR: u32 = 0x010be1da;
pub const TOMB: u32 = 0x010be1db;
pub const SKELETONS: [u32; 3] = [0x010be1ba, 0x010be1bb, 0x010be1bc];
pub const DECIPHER_TICKS: u16 = 7200;
pub const ZERUHN: u64 = 0x3f10e1c170026209;
pub const KORROLOKA: u64 = 0x60e8270e1e1b2b82;
pub const EAST_ALTEPA: u64 = 0x873dd61f09a8cfc1;
pub const WEST_ALTEPA: u64 = 0xa9ba97063f31e164;
pub const GARDENER: u32 = 0x010e900e;
pub const LASTHENES: u32 = 0x010ac054;
pub const ROSE_FORMATION: u32 = 6;
pub const TOMB_FORMATION: u32 = 7;
// Authored threshold placements checked against the owned H-8 chamber floor.
pub const TOMB_INNER_ENTRY: glam::Vec3 = glam::Vec3::new(-92., -9., 60.);
pub const TOMB_OUTER_ENTRY: glam::Vec3 = glam::Vec3::new(-73.5, -7.5, 60.);
pub fn service_arrivals(scene: u64, actor: u32) -> Vec<glam::Vec3> {
    if scene == super::TOMB_SCENE && actor == STONE_DOOR {
        vec![TOMB_INNER_ENTRY, TOMB_OUTER_ENTRY]
    } else {
        vec![]
    }
}

/// The route's areas (ordinal, scene); the first four introduce the pack.
const ROUTE: [(u16, u64); 8] = [
    (172, ZERUHN),
    (173, KORROLOKA),
    (114, EAST_ALTEPA),
    (125, WEST_ALTEPA),
    (234, 0xb719ea50f241525e),
    (233, super::journey::CHATEAU),
    (190, super::TOMB_SCENE),
    (230, crate::campaign::SOUTHERN_SAN_DORIA),
];
/// The area ordinals [`available_in`] requires.
pub const AREAS: [u16; 8] = {
    let mut areas = [0; 8];
    let mut i = 0;
    while i < 8 {
        areas[i] = ROUTE[i].0;
        i += 1;
    }
    areas
};

/// The host separately validates walking connections and local clearance.
/// A partial pack fails before progress can be created or adopted.
pub fn available_in(areas: &[crate::area::Definition]) -> Result<bool, String> {
    use crate::area::Role;
    let route = ROUTE;
    if !areas.iter().any(|a| {
        route[..4]
            .iter()
            .any(|(id, _)| *id == a.binding().area_ordinal)
    }) {
        return Ok(false);
    }
    for (ordinal, scene) in route {
        if areas
            .iter()
            .filter(|a| a.binding().area_ordinal == ordinal)
            .count()
            != 1
            || areas
                .iter()
                .find(|a| a.binding().area_ordinal == ordinal)
                .is_none_or(|a| a.binding().scene != scene)
        {
            return Err(format!(
                "Royal missions require complete source-bound route area {ordinal}"
            ));
        }
    }
    let mut actors = vec![
        (172, LASTHENES, Role::Interactable),
        (125, DREAMROSE, Role::Interactable),
        (125, SABOTENDER, Role::Hostile),
        (233, super::journey::HALVER, Role::Interactable),
        (233, super::rank_three::PRINCE_DOOR, Role::Interactable),
        (233, super::shadow_lord::GREAT_HALL[0], Role::Interactable),
        (233, GARDENER, Role::Interactable),
        (230, super::ENDRACION, Role::Interactable),
        (190, STONE_DOOR, Role::Interactable),
        (190, TOMB, Role::Interactable),
    ];
    actors.extend(SKELETONS.map(|id| (190, id, Role::Hostile)));
    for (ordinal, id, role) in actors {
        if !areas.iter().any(|a| {
            a.binding().area_ordinal == ordinal && a.actor(id).is_some_and(|r| r.role == role)
        }) {
            return Err(format!(
                "Royal missions require actor {id:#010x} in area {ordinal}"
            ));
        }
    }
    Ok(true)
}

const ROSE: u8 = 1;
const PAPER: u8 = 2;
const BOOK: u8 = 4;
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mission {
    LeautesLastWishes = 1,
    RanperresFinalRest = 2,
}
impl Mission {
    pub fn label(self) -> &'static str {
        match self {
            Self::LeautesLastWishes => "Leaute's Last Wishes",
            Self::RanperresFinalRest => "Ranperre's Final Rest",
        }
    }
    fn decode(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::LeautesLastWishes),
            2 => Ok(Self::RanperresFinalRest),
            _ => Err("Unknown royal mission".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    enabled: bool,
    completed: u8,
    active: Option<Mission>,
    stage: u8,
    defeated: u8,
    keys: u8,
    wait: u16,
}
impl Progress {
    /// Every key item of these missions held (tests of the held list).
    #[cfg(test)]
    pub(crate) fn with_every_key() -> Self {
        Self {
            keys: !0,
            ..Self::default()
        }
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    /// Capability must come from complete content validation, never mere area count.
    pub fn adopt(&mut self, control_book: bool, content_complete: bool) -> Result<bool, String> {
        if !control_book || !content_complete {
            return Err(
                "Royal missions need control-magic adoption and the complete route/actor pack"
                    .into(),
            );
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unrecognized royal predecessor; preserve save".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn active(self) -> Option<Mission> {
        self.active
    }
    pub fn stage(self) -> u8 {
        self.stage
    }
    pub fn wait(self) -> u16 {
        self.wait
    }
    pub fn completed(self, m: Mission) -> bool {
        self.completed & (1 << (m as u8 - 1)) != 0
    }
    pub fn rank(self, previous: u8) -> u8 {
        if self.completed(Mission::RanperresFinalRest) {
            7
        } else {
            previous
        }
    }
    pub fn earned_rank_points(self) -> u16 {
        self.completed.count_ones() as u16
    }
    pub fn available(self, previous: super::Progress) -> Option<Mission> {
        if !self.enabled
            || self.active.is_some()
            || previous.rank() < 6
            || previous.active().is_some()
        {
            None
        } else if !self.completed(Mission::LeautesLastWishes) {
            Some(Mission::LeautesLastWishes)
        } else if !self.completed(Mission::RanperresFinalRest) {
            Some(Mission::RanperresFinalRest)
        } else {
            None
        }
    }
    pub fn accept(&mut self, m: Mission, previous: super::Progress) -> bool {
        if self.available(previous) != Some(m) {
            return false;
        }
        self.active = Some(m);
        self.stage = 0;
        true
    }
    /// re781: withdraw an acceptance nothing has advanced yet (the owned
    /// mission list ended on another answer, `sandoria_events`).
    pub fn withdraw(&mut self, m: Mission) -> bool {
        if self.active != Some(m) || self.stage != 0 || self.defeated != 0 {
            return false;
        }
        self.active = None;
        true
    }
    pub fn keys(self) -> Vec<&'static str> {
        [
            (ROSE, "Dreamrose"),
            (PAPER, "Piece of paper"),
            (BOOK, "Ancient San d'Orian book"),
        ]
        .into_iter()
        .filter_map(|(bit, name)| (self.keys & bit != 0).then_some(name))
        .collect()
    }
    /// Original readable staging; actor identities are source bound by the pack.
    pub fn pages(
        self,
        ordinal: u16,
        actor: u32,
        previous: super::Progress,
        wallet: Wallet,
    ) -> Option<Vec<String>> {
        if ordinal == 172 && actor == LASTHENES {
            return Some(vec!["The eastern passage leads back to Bastok Mines. Follow the western mine passages down to Korroloka Tunnel, cross to Eastern Altepa, then continue west to the desert oasis.".into()]);
        }
        if previous.rank() < 6 || previous.active().is_some() {
            return None;
        }
        let supported = match ordinal {
            230 => actor == super::ENDRACION,
            233 => [
                super::journey::HALVER,
                super::rank_three::PRINCE_DOOR,
                super::shadow_lord::GREAT_HALL[0],
                GARDENER,
            ]
            .contains(&actor),
            172 => actor == LASTHENES,
            125 => actor == DREAMROSE,
            190 => [STONE_DOOR, TOMB].contains(&actor),
            _ => false,
        };
        if !supported {
            return None;
        }
        if !self.enabled {
            return Some(vec!["Your next royal assignment requires this character's mission upgrade. Close the game and use the Royal mission launcher's upgrade command, then return to Endracion. Your earned progress will be preserved.".into()]);
        }
        let title = self
            .active
            .map_or_else(|| "Royal missions".into(), |m| m.label().to_owned());
        let narrative = match (ordinal, actor, self.active, self.stage) {
            (233, super::journey::HALVER, Some(Mission::LeautesLastWishes), 1) => Some("His Majesty has a request concerning the late Queen Leaute. Please enter the Great Hall."),
            (233, a, Some(Mission::LeautesLastWishes), 2) if a == super::shadow_lord::GREAT_HALL[0] => Some("The king asks you to bring back a Dreamrose in remembrance of Queen Leaute. Speak with Halver before setting out."),
            (233, super::journey::HALVER, Some(Mission::LeautesLastWishes), 3) => Some("Seek the Dreamrose beside Revelation Rock in the Western Altepa oasis. Prepare your companions for the creature guarding it."),
            (233, super::journey::HALVER, Some(Mission::LeautesLastWishes), 7) => Some("You have brought the Dreamrose safely home. Visit Chalvatot at the garden to conclude the queen's remembrance."),
            (233, GARDENER, None, _) if self.completed(Mission::LeautesLastWishes) => Some("The royal family remembers Queen Leaute in the garden. You have been entrusted with a Piece of paper. Keep it safe, and return to the mission guard when you are ready."),
            (233, super::rank_three::PRINCE_DOOR, Some(Mission::RanperresFinalRest), 1) => Some("Prince Trion asks you to investigate King Ranperre's resting place. The Heavy Stone Door in the tomb conceals the way forward."),
            (190, TOMB, Some(Mission::RanperresFinalRest), 5) => Some("An ancient San d'Orian book lies within the resting chamber. Its writing may hold the answers Trion seeks. Bring it to the mission guard for deciphering."),
            (230, super::ENDRACION, Some(Mission::RanperresFinalRest), 6) => Some("Our scholars will decipher this book. Give them time to work, then take their findings to Prince Trion."),
            _ => None,
        };
        let mut pages = narrative.into_iter().map(str::to_owned).collect::<Vec<_>>();
        pages.push(format!("{title}: {}", self.objective()));
        if ordinal == 172 && actor == LASTHENES {
            pages.push("The passage through Zeruhn reaches Korroloka Tunnel. Cross the tunnel to Eastern Altepa, then continue west to the desert oasis.".into());
        }
        if ordinal == 190 && actor == STONE_DOOR {
            pages.push("Defeat all three corrupted guardians before proceeding. Examine the door after victory, then the inner Tombstone. This offline encounter uses the full group rather than the optional despawn method.".into());
        }
        if self.active == Some(Mission::RanperresFinalRest)
            && self.stage == 8
            && wallet.gil() > crate::currency::MAX_GIL - 40000
        {
            pages.push("No room for the 40,000 gil reward. Spend some gil before reporting; your mission remains ready.".into());
        }
        let keys = self.keys();
        if !keys.is_empty() {
            pages.push(format!("Mission key items: {}", keys.join(", ")));
        }
        Some(pages)
    }
    pub fn objective(self) -> &'static str {
        match (self.active,self.stage) {
            (Some(Mission::LeautesLastWishes),0)=>"Speak with Halver in Chateau d'Oraguille.",
            (Some(Mission::LeautesLastWishes),1)=>"Examine Door:Great Hall for the king's request.",
            (Some(Mission::LeautesLastWishes),2)=>"Speak with Halver again before departing for Altepa.",
            (Some(Mission::LeautesLastWishes),3)=>"Walk Bastok Mines -> Zeruhn -> Korroloka -> Eastern Altepa -> Western Altepa. Examine Dreamrose at the oasis and prepare for Sabotender Enamorado.",
            (Some(Mission::LeautesLastWishes),4)=>"Defeat Sabotender Enamorado with your party, then inspect Dreamrose.",
            (Some(Mission::LeautesLastWishes),5)=>"Examine Dreamrose after the victory to collect the flower.",
            (Some(Mission::LeautesLastWishes),6)=>"Return the Dreamrose to Halver in Chateau d'Oraguille.",
            (Some(Mission::LeautesLastWishes),_)=>"Visit Chalvatot in the royal garden to conclude the remembrance of Queen Leaute.",
            (Some(Mission::RanperresFinalRest),0)=>"Examine Prince Trion's room in Chateau d'Oraguille.",
            (Some(Mission::RanperresFinalRest),1)=>"Examine the Heavy Stone Door in King Ranperre's Tomb. Prepare for three corrupted skeletons.",
            (Some(Mission::RanperresFinalRest),2)=>"Defeat Corrupted Yorgos, Soffeil and Ulbrig. This offline battle requires all three.",
            (Some(Mission::RanperresFinalRest),3)=>"Examine the Heavy Stone Door again to enter the tomb chamber.",
            (Some(Mission::RanperresFinalRest),4)=>"Examine the inner Tombstone to obtain the Ancient San d'Orian book.",
            (Some(Mission::RanperresFinalRest),5)=>"Return the Ancient San d'Orian book to Endracion for deciphering.",
            (Some(Mission::RanperresFinalRest),6) if self.wait>0=>"The scholars are deciphering the book. Close dialogue and allow 120 seconds of unpaused play, then visit Prince Trion.",
            (Some(Mission::RanperresFinalRest),6)=>"The book is deciphered. Visit Prince Trion's room.",
            (Some(Mission::RanperresFinalRest),7)=>"Return to the Heavy Stone Door in King Ranperre's Tomb for the final revelation.",
            (Some(Mission::RanperresFinalRest),_)=>"Report to Endracion for Rank 7 and 40,000 gil.",
            _=>"No active royal mission. Ask a San d'Oria gate guard for the next one.",
        }
    }
    /// Ordinal and actor must be obtained from the authority's validated active
    /// population and nearby conversation. Garden is a separate bounded event.
    pub fn visit(&mut self, ordinal: u16, actor: u32, wallet: &mut Wallet) -> bool {
        use Mission::*;
        match (self.active, self.stage, ordinal, actor) {
            (Some(LeautesLastWishes), 0, 233, super::journey::HALVER) => self.stage = 1,
            (Some(LeautesLastWishes), 1, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                self.stage = 2
            }
            (Some(LeautesLastWishes), 2, 233, super::journey::HALVER) => self.stage = 3,
            (Some(LeautesLastWishes), 5, 125, DREAMROSE) => {
                self.keys |= ROSE;
                self.stage = 6;
            }
            (Some(LeautesLastWishes), 6, 233, super::journey::HALVER) => {
                self.keys &= !ROSE;
                self.stage = 7;
            }
            (Some(RanperresFinalRest), 0, 233, super::rank_three::PRINCE_DOOR) => self.stage = 1,
            (Some(RanperresFinalRest), 3, 190, STONE_DOOR) => self.stage = 4,
            (Some(RanperresFinalRest), 4, 190, TOMB) => {
                self.keys |= BOOK;
                self.stage = 5;
            }
            (Some(RanperresFinalRest), 5, 230, super::ENDRACION) => {
                self.keys &= !BOOK;
                self.stage = 6;
                self.wait = DECIPHER_TICKS;
            }
            (Some(RanperresFinalRest), 6, 233, super::rank_three::PRINCE_DOOR)
                if self.wait == 0 =>
            {
                self.stage = 7
            }
            (Some(RanperresFinalRest), 7, 190, STONE_DOOR) => self.stage = 8,
            (Some(RanperresFinalRest), 8, 230, super::ENDRACION) => {
                let mut next = *wallet;
                if !next.credit(40000) {
                    return false;
                }
                self.finish(RanperresFinalRest);
                *wallet = next;
            }
            _ => return false,
        }
        true
    }
    fn finish(&mut self, m: Mission) {
        self.completed |= 1 << (m as u8 - 1);
        self.active = None;
        self.stage = 0;
        self.defeated = 0;
        self.wait = 0;
    }
    pub fn garden_event(&mut self) -> bool {
        if self.active != Some(Mission::LeautesLastWishes) || self.stage != 7 {
            return false;
        }
        self.keys |= PAPER;
        self.finish(Mission::LeautesLastWishes);
        true
    }
    pub fn battle_ready(self, ordinal: u16, actor: u32) -> bool {
        matches!(
            (self.active, self.stage, ordinal, actor),
            (Some(Mission::LeautesLastWishes), 2 | 3, 125, DREAMROSE)
                | (Some(Mission::RanperresFinalRest), 1, 190, STONE_DOOR)
        )
    }
    pub fn enter_battle(&mut self, ordinal: u16, actor: u32) -> bool {
        if !self.battle_ready(ordinal, actor) {
            return false;
        }
        // Halver's words before the Dreamrose (stage 3) may be left out.
        self.stage = match self.active {
            Some(Mission::LeautesLastWishes) => 4,
            _ => self.stage + 1,
        };
        self.defeated = 0;
        true
    }
    pub fn victory(&mut self, ordinal: u16, actor: u32) -> bool {
        match (self.active, self.stage, ordinal, actor) {
            (Some(Mission::LeautesLastWishes), 4, 125, SABOTENDER) => {
                self.stage = 5;
                true
            }
            (Some(Mission::RanperresFinalRest), 2, 190, a) => {
                let Some(i) = SKELETONS.iter().position(|id| *id == a) else {
                    return false;
                };
                let mask = 1 << i;
                if self.defeated & mask != 0 {
                    return false;
                }
                self.defeated |= mask;
                if self.defeated == 7 {
                    self.stage = 3
                }
                true
            }
            _ => false,
        }
    }
    pub fn fail_battle(&mut self) -> bool {
        match (self.active, self.stage) {
            (Some(Mission::LeautesLastWishes), 4) => self.stage = 3,
            (Some(Mission::RanperresFinalRest), 2) => self.stage = 1,
            _ => return false,
        }
        self.defeated = 0;
        true
    }
    pub fn advance_tick(&mut self) {
        if self.active == Some(Mission::RanperresFinalRest) && self.stage == 6 {
            self.wait = self.wait.saturating_sub(1);
        }
    }
    pub fn validate(self) -> Result<(), String> {
        use Mission::*;
        let rose = self.active == Some(LeautesLastWishes) && self.stage == 6;
        let book = self.active == Some(RanperresFinalRest) && self.stage == 5;
        if !self.enabled && self != Self::default()
            || self.completed & !3 != 0
            || self.keys & !7 != 0
            || self.completed(RanperresFinalRest) && !self.completed(LeautesLastWishes)
            || (self.keys & ROSE != 0) != rose
            || (self.keys & BOOK != 0) != book
            || (self.keys & PAPER != 0) != self.completed(LeautesLastWishes)
            || self.active.is_some_and(|m| self.completed(m))
            || self.active == Some(RanperresFinalRest) && !self.completed(LeautesLastWishes)
            || self.wait > DECIPHER_TICKS
            || self.wait > 0 && !(self.active == Some(RanperresFinalRest) && self.stage == 6)
            || match self.active {
                Some(LeautesLastWishes) => self.stage > 7 || self.defeated != 0,
                Some(RanperresFinalRest) => {
                    self.stage > 8
                        || self.defeated > 7
                        || self.stage < 2 && self.defeated != 0
                        || self.stage == 2 && self.defeated == 7
                        || self.stage > 2 && self.defeated != 7
                }
                None => self.stage != 0 || self.defeated != 0 || self.wait != 0,
            }
        {
            return Err("Invalid royal mission progress; preserve save".into());
        }
        Ok(())
    }
    pub fn tomb_passage_open(self) -> bool {
        self.enabled
            && (self.completed(Mission::RanperresFinalRest)
                || self.active == Some(Mission::RanperresFinalRest) && self.stage >= 4)
    }
    /// The inner latch permits return even while a quest is being deciphered.
    pub fn passage_blocker(self, scene: u64, destination: glam::Vec3) -> Option<&'static str> {
        (scene == super::TOMB_SCENE
            && destination.distance(TOMB_INNER_ENTRY) < 1.
            && !self.tomb_passage_open())
        .then_some("Defeat the three guardians, then examine the Heavy Stone Door before entering.")
    }
    pub fn service_destination(
        self,
        scene: u64,
        actor: u32,
    ) -> Option<Result<glam::Vec3, &'static str>> {
        if scene != super::TOMB_SCENE || actor != STONE_DOOR {
            return None;
        }
        Some(
            self.passage_blocker(scene, TOMB_INNER_ENTRY)
                .map_or(Ok(TOMB_INNER_ENTRY), Err),
        )
    }
    pub fn entry_blocker(self, ordinal: u16, actor: u32) -> Option<&'static str> {
        let mut probe = self;
        (!probe.enter_battle(ordinal, actor)).then_some(self.objective())
    }
    pub fn validate_battle(
        self,
        group: crate::battle_group::Group,
        primary: Option<crate::practice::Round>,
        scene: u64,
    ) -> Result<(), String> {
        let expected = match (self.active, self.stage) {
            (Some(Mission::LeautesLastWishes), 4) => Some((ROSE_FORMATION, WEST_ALTEPA)),
            (Some(Mission::RanperresFinalRest), 2) => Some((TOMB_FORMATION, super::TOMB_SCENE)),
            _ => None,
        };
        let royal =
            group.active() && matches!(group.formation_id(), Some(ROSE_FORMATION | TOMB_FORMATION));
        if expected.is_some() != royal
            || expected.is_some_and(|(id, s)| scene != s || group.formation_id() != Some(id))
        {
            return Err("Royal mission/battle context mismatch; preserve save".into());
        }
        if expected.is_some_and(|(id, _)| id == TOMB_FORMATION) {
            let defeated = group
                .rounds(primary)
                .into_iter()
                .flatten()
                .filter(|r| r.outcome == crate::practice::Outcome::Won)
                .fold(0u8, |mask, r| {
                    mask | SKELETONS
                        .iter()
                        .position(|id| *id == r.opponent.npc_id())
                        .map_or(0, |i| 1 << i)
                });
            if defeated != self.defeated {
                return Err(
                    "Royal skeleton claims differ from saved battle outcomes; preserve save".into(),
                );
            }
        }
        Ok(())
    }
    pub fn validate_previous(self, previous: super::Progress) -> Result<(), String> {
        self.validate()?;
        if (self.active.is_some() || self.completed != 0) && previous.rank() < 6 {
            return Err("Royal missions require the earned Shadow Lord epilogue".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"RYL1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.completed;
        b[17] = self.active.map_or(0, |m| m as u8);
        b[18] = self.stage;
        b[19] = self.defeated;
        b[20] = self.keys;
        b[22..24].copy_from_slice(&self.wait.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown royal mission extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"RYL1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[21] != 0
            || b[24..].iter().any(|v| *v != 0)
        {
            return Err("Unknown royal mission revision/identity/padding; preserve save".into());
        }
        let p = Self {
            enabled: true,
            completed: b[16],
            active: if b[17] == 0 {
                None
            } else {
                Some(Mission::decode(b[17])?)
            },
            stage: b[18],
            defeated: b[19],
            keys: b[20],
            wait: u16::from_le_bytes(b[22..24].try_into().unwrap()),
        };
        p.validate()?;
        Ok(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn previous() -> super::super::Progress {
        let mut b = vec![0; 32];
        b[..8].copy_from_slice(b"FFXIMISS");
        b[8..12].copy_from_slice(&11u32.to_le_bytes());
        b[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
        b[18..20].copy_from_slice(&12u16.to_le_bytes());
        b[23] = 1;
        b[26] = 1;
        b[27..29].copy_from_slice(&1663u16.to_le_bytes());
        b[29] = 7;
        b[30] = 3;
        super::super::Progress::decode(&b).unwrap()
    }
    fn roundtrip(p: Progress) -> Progress {
        let q = Progress::decode(&p.encode().unwrap()).unwrap();
        assert_eq!(p, q);
        q
    }
    #[test]
    fn earned_prerequisite_ordered_flower_victory_and_garden_are_required() {
        let mut p = Progress::default();
        assert!(!p.accept(Mission::LeautesLastWishes, previous()));
        assert!(p.adopt(false, true).is_err());
        assert!(p.adopt(true, false).is_err());
        p.adopt(true, true).unwrap();
        assert!(!p.accept(
            Mission::LeautesLastWishes,
            super::super::Progress::default()
        ));
        assert!(p.accept(Mission::LeautesLastWishes, previous()));
        let mut w = Wallet::default().prepare();
        assert!(!p.garden_event());
        assert!(!p.victory(125, SABOTENDER));
        assert!(!p.visit(233, super::super::shadow_lord::GREAT_HALL[0], &mut w));
        for actor in [
            super::super::journey::HALVER,
            super::super::shadow_lord::GREAT_HALL[0],
            super::super::journey::HALVER,
        ] {
            assert!(p.visit(233, actor, &mut w));
            p = roundtrip(p);
        }
        assert!(!p.visit(125, DREAMROSE, &mut w));
        assert!(p.enter_battle(125, DREAMROSE));
        assert!(p.fail_battle());
        assert!(p.enter_battle(125, DREAMROSE));
        assert!(!p.victory(190, SABOTENDER));
        assert!(p.victory(125, SABOTENDER));
        p = roundtrip(p);
        assert!(p.visit(125, DREAMROSE, &mut w));
        assert_eq!(p.keys(), vec!["Dreamrose"]);
        assert!(p.visit(233, super::super::journey::HALVER, &mut w));
        assert!(p.garden_event());
        assert!(!p.garden_event());
        assert_eq!(p.keys(), vec!["Piece of paper"]);
        assert_eq!(w.gil(), 0);
        p.validate_previous(previous()).unwrap();
        roundtrip(p);
    }
    #[test]
    fn skeleton_partial_retry_saved_wait_and_once_only_atomic_rank_reward() {
        let mut p = Progress {
            enabled: true,
            completed: 1,
            keys: PAPER,
            ..Progress::default()
        };
        let mut w = Wallet::default().prepare();
        assert!(p.accept(Mission::RanperresFinalRest, previous()));
        assert!(p.visit(233, super::super::rank_three::PRINCE_DOOR, &mut w));
        assert!(p.enter_battle(190, STONE_DOOR));
        assert!(p.victory(190, SKELETONS[0]));
        assert!(!p.victory(190, SKELETONS[0]));
        p = roundtrip(p);
        assert!(p.fail_battle());
        assert_eq!(p.defeated, 0);
        assert!(p.enter_battle(190, STONE_DOOR));
        for id in SKELETONS {
            assert!(p.victory(190, id));
            p = roundtrip(p);
        }
        assert!(p.visit(190, STONE_DOOR, &mut w));
        assert!(p.visit(190, TOMB, &mut w));
        assert!(p.visit(230, super::super::ENDRACION, &mut w));
        assert_eq!(p.wait(), 7200);
        assert!(!p.visit(233, super::super::rank_three::PRINCE_DOOR, &mut w));
        for _ in 0..37 {
            p.advance_tick()
        }
        p = roundtrip(p);
        assert_eq!(p.wait(), 7163);
        for _ in 0..7163 {
            p.advance_tick()
        }
        assert!(p.visit(233, super::super::rank_three::PRINCE_DOOR, &mut w));
        assert!(p.visit(190, STONE_DOOR, &mut w));
        let mut full = w.encode();
        full[16..20].copy_from_slice(&crate::currency::MAX_GIL.to_le_bytes());
        let mut full = Wallet::decode(&full).unwrap();
        let before = p;
        assert!(!p.visit(230, super::super::ENDRACION, &mut full));
        assert_eq!(p, before);
        assert!(p.visit(230, super::super::ENDRACION, &mut w));
        assert_eq!(p.rank(6), 7);
        assert_eq!(w.gil(), 40000);
        assert!(!p.visit(230, super::super::ENDRACION, &mut w));
        assert_eq!(w.gil(), 40000);
        assert_eq!(p.earned_rank_points(), 2);
        roundtrip(p);
    }
    #[test]
    fn saved_partial_claims_must_match_actual_skeleton_outcomes() {
        let mut p = Progress {
            enabled: true,
            completed: 1,
            keys: PAPER,
            ..Progress::default()
        };
        p.accept(Mission::RanperresFinalRest, previous());
        p.visit(
            233,
            super::super::rank_three::PRINCE_DOOR,
            &mut Wallet::default().prepare(),
        );
        p.enter_battle(190, STONE_DOOR);
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = crate::battle_group::builtin()
            .unwrap()
            .current(TOMB_FORMATION)
            .unwrap();
        let r = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(f.members[0]),
            100,
            c,
        )
        .unwrap();
        let g = crate::battle_group::Group::begin(f, r, c).unwrap();
        p.validate_battle(g, Some(r), super::super::TOMB_SCENE)
            .unwrap();
        assert!(p.victory(190, SKELETONS[1]));
        assert!(p
            .validate_battle(g, Some(r), super::super::TOMB_SCENE)
            .is_err());
    }
    #[test]
    fn tomb_door_requires_won_guardians_and_inspection_but_return_is_always_available() {
        let scene = super::super::TOMB_SCENE;
        let mut p = Progress {
            enabled: true,
            completed: 1,
            keys: PAPER,
            ..Progress::default()
        };
        assert!(p.passage_blocker(scene, TOMB_INNER_ENTRY).is_some());
        assert!(p.passage_blocker(scene, TOMB_OUTER_ENTRY).is_none());
        assert!(p.service_destination(scene, STONE_DOOR).unwrap().is_err());
        p.accept(Mission::RanperresFinalRest, previous());
        let mut wallet = Wallet::default().prepare();
        p.visit(233, super::super::rank_three::PRINCE_DOOR, &mut wallet);
        p.enter_battle(190, STONE_DOOR);
        for id in SKELETONS {
            p.victory(190, id);
        }
        assert!(!p.tomb_passage_open(), "inspect the door after the victory");
        assert!(p.visit(190, STONE_DOOR, &mut wallet));
        assert!(p.tomb_passage_open());
        assert_eq!(
            p.service_destination(scene, STONE_DOOR),
            Some(Ok(TOMB_INNER_ENTRY))
        );
        let resumed = roundtrip(p);
        assert!(resumed.tomb_passage_open());
        assert!(resumed.service_destination(scene, TOMB).is_none());
        assert!(resumed.service_destination(42, STONE_DOOR).is_none());
    }
    #[test]
    fn keyed_record_rejects_unknown_content_padding_and_impossible_stage() {
        let mut p = Progress::default();
        p.adopt(true, true).unwrap();
        let b = p.encode().unwrap();
        assert_eq!(Progress::decode(&[0; 64]).unwrap(), Progress::default());
        for at in [0, 4, 8, 17, 18, 19, 20, 21, 22, 24, 63] {
            let mut bad = b;
            bad[at] ^= 128;
            assert!(Progress::decode(&bad).is_err(), "offset {at}");
        }
        assert!(Progress::decode(&b[..63]).is_err());
    }
    /// re781: each 6-1 and 6-2 transition names its owned event once
    /// (`sandoria_events::later::royal`); fights, the rose's pickup, the
    /// passage and the wait name none. A fresh acceptance withdraws.
    #[test]
    fn royal_steps_name_their_owned_events() {
        use crate::sandoria_events::later;
        let mut p = Progress::default();
        p.adopt(true, true).unwrap();
        let mut w = Wallet::default().prepare();
        let mut seen = Vec::new();
        macro_rules! go {
            ($actor:expr, $change:expr) => {{
                let before = p;
                assert!($change);
                seen.push(later::royal(before, p, $actor).map(|c| (c.zone, c.event, c.params)));
            }};
        }
        assert!(p.accept(Mission::LeautesLastWishes, previous()));
        let accepted = p;
        assert!(p.withdraw(Mission::LeautesLastWishes));
        assert_eq!(p.available(previous()), Some(Mission::LeautesLastWishes));
        p = accepted;
        let hall = super::super::shadow_lord::GREAT_HALL[0];
        let halver = super::super::journey::HALVER;
        go!(halver, p.visit(233, halver, &mut w));
        go!(hall, p.visit(233, hall, &mut w));
        go!(halver, p.visit(233, halver, &mut w));
        assert!(!p.withdraw(Mission::LeautesLastWishes));
        go!(DREAMROSE, p.enter_battle(125, DREAMROSE));
        go!(SABOTENDER, p.victory(125, SABOTENDER));
        go!(DREAMROSE, p.visit(125, DREAMROSE, &mut w));
        go!(halver, p.visit(233, halver, &mut w));
        go!(GARDENER, p.garden_event());
        assert!(p.accept(Mission::RanperresFinalRest, previous()));
        let door = super::super::rank_three::PRINCE_DOOR;
        go!(door, p.visit(233, door, &mut w));
        go!(STONE_DOOR, p.enter_battle(190, STONE_DOOR));
        for id in SKELETONS {
            go!(id, p.victory(190, id));
        }
        go!(STONE_DOOR, p.visit(190, STONE_DOOR, &mut w));
        go!(TOMB, p.visit(190, TOMB, &mut w));
        go!(
            super::super::ENDRACION,
            p.visit(230, super::super::ENDRACION, &mut w)
        );
        for _ in 0..DECIPHER_TICKS {
            p.advance_tick()
        }
        go!(door, p.visit(233, door, &mut w));
        go!(STONE_DOOR, p.visit(190, STONE_DOOR, &mut w));
        go!(
            super::super::ENDRACION,
            p.visit(230, super::super::ENDRACION, &mut w)
        );
        let named: Vec<_> = seen.iter().flatten().map(|(z, e, _)| (*z, *e)).collect();
        assert_eq!(
            named,
            [
                (233, 25),
                (233, 87),
                (233, 24),
                (233, 22),
                (233, 111),
                (233, 81),
                (190, 8),
                (230, 1035),
                (233, 21),
                (190, 5),
                (230, 1033),
            ]
        );
        // The dreamrose and the book are named through their parameters.
        let params = |e| seen.iter().flatten().find(|c| c.1 == e).unwrap().2;
        assert_eq!(params(24)[2], crate::sandoria_events::DREAMROSE);
        assert_eq!(params(8)[7], crate::sandoria_events::BOOK);
        let listed = crate::sandoria_events::scenes();
        assert!(named
            .iter()
            .all(|(z, e)| listed.iter().any(|(lz, le, _)| (lz, le) == (z, e))));
    }
}
