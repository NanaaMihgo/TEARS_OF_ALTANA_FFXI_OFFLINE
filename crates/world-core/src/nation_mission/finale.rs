//! San d'Oria 8-1 through 9-2 progress rules. The Lightbringer and rank-ten
//! chapters are runtime-gated by their complete catalog markers; a private
//! candidate can enable them after structural validation. No packet or
//! development command can grant stages through this module.
pub mod fountain;
pub mod lightbringer;
pub mod rank_ten;
pub mod world;
use super::{journey, rank_seven as prior};
use crate::{
    currency::Wallet,
    inventory::{Bag, Item},
    storage::Storage,
};
pub const SOURCE: &str = include_str!("../../content/campaign/nation-finale.txt");
pub const RECORD_SIZE: usize = 128;
pub const TRION_MAX_HP: u16 = 3000;
pub const TRION_DEFENSE: u16 = 25;
pub const FOUNTAIN: u32 = 0x010d021e;
pub const SEA_MONKS: [u32; 2] = [0x010d0001, 0x010d0002];
pub const GUARDIAN: u32 = 0x0109f00e;
pub const NIOS: [u32; 2] = [0x0109f00f, 0x0109f010];
pub const RAHAL: u32 = 0x010e9008;
pub const PRELATE_SUPPLIER: u32 = 0x0109f0c0;
// These owned anonymous/door identities are explicit authored event assignments;
// names alone do not establish retail event association or map coordinates.
pub const GUARDIAN_DOOR: u32 = 0x0109f1ae;
pub const PRELATE_DOOR: u32 = 0x0109f1d0;
pub const FRAGMENTS: [u32; 3] = [0x0109f1a1, 0x0109f1a2, 0x0109f1a3];
pub const NIO_TRIGGER: u32 = 0x0109f1a4;
/// The Granite Door (`_4fv`) before the Nio's room, where the ??? stands.
pub const NIO_DOOR: u32 = 0x0109f1e8;
const NIO_DOOR_Z: f32 = -146.26;
pub const TITAN_TRIGGER: u32 = 0x01080027;
pub const GARUDA_TRIGGER: u32 = 0x01070136;
pub const ISLAND_TRIGGER: u32 = 0x010691f0;
pub const BIRDS: [u32; 2] = [0x01069191, 0x01069192];
pub const CIRCLE: u32 = 0x010ce252;
pub const TRION: u32 = 0x010ce25b;
pub const FIRST_ORCS: [u32; 11] = [
    0x010ce019, 0x010ce01a, 0x010ce01b, 0x010ce01c, 0x010ce01d, 0x010ce01e, 0x010ce01f, 0x010ce020,
    0x010ce021, 0x010ce022, 0x010ce023,
];
pub const COMMANDERS: [u32; 3] = [0x010ce016, 0x010ce017, 0x010ce018];
const DROPS: u16 = 1;
const DOWSER: u16 = 2;
const BROKEN: u16 = 4 | 8 | 16;
const TITAN: u16 = 32;
const GARUDA: u16 = 64;
const LEVIATHAN: u16 = 128;
const FIGURES: u16 = TITAN | GARUDA | LEVIATHAN;
const GUARDIAN_PASS: u16 = 256;
const PRELATE_PASS: u16 = 512;
const MAX_UTC: u64 = 253_402_300_799;
/// Required actor roles are authored, while every identity is checked against
/// the owned area-name resource. This list also binds the saved revision.
pub fn required_actors() -> Vec<(u16, u32, crate::area::Role)> {
    use crate::area::Role::{Hostile, Interactable};
    let mut actors = vec![
        (208, FOUNTAIN, Interactable),
        (159, GUARDIAN, Hostile),
        (159, PRELATE_SUPPLIER, Hostile),
        (159, GUARDIAN_DOOR, Interactable),
        (159, PRELATE_DOOR, Interactable),
        (159, NIO_TRIGGER, Interactable),
        (233, RAHAL, Interactable),
        (233, journey::HALVER, Interactable),
        (233, super::shadow_lord::GREAT_HALL[0], Interactable),
        (128, TITAN_TRIGGER, Interactable),
        (112, GARUDA_TRIGGER, Interactable),
        (105, ISLAND_TRIGGER, Interactable),
        (206, CIRCLE, Interactable),
        (206, TRION, Interactable),
        (190, super::royal::STONE_DOOR, Interactable),
        (230, super::ENDRACION, Interactable),
    ];
    actors.extend(SEA_MONKS.map(|id| (208, id, Hostile)));
    actors.extend(NIOS.map(|id| (159, id, Hostile)));
    actors.extend(FRAGMENTS.map(|id| (159, id, Interactable)));
    actors.extend(BIRDS.map(|id| (105, id, Hostile)));
    actors.extend(FIRST_ORCS.map(|id| (206, id, Hostile)));
    actors.extend(COMMANDERS.map(|id| (206, id, Hostile)));
    actors
}
fn identity_bytes() -> Vec<u8> {
    let mut b = SOURCE.as_bytes().to_vec();
    for (ordinal, id, role) in required_actors() {
        b.extend_from_slice(&ordinal.to_le_bytes());
        b.extend_from_slice(&id.to_le_bytes());
        b.push(role as u8);
    }
    for item in [Item::PrelateKey, Item::SanDorianFlag] {
        b.extend_from_slice(&(item as u32).to_le_bytes());
    }
    b
}
pub(crate) fn legacy_identity() -> u64 {
    crate::area::fingerprint(&identity_bytes())
}
pub fn identity() -> u64 {
    let mut b = identity_bytes();
    b.extend_from_slice(b"rank-ten-trion-focus-warlord");
    b.extend_from_slice(&TRION_MAX_HP.to_le_bytes());
    b.extend_from_slice(&TRION_DEFENSE.to_le_bytes());
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "FFXI_NATION_FINALE 1",
        "mission 1 1 sandoria.coming.of.age Coming_of_Age",
        "mission 2 1 sandoria.lightbringer Lightbringer",
        "mission 3 1 sandoria.breaking.barriers Breaking_Barriers",
        "mission 4 1 sandoria.heir.to.light The_Heir_to_the_Light",
        "policy earned-rank8 sequential no-development-grants no-rank-point-grind-offline",
        "policy coming castle-entry halver fountain-pair examine-drops halver next-jst-midnight northern-ceremony",
        "policy light great-hall rahal-dowser guardian-gate paid-prelate-key three-fragments nio-pair examine great-hall atomic80000gil rank9",
        "policy barriers great-hall three-figures any-order island-pair examine great-hall",
        "policy heir northern castle feiyin qubia eleven-orcs three-commanders trion-must-survive northern great-hall tomb halver southern atomic100000gil-and-flag rank10",
        "policy field-unexamined-victory-lost-on-departure retry-retains-player-costs complete-key-items-persist no-repeat-rewards",
        "policy authored-anonymous-anchors both-paired-enemies-required no-single-enemy-despawn-shortcut",
    ]){return Err("Unknown nation finale definitions; preserve save".into());}
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mission {
    ComingOfAge = 1,
    Lightbringer = 2,
    BreakingBarriers = 3,
    HeirToTheLight = 4,
}
impl Mission {
    pub const ALL: [Self; 4] = [
        Self::ComingOfAge,
        Self::Lightbringer,
        Self::BreakingBarriers,
        Self::HeirToTheLight,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::ComingOfAge => "sandoria.coming.of.age",
            Self::Lightbringer => "sandoria.lightbringer",
            Self::BreakingBarriers => "sandoria.breaking.barriers",
            Self::HeirToTheLight => "sandoria.heir.to.light",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ComingOfAge => "Coming of Age",
            Self::Lightbringer => "Lightbringer",
            Self::BreakingBarriers => "Breaking Barriers",
            Self::HeirToTheLight => "The Heir to the Light",
        }
    }
    fn decode(n: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|m| *m as u8 == n)
            .ok_or("Unknown finale mission".into())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    enabled: bool,
    completed: u8,
    active: Option<Mission>,
    stage: u8,
    ceremony: bool,
    keys: u16,
    victories: u16,
    ceremony_after: u64,
    trion_hp: u16,
}
/// How long after Halver's report Claidie's ceremony begins, in real seconds
/// (LandSandBoat's `sandoria/8_1`: one minute).
pub const CEREMONY_WAIT: u64 = 60;
fn ceremony_time(now: u64) -> Option<u64> {
    now.checked_add(CEREMONY_WAIT).filter(|t| *t <= MAX_UTC)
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
    pub fn requires_later_content(self) -> bool {
        self.completed & !1 != 0 || self.active.is_some_and(|m| m != Mission::ComingOfAge)
    }
    pub fn requires_after_lightbringer(self) -> bool {
        self.completed & !3 != 0
            || self
                .active
                .is_some_and(|m| matches!(m, Mission::BreakingBarriers | Mission::HeirToTheLight))
    }
    /// A saved chapter may load only when its complete world/runtime pack is
    /// present. Later chapters require the rank-ten marker after Lightbringer.
    pub(crate) fn validate_runtime_content(
        self,
        fountain: bool,
        lightbringer: bool,
        rank_ten: bool,
        afflictions: bool,
    ) -> Result<(), String> {
        if self.requires_after_lightbringer() && !rank_ten {
            return Err(
                "Rank-ten progress requires its complete content catalog; preserve save".into(),
            );
        }
        if self.enabled
            && (!fountain || !afflictions || self.requires_later_content() && !lightbringer)
        {
            return Err(
                "Finale progress requires its complete chapter/status catalog; preserve save"
                    .into(),
            );
        }
        Ok(())
    }
    pub fn fountain_pages(
        self,
        ordinal: u16,
        actor: u32,
        previous: prior::Progress,
    ) -> Option<Vec<String>> {
        if !self.enabled || !previous.completed(prior::Mission::TheSecretWeapon) {
            return None;
        }
        let relevant = (ordinal == 230 && actor == super::ENDRACION)
            || (ordinal == 233 && actor == journey::HALVER)
            || (ordinal == 208 && actor == FOUNTAIN);
        if !relevant {
            return None;
        }
        let mut pages = vec![
            "Coming of Age — Princess Claidie's ceremony".into(),
            self.objective().into(),
        ];
        if self.active == Some(Mission::ComingOfAge) && self.stage == 2 && ordinal == 208 {
            pages.push("Examine the fountain when your party is ready. Both Honor and Valor must be defeated, then examine it again for Drops of Amnio. Honor casts area Silence and Paralyze; Valor uses Hundred Fists. No HP, MP or ability timers are reset on entry.".into());
        } else if self.completed(Mission::ComingOfAge) && self.ceremony {
            pages.push("The ceremony is complete. Lightbringer requires its connected Temple and jungle content pack before it can be accepted.".into());
        }
        Some(pages)
    }
    pub fn active(self) -> Option<Mission> {
        self.active
    }
    pub fn stage(self) -> u8 {
        self.stage
    }
    pub fn completed(self, m: Mission) -> bool {
        self.completed & (1 << (m as u8 - 1)) != 0
    }
    pub fn ceremony_after(self) -> Option<u64> {
        (self.ceremony_after != 0).then_some(self.ceremony_after)
    }
    pub fn ceremony_done(self) -> bool {
        self.ceremony
    }
    pub fn trion_hp(self) -> u16 {
        self.trion_hp
    }
    pub fn trion_alive(self) -> bool {
        self.trion_hp > 0
    }
    /// Rojgnoj focuses the allied prince during the commander phase. The
    /// encounter controller persists every hit through this mission record.
    pub fn trion_target(self, enemy: u32) -> bool {
        self.active == Some(Mission::HeirToTheLight)
            && self.stage == 5
            && enemy == COMMANDERS[0]
            && self.trion_hp > 0
    }
    pub fn damage_trion(&mut self, amount: u16) -> Option<u16> {
        if !self.trion_target(COMMANDERS[0]) || amount == 0 {
            return None;
        }
        self.trion_hp = self.trion_hp.saturating_sub(amount);
        Some(self.trion_hp)
    }
    /// The key items held, by LandSandBoat number (`xi.ki`): the Drops of
    /// Amnio, the Crystal Dowser, the broken key's pieces and the figures.
    /// The two doors' passes are the engine's own marks, no key items.
    pub fn key_items(self) -> Vec<u16> {
        [
            (DROPS, 288),
            (DOWSER, 284),
            (4, 285),
            (8, 286),
            (16, 287),
            (LEVIATHAN, 481),
            (GARUDA, 482),
            (TITAN, 483),
        ]
        .into_iter()
        .filter(|(bit, _)| self.keys & bit != 0)
        .map(|(_, id)| id)
        .collect()
    }
    pub fn earned_rank_points(self) -> u16 {
        self.completed.count_ones() as u16
    }
    pub fn rank(self, earlier: u8) -> u8 {
        if self.completed(Mission::HeirToTheLight) {
            earlier.max(10)
        } else if self.completed(Mission::Lightbringer) {
            earlier.max(9)
        } else {
            earlier
        }
    }
    pub fn adopt(&mut self, previous: prior::Progress, complete: bool) -> Result<bool, String> {
        previous.validate()?;
        if !complete || !previous.enabled() {
            return Err("Finale requires the complete pack and rank 7 book; preserve save".into());
        }
        if self.enabled {
            self.validate_previous(previous)?;
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unknown finale predecessor; preserve save".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn available(self, previous: prior::Progress) -> Option<Mission> {
        if !self.enabled
            || self.active.is_some()
            || previous.active().is_some()
            || !previous.completed(prior::Mission::TheSecretWeapon)
            || self.validate_previous(previous).is_err()
        {
            return None;
        }
        let next = Mission::ALL.into_iter().find(|m| !self.completed(*m))?;
        (next != Mission::Lightbringer || self.ceremony).then_some(next)
    }
    pub fn accept(&mut self, m: Mission, previous: prior::Progress) -> bool {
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
        if self.active != Some(m) || self.stage != 0 || self.victories != 0 {
            return false;
        }
        self.active = None;
        true
    }
    fn finish(&mut self, m: Mission) {
        self.completed |= 1 << (m as u8 - 1);
        self.active = None;
        self.stage = 0;
        self.keys = 0;
        self.victories = 0;
    }
    /// Called only after a host-confirmed area arrival. `now` is authoritative
    /// Unix time; it is never read from a client request or save timestamp edit.
    pub fn arrive(
        &mut self,
        ordinal: u16,
        now: u64,
        wallet: &mut Wallet,
        bag: &mut Bag,
        storage: Storage,
    ) -> bool {
        use Mission::*;
        if now > MAX_UTC {
            return false;
        }
        if self.completed(ComingOfAge)
            && !self.ceremony
            && ordinal == 231
            && self.ceremony_after != 0
            // (A save from before the wait was a minute holds the next
            // midnight in Japan: further off than any wait now.)
            && (now >= self.ceremony_after || self.ceremony_after - now > CEREMONY_WAIT)
        {
            self.ceremony = true;
            self.ceremony_after = 0;
            return true;
        }
        match (self.active, self.stage, ordinal) {
            (Some(ComingOfAge), 0, 233) => self.stage = 1,
            (Some(HeirToTheLight), 0, 231) => self.stage = 1,
            (Some(HeirToTheLight), 1, 233) => self.stage = 2,
            (Some(HeirToTheLight), 2, 204) => self.stage = 3,
            (Some(HeirToTheLight), 6, 231) => self.stage = 7,
            (Some(HeirToTheLight), 10, 230) => {
                let (mut paid, mut received) = (*wallet, *bag);
                if storage.count(Item::SanDorianFlag) > 0
                    || !received.add(Item::SanDorianFlag, 1)
                    || !paid.credit(100_000)
                {
                    return false;
                }
                self.finish(HeirToTheLight);
                *wallet = paid;
                *bag = received;
            }
            _ => return false,
        }
        true
    }
    /// Authority validates the nearby actor and correct source-bound area.
    pub fn visit(
        &mut self,
        ordinal: u16,
        actor: u32,
        now: u64,
        wallet: &mut Wallet,
        bag: &mut Bag,
    ) -> bool {
        use Mission::*;
        match (self.active, self.stage, ordinal, actor) {
            (Some(ComingOfAge), 1, 233, journey::HALVER) => self.stage = 2,
            (Some(ComingOfAge), 4, 208, FOUNTAIN) => {
                self.keys = DROPS;
                self.victories = 0;
                self.stage = 5;
            }
            (Some(ComingOfAge), 5, 233, journey::HALVER) => {
                let Some(after) = ceremony_time(now) else {
                    return false;
                };
                self.finish(ComingOfAge);
                self.ceremony_after = after;
            }
            (Some(Lightbringer), 0, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                self.stage = 1
            }
            (Some(Lightbringer), 1, 233, RAHAL) => {
                self.keys = DOWSER;
                self.stage = 2;
            }
            (Some(Lightbringer), 4, 159, GUARDIAN_DOOR) => self.stage = 5,
            (Some(Lightbringer), 5, 159, PRELATE_DOOR) => {
                let mut paid = *bag;
                if !paid.remove(Item::PrelateKey, 1) {
                    return false;
                }
                self.keys |= PRELATE_PASS;
                self.stage = 6;
                *bag = paid;
            }
            // The dowser finds the pieces from the first: the Guardian and the
            // Prelate Key are only the temple's own doors on the way.
            (Some(Lightbringer), 2 | 4 | 5 | 6, 159, a) if FRAGMENTS.contains(&a) => {
                let bit = 4 << FRAGMENTS.iter().position(|id| *id == a).unwrap();
                if self.keys & bit != 0 {
                    return false;
                }
                self.keys |= bit;
                if self.keys & BROKEN == BROKEN {
                    self.stage = 7;
                }
            }
            (Some(Lightbringer), 9, 159, NIO_TRIGGER) => {
                self.stage = 10;
                self.victories = 0;
            }
            (Some(Lightbringer), 10, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                let mut paid = *wallet;
                if !paid.credit(80_000) {
                    return false;
                }
                self.finish(Lightbringer);
                *wallet = paid;
            }
            (Some(BreakingBarriers), 0, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                self.stage = 1
            }
            (Some(BreakingBarriers), 1, 128, TITAN_TRIGGER) => {
                if self.keys & TITAN != 0 {
                    return false;
                }
                self.keys |= TITAN;
                self.figures_ready();
            }
            (Some(BreakingBarriers), 1, 112, GARUDA_TRIGGER) => {
                if self.keys & GARUDA != 0 {
                    return false;
                }
                self.keys |= GARUDA;
                self.figures_ready();
            }
            (Some(BreakingBarriers), 3, 105, ISLAND_TRIGGER) => {
                self.keys |= LEVIATHAN;
                self.victories = 0;
                self.stage = 1;
                self.figures_ready();
            }
            (Some(BreakingBarriers), 4, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                self.finish(BreakingBarriers)
            }
            (Some(HeirToTheLight), 7, 233, a) if super::shadow_lord::GREAT_HALL.contains(&a) => {
                self.stage = 8
            }
            (Some(HeirToTheLight), 8, 190, super::royal::STONE_DOOR) => self.stage = 9,
            (Some(HeirToTheLight), 9, 233, journey::HALVER) => self.stage = 10,
            _ => return false,
        }
        true
    }
    /// Whether the Granite Door of the Nio's room opens: to whoever has the
    /// three pieces, and to let out anyone behind it.
    pub fn nio_door_opens(self, door: u32, feet: glam::Vec3) -> bool {
        door == NIO_DOOR
            && (self.completed(Mission::Lightbringer)
                || self.active == Some(Mission::Lightbringer) && self.stage >= 7
                || feet.z > NIO_DOOR_Z)
    }
    fn figures_ready(&mut self) {
        if self.keys & FIGURES == FIGURES {
            self.stage = 4;
        }
    }
    pub fn battle_ready(self, ordinal: u16, actor: u32) -> bool {
        use Mission::*;
        matches!(
            (self.active, self.stage, ordinal, actor),
            (Some(ComingOfAge), 2, 208, FOUNTAIN)
                | (Some(Lightbringer), 2, 159, GUARDIAN_DOOR)
                | (Some(Lightbringer), 7, 159, NIO_TRIGGER)
                | (Some(HeirToTheLight), 3, 206, CIRCLE)
                | (Some(HeirToTheLight), 5, 206, CIRCLE)
        ) || self.active == Some(BreakingBarriers)
            && self.stage == 1
            && self.keys & LEVIATHAN == 0
            && ordinal == 105
            && actor == ISLAND_TRIGGER
    }
    pub fn enter_battle(&mut self, ordinal: u16, actor: u32) -> bool {
        if !self.battle_ready(ordinal, actor) {
            return false;
        }
        // The Heir's commanders are a second fight in the same Circle. Keep
        // the mission objective stage stable while its battle runs so receipts,
        // Trion's survival check, and retry semantics all use stage5.
        if !(self.active == Some(Mission::HeirToTheLight) && self.stage == 5) {
            self.stage += 1;
        }
        self.victories = 0;
        true
    }
    fn enemies(self) -> Option<(u16, &'static [u32])> {
        use Mission::*;
        match (self.active, self.stage) {
            (Some(ComingOfAge), 3) => Some((208, &SEA_MONKS)),
            (Some(Lightbringer), 3) => Some((159, &[GUARDIAN])),
            (Some(Lightbringer), 8) => Some((159, &NIOS)),
            (Some(BreakingBarriers), 2) => Some((105, &BIRDS)),
            (Some(HeirToTheLight), 4) => Some((206, &FIRST_ORCS)),
            (Some(HeirToTheLight), 5) => Some((206, &COMMANDERS)),
            _ => None,
        }
    }
    /// Called only for an actual attributed Won round. The host must compare
    /// the claim mask with live saved rounds before accepting/restoring state.
    pub fn victory(&mut self, ordinal: u16, actor: u32) -> bool {
        let Some((area, enemies)) = self.enemies() else {
            return false;
        };
        if area != ordinal {
            return false;
        }
        let Some(i) = enemies.iter().position(|id| *id == actor) else {
            return false;
        };
        let bit = 1 << i;
        if self.victories & bit != 0 {
            return false;
        }
        self.victories |= bit;
        true
    }
    /// Exact local encounter receipts, not caller-reported kill counts. The
    /// authority additionally validates each Round against its enemy definition.
    /// Supply no finale rounds when a different content pack owns the encounter.
    pub fn validate_battle(
        self,
        ordinal: u16,
        rounds: &[crate::practice::Round],
    ) -> Result<(), String> {
        let Some((area, enemies)) = self.enemies() else {
            return if rounds.is_empty() {
                Ok(())
            } else {
                Err("Finale rounds without an active mission battle; preserve save".into())
            };
        };
        if ordinal != area
            || rounds.len() != enemies.len()
            || enemies.iter().any(|id| {
                rounds
                    .iter()
                    .filter(|r| r.opponent == crate::practice::Opponent::Area(*id))
                    .count()
                    != 1
            })
        {
            return Err("Finale battle area/participants differ; preserve save".into());
        }
        let mut claimed = 0;
        for (i, id) in enemies.iter().enumerate() {
            let r = rounds
                .iter()
                .find(|r| r.opponent == crate::practice::Opponent::Area(*id))
                .unwrap();
            match r.outcome {
                crate::practice::Outcome::Won if r.enemy_hp == 0 => claimed |= 1 << i,
                crate::practice::Outcome::Active if r.enemy_hp > 0 => {}
                _ => return Err("Finale round result/HP differs; preserve save".into()),
            }
        }
        if claimed != self.victories {
            return Err("Finale claims differ from actual rounds; preserve save".into());
        }
        Ok(())
    }
    /// Separate from claiming a kill: every required round and the living ally
    /// must be confirmed by the live host adapter. Never grants player resources.
    pub fn finish_battle(&mut self, ordinal: u16, rounds: &[crate::practice::Round]) -> bool {
        if self.validate_battle(ordinal, rounds).is_err() {
            return false;
        }
        let Some((_, enemies)) = self.enemies() else {
            return false;
        };
        if self.victories != (1 << enemies.len()) - 1
            || self.active == Some(Mission::HeirToTheLight)
                && self.stage == 5
                && !self.trion_alive()
        {
            return false;
        }
        if self.active == Some(Mission::Lightbringer) && self.stage == 3 {
            self.keys |= GUARDIAN_PASS;
        }
        if self.active == Some(Mission::HeirToTheLight) && self.stage == 4 {
            self.trion_hp = TRION_MAX_HP;
        } else if self.active == Some(Mission::HeirToTheLight) && self.stage == 5 {
            self.trion_hp = 0;
        }
        self.stage += 1;
        self.victories = 0;
        true
    }
    pub fn fail_battle(&mut self) -> bool {
        use Mission::*;
        match (self.active, self.stage) {
            (Some(ComingOfAge), 3 | 4) => self.stage = 2,
            (Some(Lightbringer), 3 | 4) => {
                self.stage = 2;
                self.keys &= !GUARDIAN_PASS;
            }
            (Some(Lightbringer), 8 | 9) => self.stage = 7,
            (Some(BreakingBarriers), 2 | 3) => self.stage = 1,
            (Some(HeirToTheLight), 4 | 5) => {
                self.stage = 3;
                self.trion_hp = 0;
            }
            _ => return false,
        }
        self.victories = 0;
        true
    }
    pub fn depart(&mut self, ordinal: u16) -> bool {
        if matches!(
            (self.active, ordinal),
            (Some(Mission::ComingOfAge), 208)
                | (Some(Mission::Lightbringer), 159)
                | (Some(Mission::BreakingBarriers), 105)
                | (Some(Mission::HeirToTheLight), 206)
        ) {
            // The birds of the Batallia island stay beaten (LandSandBoat keeps
            // the mission's mark), and their ??? waits for the player.
            if self.active == Some(Mission::BreakingBarriers) && self.stage == 3 {
                return false;
            }
            self.fail_battle()
        } else {
            false
        }
    }
    /// Whom or what to see next (`spots`), for the steps whose text holds no
    /// name of an entity.
    pub(super) fn spots(self) -> Vec<u32> {
        use Mission::*;
        let hall = vec![super::shadow_lord::GREAT_HALL[0]];
        match (self.active, self.stage) {
            (None, _) if self.ceremony && !self.completed(HeirToTheLight) => vec![super::ENDRACION],
            (Some(ComingOfAge), 3) => vec![SEA_MONKS[0]],
            (Some(Lightbringer), 0 | 10) => hall,
            (Some(Lightbringer), 1) => vec![RAHAL],
            (Some(Lightbringer), 2 | 4) => vec![GUARDIAN_DOOR],
            (Some(Lightbringer), 3) => vec![GUARDIAN],
            (Some(Lightbringer), 5) => vec![PRELATE_DOOR],
            (Some(Lightbringer), 6) => (FRAGMENTS.iter().enumerate())
                .filter(|(i, _)| self.keys & (4 << i) == 0)
                .map(|(_, id)| *id)
                .collect(),
            (Some(Lightbringer), 7 | 9) => vec![NIO_TRIGGER],
            (Some(Lightbringer), 8) => vec![NIOS[0]],
            (Some(BreakingBarriers), 0 | 4) => hall,
            (Some(BreakingBarriers), 1) => [
                (TITAN, TITAN_TRIGGER),
                (GARUDA, GARUDA_TRIGGER),
                (LEVIATHAN, ISLAND_TRIGGER),
            ]
            .into_iter()
            .filter(|(key, _)| self.keys & key == 0)
            .map(|(_, id)| id)
            .collect(),
            (Some(BreakingBarriers), 2) => vec![BIRDS[0]],
            (Some(BreakingBarriers), 3) => vec![ISLAND_TRIGGER],
            (Some(HeirToTheLight), 3 | 5) => vec![CIRCLE],
            (Some(HeirToTheLight), 7) => hall,
            _ => Vec::new(),
        }
    }
    /// A mission at a stage, for the tests of what a stage means.
    #[cfg(test)]
    pub(crate) fn at_stage(active: Mission, stage: u8) -> Self {
        Self {
            active: Some(active),
            stage,
            ..Self::default()
        }
    }
    pub fn objective(self) -> &'static str {
        use Mission::*;
        match(self.active,self.stage){
            (None,_) if self.completed(HeirToTheLight)=>"The San d'Oria nation storyline is complete through rank 10.",
            (None,_) if self.completed(ComingOfAge)&&self.ceremony=>"Coming of Age is complete. The next mission is Lightbringer.",
            (None,_) if self.ceremony_after!=0=>"Claidie's ceremony is about to begin. Enter Northern San d'Oria in a minute.",
            (Some(ComingOfAge),0)=>"Enter Chateau d'Oraguille to hear about Claidie's ceremony.",
            (Some(ComingOfAge),1)=>"Speak with Halver about the ceremony water.",
            (Some(ComingOfAge),2)=>"Walk from Eastern Altepa to Quicksand Caves and examine the Fountain of Kings.",
            (Some(ComingOfAge),3)=>"Defeat Honor and Valor; watch for area Silence/Paralyze and Hundred Fists.",
            (Some(ComingOfAge),4)=>"Examine the Fountain of Kings to collect Drops of Amnio.",
            (Some(ComingOfAge),_)=>"Return Drops of Amnio to Halver.",
            (Some(Lightbringer),0)=>"Examine the Great Hall doors for the king's instructions.",
            (Some(Lightbringer),1)=>"Speak with Rahal for the Crystal Dowser.",
            (Some(Lightbringer),2|3)=>"Find the three pieces of a broken key in the Temple of Uggalepih. The way leads past the Temple Guardian's gate; defeat its guardian.",
            (Some(Lightbringer),4|5)=>"Pass the guardian gate and trade a Prelate Key to the next Granite Door.",
            (Some(Lightbringer),6)=>"Examine the three ??? before the Granite Doors for the pieces of a broken key, in any order.",
            (Some(Lightbringer),7|8)=>"Open the Granite Door between the ???, third from the east, examine the ??? behind it and defeat Nio-A and Nio-Hum.",
            (Some(Lightbringer),9)=>"Examine the ??? behind the Granite Door again to learn what happened.",
            (Some(Lightbringer),_)=>"Return to the Great Hall for your report and rank 9 reward.",
            (Some(BreakingBarriers),0)=>"Examine the Great Hall doors for the king's orders.",
            (Some(BreakingBarriers),1)=>"Recover figures from Valley of Sorrows, Xarcabard and the Batallia island reached through Eldieme.",
            (Some(BreakingBarriers),2)=>"Defeat Suparna and Suparna Fledgling on the island.",
            (Some(BreakingBarriers),3)=>"Examine the island marker again for the figure of Leviathan.",
            (Some(BreakingBarriers),_)=>"Return all three figures to the Great Hall.",
            (Some(HeirToTheLight),0)=>"Enter Northern San d'Oria for the succession ceremony.",
            (Some(HeirToTheLight),1)=>"Enter Chateau d'Oraguille for urgent orders.",
            (Some(HeirToTheLight),2)=>"Walk to Fei'Yin for the next revelation.",
            (Some(HeirToTheLight),3)=>"Prepare your party at the Qu'Bia Burning Circle.",
            (Some(HeirToTheLight),4)=>"Defeat the eleven Orcs and warmachine of the first force.",
            (Some(HeirToTheLight),5)=>"Defeat the three commanders and keep Trion alive.",
            (Some(HeirToTheLight),6)=>"Return to Northern San d'Oria.",
            (Some(HeirToTheLight),7)=>"Report at the Great Hall doors.",
            (Some(HeirToTheLight),8)=>"Visit the Heavy Stone Door in King Ranperre's Tomb.",
            (Some(HeirToTheLight),9)=>"Speak with Halver at the Chateau.",
            (Some(HeirToTheLight),_)=>"Enter Southern San d'Oria for the ending. Keep one bag slot and room for 100,000 gil.",
            _=>"Speak with the mission guard after earning Rank 8.",
        }
    }
    pub fn validate_previous(self, previous: prior::Progress) -> Result<(), String> {
        self.validate()?;
        previous.validate()?;
        if self.enabled && !previous.enabled()
            || (self.active.is_some() || self.completed != 0)
                && (!previous.completed(prior::Mission::TheSecretWeapon)
                    || previous.active().is_some())
        {
            return Err("Finale lacks earned rank 8 predecessor; preserve save".into());
        }
        Ok(())
    }
    pub fn validate(self) -> Result<(), String> {
        use Mission::*;
        let bad_keys = match self.active {
            Some(ComingOfAge) => self.keys != if self.stage == 5 { DROPS } else { 0 },
            Some(Lightbringer) => {
                self.keys & !(DOWSER | BROKEN | GUARDIAN_PASS | PRELATE_PASS) != 0
                    || (self.keys & DOWSER != 0) != (self.stage >= 2)
                    // A pass is the way in for good; whoever found all three
                    // pieces without one needs it no more.
                    || (4..7).contains(&self.stage) && self.keys & GUARDIAN_PASS == 0
                    || self.stage < 4 && self.keys & GUARDIAN_PASS != 0
                    || self.stage == 6 && self.keys & PRELATE_PASS == 0
                    || self.stage < 6 && self.keys & PRELATE_PASS != 0
                    || self.keys & PRELATE_PASS != 0 && self.keys & GUARDIAN_PASS == 0
                    || self.stage < 2 && self.keys & BROKEN != 0
                    || (self.stage >= 7) != (self.keys & BROKEN == BROKEN)
            }
            Some(BreakingBarriers) => {
                self.keys & !FIGURES != 0
                    || self.stage == 0 && self.keys != 0
                    || self.stage < 4 && self.keys == FIGURES
                    || self.stage == 4 && self.keys != FIGURES
                    || matches!(self.stage, 2 | 3) && self.keys & LEVIATHAN != 0
            }
            _ => self.keys != 0,
        };
        let max_stage = match self.active {
            Some(ComingOfAge) => 5,
            Some(Lightbringer) | Some(HeirToTheLight) => 10,
            Some(BreakingBarriers) => 4,
            None => 0,
        };
        let mask = self.enemies().map_or(0, |(_, e)| (1u16 << e.len()) - 1);
        if !self.enabled && self != Self::default()
            || ![0, 1, 3, 7, 15].contains(&self.completed)
            || self
                .active
                .is_some_and(|m| self.completed != (1 << (m as u8 - 1)) - 1)
            || self.stage > max_stage
            || bad_keys
            || self.victories & !mask != 0
            || self.ceremony && !self.completed(ComingOfAge)
            || self.completed(Lightbringer) && !self.ceremony
            || (self.active == Some(Lightbringer)) && !self.ceremony
            || self.completed(ComingOfAge) && !self.ceremony && self.ceremony_after == 0
            || self.trion_hp > TRION_MAX_HP
            || self.trion_hp != 0 && !(self.active == Some(HeirToTheLight) && self.stage == 5)
            || self.ceremony_after != 0
                && (!self.completed(ComingOfAge) || self.ceremony || self.ceremony_after > MAX_UTC)
        {
            return Err("Malformed nation finale progress; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"NFN1");
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.completed;
        b[17] = self.active.map_or(0, |m| m as u8);
        b[18] = self.stage;
        b[19] = u8::from(self.ceremony);
        b[20..22].copy_from_slice(&self.keys.to_le_bytes());
        b[22..24].copy_from_slice(&self.victories.to_le_bytes());
        b[24..32].copy_from_slice(&self.ceremony_after.to_le_bytes());
        b[32..34].copy_from_slice(&self.trion_hp.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown finale record extent; preserve save".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let version = u32::from_le_bytes(b[4..8].try_into().unwrap());
        if &b[..4] != b"NFN1"
            || !matches!(version, 1 | 2)
            || b[8..16]
                != if version == 1 {
                    legacy_identity().to_le_bytes()
                } else {
                    identity().to_le_bytes()
                }
            || b[19] > 1
            || if version == 1 {
                b[32..].iter().any(|v| *v != 0)
            } else {
                b[34..].iter().any(|v| *v != 0)
            }
        {
            return Err("Unknown finale revision/identity/padding; preserve save".into());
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
            ceremony: b[19] != 0,
            keys: u16::from_le_bytes(b[20..22].try_into().unwrap()),
            victories: u16::from_le_bytes(b[22..24].try_into().unwrap()),
            ceremony_after: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            // Revision 1 saves had no modeled ally body. Preserve a mission
            // already at the commander phase by migrating Trion at full HP.
            trion_hp: if version == 1 {
                if b[17] == Mission::HeirToTheLight as u8 && b[18] == 5 {
                    TRION_MAX_HP
                } else {
                    0
                }
            } else {
                u16::from_le_bytes(b[32..34].try_into().unwrap())
            },
        };
        p.validate()?;
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    const NOW: u64 = 1_700_000_000;
    fn rank8() -> prior::Progress {
        let mut b = [0; prior::RECORD_SIZE];
        b[..4].copy_from_slice(b"R8M1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&prior::identity().to_le_bytes());
        b[16] = 3;
        prior::Progress::decode(&b).unwrap()
    }
    fn resume(p: Progress) -> Progress {
        p.validate_previous(rank8()).unwrap();
        let next = Progress::decode(&p.encode().unwrap()).unwrap();
        assert_eq!(p, next);
        next
    }
    std::thread_local! {
        /// re781: the owned events the walk's steps name, in order.
        static NAMED: std::cell::RefCell<Vec<(u16, u16)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    fn named(cue: Option<crate::sandoria_events::Cue>) {
        if let Some(c) = cue {
            NAMED.with(|n| n.borrow_mut().push((c.zone, c.event)));
        }
    }
    fn visit(p: &mut Progress, ordinal: u16, actor: u32, w: &mut Wallet, b: &mut Bag) {
        let before = *p;
        assert!(
            p.visit(ordinal, actor, NOW, w, b),
            "{} {:?}/{}",
            actor,
            p.active,
            p.stage
        );
        named(crate::sandoria_events::later::finale(before, *p, actor));
        *p = resume(*p);
    }
    fn arrive(p: &mut Progress, ordinal: u16, now: u64, w: &mut Wallet, b: &mut Bag) {
        let before = *p;
        assert!(p.arrive(ordinal, now, w, b, Storage::default()));
        named(crate::sandoria_events::later::arrival(before, *p, ordinal));
        *p = resume(*p);
    }
    // Explicit private retired receipts prove state/attribution shape only;
    // they do not model the still-unimplemented live enemy controllers.
    fn receipts(ids: &[u32]) -> Vec<crate::practice::Round> {
        ids.iter()
            .map(|id| {
                let mut r =
                    crate::practice::Round::for_opponent(crate::practice::Opponent::Area(*id), 100);
                r.enemy_hp = 0;
                r.finish(crate::practice::Outcome::Won);
                r
            })
            .collect()
    }
    fn finish(p: &mut Progress) -> bool {
        let Some((area, ids)) = p.enemies() else {
            return false;
        };
        p.finish_battle(area, &receipts(ids))
    }
    fn win(p: &mut Progress, area: u16, actors: &[u32]) {
        for id in actors {
            assert!(p.victory(area, *id));
            *p = resume(*p);
            assert!(!p.victory(area, *id));
        }
        assert!(finish(p));
        *p = resume(*p);
    }
    fn coming() -> (Progress, Wallet, Bag) {
        let mut p = Progress::default();
        p.adopt(rank8(), true).unwrap();
        assert!(p.accept(Mission::ComingOfAge, rank8()));
        let (mut w, mut b) = (Wallet::default().prepare(), Bag::default());
        assert!(!p.visit(208, FOUNTAIN, NOW, &mut w, &mut b));
        arrive(&mut p, 233, NOW, &mut w, &mut b);
        visit(&mut p, 233, journey::HALVER, &mut w, &mut b);
        assert!(p.enter_battle(208, FOUNTAIN));
        win(&mut p, 208, &SEA_MONKS);
        visit(&mut p, 208, FOUNTAIN, &mut w, &mut b);
        visit(&mut p, 233, journey::HALVER, &mut w, &mut b);
        assert_eq!(w.gil(), 0);
        assert!(p.completed(Mission::ComingOfAge));
        assert!(!p.accept(Mission::Lightbringer, rank8()));
        let after = p.ceremony_after().unwrap();
        assert!(after > NOW);
        assert!(!p.arrive(231, after - 1, &mut w, &mut b, Storage::default()));
        arrive(&mut p, 231, after, &mut w, &mut b);
        assert!(p.ceremony_done());
        (p, w, b)
    }
    fn light() -> (Progress, Wallet, Bag) {
        let (mut p, mut w, mut b) = coming();
        assert!(p.accept(Mission::Lightbringer, rank8()));
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        visit(&mut p, 233, RAHAL, &mut w, &mut b);
        assert!(p.enter_battle(159, GUARDIAN_DOOR));
        win(&mut p, 159, &[GUARDIAN]);
        visit(&mut p, 159, GUARDIAN_DOOR, &mut w, &mut b);
        let before = (p, b, w);
        assert!(!p.visit(159, PRELATE_DOOR, NOW, &mut w, &mut b));
        assert_eq!((p, b, w), before);
        assert_eq!(
            lightbringer::award_prelate_key(
                p,
                lightbringer::TEMPLE,
                PRELATE_SUPPLIER,
                0,
                &mut b,
                Storage::default()
            ),
            Some(true)
        );
        visit(&mut p, 159, PRELATE_DOOR, &mut w, &mut b);
        assert_eq!(b.count(Item::PrelateKey), 0);
        for id in [FRAGMENTS[2], FRAGMENTS[0], FRAGMENTS[1]] {
            visit(&mut p, 159, id, &mut w, &mut b);
            assert!(!p.visit(159, id, NOW, &mut w, &mut b));
        }
        assert!(p.enter_battle(159, NIO_TRIGGER));
        win(&mut p, 159, &NIOS);
        visit(&mut p, 159, NIO_TRIGGER, &mut w, &mut b);
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        assert_eq!(w.gil(), 80_000);
        assert_eq!(p.rank(8), 9);
        (p, w, b)
    }
    fn barriers() -> (Progress, Wallet, Bag) {
        let (mut p, mut w, mut b) = light();
        assert!(p.accept(Mission::BreakingBarriers, rank8()));
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        // Three figures may be gathered in any order, without losing already
        // examined keys if the later island fight is abandoned.
        assert!(p.enter_battle(105, ISLAND_TRIGGER));
        win(&mut p, 105, &BIRDS);
        visit(&mut p, 105, ISLAND_TRIGGER, &mut w, &mut b);
        visit(&mut p, 112, GARUDA_TRIGGER, &mut w, &mut b);
        visit(&mut p, 128, TITAN_TRIGGER, &mut w, &mut b);
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        assert_eq!(w.gil(), 80_000);
        (p, w, b)
    }
    #[test]
    fn the_figures_places_have_words_and_a_won_fight_stays_won() {
        let (mut p, mut w, mut b) = light();
        let places = [
            (128, TITAN_TRIGGER),
            (112, GARUDA_TRIGGER),
            (105, ISLAND_TRIGGER),
        ];
        for (area, id) in places {
            assert_eq!(rank_ten::pages(p, area, id), None);
        }
        assert!(p.accept(Mission::BreakingBarriers, rank8()));
        let hall = super::super::shadow_lord::GREAT_HALL[0];
        visit(&mut p, 233, hall, &mut w, &mut b);
        for (area, id) in places {
            let words = rank_ten::pages(p, area, id).unwrap();
            assert_eq!(words[1], p.objective());
            assert_eq!(rank_ten::pages(p, 206, id), None);
        }
        // Leaving in the middle of the fight gives it up; once the birds are
        // beaten the ??? waits, wherever the player goes.
        assert!(p.enter_battle(105, ISLAND_TRIGGER));
        assert!(p.depart(105));
        assert_eq!(p.stage(), 1);
        assert!(p.enter_battle(105, ISLAND_TRIGGER));
        win(&mut p, 105, &BIRDS);
        assert_eq!(p.stage(), 3);
        assert!(!p.depart(105));
        assert_eq!(p.stage(), 3);
        visit(&mut p, 105, ISLAND_TRIGGER, &mut w, &mut b);
        assert_eq!(p.keys & FIGURES, LEVIATHAN);
    }
    fn heir() -> (Progress, Wallet, Bag) {
        let (mut p, mut w, mut b) = barriers();
        assert!(p.accept(Mission::HeirToTheLight, rank8()));
        for area in [231, 233, 204] {
            arrive(&mut p, area, NOW, &mut w, &mut b);
        }
        assert!(p.enter_battle(206, CIRCLE));
        win(&mut p, 206, &FIRST_ORCS);
        assert_eq!(p.stage(), 5);
        assert!(p.battle_ready(206, CIRCLE));
        assert!(p.enter_battle(206, CIRCLE));
        assert_eq!(p.stage(), 5, "commander encounter changed mission stage");
        win(&mut p, 206, &COMMANDERS);
        assert_eq!(p.stage(), 6);
        arrive(&mut p, 231, NOW, &mut w, &mut b);
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        visit(&mut p, 190, super::super::royal::STONE_DOOR, &mut w, &mut b);
        visit(&mut p, 233, journey::HALVER, &mut w, &mut b);
        assert_eq!(p.stage(), 10);
        (p, w, b)
    }
    /// re781: the whole 8-1..9-2 walk names each owned event once
    /// (`sandoria_events::later`); fights, key pieces and the figures'
    /// pickups beyond their own scenes name none.
    #[test]
    fn finale_steps_and_arrivals_name_their_owned_events() {
        let (mut p, mut w, mut b) = heir();
        arrive(&mut p, 230, NOW, &mut w, &mut b);
        let seen = NAMED.with(|n| n.borrow().clone());
        assert_eq!(
            seen,
            [
                (233, 116),
                (233, 58),
                (233, 102),
                (231, 16),
                (233, 100),
                (233, 106),
                (159, 65),
                (233, 104),
                (233, 32),
                (105, 904),
                (112, 12),
                (128, 0),
                (233, 76),
                (231, 1),
                (233, 10),
                (204, 23),
                (231, 0),
                (233, 8),
                (190, 14),
                (233, 9),
                (230, 0),
            ]
        );
        let listed = crate::sandoria_events::scenes();
        assert!(seen
            .iter()
            .all(|(z, e)| listed.iter().any(|(lz, le, _)| (lz, le) == (z, e))));
        // A fresh acceptance withdraws; an advanced one does not.
        let (mut q, mut qw, mut qb) = coming();
        assert!(q.accept(Mission::Lightbringer, rank8()));
        assert!(q.withdraw(Mission::Lightbringer));
        assert_eq!(q.available(rank8()), Some(Mission::Lightbringer));
        assert!(q.accept(Mission::Lightbringer, rank8()));
        let hall = super::super::shadow_lord::GREAT_HALL[0];
        visit(&mut q, 233, hall, &mut qw, &mut qb);
        assert!(!q.withdraw(Mission::Lightbringer));
    }
    #[test]
    fn ordered_full_story_reports_real_flag_and_rewards_once() {
        validate_definition().unwrap();
        let (mut p, mut w, mut b) = heir();
        arrive(&mut p, 230, NOW, &mut w, &mut b);
        assert_eq!(w.gil(), 180_000);
        assert_eq!(b.count(Item::SanDorianFlag), 1);
        assert_eq!(p.rank(8), 10);
        assert_eq!(p.earned_rank_points(), 4);
        assert_eq!(p.available(rank8()), None);
        let original = (p, w, b);
        assert!(!p.arrive(230, NOW, &mut w, &mut b, Storage::default()));
        assert_eq!((p, w, b), original);
        assert_eq!(Item::decode(181).unwrap(), Item::SanDorianFlag);
        assert_eq!(Item::decode(1137).unwrap(), Item::PrelateKey);
    }
    #[test]
    fn runtime_content_gate_allows_rank_ten_continues_only_with_its_complete_marker() {
        let (rank_nine, _, _) = light();
        rank_nine
            .validate_runtime_content(true, true, false, true)
            .unwrap();

        let (mut rank_ten, _, _) = barriers();
        assert!(rank_ten.accept(Mission::HeirToTheLight, rank8()));
        assert!(rank_ten
            .validate_runtime_content(true, true, true, true)
            .is_ok());
        assert!(rank_ten
            .validate_runtime_content(true, true, false, true)
            .is_err());
        assert!(rank_ten
            .validate_runtime_content(true, false, true, true)
            .is_err());
        assert!(rank_ten
            .validate_runtime_content(false, true, true, true)
            .is_err());
        assert!(rank_ten
            .validate_runtime_content(true, true, true, false)
            .is_err());
    }
    #[test]
    fn the_ceremony_begins_a_minute_after_the_report_and_old_waits_are_over() {
        assert_eq!(ceremony_time(0), Some(60));
        assert_eq!(ceremony_time(u64::MAX), None);
        assert_eq!(ceremony_time(MAX_UTC), None);
        let (mut p, mut w, mut b) = coming();
        assert!(p.ceremony_done());
        assert!(!p.arrive(231, NOW, &mut w, &mut b, Storage::default()));
        p.ceremony = false;
        p.ceremony_after = ceremony_time(NOW).unwrap();
        let mut p = resume(p);
        let before = p;
        assert!(!p.arrive(230, p.ceremony_after, &mut w, &mut b, Storage::default()));
        assert!(!p.arrive(231, NOW, &mut w, &mut b, Storage::default()));
        assert_eq!(p, before);
        let after = p.ceremony_after;
        arrive(&mut p, 231, after, &mut w, &mut b);
        // An older save's wait for the next midnight in Japan still opens, and
        // need not be sat out.
        let mut p = before;
        p.ceremony_after = (NOW + 9 * 3600).div_ceil(86400) * 86400 - 9 * 3600;
        assert!(p.ceremony_after - NOW > CEREMONY_WAIT);
        let mut p = resume(p);
        arrive(&mut p, 231, NOW, &mut w, &mut b);
        assert!(p.ceremony_done());
    }
    #[test]
    fn pairs_claims_examination_and_departure_are_separate() {
        let mut p = Progress::default();
        p.adopt(rank8(), true).unwrap();
        p.accept(Mission::ComingOfAge, rank8());
        let (mut w, mut b) = (Wallet::default().prepare(), Bag::default());
        arrive(&mut p, 233, NOW, &mut w, &mut b);
        visit(&mut p, 233, journey::HALVER, &mut w, &mut b);
        assert!(p.enter_battle(208, FOUNTAIN));
        assert!(!p.victory(159, SEA_MONKS[0]));
        assert!(p.victory(208, SEA_MONKS[0]));
        assert!(!finish(&mut p));
        assert!(!p.visit(208, FOUNTAIN, NOW, &mut w, &mut b));
        p = resume(p);
        assert!(p.depart(208));
        assert_eq!(p.stage(), 2);
        assert!(p.enter_battle(208, FOUNTAIN));
        win(&mut p, 208, &SEA_MONKS);
        assert!(p.depart(208));
        assert_eq!(p.stage(), 2);
        assert!(p.enter_battle(208, FOUNTAIN));
        win(&mut p, 208, &SEA_MONKS);
        visit(&mut p, 208, FOUNTAIN, &mut w, &mut b);
        assert!(!p.depart(208));
        assert_eq!(resume(p).stage(), 5);
    }
    #[test]
    fn fragment_prerequisites_paid_key_and_unexamined_nio_reset() {
        let (mut p, mut w, mut b) = coming();
        p.accept(Mission::Lightbringer, rank8());
        let before = p;
        assert!(!p.visit(159, FRAGMENTS[0], NOW, &mut w, &mut b));
        assert!(!p.enter_battle(159, NIO_TRIGGER));
        assert_eq!(p, before);
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        visit(&mut p, 233, RAHAL, &mut w, &mut b);
        p.enter_battle(159, GUARDIAN_DOOR);
        win(&mut p, 159, &[GUARDIAN]);
        visit(&mut p, 159, GUARDIAN_DOOR, &mut w, &mut b);
        b.add(Item::PrelateKey, 1);
        visit(&mut p, 159, PRELATE_DOOR, &mut w, &mut b);
        for id in FRAGMENTS {
            visit(&mut p, 159, id, &mut w, &mut b);
        }
        p.enter_battle(159, NIO_TRIGGER);
        win(&mut p, 159, &NIOS);
        assert!(p.depart(159));
        assert_eq!(p.stage(), 7);
        assert_eq!(b.count(Item::PrelateKey), 0);
        assert!(!p.visit(159, PRELATE_DOOR, NOW, &mut w, &mut b));
        assert!(p.enter_battle(159, NIO_TRIGGER));
        win(&mut p, 159, &NIOS);
        visit(&mut p, 159, NIO_TRIGGER, &mut w, &mut b);
        assert!(!p.depart(159));
        assert_eq!(resume(p).stage(), 10);
    }
    #[test]
    fn the_fragments_come_in_any_order_and_the_temple_opens_from_within() {
        let (mut p, mut w, mut b) = coming();
        p.accept(Mission::Lightbringer, rank8());
        let hall = super::super::shadow_lord::GREAT_HALL[0];
        visit(&mut p, 233, hall, &mut w, &mut b);
        visit(&mut p, 233, RAHAL, &mut w, &mut b);
        assert_eq!(p.stage(), 2);
        // Outside the Nios' door it stays shut; behind it, it opens.
        let (out, behind) = (Vec3::new(-50., 17., -148.), Vec3::new(-50., 17., -144.));
        assert!(!p.nio_door_opens(NIO_DOOR, out));
        assert!(p.nio_door_opens(NIO_DOOR, behind));
        assert!(!p.nio_door_opens(GUARDIAN_DOOR, behind));
        // Without a pass, by another way in: the last one first.
        for (i, id) in [FRAGMENTS[2], FRAGMENTS[0], FRAGMENTS[1]]
            .into_iter()
            .enumerate()
        {
            assert!(!p.nio_door_opens(NIO_DOOR, out));
            visit(&mut p, 159, id, &mut w, &mut b);
            p = resume(p);
            assert_eq!(p.stage(), if i == 2 { 7 } else { 2 });
        }
        assert!(p.nio_door_opens(NIO_DOOR, out));
        p.enter_battle(159, NIO_TRIGGER);
        win(&mut p, 159, &NIOS);
        visit(&mut p, 159, NIO_TRIGGER, &mut w, &mut b);
        assert_eq!(resume(p).stage(), 10);
    }
    #[test]
    fn a_pass_found_after_a_fragment_keeps_it() {
        let (mut p, mut w, mut b) = coming();
        p.accept(Mission::Lightbringer, rank8());
        let hall = super::super::shadow_lord::GREAT_HALL[0];
        visit(&mut p, 233, hall, &mut w, &mut b);
        visit(&mut p, 233, RAHAL, &mut w, &mut b);
        visit(&mut p, 159, FRAGMENTS[1], &mut w, &mut b);
        p.enter_battle(159, GUARDIAN_DOOR);
        win(&mut p, 159, &[GUARDIAN]);
        visit(&mut p, 159, GUARDIAN_DOOR, &mut w, &mut b);
        p = resume(p);
        b.add(Item::PrelateKey, 1);
        visit(&mut p, 159, PRELATE_DOOR, &mut w, &mut b);
        p = resume(p);
        for id in [FRAGMENTS[0], FRAGMENTS[2]] {
            visit(&mut p, 159, id, &mut w, &mut b);
        }
        assert_eq!(resume(p).stage(), 7);
    }
    #[test]
    fn trion_loss_and_second_phase_failure_require_fresh_first_force() {
        let (mut p, mut w, mut b) = barriers();
        p.accept(Mission::HeirToTheLight, rank8());
        for area in [231, 233, 204] {
            arrive(&mut p, area, NOW, &mut w, &mut b);
        }
        p.enter_battle(206, CIRCLE);
        assert!(!p.victory(206, COMMANDERS[0]));
        win(&mut p, 206, &FIRST_ORCS);
        for id in COMMANDERS {
            assert!(p.victory(206, id));
        }
        assert_eq!(p.trion_hp(), TRION_MAX_HP);
        assert_eq!(p.damage_trion(TRION_MAX_HP), Some(0));
        assert!(!finish(&mut p));
        p = resume(p);
        assert_eq!(p.trion_hp(), 0);
        assert!(p.fail_battle());
        assert_eq!(p.stage(), 3);
        assert_eq!(p.trion_hp(), 0);
        assert!(!finish(&mut p));
        assert!(p.enter_battle(206, CIRCLE));
        assert!(!p.victory(206, COMMANDERS[0]));
        win(&mut p, 206, &FIRST_ORCS);
        win(&mut p, 206, &COMMANDERS);
        assert_eq!(resume(p).stage(), 6);
    }
    #[test]
    fn commander_phase_persists_trion_damage_and_migrates_legacy_participants() {
        let (mut p, mut w, mut b) = barriers();
        p.accept(Mission::HeirToTheLight, rank8());
        for area in [231, 233, 204] {
            arrive(&mut p, area, NOW, &mut w, &mut b);
        }
        assert!(p.enter_battle(206, CIRCLE));
        win(&mut p, 206, &FIRST_ORCS);
        assert_eq!(p.stage(), 5);
        assert_eq!(p.trion_hp(), TRION_MAX_HP);
        assert!(!p.trion_target(COMMANDERS[1]));
        assert!(p.trion_target(COMMANDERS[0]));
        assert_eq!(p.damage_trion(137), Some(TRION_MAX_HP - 137));
        p = resume(p);
        assert_eq!(p.trion_hp(), TRION_MAX_HP - 137);

        let mut legacy = p.encode().unwrap();
        legacy[4..8].copy_from_slice(&1u32.to_le_bytes());
        legacy[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        legacy[32..].fill(0);
        let migrated = Progress::decode(&legacy).unwrap();
        assert_eq!(migrated.trion_hp(), TRION_MAX_HP);
        assert_eq!(migrated.stage(), 5);
    }
    #[test]
    fn full_bag_or_wallet_cannot_partially_claim_final_reward() {
        let (mut p, mut w, mut b) = heir();
        for i in [
            Item::RabbitHide,
            Item::BatFang,
            Item::BatWing,
            Item::BirdFeather,
            Item::Sleepshroom,
            Item::InsectWing,
            Item::LizardSkin,
        ] {
            assert!(b.add(i, 1));
        }
        let before = (p, w, b);
        assert!(!p.arrive(230, NOW, &mut w, &mut b, Storage::default()));
        assert_eq!((p, w, b), before);
        assert!(b.remove(Item::BatWing, 1));
        assert!(w.credit(crate::currency::MAX_GIL - w.gil()));
        let before = (p, w, b);
        assert!(!p.arrive(230, NOW, &mut w, &mut b, Storage::default()));
        assert_eq!((p, w, b), before);
        assert!(w.debit(100_000));
        arrive(&mut p, 230, NOW, &mut w, &mut b);
        assert_eq!(w.gil(), crate::currency::MAX_GIL);
        assert_eq!(b.count(Item::SanDorianFlag), 1);
        assert!(!b.add(Item::SanDorianFlag, 1));
    }
    #[test]
    fn exact_round_receipts_block_missing_duplicate_foreign_and_false_wins() {
        let mut p = Progress::default();
        p.adopt(rank8(), true).unwrap();
        p.accept(Mission::ComingOfAge, rank8());
        let (mut w, mut b) = (Wallet::default().prepare(), Bag::default());
        arrive(&mut p, 233, NOW, &mut w, &mut b);
        visit(&mut p, 233, journey::HALVER, &mut w, &mut b);
        p.enter_battle(208, FOUNTAIN);
        for id in SEA_MONKS {
            assert!(p.victory(208, id));
        }
        let before = p;
        let good = receipts(&SEA_MONKS);
        assert!(!p.finish_battle(208, &good[..1]));
        assert!(!p.finish_battle(159, &good));
        let mut duplicate = good.clone();
        duplicate[1] = duplicate[0];
        assert!(!p.finish_battle(208, &duplicate));
        let mut foreign = good.clone();
        foreign[1].opponent = crate::practice::Opponent::Area(NIOS[0]);
        assert!(!p.finish_battle(208, &foreign));
        let mut false_win = good.clone();
        false_win[0].enemy_hp = 1;
        assert!(!p.finish_battle(208, &false_win));
        assert_eq!(p, before);
        assert!(p.finish_battle(208, &good));
        assert_eq!(resume(p).stage(), 4);
        assert!(p.validate_battle(208, &good).is_err());
    }
    #[test]
    fn rank9_full_wallet_preserves_ready_mission_and_repeat_cannot_credit() {
        // Explicit private report-ready snapshot, not an earned combat fixture.
        let (mut p, mut w, mut b) = light();
        p.completed = 1;
        p.active = Some(Mission::Lightbringer);
        p.stage = 10;
        p.keys = DOWSER | BROKEN | GUARDIAN_PASS | PRELATE_PASS;
        p = resume(p);
        assert!(w.credit(crate::currency::MAX_GIL - w.gil()));
        let before = (p, w, b);
        assert!(!p.visit(
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            NOW,
            &mut w,
            &mut b
        ));
        assert_eq!((p, w, b), before);
        assert!(w.debit(80_000));
        visit(
            &mut p,
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            &mut w,
            &mut b,
        );
        assert_eq!(w.gil(), crate::currency::MAX_GIL);
        assert_eq!(p.rank(8), 9);
        let before = (p, w, b);
        assert!(!p.visit(
            233,
            super::super::shadow_lord::GREAT_HALL[0],
            NOW,
            &mut w,
            &mut b
        ));
        assert_eq!((p, w, b), before);
    }
    #[test]
    fn definitions_revisions_corruption_and_missing_predecessor_reject() {
        let mut p = Progress::default();
        assert!(p.adopt(prior::Progress::default(), true).is_err());
        assert!(p.adopt(rank8(), false).is_err());
        p.adopt(rank8(), true).unwrap();
        let before = p;
        assert!(!p.adopt(rank8(), true).unwrap());
        assert_eq!(p, before);
        assert!(!p.accept(Mission::HeirToTheLight, rank8()));
        let mut p = coming().0;
        p.ceremony = false;
        p.ceremony_after = ceremony_time(NOW).unwrap();
        let bytes = p.encode().unwrap();
        for offset in [0, 4, 8, 16, 17, 18, 19, 20, 22, 31, 32, 127] {
            let mut bad = bytes;
            bad[offset] ^= 0x80;
            assert!(Progress::decode(&bad).is_err(), "offset{offset}");
        }
        assert!(Progress::decode(&bytes[..127]).is_err());
        assert_eq!(
            Progress::decode(&[0; RECORD_SIZE]).unwrap(),
            Progress::default()
        );
        assert!(p.validate_previous(prior::Progress::default()).is_err());
    }
}
