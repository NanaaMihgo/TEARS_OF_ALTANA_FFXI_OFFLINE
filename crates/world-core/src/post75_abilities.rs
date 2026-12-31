//! The level 76-99 job abilities whose effect family the engine already has,
//! and the one record that keeps their recasts and short effects.
//!
//! Each job's own saved ability record (DRG1, PUP1, RNG1 and the others) is
//! fixed-size and full or binds a hash of its content table, so a new row
//! there would change the meaning of every old save. These abilities keep
//! their state here instead: one record per character, kept beside the save
//! like the conquest record (`world_host::post75_abilities`, the `.ja99`
//! sidecar). A save without it loads with nothing on recast and no effect
//! up.
//!
//! The numbers (job, level, recast, duration and power) are LandSandBoat's
//! (`content/lsb/abilities.tsv` and its `job_utils` scripts, GPL-3.0-or-later,
//! used as a behaviour reference). Where the engine has no hook for a part of
//! the retail effect (a forced critical hit, the job point and gear
//! modifiers) the part is left out; `docs/STATUS.md` says which.
//!
//! The record: magic `JA99`, the rules identity (`identity`), then
//! [`SLOTS`] slots of (recast frames u32, effect frames u32). A slot is an
//! ability's frozen [`Ability::slot`]; slots no ability holds must be zero,
//! so a later build may give a spare slot to a new ability without changing
//! this layout, and an older build refuses a record that uses it (its
//! sidecar is then ignored: nothing on recast).
use crate::jobs::Job;

/// Frames per second of every clock here.
pub const TICKS: u32 = 60;
/// The record's slots (the abilities use the first ones; the rest are
/// spare and must be zero).
pub const SLOTS: usize = 32;
pub const RECORD_SIZE: usize = 4 + 8 + SLOTS * 8;
const MAGIC: &[u8; 4] = b"JA99";

/// A wired level 76-99 ability. The discriminant is its frozen record slot:
/// never reorder or reuse one.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ability {
    SpiritJump = 0,
    SoulJump = 1,
    EnmityDouse = 2,
    Manawell = 3,
    Spontaneity = 4,
    NetherVoid = 5,
    BloodRage = 6,
    BrazenRush = 7,
    PerfectCounter = 8,
    InnerStrength = 9,
    Sacrosanctity = 10,
    Asylum = 11,
    SubtleSorcery = 12,
    Stymie = 13,
    Conspirator = 14,
    DivineEmblem = 15,
    Palisade = 16,
    Overkill = 17,
    Sengikori = 18,
    Futae = 19,
    Issekigan = 20,
    FlyHigh = 21,
    ManaCede = 22,
    AstralConduit = 23,
    GrandPas = 24,
}

/// One ability's LandSandBoat numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub label: &'static str,
    /// LandSandBoat's (and the client's) ability id.
    pub id: u16,
    pub job: Job,
    pub level: u8,
    /// Recast in seconds.
    pub recast: u16,
    /// Effect duration in seconds (0: the ability acts at once).
    pub duration: u16,
    /// The effect's power (its unit is the ability's; see [`Ability`]).
    pub power: u16,
}

const fn def(
    label: &'static str,
    id: u16,
    job: Job,
    level: u8,
    recast: u16,
    duration: u16,
    power: u16,
) -> Definition {
    Definition {
        label,
        id,
        job,
        level,
        recast,
        duration,
        power,
    }
}

impl Ability {
    pub const ALL: [Self; 25] = [
        Self::SpiritJump,
        Self::SoulJump,
        Self::EnmityDouse,
        Self::Manawell,
        Self::Spontaneity,
        Self::NetherVoid,
        Self::BloodRage,
        Self::BrazenRush,
        Self::PerfectCounter,
        Self::InnerStrength,
        Self::Sacrosanctity,
        Self::Asylum,
        Self::SubtleSorcery,
        Self::Stymie,
        Self::Conspirator,
        Self::DivineEmblem,
        Self::Palisade,
        Self::Overkill,
        Self::Sengikori,
        Self::Futae,
        Self::Issekigan,
        Self::FlyHigh,
        Self::ManaCede,
        Self::AstralConduit,
        Self::GrandPas,
    ];
    /// The frozen record slot.
    pub fn slot(self) -> usize {
        self as usize
    }
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn decode(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    /// LandSandBoat's numbers (`abilities.tsv` and the ability's script).
    /// Powers: the jumps' attack bonus in percent with a wyvern out (their
    /// TP multiplier is [`Ability::jump_tp_times`]); Nether Void the percent added to the next Drain or Aspir; Blood
    /// Rage the critical hit rate in percent; Brazen Rush the double attack
    /// rate in percent at its start; Sacrosanctity magic defense; Asylum the
    /// percent of ailments resisted; Subtle Sorcery and Stymie magic accuracy
    /// (Stymie's always lands); Conspirator Subtle Blow; Palisade and Issekigan
    /// the percent added to the block and the parry rate; Sengikori and Futae
    /// the percent added to a skillchain and to elemental ninjutsu; Mana Cede
    /// the avatar's TP; Fly High the jumps' recast in seconds.
    pub fn definition(self) -> Definition {
        use Job::*;
        match self {
            Self::SpiritJump => def("Spirit Jump", 260, Dragoon, 77, 60, 0, 25),
            Self::SoulJump => def("Soul Jump", 293, Dragoon, 85, 120, 0, 50),
            Self::EnmityDouse => def("Enmity Douse", 272, BlackMage, 87, 600, 0, 0),
            Self::Manawell => def("Manawell", 273, BlackMage, 95, 600, 60, 0),
            Self::Spontaneity => def("Spontaneity", 275, RedMage, 95, 600, 60, 0),
            Self::NetherVoid => def("Nether Void", 256, DarkKnight, 78, 300, 60, 50),
            Self::BloodRage => def("Blood Rage", 267, Warrior, 87, 300, 30, 20),
            Self::BrazenRush => def("Brazen Rush", 323, Warrior, 96, 3600, 30, 100),
            Self::PerfectCounter => def("Perfect Counter", 253, Monk, 79, 60, 30, 100),
            Self::InnerStrength => def("Inner Strength", 324, Monk, 96, 3600, 30, 100),
            Self::Sacrosanctity => def("Sacrosanctity", 271, WhiteMage, 95, 600, 60, 75),
            Self::Asylum => def("Asylum", 325, WhiteMage, 96, 3600, 30, 98),
            Self::SubtleSorcery => def("Subtle Sorcery", 326, BlackMage, 96, 3600, 60, 100),
            Self::Stymie => def("Stymie", 327, RedMage, 96, 3600, 60, 1000),
            Self::Conspirator => def("Conspirator", 276, Thief, 87, 300, 60, 20),
            Self::DivineEmblem => def("Divine Emblem", 255, Paladin, 78, 180, 60, 50),
            Self::Palisade => def("Palisade", 278, Paladin, 95, 300, 60, 30),
            Self::Overkill => def("Overkill", 333, Ranger, 96, 3600, 60, 33),
            Self::Sengikori => def("Sengikori", 258, Samurai, 77, 180, 60, 25),
            Self::Futae => def("Futae", 259, Ninja, 77, 180, 60, 50),
            Self::Issekigan => def("Issekigan", 291, Ninja, 95, 300, 60, 25),
            Self::FlyHigh => def("Fly High", 336, Dragoon, 96, 3600, 30, 10),
            Self::ManaCede => def("Mana Cede", 296, Summoner, 87, 300, 0, 1000),
            Self::AstralConduit => def("Astral Conduit", 337, Summoner, 96, 3600, 30, 0),
            Self::GrandPas => def("Grand Pas", 341, Dancer, 96, 3600, 30, 0),
        }
    }
    pub fn recast_frames(self) -> u32 {
        u32::from(self.definition().recast) * TICKS
    }
    pub fn duration_frames(self) -> u32 {
        u32::from(self.definition().duration) * TICKS
    }
    /// Spirit Jump doubles and Soul Jump triples the TP the jump earns with
    /// a wyvern out (LandSandBoat's `useSpiritJump` / `useSoulJump`).
    pub fn jump_tp_times(self) -> u32 {
        match self {
            Self::SpiritJump => 2,
            Self::SoulJump => 3,
            _ => 1,
        }
    }
    /// A job's second SP ability.
    pub fn special(self) -> bool {
        self.definition().level == 96
    }
    /// Only the main job has it: the SP abilities, and what LandSandBoat's
    /// table marks so.
    pub fn main_only(self) -> bool {
        self.special() || self == Self::Conspirator
    }
    /// What it does, in the engine's words.
    pub fn effect_text(self) -> &'static str {
        match self {
            Self::SpiritJump => "A jump attack; with the wyvern out, stronger and twice the TP",
            Self::SoulJump => "A jump attack; with the wyvern out, stronger and three times the TP",
            Self::EnmityDouse => "Your enmity with the target falls to almost nothing",
            Self::Manawell => "The next spell costs no MP",
            Self::Spontaneity => "The next spell is cast at once",
            Self::NetherVoid => "The next Drain or Aspir takes half as much again",
            Self::BloodRage => "Critical hit rate +20%",
            Self::BrazenRush => "Double attacks, certain at first and rarer as it runs out",
            Self::PerfectCounter => "Counters the next melee hit on you",
            Self::InnerStrength => "Doubles your maximum HP and counters melee hits",
            Self::Sacrosanctity => "Magic defense +75",
            Self::Asylum => "Resists nearly every ailment",
            Self::SubtleSorcery => "Magic accuracy +100",
            Self::Stymie => "The next enfeebling spell lands in full",
            Self::Conspirator => "Accuracy +15 and Subtle Blow +20",
            Self::DivineEmblem => "The next divine spell does more damage, by your divine skill",
            Self::Palisade => "Shield block rate +30%",
            Self::Overkill => "Ranged attacks fire a second shot, and at times a third",
            Self::Sengikori => "The next skillchain you close does 25% more damage",
            Self::Futae => "The next elemental ninjutsu does 50% more damage",
            Self::Issekigan => "Parry rate +25%",
            Self::FlyHigh => "Every jump is ready again after 10 seconds",
            Self::ManaCede => "Gives your avatar 1000 TP for 100 MP",
            Self::AstralConduit => "Restores all MP; Blood Pacts have no wait",
            Self::GrandPas => "Finishing Moves stay at their most",
        }
    }
    /// The abilities of `job` in level order.
    pub fn of(job: Job) -> impl Iterator<Item = Self> {
        let mut v: Vec<Self> = Self::ALL
            .into_iter()
            .filter(|a| a.definition().job == job)
            .collect();
        v.sort_by_key(|a| a.definition().level);
        v.into_iter()
    }
}

/// Brazen Rush's double attack falls by this many points every 3 s
/// (LandSandBoat's `effects/brazen_rush.lua`: 100 at the start).
pub const BRAZEN_RUSH_STEP: u16 = 10;

/// Whether a character of main job `main` at main level `level` with the
/// support job and level `support` has learned `a`
/// ([`Ability::main_only`] ones never from a support job).
pub fn learned(main: Option<Job>, level: u8, support: Option<(Job, u8)>, a: Ability) -> bool {
    let d = a.definition();
    main == Some(d.job) && level >= d.level
        || !a.main_only() && support.is_some_and(|(job, level)| job == d.job && level >= d.level)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Slot {
    recast: u32,
    effect: u32,
}

/// The recasts and effects of the wired abilities. Kept beside the save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    slots: [Slot; SLOTS],
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// Frames until `a` is ready.
    pub fn recast(self, a: Ability) -> u32 {
        self.slots[a.slot()].recast
    }
    /// Frames `a`'s effect has left (0: not up).
    pub fn effect(self, a: Ability) -> u32 {
        self.slots[a.slot()].effect
    }
    pub fn active(self, a: Ability) -> bool {
        self.effect(a) > 0
    }
    /// The gate before payment: learned at this job and level, ready.
    pub fn blocker(
        self,
        main: Option<Job>,
        level: u8,
        support: Option<(Job, u8)>,
        a: Ability,
    ) -> Option<&'static str> {
        if !learned(main, level, support, a) {
            return Some("Not learned at this job and level");
        }
        if self.recast(a) > 0 {
            return Some("Ability recovering");
        }
        None
    }
    /// Pay `a`'s recast and raise its effect (if it has one).
    pub fn begin(&mut self, a: Ability) {
        self.slots[a.slot()] = Slot {
            recast: a.recast_frames(),
            effect: a.duration_frames(),
        };
    }
    /// Spend `a`'s effect (a "next action" effect is used up): whether it
    /// was up.
    pub fn consume(&mut self, a: Ability) -> bool {
        let up = self.active(a);
        self.slots[a.slot()].effect = 0;
        up
    }
    /// Leave `a` at most `most` frames of its recast (Fly High).
    pub(crate) fn hold_recast(&mut self, a: Ability, most: u32) {
        let slot = &mut self.slots[a.slot()];
        slot.recast = slot.recast.min(most);
    }
    /// End every effect (death, a job change); the recasts keep running.
    pub fn clear_effects(&mut self) {
        for s in &mut self.slots {
            s.effect = 0;
        }
    }
    /// `a`'s power as a percent while it is up.
    pub fn rate(self, a: Ability) -> u8 {
        if self.active(a) {
            a.definition().power.min(100) as u8
        } else {
            0
        }
    }
    /// Blood Rage's critical hit rate in percent while it is up.
    pub fn blood_rage_percent(self) -> u8 {
        self.rate(Ability::BloodRage)
    }
    /// Brazen Rush's double attack now: its power less one step per full
    /// 3 s gone ([`BRAZEN_RUSH_STEP`]).
    pub fn brazen_rush_percent(self) -> u16 {
        let left = self.effect(Ability::BrazenRush);
        if left == 0 {
            return 0;
        }
        let gone = (Ability::BrazenRush.duration_frames() - left) / (3 * TICKS);
        Ability::BrazenRush
            .definition()
            .power
            .saturating_sub(BRAZEN_RUSH_STEP * gone as u16)
    }
    /// One 60 Hz tick: the abilities whose effect wore off on it.
    pub fn tick(&mut self) -> Vec<Ability> {
        let mut off = Vec::new();
        for a in Ability::ALL {
            let s = &mut self.slots[a.slot()];
            s.recast = s.recast.saturating_sub(1);
            if s.effect > 0 {
                s.effect -= 1;
                if s.effect == 0 {
                    off.push(a);
                }
            }
        }
        off
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for a in Ability::ALL {
            if !a.special() {
                crate::ability_wait::cut(&mut self.slots[a.slot()].recast, extra);
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        for (i, s) in self.slots.iter().enumerate() {
            match Ability::ALL.get(i) {
                Some(a) => {
                    if s.recast > a.recast_frames() || s.effect > a.duration_frames() {
                        return Err(format!("Invalid {} recast or effect", a.label()));
                    }
                }
                None if *s != Slot::default() => {
                    return Err("Unknown level 76-99 ability slot".into());
                }
                None => {}
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        for (i, s) in self.slots.iter().enumerate() {
            let o = 12 + 8 * i;
            b[o..o + 4].copy_from_slice(&s.recast.to_le_bytes());
            b[o + 4..o + 8].copy_from_slice(&s.effect.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid level 76-99 ability record extent")?;
        if &b[..4] != MAGIC || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity() {
            return Err("Invalid level 76-99 ability record rules/header".into());
        }
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let mut r = Self::default();
        for (i, s) in r.slots.iter_mut().enumerate() {
            *s = Slot {
                recast: u32_at(12 + 8 * i),
                effect: u32_at(16 + 8 * i),
            };
        }
        r.validate()?;
        Ok(r)
    }
}

/// The record's rules: its layout and what a slot means. The ability table
/// is not hashed in: a slot is frozen once given, and a new ability takes a
/// spare one.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"post75-abilities-v1:32-slots:recast-frames-u32:effect-frames-u32:frozen-slots:spare-zero",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_landsandboats() {
        let lsb = crate::lsb_battle::tables();
        for a in Ability::ALL {
            let d = a.definition();
            let row = lsb.abilities.iter().find(|r| r.id == d.id).unwrap();
            assert_eq!(row.job, d.job as u8, "{}", d.label);
            assert_eq!(row.level, d.level, "{}", d.label);
            assert_eq!(row.recast, d.recast, "{}", d.label);
            assert_eq!(
                row.name.replace('_', " "),
                d.label.to_ascii_lowercase(),
                "{}",
                d.label
            );
            assert!(d.level > 75);
            assert_eq!(Ability::decode(a.code()), Some(a));
        }
        assert_eq!(Ability::decode(Ability::ALL.len() as u8), None);
        assert!(Ability::ALL.len() <= SLOTS);
        for (i, a) in Ability::ALL.iter().enumerate() {
            assert_eq!(a.slot(), i);
        }
    }

    #[test]
    fn the_record_round_trips_ticks_and_refuses_damage() {
        let mut r = Record::default();
        assert!(r.is_default());
        assert_eq!(
            r.blocker(Some(Job::Warrior), 86, None, Ability::BloodRage),
            Some("Not learned at this job and level")
        );
        assert!(r
            .blocker(Some(Job::Monk), 99, None, Ability::BloodRage)
            .is_some());
        assert_eq!(
            r.blocker(Some(Job::Warrior), 87, None, Ability::BloodRage),
            None
        );
        r.begin(Ability::BloodRage);
        assert_eq!(
            r.blocker(Some(Job::Warrior), 87, None, Ability::BloodRage),
            Some("Ability recovering")
        );
        assert_eq!(r.recast(Ability::BloodRage), 300 * 60);
        assert_eq!(r.effect(Ability::BloodRage), 30 * 60);
        r.begin(Ability::BrazenRush);
        assert_eq!(r.brazen_rush_percent(), 100);
        for _ in 0..3 * 60 {
            assert!(r.tick().is_empty());
        }
        assert_eq!(r.brazen_rush_percent(), 90);
        let mut off = Vec::new();
        for _ in 0..27 * 60 {
            off.extend(r.tick());
        }
        assert_eq!(off, [Ability::BloodRage, Ability::BrazenRush]);
        assert_eq!(r.brazen_rush_percent(), 0);
        assert_eq!(r.recast(Ability::BloodRage), 270 * 60);
        r.begin(Ability::Manawell);
        assert!(r.consume(Ability::Manawell));
        assert!(!r.consume(Ability::Manawell));
        r.begin(Ability::Spontaneity);
        r.clear_effects();
        assert!(!r.active(Ability::Spontaneity));
        assert!(r.recast(Ability::Spontaneity) > 0);
        let b = r.encode();
        assert_eq!(Record::decode(&b).unwrap(), r);
        assert_eq!(
            Record::decode(&Record::default().encode()).unwrap(),
            Record::default()
        );
        for i in 0..12 {
            let mut bad = b;
            bad[i] ^= 1;
            assert!(Record::decode(&bad).is_err(), "byte {i}");
        }
        // A recast above the ability's base, an effect above its duration,
        // a spare slot in use: refused.
        let o = 12 + 8 * Ability::BloodRage.slot();
        let mut over = b;
        over[o..o + 4].copy_from_slice(&(300 * 60 + 1u32).to_le_bytes());
        assert!(Record::decode(&over).is_err());
        let mut over = b;
        over[o + 4..o + 8].copy_from_slice(&(30 * 60 + 1u32).to_le_bytes());
        assert!(Record::decode(&over).is_err());
        let mut spare = b;
        spare[RECORD_SIZE - 1] = 1;
        assert!(Record::decode(&spare).is_err());
        assert!(Record::decode(&b[..RECORD_SIZE - 1]).is_err());
    }

    #[test]
    fn the_identity_is_the_layout_alone() {
        assert_eq!(
            identity(),
            crate::area::fingerprint(
                b"post75-abilities-v1:32-slots:recast-frames-u32:effect-frames-u32:frozen-slots:spare-zero"
            )
        );
    }
}
