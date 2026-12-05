//! re870: Songbirds in a Snowstorm and Blood of Heroes, San d'Oria's ninth
//! and tenth Crystal War quests (LandSandBoat's `WOTG_SAN_9`,
//! `WOTG_SAN_10`, read as references; every event in the owned banks).
//! Blood of Heroes is WotG mission 26's gate (`meetsMission26Reqs`).
//!
//! **Songbirds in a Snowstorm** (once Bonds That Never Die and WotG
//! mission 25 are complete): Rholont 113 (`Prog` 1), 655 (`Option`), 49
//! after; Daigraffeaux 114 (the quest); Beaucedine Glacier [S]'s arrival 1
//! (its update reply's parameters; `Prog` 2); the Colossal Footprint 2
//! (`Prog` 3); the Rocky Perch's Goliath Worm (LandSandBoat's
//! `NONDESCRIPT_MASS`); **ENGINE**: the Colossal Footprint with the worm
//! (taken) gives the Lance Fish, the Paladin Lobster and the Scutum Crab
//! (LandSandBoat has no source for them; the engine has no fishing) and
//! plays 3 (`Prog` 4); the Charred Firewood takes a Flint Stone (4, `Prog`
//! 5); the Compressed Snow 5 (`Prog` 6), 27 calling up the Orcish
//! Bloodletter, whose defeat is `Prog` 7, and 6 (complete: an Icarus
//! Wing).
//!
//! **Blood of Heroes**: Xarcabard [S]'s Animal Spoor 1 (the quest), the
//! Wheel Rut 2 (`Prog` 1), the Spoor 3 (the Vial of Military Prism Powder,
//! `Prog` 2), the Forbidding Portal 4 (`Prog` 3); **ENGINE**: the Portal
//! with the vial leads into Ghoyu's Reverie (LandSandBoat finishes an event
//! 10000 there with no instance), whose battle (`instance_battles`) spends
//! it; won, `Prog` 4 and LandSandBoat's `setPos` back into Xarcabard [S],
//! whose arrival plays 6 (`Prog` 5); the Wheel Rut's 7 completes it (a
//! Ram Staff; the title House Aurchiat Retainer, `titles`). A lost battle:
//! the Spoor's 13 gives the vial again (15 while held; ENGINE: at once,
//! LandSandBoat's `Timer` note unset).
//!
//! Neither quest is ever in CWQ1 or `.coalition` (both checked byte for
//! byte by older builds): their state rides in `.extras`' wings entry
//! ([`Log::heroes_story`]).
use super::*;

pub const SONGBIRDS_IN_A_SNOWSTORM: u8 = 51;
pub const BEAUCEDINE_GLACIER_S: u16 = 136;
pub const XARCABARD_S: u16 = 137;
pub const GHOYUS_REVERIE_ZONE: u16 = 129;
/// The Orcish Bloodletter (LandSandBoat's scripted spawn 17334549, the
/// owned row of the same id).
pub const ORCISH_BLOODLETTER: u32 = 0x0108_8115;
/// LandSandBoat's `setPos(319.8, -7.887, 153.741, 65)` into Xarcabard [S]
/// after the Ghoyu's Reverie battle (server frame and facing).
pub const HEROES_RETURN: ([f32; 3], u8) = ([319.8, -7.887, 153.741], 65);
/// Songbirds' arrival event's update reply (option 11).
pub const SONGBIRDS_ARRIVAL_PARAMS: [i32; 8] = [0, 23, 1756, 0, 0, 5_832_718, 0, 1];
pub const LANCE_FISH: &str = "Lance Fish";
pub const PALADIN_LOBSTER: &str = "Paladin Lobster";
pub const SCUTUM_CRAB: &str = "Scutum Crab";
pub const PRISM_POWDER: &str = "Vial of Military Prism Powder";
/// Beaucedine Glacier [S]'s message 7776 as LandSandBoat quotes it
/// (`NONDESCRIPT_MASS`, 7776 in both tables; its `IDs.lua` comment,
/// GPL-3.0-or-later, see NOTICE).
pub const NONDESCRIPT_MASS: &str = "A nondescript mass squirms hypnotically beneath the rock.";
const HERO_FISH_STAND_IN: &str = "You lure the creatures of the pool with the Goliath Worm. Obtained key items: Lance Fish, Paladin Lobster, Scutum Crab.";
const PORTAL_PASSAGE: &str = "The powder reveals a way beyond the Forbidding Portal.";

/// The heroes' state bits ([`Log::later`]): Songbirds' `Prog` (0-7) and
/// `Option`, the Bloodletter called; Blood of Heroes' `Prog` (0-5), the
/// vial held, the battle entered.
const S_PROG: u16 = 0x07;
const S_OPTION: u16 = 0x08;
const S_CALLED: u16 = 0x10;
const B_SHIFT: u16 = 8;
const B_PROG: u16 = 0x07 << B_SHIFT;
const B_VIAL: u16 = 0x08 << B_SHIFT;
const B_ENTERED: u16 = 0x10 << B_SHIFT;
const LATER_BITS: u16 = S_PROG | S_OPTION | S_CALLED | B_PROG | B_VIAL | B_ENTERED;

impl Log {
    pub fn songbirds_progress(self) -> u8 {
        (self.later & S_PROG) as u8
    }
    pub fn heroes_progress(self) -> u8 {
        ((self.later & B_PROG) >> B_SHIFT) as u8
    }
    fn set_songbirds(&mut self, p: u8) {
        self.later = (self.later & !S_PROG) | u16::from(p & 7);
    }
    fn set_heroes(&mut self, p: u8) {
        self.later = (self.later & !B_PROG) | (u16::from(p & 7) << B_SHIFT);
    }
    /// The two quests' key items held, by name.
    pub fn heroes_keys(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if (self.accepted(SONGBIRDS_IN_A_SNOWSTORM) && self.songbirds_progress() >= 4)
            || self.completed(SONGBIRDS_IN_A_SNOWSTORM)
        {
            out.extend([LANCE_FISH, PALADIN_LOBSTER, SCUTUM_CRAB]);
        }
        if self.later & B_VIAL != 0 {
            out.push(PRISM_POWDER);
        }
        out
    }
    /// Whether the Orcish Bloodletter is called up (`Prog` 6, called).
    pub fn bloodletter_up(self) -> bool {
        self.accepted(SONGBIRDS_IN_A_SNOWSTORM)
            && self.songbirds_progress() == 6
            && self.later & S_CALLED != 0
    }
    /// His defeat: `Prog` 7. `true` when it counted.
    pub fn bloodletter_defeated(&mut self) -> bool {
        if !self.bloodletter_up() {
            return false;
        }
        self.later &= !S_CALLED;
        self.set_songbirds(7);
        true
    }
    /// The Ghoyu's Reverie battle opens on arrival (`Prog` 3, the vial
    /// held: spent).
    pub fn enter_heroes_instance(&mut self) -> bool {
        if !self.accepted(BLOOD_OF_HEROES)
            || self.heroes_progress() != 3
            || self.later & B_VIAL == 0
        {
            return false;
        }
        self.later = (self.later & !B_VIAL) | B_ENTERED;
        true
    }
    /// The battle was entered and not yet won.
    pub fn heroes_entered(self) -> bool {
        self.accepted(BLOOD_OF_HEROES) && self.heroes_progress() == 3 && self.later & B_ENTERED != 0
    }
    /// The battle won: `Prog` 4.
    pub fn heroes_instance_won(&mut self) -> bool {
        if !self.heroes_entered() {
            return false;
        }
        self.later &= !B_ENTERED;
        self.set_heroes(4);
        true
    }
    /// The two quests' state for `.extras`' wings entry: per quest its
    /// status (0 available, 1 accepted, 2 complete) in bits 0-1 and its
    /// variables above (Songbirds: `Prog` 2-4, `Option` 5, called 6; Blood
    /// of Heroes: `Prog` 2-4, vial 5, entered 6).
    pub fn heroes_story(self) -> [u8; 2] {
        let s = |q| match self.status(q) {
            Status::Available => 0u8,
            Status::Accepted => 1,
            Status::Completed => 2,
        };
        let l = self.later;
        [
            s(SONGBIRDS_IN_A_SNOWSTORM) | ((l & 0x1f) as u8) << 2,
            s(BLOOD_OF_HEROES) | (((l >> B_SHIFT) & 0x1f) as u8) << 2,
        ]
    }
    /// The log with the wings entry's quest bytes applied (only onto a log
    /// holding neither quest, and only when valid); else unchanged.
    pub fn with_heroes_story(self, b: [u8; 2]) -> Self {
        if b == [0, 0] {
            return self;
        }
        if self.later != 0
            || self.status(SONGBIRDS_IN_A_SNOWSTORM) != Status::Available
            || self.status(BLOOD_OF_HEROES) != Status::Available
            || b.iter().any(|x| x & 0x80 != 0)
        {
            return self;
        }
        let mut r = self;
        for (q, st) in [
            (SONGBIRDS_IN_A_SNOWSTORM, b[0] & 3),
            (BLOOD_OF_HEROES, b[1] & 3),
        ] {
            match st {
                0 => {}
                1 => r.accepted |= 1 << q,
                2 => r.completed |= 1 << q,
                _ => return self,
            }
        }
        r.later = u16::from(b[0] >> 2) | (u16::from(b[1] >> 2) << B_SHIFT);
        if r.validate().is_err() {
            return self;
        }
        r
    }
    /// The two quests' variables against their statuses.
    pub(super) fn heroes_valid(self) -> bool {
        let l = self.later;
        let song = self.status(SONGBIRDS_IN_A_SNOWSTORM);
        let blood = self.status(BLOOD_OF_HEROES);
        l & !LATER_BITS == 0
            && (song != Status::Completed || l & (S_PROG | S_OPTION | S_CALLED) == 0)
            && (l & S_CALLED == 0 || (song == Status::Accepted && self.songbirds_progress() == 6))
            && (song != Status::Available || self.songbirds_progress() <= 1)
            && (blood == Status::Accepted || l & (B_PROG | B_VIAL | B_ENTERED) == 0)
            && self.heroes_progress() <= 5
            && (blood == Status::Available || song == Status::Completed)
    }
    /// The two quests' arrivals: Songbirds' 1 in Beaucedine Glacier [S]
    /// (`Prog` 1), Blood of Heroes' 6 in Xarcabard [S] (`Prog` 4).
    pub(super) fn heroes_arrival(&mut self, zone: u16) -> Option<Answer> {
        match zone {
            BEAUCEDINE_GLACIER_S
                if self.accepted(SONGBIRDS_IN_A_SNOWSTORM) && self.songbirds_progress() == 1 =>
            {
                self.set_songbirds(2);
                Some(Answer {
                    event: Some((1, Some(SONGBIRDS_ARRIVAL_PARAMS))),
                    ..page("The songbirds' trail leads into the snow.")
                })
            }
            XARCABARD_S if self.accepted(BLOOD_OF_HEROES) && self.heroes_progress() == 4 => {
                self.set_heroes(5);
                Some(event(6, "Examine the Wheel Rut once more."))
            }
            _ => None,
        }
    }
}

/// The two quests' steps at their actors. `None`: not theirs.
pub(super) fn heroes(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    if !log.completed(BONDS_THAT_NEVER_DIE) || !held.mission_twenty_five_done {
        return None;
    }
    let song = log.status(SONGBIRDS_IN_A_SNOWSTORM);
    let sp = log.songbirds_progress();
    if song != Status::Completed {
        return Some(match (actor, song) {
            (Rholont, Status::Available) if sp == 0 => {
                log.set_songbirds(1);
                event(113, "Rholont tells of songbirds lost in the snowstorm.")
            }
            (Rholont, Status::Available) if log.later & S_OPTION == 0 => {
                log.later |= S_OPTION;
                event(655, "Rholont awaits Daigraffeaux's word.")
            }
            (Rholont, Status::Available) => event(49, "Rholont awaits Daigraffeaux's word."),
            (Daigraffeaux, Status::Available) if sp == 1 => {
                log.begin(SONGBIRDS_IN_A_SNOWSTORM);
                log.later &= !S_OPTION;
                event(114, "Quest accepted: Songbirds in a Snowstorm.")
            }
            (Rholont, Status::Accepted) => event(656, "Make for Beaucedine Glacier."),
            (ColossalFootprint, Status::Accepted) if sp == 3 && held.goliath_worm => {
                log.set_songbirds(4);
                let mut a = event(3, HERO_FISH_STAND_IN);
                a.event = Some((3, Some([136, 0, 0, 0, 0, 0, 0, 0])));
                a.take = Some((Item::GoliathWorm, 1));
                a
            }
            (ColossalFootprint, Status::Accepted) if sp == 2 => {
                log.set_songbirds(3);
                event(2, "Something lurks beneath the colossal footprint.")
            }
            (RockyPerch, Status::Accepted) if sp == 3 && !held.goliath_worm => {
                let mut a = page(format!("{NONDESCRIPT_MASS} Obtained: Goliath Worm."));
                a.give = Some((Item::GoliathWorm, 1));
                a
            }
            (CharredFirewood, Status::Accepted) if sp == 4 && held.flint_stone => {
                log.set_songbirds(5);
                let mut a = event(4, "The firewood catches with a spark of flint.");
                a.take = Some((Item::FlintStone, 1));
                a
            }
            (CompressedSnow, Status::Accepted) if sp == 5 => {
                log.set_songbirds(6);
                event(5, "Something is buried beneath the snow.")
            }
            (CompressedSnow, Status::Accepted)
                if sp == 6 && log.later & S_CALLED == 0 && !held.bloodletter_present =>
            {
                log.later |= S_CALLED;
                event(27, "The Orcish Bloodletter bursts from the snow!")
            }
            (CompressedSnow, Status::Accepted) if sp == 7 => {
                log.complete(SONGBIRDS_IN_A_SNOWSTORM);
                log.later &= !(S_PROG | S_OPTION | S_CALLED);
                let mut a = completes(
                    event(
                        6,
                        "Quest complete: Songbirds in a Snowstorm. Obtained: Icarus Wing.",
                    ),
                    SONGBIRDS_IN_A_SNOWSTORM,
                );
                a.give = Some((Item::IcarusWing, 1));
                a
            }
            _ => return None,
        });
    }
    let blood = log.status(BLOOD_OF_HEROES);
    let bp = log.heroes_progress();
    let vial = log.later & B_VIAL != 0;
    Some(match (actor, blood) {
        (Rholont, Status::Available) => event(656, "Make for Xarcabard."),
        (AnimalSpoor, Status::Available) => {
            log.begin(BLOOD_OF_HEROES);
            log.set_heroes(0);
            event(1, "Quest accepted: Blood of Heroes.")
        }
        (WheelRut, Status::Accepted) if bp == 0 => {
            log.set_heroes(1);
            event(2, "Wheel ruts lead away through the snow.")
        }
        (AnimalSpoor, Status::Accepted) if bp == 1 => {
            log.set_heroes(2);
            log.later |= B_VIAL;
            event(3, format!("Obtained key item: {PRISM_POWDER}."))
        }
        (AnimalSpoor, Status::Accepted) if bp == 3 && !vial => {
            log.later = (log.later & !B_ENTERED) | B_VIAL;
            event(13, format!("Obtained key item: {PRISM_POWDER}."))
        }
        (AnimalSpoor, Status::Accepted) if bp == 3 => event(15, "Use the powder at the portal."),
        (ForbiddingPortal, Status::Accepted) if bp == 2 => {
            log.set_heroes(3);
            event(4, "The Forbidding Portal shimmers.")
        }
        // ENGINE-AUTHORED: the way into Ghoyu's Reverie.
        (ForbiddingPortal, Status::Accepted) if bp == 3 && vial => {
            let mut a = page(PORTAL_PASSAGE);
            a.passage = Some(crate::gate_passages::HEROES_PORTAL_INDEX);
            a
        }
        (WheelRut, Status::Accepted) if bp == 5 => {
            log.complete(BLOOD_OF_HEROES);
            log.later &= !(B_PROG | B_VIAL | B_ENTERED);
            let mut a = completes(
                event(7, "Quest complete: Blood of Heroes. Obtained: Ram Staff."),
                BLOOD_OF_HEROES,
            );
            a.give = Some((Item::RamStaff, 1));
            a
        }
        _ => return None,
    })
}

/// The two quests' owned events (the certification candidates).
pub fn heroes_scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    for e in [113, 114, 655, 49, 656] {
        out.push((SOUTHERN_SAN_DORIA_S, e, [0; 8]));
    }
    out.push((BEAUCEDINE_GLACIER_S, 1, SONGBIRDS_ARRIVAL_PARAMS));
    out.push((BEAUCEDINE_GLACIER_S, 3, [136, 0, 0, 0, 0, 0, 0, 0]));
    for e in [2, 4, 5, 6, 27] {
        out.push((BEAUCEDINE_GLACIER_S, e, [0; 8]));
    }
    for e in [1, 2, 3, 4, 6, 7, 13, 15] {
        out.push((XARCABARD_S, e, [0; 8]));
    }
    out
}

#[cfg(test)]
#[path = "heroes_tests.rs"]
mod tests;
