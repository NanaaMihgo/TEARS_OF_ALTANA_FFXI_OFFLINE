//! Ordered rank7 missions, independent of frozen Royal rules.
//! The rank8 checkpoint supplies the full source-bound pack and backed-up
//! population/adoption upgrade; encounter clocks remain area-local.
use super::royal;
pub mod combat;
pub mod secret;
pub mod world;
use crate::{
    area::{Definition, Role},
    currency::Wallet,
};

pub const SOURCE: &str = include_str!("../../content/campaign/rank-seven.txt");
pub const RECORD_SIZE: usize = 64;
pub const BOSTAUNIEUX: u64 = 0x2071f8221c0843b4;
pub const WEST_RONFAURE: u64 = 0xcf4bef0af0fb23d6;
pub const HORLAIS: u64 = 0x252b522bafc04686;
pub const MARAUDER: u32 = 0x010641c9;
// An owned ??? identity assigned explicitly to this authored mission anchor.
// The client name alone does not prove a retail actor/event association.
pub const FIELD_TRIGGER: u32 = 0x010642b5;
pub const SEWER_ATTENDANT: u32 = 0x010a7109;
pub const SEWER_LID: u32 = 0x010a710a;
pub const CIRCLE: u32 = 0x0108b223;
// A single coherent set from the owned arena table, not inferred spawn rows.
pub const ORCS: [u32; 5] = [0x0108b007, 0x0108b008, 0x0108b009, 0x0108b00a, 0x0108b00b];
/// Owned adjacent pet identity; the association with this selected battlefield
/// set is an explicit authored choice supported by the documented DRG pet.
pub const WYVERN: u32 = 0x0108b00c;
pub const MARAUDER_FORMATION: u32 = 8;
pub const SECRET_FORMATION: u32 = 9;
pub const RANK8_GIL: u32 = 60_000;
const TABLET: u8 = 1;

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_RANK_SEVEN 1",
        "mission 1 1 sandoria.prestige.papsque Prestige_of_the_Papsque",
        "mission 2 1 sandoria.secret.weapon The_Secret_Weapon",
        "policy earned-rank7 sequential no-level-grant no-development-grant no-rank-point-grind-offline",
        "policy prestige papal-request field-marauder examine-after-victory tablet papal-return-completes",
        "policy secret garden-briefing guard-orders circle-party all-five-victories guard-report atomic60000gil rank8",
        "policy secret-live-group five-original-claims pet-resolution-before-findings room-return-no-refill deadline108000-offline-approximation",
        "policy failure-reset-partial-defeat field-unclaimed-victory-lost-on-departure battlefield-victory-retained no-repeat-rewards",
    ]) { return Err("Unknown rank 7 mission definitions; preserve save".into()); }
    Ok(())
}
/// Complete, exact checkpoint markers. Population presence alone never enables
/// the mission book: its world and both live controllers must travel together.
pub const PACK_MARKERS: [(&str, &str); 4] = [
    ("rank-seven.rules", SOURCE),
    ("rank-seven-world.rules", world::SOURCE),
    ("rank-seven-combat.rules", combat::SOURCE),
    ("secret-weapon-combat.rules", secret::SOURCE),
];
pub fn validate_pack_definition() -> Result<(), String> {
    validate_definition()?;
    world::validate_definition()?;
    combat::validate_definition()?;
    secret::validate_definition()
}
/// Exact additive mission actors. Existing actors/source bindings remain under
/// Definition::validate_extension; no arbitrary new hostile can use this path.
pub fn validate_population_extension(
    before: &Definition,
    after: &Definition,
) -> Result<(), String> {
    before.validate_extension(after)?;
    let (scene, ordinal, expected): (_, _, Vec<_>) = match before.binding().area_ordinal {
        100 => (
            WEST_RONFAURE,
            100,
            vec![
                (FIELD_TRIGGER, Role::Interactable),
                (MARAUDER, Role::Hostile),
            ],
        ),
        139 => (
            HORLAIS,
            139,
            ORCS.into_iter()
                .chain([WYVERN])
                .map(|id| (id, Role::Hostile))
                .collect(),
        ),
        _ => {
            return Err("Rank 7 expansion is limited to Ronfaure and Horlais; preserve save".into())
        }
    };
    if before.binding().scene != scene
        || after.binding().area_ordinal != ordinal
        || expected.iter().any(|(id, role)| {
            before.actor(*id).is_some() || after.actor(*id).is_none_or(|a| a.role != *role)
        })
        || after
            .actors()
            .iter()
            .any(|a| before.actor(a.id).is_none() && !expected.contains(&(a.id, a.role)))
    {
        return Err("Rank 7 expansion requires its exact new mission actors; preserve save".into());
    }
    crate::enemies::builtin()?.validate_area(after)
}
/// Population dependencies only. The host must additionally validate the walking
/// route, the one-way ledge, clear admissions and complete encounter definitions.
pub fn available_in(areas: &[Definition]) -> Result<bool, String> {
    if !areas.iter().any(|a| {
        a.binding().area_ordinal == 167
            || a.actor(MARAUDER).is_some()
            || ORCS.iter().any(|id| a.actor(*id).is_some())
            || a.actor(WYVERN).is_some()
    }) {
        return Ok(false);
    }
    validate_definition()?;
    if !royal::available_in(areas)? {
        return Err("Rank 7 missions require the complete Royal pack".into());
    }
    for (ordinal, scene) in [
        (100, WEST_RONFAURE),
        (167, BOSTAUNIEUX),
        (139, HORLAIS),
        (231, super::NORTHERN_SCENE),
        (233, super::journey::CHATEAU),
        (230, crate::campaign::SOUTHERN_SAN_DORIA),
    ] {
        let matching = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == ordinal)
            .collect::<Vec<_>>();
        if matching.len() != 1 || matching[0].binding().scene != scene {
            return Err(format!(
                "Rank 7 missions require verified route area{ordinal}"
            ));
        }
    }
    let mut actors = vec![
        (100, FIELD_TRIGGER, Role::Interactable),
        (100, MARAUDER, Role::Hostile),
        (167, SEWER_ATTENDANT, Role::Interactable),
        (167, SEWER_LID, Role::Interactable),
        (231, super::PAPAL_CHAMBERS, Role::Interactable),
        (233, royal::GARDENER, Role::Interactable),
        (230, super::ENDRACION, Role::Interactable),
        (139, CIRCLE, Role::Interactable),
    ];
    actors.extend(ORCS.map(|id| (139, id, Role::Hostile)));
    actors.push((139, WYVERN, Role::Hostile));
    for (ordinal, id, role) in actors {
        if !areas.iter().any(|a| {
            a.binding().area_ordinal == ordinal
                && a.actor(id).is_some_and(|actor| actor.role == role)
        }) {
            return Err(format!(
                "Rank 7 missions require actor{id:#010x} in area{ordinal}"
            ));
        }
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mission {
    PrestigeOfThePapsque = 1,
    TheSecretWeapon = 2,
}
impl Mission {
    pub fn label(self) -> &'static str {
        match self {
            Self::PrestigeOfThePapsque => "Prestige of the Papsque",
            Self::TheSecretWeapon => "The Secret Weapon",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::PrestigeOfThePapsque => "sandoria.prestige.papsque",
            Self::TheSecretWeapon => "sandoria.secret.weapon",
        }
    }
    fn decode(n: u8) -> Result<Self, String> {
        match n {
            1 => Ok(Self::PrestigeOfThePapsque),
            2 => Ok(Self::TheSecretWeapon),
            _ => Err("Unknown rank7 mission".into()),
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
    pub fn active(self) -> Option<Mission> {
        self.active
    }
    pub fn stage(self) -> u8 {
        self.stage
    }
    pub fn defeated(self) -> u8 {
        self.defeated
    }
    pub fn has_tablet(self) -> bool {
        self.keys & TABLET != 0
    }
    pub fn completed(self, m: Mission) -> bool {
        self.completed & (1 << (m as u8 - 1)) != 0
    }
    pub fn rank(self, earlier: u8) -> u8 {
        if self.completed(Mission::TheSecretWeapon) {
            earlier.max(8)
        } else {
            earlier
        }
    }
    pub fn earned_rank_points(self) -> u16 {
        self.completed.count_ones() as u16
    }
    pub fn adopt(&mut self, royal: royal::Progress, complete: bool) -> Result<bool, String> {
        if !royal.enabled() || !complete {
            return Err(
                "Rank 7 missions require Royal adoption and their complete world pack".into(),
            );
        }
        if self.enabled {
            self.validate()?;
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unrecognized rank 7 mission predecessor; preserve save".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn available(self, royal: royal::Progress, earlier: super::Progress) -> Option<Mission> {
        if !self.enabled
            || self.active.is_some()
            || royal.active().is_some()
            || !royal.completed(royal::Mission::RanperresFinalRest)
            || earlier.active().is_some()
            || royal.validate_previous(earlier).is_err()
        {
            return None;
        }
        if !self.completed(Mission::PrestigeOfThePapsque) {
            Some(Mission::PrestigeOfThePapsque)
        } else if !self.completed(Mission::TheSecretWeapon) {
            Some(Mission::TheSecretWeapon)
        } else {
            None
        }
    }
    pub fn accept(
        &mut self,
        mission: Mission,
        royal: royal::Progress,
        earlier: super::Progress,
    ) -> bool {
        if self.available(royal, earlier) != Some(mission) {
            return false;
        }
        self.active = Some(mission);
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
    pub fn objective(self) -> &'static str {
        use Mission::*;
        match (self.active, self.stage) {
            (Some(PrestigeOfThePapsque), 0) => "At the Northern San d'Oria cathedral, examine Door:Papal Chambers near Arnau.",
            (Some(PrestigeOfThePapsque), 1) => "Walk through Chateau d'Oraguille and Bostaunieux Oubliette to the West Ronfaure ledge; examine ??? when prepared.",
            (Some(PrestigeOfThePapsque), 2) => "Defeat Marauder Dvogzog. Be prepared for Hundred Fists.",
            (Some(PrestigeOfThePapsque), 3) => "Examine the ledge ??? again to recover the Ancient San d'Orian tablet.",
            (Some(PrestigeOfThePapsque), 4) => "Return the Ancient San d'Orian tablet to the Papal Chambers.",
            (Some(TheSecretWeapon), 0) => "Visit the royal garden in Chateau d'Oraguille for the mission briefing.",
            (Some(TheSecretWeapon), 1) => "Return to Endracion for the battlefield orders.",
            (Some(TheSecretWeapon), 2) => "Walk to Horlais Peak and select The Secret Weapon at the Burning Circle. Prepare your companions.",
            (Some(TheSecretWeapon), 3) => "Defeat all three Orcs, both warmachines and the summoned wyvern in the battlefield.",
            (Some(TheSecretWeapon), _) => "Report the battlefield findings to Endracion for Rank 8 and 60,000 gil.",
            _ => "No active rank 7 assignment. Speak to Endracion after Ranperre's Final Rest.",
        }
    }
    /// Original readable staging. These pages do not grant stages or rewards;
    /// the authority must separately validate the nearby service interaction.
    pub fn pages(self, ordinal: u16, actor: u32, wallet: Wallet) -> Option<Vec<String>> {
        if !self.enabled
            || !match ordinal {
                230 => actor == super::ENDRACION,
                231 => actor == super::PAPAL_CHAMBERS,
                233 => actor == royal::GARDENER,
                100 => actor == FIELD_TRIGGER,
                167 => [SEWER_ATTENDANT, SEWER_LID].contains(&actor),
                139 => actor == CIRCLE,
                _ => false,
            }
        {
            return None;
        }
        let line = match (self.active, self.stage, ordinal, actor) {
            (_, _, 167, _) => "The sewers lead out to an isolated West Ronfaure ledge. Once outside, the drop leads back to the field; return to the city by its ordinary gate.",
            (Some(Mission::PrestigeOfThePapsque), 1, 231, _) => "A tablet belonging to the cathedral must be recovered. The trail leads through the castle's oubliette to West Ronfaure. Prepare your party before disturbing the hidden cache.",
            (Some(Mission::PrestigeOfThePapsque), 3, 100, _) => "The Orc has fallen. Examine the cache again to recover the cathedral's tablet.",
            (Some(Mission::PrestigeOfThePapsque), 4, 100, _) => "You recovered the Ancient San d'Orian tablet. Bring it to the Papal Chambers in the cathedral.",
            (None, _, 231, _) if self.completed(Mission::PrestigeOfThePapsque) => "The tablet has been returned to the cathedral. Speak to the mission guard when you are ready for your next assignment.",
            (Some(Mission::TheSecretWeapon), 0, 230, _) => "Before receiving your next orders, attend the briefing in the royal garden.",
            (Some(Mission::TheSecretWeapon), 2, 139, _) => "The Orcs are preparing a secret weapon. This battlefield requires a party to overcome three Orcs and two warmachines. Admission does not restore your resources.",
            (Some(Mission::TheSecretWeapon), 4, 139, _) => "The Orc force is defeated. Leave the battlefield and report to Endracion.",
            _ => self.objective(),
        };
        let mut pages = vec![line.to_owned()];
        if line != self.objective() {
            pages.push(self.objective().into());
        }
        if self.has_tablet() {
            pages.push("Mission key item: Ancient San d'Orian tablet".into());
        }
        if ordinal == 230
            && self.active == Some(Mission::TheSecretWeapon)
            && self.stage == 4
            && wallet.gil() > crate::currency::MAX_GIL - RANK8_GIL
        {
            pages.push("No room for the 60,000 gil reward. Spend some gil before reporting; your earned victory remains ready.".into());
        }
        Some(pages)
    }
    /// This trusted adapter receives only the authority's validated nearby actor.
    /// Opening a page twice or calling it in a different area never skips a step.
    pub fn visit(&mut self, ordinal: u16, actor: u32, wallet: &mut Wallet) -> bool {
        use Mission::*;
        match (self.active, self.stage, ordinal, actor) {
            (Some(PrestigeOfThePapsque), 0, 231, super::PAPAL_CHAMBERS) => self.stage = 1,
            (Some(PrestigeOfThePapsque), 3, 100, FIELD_TRIGGER) => {
                self.keys = TABLET;
                self.stage = 4;
            }
            (Some(PrestigeOfThePapsque), 4, 231, super::PAPAL_CHAMBERS) => {
                self.finish(PrestigeOfThePapsque)
            }
            (Some(TheSecretWeapon), 1, 230, super::ENDRACION) => self.stage = 2,
            (Some(TheSecretWeapon), 4, 230, super::ENDRACION) => {
                let mut paid = *wallet;
                if !paid.credit(RANK8_GIL) {
                    return false;
                }
                self.finish(TheSecretWeapon);
                *wallet = paid;
            }
            _ => return false,
        }
        true
    }
    pub fn garden_event(&mut self) -> bool {
        if self.active != Some(Mission::TheSecretWeapon) || self.stage != 0 {
            return false;
        }
        self.stage = 1;
        true
    }
    fn finish(&mut self, mission: Mission) {
        self.completed |= 1 << (mission as u8 - 1);
        self.active = None;
        self.stage = 0;
        self.defeated = 0;
        self.keys = 0;
    }
    pub fn battle_ready(self, ordinal: u16, actor: u32) -> bool {
        matches!(
            (self.active, self.stage, ordinal, actor),
            (Some(Mission::PrestigeOfThePapsque), 1, 100, FIELD_TRIGGER)
                | (Some(Mission::TheSecretWeapon), 2, 139, CIRCLE)
        )
    }
    pub fn enter_battle(&mut self, ordinal: u16, actor: u32) -> bool {
        if !self.battle_ready(ordinal, actor) {
            return false;
        }
        self.stage += 1;
        self.defeated = 0;
        true
    }
    /// Only an attributed Won round is allowed to call this host adapter.
    pub fn victory(&mut self, ordinal: u16, actor: u32) -> bool {
        match (self.active, self.stage, ordinal, actor) {
            (Some(Mission::PrestigeOfThePapsque), 2, 100, MARAUDER) => {
                self.defeated = 1;
                self.stage = 3;
            }
            (Some(Mission::TheSecretWeapon), 3, 139, actor) => {
                let Some(i) = ORCS.iter().position(|id| *id == actor) else {
                    return false;
                };
                let bit = 1 << i;
                if self.defeated & bit != 0 {
                    return false;
                }
                self.defeated |= bit;
            }
            _ => return false,
        }
        true
    }
    /// Only the live host's complete Won group may produce battlefield findings.
    /// The five original claims alone cannot bypass a still-fighting DRG pet.
    /// Requiring its resolution is an explicit offline encounter rule.
    pub fn battlefield_victory(
        &mut self,
        group: crate::battle_group::Group,
        primary: Option<crate::practice::Round>,
    ) -> bool {
        if self.active != Some(Mission::TheSecretWeapon)
            || self.stage != 3
            || self.defeated != 31
            || group.formation_id() != Some(SECRET_FORMATION)
        {
            return false;
        }
        let rounds = group.rounds(primary);
        if !ORCS.into_iter().chain([WYVERN]).all(|id| {
            rounds
                .iter()
                .flatten()
                .any(|r| r.opponent.npc_id() == id && r.outcome == crate::practice::Outcome::Won)
        }) {
            return false;
        }
        self.stage = 4;
        true
    }
    pub fn fail_battle(&mut self) -> bool {
        match (self.active, self.stage) {
            (Some(Mission::PrestigeOfThePapsque), 2) => self.stage = 1,
            (Some(Mission::TheSecretWeapon), 3) => self.stage = 2,
            _ => return false,
        }
        self.defeated = 0;
        true
    }
    /// A field victory is not the tablet: zoning or leaving the ledge before
    /// examination requires another fight. Earned battlefield findings persist.
    pub fn depart_scene(&mut self, scene: u64) -> bool {
        if scene == WEST_RONFAURE && self.active == Some(Mission::PrestigeOfThePapsque) {
            if self.stage == 2 {
                return self.fail_battle();
            }
            return self.leave_ledge();
        }
        if scene == HORLAIS && self.active == Some(Mission::TheSecretWeapon) {
            return self.fail_battle();
        }
        false
    }
    pub fn leave_ledge(&mut self) -> bool {
        if self.active != Some(Mission::PrestigeOfThePapsque) || self.stage != 3 {
            return false;
        }
        self.stage = 1;
        self.defeated = 0;
        true
    }
    pub fn validate(self) -> Result<(), String> {
        use Mission::*;
        if !self.enabled && self != Self::default()
            || self.completed & !3 != 0
            || self.keys & !TABLET != 0
            || self.completed(TheSecretWeapon) && !self.completed(PrestigeOfThePapsque)
            || self.active.is_some_and(|m| self.completed(m))
            || self.active == Some(TheSecretWeapon) && !self.completed(PrestigeOfThePapsque)
            || self.has_tablet() != (self.active == Some(PrestigeOfThePapsque) && self.stage == 4)
            || match self.active {
                Some(PrestigeOfThePapsque) => {
                    self.stage > 4 || self.defeated != u8::from(self.stage >= 3)
                }
                Some(TheSecretWeapon) => {
                    self.stage > 4
                        || self.defeated & !31 != 0
                        || self.stage < 3 && self.defeated != 0
                        || self.stage == 4 && self.defeated != 31
                }
                None => self.stage != 0 || self.defeated != 0 || self.keys != 0,
            }
        {
            return Err("Invalid rank 7 mission progress; preserve save".into());
        }
        Ok(())
    }
    pub fn validate_battle(
        self,
        group: crate::battle_group::Group,
        primary: Option<crate::practice::Round>,
        scene: u64,
    ) -> Result<(), String> {
        let expected = match (self.active, self.stage) {
            (Some(Mission::PrestigeOfThePapsque), 2) => Some((MARAUDER_FORMATION, WEST_RONFAURE)),
            (Some(Mission::TheSecretWeapon), 3) => Some((SECRET_FORMATION, HORLAIS)),
            _ => None,
        };
        let active = group.active()
            && matches!(
                group.formation_id(),
                Some(MARAUDER_FORMATION | SECRET_FORMATION)
            );
        if expected.is_some() != active
            || expected.is_some_and(|(id, s)| scene != s || group.formation_id() != Some(id))
        {
            return Err("Rank 7 mission/battle context mismatch; preserve save".into());
        }
        if expected.is_some_and(|(id, _)| id == SECRET_FORMATION) {
            let defeated = group
                .rounds(primary)
                .into_iter()
                .flatten()
                .filter(|r| r.outcome == crate::practice::Outcome::Won)
                .fold(0u8, |mask, r| {
                    mask | ORCS
                        .iter()
                        .position(|id| *id == r.opponent.npc_id())
                        .map_or(0, |i| 1 << i)
                });
            if defeated != self.defeated {
                return Err(
                    "Rank 7 battlefield claims differ from actual rounds; preserve save".into(),
                );
            }
        }
        Ok(())
    }
    pub fn validate_previous(
        self,
        royal: royal::Progress,
        earlier: super::Progress,
    ) -> Result<(), String> {
        self.validate()?;
        royal.validate_previous(earlier)?;
        if self.enabled && !royal.enabled()
            || (self.active.is_some() || self.completed != 0)
                && (!royal.completed(royal::Mission::RanperresFinalRest)
                    || royal.active().is_some()
                    || earlier.active().is_some())
        {
            return Err("Rank 7 missions require earned Ranperre completion and no earlier active assignment".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut out = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(out);
        }
        out[..4].copy_from_slice(b"R8M1");
        out[4..8].copy_from_slice(&1u32.to_le_bytes());
        out[8..16].copy_from_slice(&identity().to_le_bytes());
        out[16] = self.completed;
        out[17] = self.active.map_or(0, |m| m as u8);
        out[18] = self.stage;
        out[19] = self.defeated;
        out[20] = self.keys;
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown rank 7 mission extent; preserve save".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"R8M1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[21..].iter().any(|b| *b != 0)
        {
            return Err("Unknown rank 7 mission revision/identity/padding; preserve save".into());
        }
        let out = Self {
            enabled: true,
            completed: bytes[16],
            active: if bytes[17] == 0 {
                None
            } else {
                Some(Mission::decode(bytes[17])?)
            },
            stage: bytes[18],
            defeated: bytes[19],
            keys: bytes[20],
        };
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn history() -> (royal::Progress, super::super::Progress) {
        let mut b = [0; 32];
        b[..8].copy_from_slice(b"FFXIMISS");
        b[8..12].copy_from_slice(&11u32.to_le_bytes());
        b[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
        b[18..20].copy_from_slice(&12u16.to_le_bytes());
        b[23] = 1;
        b[26] = 1;
        b[27..29].copy_from_slice(&1663u16.to_le_bytes());
        b[29] = 7;
        b[30] = 3;
        let earlier = super::super::Progress::decode(&b).unwrap();
        let mut b = [0; 64];
        b[..4].copy_from_slice(b"RYL1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&royal::identity().to_le_bytes());
        b[16] = 3;
        b[20] = 2;
        let royal = royal::Progress::decode(&b).unwrap();
        royal.validate_previous(earlier).unwrap();
        (royal, earlier)
    }
    fn resume(p: Progress) -> Progress {
        let (royal, earlier) = history();
        p.validate_previous(royal, earlier).unwrap();
        let next = Progress::decode(&p.encode().unwrap()).unwrap();
        assert_eq!(p, next);
        next
    }
    fn prestige() -> Progress {
        let (royal, earlier) = history();
        let mut p = Progress::default();
        p.adopt(royal, true).unwrap();
        assert!(p.accept(Mission::PrestigeOfThePapsque, royal, earlier));
        p
    }
    fn secret() -> Progress {
        let (royal, earlier) = history();
        let mut p = prestige();
        let mut w = Wallet::default().prepare();
        assert!(p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        assert!(p.enter_battle(100, FIELD_TRIGGER));
        assert!(p.victory(100, MARAUDER));
        assert!(p.visit(100, FIELD_TRIGGER, &mut w));
        assert!(p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        assert!(p.accept(Mission::TheSecretWeapon, royal, earlier));
        assert!(!p.enter_battle(139, CIRCLE));
        assert!(!p.visit(230, super::super::ENDRACION, &mut w));
        assert!(p.garden_event());
        assert!(!p.garden_event());
        assert!(!p.enter_battle(139, CIRCLE));
        assert!(p.visit(230, super::super::ENDRACION, &mut w));
        p
    }
    fn won_battle(p: &mut Progress) {
        let c = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let f = crate::battle_group::builtin()
            .unwrap()
            .current(SECRET_FORMATION)
            .unwrap();
        let mut primary =
            crate::practice::Round::for_career(crate::practice::Opponent::Area(ORCS[0]), 100, c)
                .unwrap();
        let mut group = crate::battle_group::Group::begin(f, primary, c).unwrap();
        for mut r in group.rounds(Some(primary)).into_iter().flatten() {
            r.enemy_hp = 0;
            r.finish(crate::practice::Outcome::Won);
            if r.opponent == primary.opponent {
                primary = r;
            } else {
                group.update_enemy(r);
            }
        }
        assert!(p.battlefield_victory(group, Some(primary)));
        assert!(!p.battlefield_victory(group, Some(primary)));
    }
    #[test]
    fn earned_dependencies_and_recoverable_unknown_records() {
        validate_definition().unwrap();
        assert!(!available_in(&[]).unwrap());
        let partial_pet = Definition::new_with_spawn(
            crate::area::Binding {
                scene: HORLAIS,
                area_ordinal: 139,
                entity_slot: 6859,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: WYVERN,
                source_row: 1,
                name: "Orc's Wyvern".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            glam::Vec3::X * 2.,
        )
        .unwrap();
        assert!(
            available_in(&[partial_pet]).is_err(),
            "A lone new pet must not look like an unrelated legacy catalog"
        );
        let (royal, earlier) = history();
        let mut p = Progress::default();
        assert!(p.adopt(royal, false).is_err());
        assert!(p.adopt(royal::Progress::default(), true).is_err());
        assert!(!p.accept(Mission::PrestigeOfThePapsque, royal, earlier));
        assert!(p.adopt(royal, true).unwrap());
        let before = p;
        assert!(!p.adopt(royal, true).unwrap());
        assert_eq!(p, before);
        assert!(!p.accept(Mission::TheSecretWeapon, royal, earlier));
        assert!(!p.accept(
            Mission::PrestigeOfThePapsque,
            royal,
            super::super::Progress::default()
        ));
        let original = p.encode().unwrap();
        for offset in [0, 4, 8, 16, 17, 18, 19, 20, 21, 63] {
            let mut bad = original;
            bad[offset] ^= 0x80;
            assert!(Progress::decode(&bad).is_err(), "offset{offset}");
        }
        assert_eq!(Progress::decode(&[0; 64]).unwrap(), Progress::default());
        assert!(Progress::decode(&original[..63]).is_err());
    }
    #[test]
    fn field_victory_tablet_examination_and_papal_return_cannot_be_skipped() {
        let mut p = resume(prestige());
        let mut w = Wallet::default().prepare();
        assert!(!p.garden_event());
        assert!(!p.victory(100, MARAUDER));
        assert!(!p.visit(100, FIELD_TRIGGER, &mut w));
        assert!(!p.visit(233, super::super::PAPAL_CHAMBERS, &mut w));
        assert!(p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        p = resume(p);
        assert!(!p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        assert!(p.enter_battle(100, FIELD_TRIGGER));
        p = resume(p);
        assert!(!p.enter_battle(100, FIELD_TRIGGER));
        assert!(!p.victory(100, MARAUDER + 1));
        assert!(p.victory(100, MARAUDER));
        p = resume(p);
        assert!(!p.fail_battle());
        assert!(!p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        assert!(p.visit(100, FIELD_TRIGGER, &mut w));
        p = resume(p);
        assert!(p.has_tablet());
        assert!(!p.visit(100, FIELD_TRIGGER, &mut w));
        assert!(p.visit(231, super::super::PAPAL_CHAMBERS, &mut w));
        p = resume(p);
        assert!(!p.has_tablet());
        assert!(!p.garden_event());
        assert!(!p.visit(230, super::super::ENDRACION, &mut w));
        p = resume(p);
        assert_eq!(p.rank(7), 7);
        assert_eq!(w.gil(), 0);
        assert!(p.completed(Mission::PrestigeOfThePapsque));
    }
    #[test]
    fn failure_resets_partial_claims_but_five_real_distinct_wins_are_required() {
        let mut field = prestige();
        let mut w = Wallet::default().prepare();
        field.visit(231, super::super::PAPAL_CHAMBERS, &mut w);
        assert!(field.enter_battle(100, FIELD_TRIGGER));
        assert!(field.fail_battle());
        assert_eq!(resume(field).stage(), 1);
        let mut p = resume(secret());
        assert!(!p.enter_battle(144, CIRCLE));
        assert!(p.enter_battle(139, CIRCLE));
        assert!(p.victory(139, ORCS[0]));
        p = resume(p);
        assert!(!p.victory(139, ORCS[0]));
        assert!(!p.victory(100, ORCS[1]));
        assert!(p.fail_battle());
        p = resume(p);
        assert_eq!(p.defeated(), 0);
        assert_eq!(p.stage(), 2);
        assert!(p.enter_battle(139, CIRCLE));
        for (n, id) in ORCS.into_iter().enumerate() {
            assert!(p.victory(139, id));
            p = resume(p);
            assert!(!p.visit(230, super::super::ENDRACION, &mut w));
            if n == 4 {
                assert_eq!(p.stage(), 3);
            }
        }
        won_battle(&mut p);
        assert!(p.visit(230, super::super::ENDRACION, &mut w));
        assert_eq!(p.rank(7), 8);
        assert_eq!(w.gil(), RANK8_GIL);
        let paid = (p, w);
        assert!(!p.visit(230, super::super::ENDRACION, &mut w));
        assert!(!p.enter_battle(139, CIRCLE));
        assert!(!p.victory(139, ORCS[4]));
        assert_eq!((p, w), paid);
        let (royal, earlier) = history();
        assert_eq!(p.available(royal, earlier), None);
    }
    #[test]
    fn full_wallet_keeps_earned_victory_ready_for_exactly_one_later_claim() {
        let mut p = secret();
        assert!(p.enter_battle(139, CIRCLE));
        for id in ORCS {
            assert!(p.victory(139, id));
        }
        won_battle(&mut p);
        p = resume(p);
        let mut w = Wallet::default().prepare();
        assert!(w.credit(crate::currency::MAX_GIL));
        let before = (p, w);
        assert!(!p.visit(230, super::super::ENDRACION, &mut w));
        assert_eq!((p, w), before);
        assert!(!p.fail_battle());
        assert_eq!(p.rank(7), 7);
        let mut empty = Wallet::default().prepare();
        assert!(p.visit(230, super::super::ENDRACION, &mut empty));
        assert_eq!(empty.gil(), RANK8_GIL);
        assert_eq!(resume(p).rank(7), 8);
    }
    #[test]
    fn leaving_unclaimed_cache_loses_field_victory_but_not_tablet_or_battlefield_findings() {
        let mut p = prestige();
        let mut w = Wallet::default().prepare();
        p.visit(231, super::super::PAPAL_CHAMBERS, &mut w);
        assert!(p.enter_battle(100, FIELD_TRIGGER));
        assert!(p.victory(100, MARAUDER));
        assert!(!p.depart_scene(HORLAIS));
        assert!(p.leave_ledge());
        p = resume(p);
        assert_eq!(p.stage(), 1);
        assert!(!p.visit(100, FIELD_TRIGGER, &mut w));
        assert!(p.enter_battle(100, FIELD_TRIGGER));
        assert!(p.victory(100, MARAUDER));
        assert!(p.depart_scene(WEST_RONFAURE));
        assert!(p.enter_battle(100, FIELD_TRIGGER));
        assert!(p.victory(100, MARAUDER));
        assert!(p.visit(100, FIELD_TRIGGER, &mut w));
        assert!(!p.depart_scene(WEST_RONFAURE));
        assert!(resume(p).has_tablet());
        let mut p = secret();
        assert!(p.enter_battle(139, CIRCLE));
        assert!(p.victory(139, ORCS[0]));
        assert!(p.depart_scene(HORLAIS));
        p = resume(p);
        assert_eq!(p.stage(), 2);
        assert_eq!(p.defeated(), 0);
        assert!(p.enter_battle(139, CIRCLE));
        for id in ORCS {
            assert!(p.victory(139, id));
        }
        won_battle(&mut p);
        assert!(!p.depart_scene(HORLAIS));
        assert_eq!(resume(p).stage(), 4);
    }
    /// re781: 7-1 and 7-2 name their owned events once
    /// (`sandoria_events::later::rank_seven`), the guard reminds with 1041
    /// before the garden, and a fresh acceptance withdraws.
    #[test]
    fn rank_seven_steps_name_their_owned_events() {
        use crate::sandoria_events::later;
        let (royal, earlier) = history();
        let mut p = prestige();
        assert!(p.withdraw(Mission::PrestigeOfThePapsque));
        assert!(p.accept(Mission::PrestigeOfThePapsque, royal, earlier));
        let mut w = Wallet::default().prepare();
        let mut seen = Vec::new();
        macro_rules! go {
            ($actor:expr, $change:expr) => {{
                let before = p;
                assert!($change);
                seen.push(later::rank_seven(before, p, $actor).map(|c| (c.zone, c.event)));
            }};
        }
        let papal = super::super::PAPAL_CHAMBERS;
        go!(papal, p.visit(231, papal, &mut w));
        assert!(!p.withdraw(Mission::PrestigeOfThePapsque));
        go!(FIELD_TRIGGER, p.enter_battle(100, FIELD_TRIGGER));
        go!(MARAUDER, p.victory(100, MARAUDER));
        go!(FIELD_TRIGGER, p.visit(100, FIELD_TRIGGER, &mut w));
        go!(papal, p.visit(231, papal, &mut w));
        assert!(p.accept(Mission::TheSecretWeapon, royal, earlier));
        assert_eq!(later::reminder(p).map(|c| c.event), Some(1041));
        go!(royal::GARDENER, p.garden_event());
        assert_eq!(later::reminder(p), None);
        let guard = super::super::ENDRACION;
        go!(guard, p.visit(230, guard, &mut w));
        go!(CIRCLE, p.enter_battle(139, CIRCLE));
        for id in ORCS {
            go!(id, p.victory(139, id));
        }
        won_battle(&mut p);
        let before = p;
        assert!(p.visit(230, guard, &mut w));
        let report = later::rank_seven(before, p, guard).unwrap();
        assert_eq!(report.params[2], crate::sandoria_events::CRYSTAL_DOWSER);
        seen.push(Some((report.zone, report.event)));
        let named: Vec<_> = seen.into_iter().flatten().collect();
        assert_eq!(named, [(231, 7), (231, 8), (233, 0), (230, 1043)]);
    }
}
