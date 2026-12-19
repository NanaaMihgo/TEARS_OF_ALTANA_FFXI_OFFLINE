//! re842: the battles of the three story instances (user decision
//! 2026-11-23: open the blocked story gates, inventing content where
//! retail data does not exist, retail prerequisites kept).
//!
//! - **Light in the Darkness** (Ruhotz Silvermines, 93): LandSandBoat's
//!   `light_in_the_darkness` instance, read as a reference: nine
//!   Sapphirine Quadav and one Sapphire Quadav at its spots (level 60);
//!   seven defeated win it; 30 minutes. Entered through the Corroded Door
//!   with the Mine Shaft Key (spent).
//! - **In a Haze of Glory** (Ghoyu's Reverie, 129): **ENGINE-AUTHORED**.
//!   LandSandBoat has no instance script (`TODO ... implementation of the
//!   instance`) and lists the zone's Orcish Footsoldiers, Orcish
//!   Hexspinners and Goblin Poisoners without a position; the battle is two
//!   Orc and Goblin squads at those owned rows, placed on the owned floor
//!   near the entry (levels 70-72): all defeated win it. Entered through the
//!   Wooden Crates with the Number Eight Shelter Key (spent).
//! - **A Nation on the Brink** (WotG mission 14, Everbloom Hollow, 86):
//!   **ENGINE-AUTHORED** likewise: the Beastmen Confederate's Orcish
//!   Gladiators, Nickel Quadav and Yagudo Missionaries (levels 73-75) with
//!   a Ruby Quadav and a Yagudo Abbot leading them, at owned rows
//!   LandSandBoat lists without a position, on the owned floor beyond the
//!   entry: all defeated win it. Entered through Batallia Downs [S]'s
//!   Underpass Hatch once its event has played.
//!
//! - **Bonds That Never Die** (re847, Everbloom Hollow, 86):
//!   **ENGINE-AUTHORED**: LandSandBoat finishes an Everbloom Hollow event
//!   10000 (`Prog` 4 and the `setPos` back into Jugner Forest [S]) with no
//!   instance or monsters; the battle is One-eyed Gwajboj (the zone's own
//!   Orc row, notorious) with two Orcish Gladiators and an Orcish
//!   Hexspinner (levels 70-73) at owned rows, standing at WotG 14's spots:
//!   all defeated win it, and the way back follows at once.
//!
//! - **Dungeons and Dancers** and **Distorter of Time** (re870, WotG
//!   missions 23 and 24, Everbloom Hollow and Ruhotz Silvermines):
//!   **ENGINE-AUTHORED**: LandSandBoat finishes an event 10000 in each
//!   zone (status and the `setPos` into Beaucedine Glacier [S]) with no
//!   instance or monsters; the battles are three Orcish Veterans and three
//!   Darksteel Quadav at the zones' own owned rows (LandSandBoat's looks),
//!   standing at WotG 14's and Light in the Darkness's spots, levels 73-75:
//!   all defeated win them, and the way back follows at once. Entered with
//!   the Aroma Bug (status 1) or the Umbra Bug (spent) through the
//!   instances' passages.
//!
//! - **Darkness Descends** (WotG mission 37, the Throne Room [S], 156):
//!   **ENGINE-AUTHORED**: LandSandBoat finishes a battlefield event 32001
//!   whose battlefield it does not have and lists the zone's Shadow Lord
//!   without a pool or a position; the battle is the Shadow Lord at the
//!   zone's own first row, in its first arena (level 75, notorious).
//!   Entered through the hall's own door (`wotg::throne_door`, a same-area
//!   re-entry); won, LandSandBoat's `setPos` before the door follows.
//!
//! - **Stonewalled** (Seekers of Adoulin 3-6-3, Cirdas Caverns [U], 271):
//!   **ENGINE-AUTHORED**: LandSandBoat finishes the zone's event 1000 with
//!   no instance; its `mob_spawn_points` place the Primogenial Marolith and
//!   nine Gargouille Drudges (and the allies Ingrid, Olaviaud and Pempoint,
//!   which the engine leaves out) without levels. The battle is the
//!   Marolith and the four Drudges nearest it at those spots (level 75; the
//!   Marolith notorious): all defeated win it. Entered from Kamihr Drifts'
//!   Hollowed Pathway (`gate_passages`); won, 1000 plays and LandSandBoat's
//!   `setPos` into Cirdas Caverns follows.
//!
//! The monsters are quest monsters (`crate::quest_spawns`, the `troop`
//! rows on the ordinary field profile): called up into the live
//! population while the battle is open, dismissed before a save or a
//! departure. The battle itself is session state (never saved), as WotG
//! mission 7's battlefield: an arrival elsewhere, a restore, the time limit
//! or the character's fall ends it; its quest's own state says what a lost
//! battle costs (the spent key).
use crate::quest_spawns::{Caller, Spawn};

/// The three instance battles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Light,
    Haze,
    Nation,
    /// re847.
    Bonds,
    /// re861: Seekers of Adoulin 2-7-1's sluice battle. re871: in Rala
    /// Waterways [U], LandSandBoat's `behind_the_sluices` (25900): its four
    /// foes at their own rows and spots, Arciela beside the character (a
    /// guest alter ego, `authority::trust_actions`); all four defeated win
    /// it (LandSandBoat's `enemiesDefeated == 4`).
    Sluices,
    /// re870: WotG missions 23 and 24 (ENGINE-AUTHORED).
    Dancers,
    Distorter,
    /// re870: Blood of Heroes in Ghoyu's Reverie (ENGINE-AUTHORED).
    Heroes,
    /// re906: Fire in the Hole (Ruhotz Silvermines), Honor Under Fire and
    /// What Price Loyalty (Everbloom Hollow), WotG missions 31 and 32
    /// (Ghoyu's Reverie); all ENGINE-AUTHORED.
    Fire,
    Honor,
    Loyalty,
    Prelude,
    Crescendo,
    /// re906: WotG mission 33 (Ghoyu's Reverie; ENGINE-AUTHORED).
    Maw,
    /// WotG mission 37 in the Throne Room [S]'s first arena
    /// (ENGINE-AUTHORED: LandSandBoat has no battlefield for it): the
    /// Shadow Lord at the zone's own first row; his defeat wins it.
    Darkness,
    /// Seekers of Adoulin 3-6-3 in Cirdas Caverns [U] (ENGINE-AUTHORED
    /// battle at LandSandBoat's spawn rows): the Primogenial Marolith and
    /// four of its Gargouille Drudges; all defeated win it.
    Stonewalled,
}

pub const RUHOTZ_SILVERMINES: u16 = 93;
pub const GHOYUS_REVERIE: u16 = 129;
pub const EVERBLOOM_HOLLOW: u16 = 86;
/// The time limit (LandSandBoat's 30 minutes for Light in the Darkness;
/// ENGINE-AUTHORED the same for the other two) in 60 Hz ticks.
pub const LIMIT: u32 = 30 * 60 * 60;
/// Light in the Darkness: seven of the ten Quadav (LandSandBoat's
/// `deadCount >= 7`).
pub const LIGHT_GOAL: usize = 7;

impl Kind {
    pub const ALL: [Self; 16] = [
        Self::Light,
        Self::Haze,
        Self::Nation,
        Self::Bonds,
        Self::Sluices,
        Self::Dancers,
        Self::Distorter,
        Self::Heroes,
        Self::Fire,
        Self::Honor,
        Self::Loyalty,
        Self::Prelude,
        Self::Crescendo,
        Self::Maw,
        Self::Darkness,
        Self::Stonewalled,
    ];
    pub fn zone(self) -> u16 {
        match self {
            Self::Light | Self::Distorter | Self::Fire => RUHOTZ_SILVERMINES,
            Self::Haze | Self::Heroes | Self::Prelude | Self::Crescendo | Self::Maw => {
                GHOYUS_REVERIE
            }
            Self::Nation | Self::Bonds | Self::Dancers | Self::Honor | Self::Loyalty => {
                EVERBLOOM_HOLLOW
            }
            Self::Sluices => crate::soa::RALA_WATERWAYS_U,
            Self::Darkness => crate::wotg::THRONE_ROOM_S,
            Self::Stonewalled => crate::soa::chapter_three_late::CIRDAS_CAVERNS_U,
        }
    }
    pub fn caller(self) -> Caller {
        match self {
            Self::Light => Caller::CrystalWar(crate::crystal_war::LIGHT_IN_THE_DARKNESS),
            Self::Haze => Caller::CrystalWar(crate::crystal_war::IN_A_HAZE_OF_GLORY),
            Self::Nation => Caller::Wings(crate::wotg::A_NATION_ON_THE_BRINK),
            Self::Bonds => Caller::CrystalWar(crate::crystal_war::BONDS_THAT_NEVER_DIE),
            Self::Sluices => Caller::Adoulin(crate::soa::BEHIND_THE_SLUICES),
            Self::Dancers => Caller::Wings(crate::wotg::DUNGEONS_AND_DANCERS),
            Self::Distorter => Caller::Wings(crate::wotg::DISTORTER_OF_TIME),
            Self::Heroes => Caller::CrystalWar(crate::crystal_war::BLOOD_OF_HEROES),
            Self::Fire => Caller::CrystalWar(crate::crystal_war::FIRE_IN_THE_HOLE),
            Self::Honor => Caller::CrystalWar(crate::crystal_war::HONOR_UNDER_FIRE),
            Self::Loyalty => Caller::CrystalWar(crate::crystal_war::WHAT_PRICE_LOYALTY),
            Self::Prelude => Caller::Wings(crate::wotg::PRELUDE_TO_A_STORM),
            Self::Crescendo => Caller::Wings(crate::wotg::STORMS_CRESCENDO),
            Self::Maw => Caller::Wings(crate::wotg::INTO_THE_BEASTS_MAW),
            Self::Darkness => Caller::Wings(crate::wotg::DARKNESS_DESCENDS),
            Self::Stonewalled => Caller::Adoulin(crate::soa::chapter_three_late::STONEWALLED),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "Light in the Darkness",
            Self::Haze => "In a Haze of Glory",
            Self::Nation => "A Nation on the Brink",
            Self::Bonds => "Bonds That Never Die",
            Self::Sluices => "Behind the Sluices",
            Self::Dancers => "Dungeons and Dancers",
            Self::Distorter => "Distorter of Time",
            Self::Heroes => "Blood of Heroes",
            Self::Fire => "Fire in the Hole",
            Self::Honor => "Honor Under Fire",
            Self::Loyalty => "What Price Loyalty",
            Self::Prelude => "Prelude to a Storm",
            Self::Crescendo => "Storm's Crescendo",
            Self::Maw => "Into the Beast's Maw",
            Self::Darkness => "Darkness Descends",
            Self::Stonewalled => "Stonewalled",
        }
    }
    /// The instance's monsters (table order).
    pub fn spawns(self) -> impl Iterator<Item = &'static Spawn> {
        let caller = self.caller();
        crate::quest_spawns::zone_spawns(self.zone()).filter(move |s| s.caller == caller)
    }
    /// The defeats that win it.
    pub fn goal(self) -> usize {
        match self {
            Self::Light => LIGHT_GOAL,
            _ => self.spawns().count(),
        }
    }
    /// The battle quest monster `id` belongs to.
    pub fn of(id: u32) -> Option<Self> {
        let s = crate::quest_spawns::spawn(id)?;
        Self::ALL
            .into_iter()
            .find(|k| k.zone() == s.zone && k.caller() == s.caller)
    }
}

/// The log lines of a battle (engine text).
pub mod text {
    pub const LIGHT_BEGINS: &str = "Sapphirine Quadav block the mine shaft! Defeat seven of them.";
    pub const HAZE_BEGINS: &str =
        "Orcs and Goblins have overrun the number eight shelter! Drive them out.";
    pub const NATION_BEGINS: &str =
        "The Beastmen Confederate's vanguard holds the hollow! Defeat them all.";
    pub const BONDS_BEGINS: &str =
        "One-eyed Gwajboj's warband blocks the way to Count Aurchiat! Defeat them all.";
    pub const BONDS_WON: &str = "The warband is broken. You make your way back to Jugner Forest.";
    /// re861 (ENGINE text); re871: the four foes of Rala Waterways [U].
    pub const SLUICES_BEGINS: &str =
        "The Keeper, Mistdagger and The Briars lie in wait beyond the sluices! Defeat all four.";
    pub const SLUICES_WON: &str = "The four are defeated. The way back to the waterway lies open.";
    pub const LIGHT_WON: &str =
        "The Quadav are routed. The Lacuna Whorl leads back to the Pashhow Marshlands.";
    pub const HAZE_WON: &str = "The shelter is secure. The Lacuna Whorl leads back to the citadel.";
    pub const NATION_WON: &str =
        "The vanguard is broken. The Lacuna Whorl leads back to Batallia Downs.";
    /// re870 (ENGINE text).
    pub const DANCERS_BEGINS: &str =
        "Orcish Veterans lie in wait for the dancers in the hollow! Defeat them all.";
    pub const DANCERS_WON: &str =
        "The Orcs are routed. Cait Sith's trail leads back to Beaucedine Glacier.";
    pub const DISTORTER_BEGINS: &str =
        "Darksteel Quadav guard the shaft where time runs strange! Defeat them all.";
    pub const DISTORTER_WON: &str =
        "The Quadav are routed. Cait Sith's trail leads back to Beaucedine Glacier.";
    pub const HEROES_BEGINS: &str = "Orcs hold the reverie where the heroes fell! Defeat them all.";
    pub const HEROES_WON: &str = "The Orcs are routed. The way leads back to Xarcabard.";
    /// re906 (ENGINE text).
    pub const FIRE_BEGINS: &str = "Iron Quadav hold the old silvermine workings! Defeat them all.";
    pub const FIRE_WON: &str = "The Quadav are routed. The adit leads back to North Gustaberg.";
    pub const HONOR_BEGINS: &str =
        "The Beastman Ensign's warband waits in the hollow! Defeat them all.";
    pub const HONOR_WON: &str = "The warband is broken. The way leads back to Vunkerl Inlet.";
    pub const LOYALTY_BEGINS: &str =
        "Orcish Troopers bar the way beyond the portal! Defeat them all.";
    pub const LOYALTY_WON: &str = "The Orcs are routed. The way leads back to Xarcabard.";
    pub const PRELUDE_BEGINS: &str =
        "Yagudo lie in wait in the underground passage! Defeat them all.";
    pub const PRELUDE_WON: &str =
        "The Yagudo are routed. The Federation's preparations can go ahead.";
    pub const CRESCENDO_BEGINS: &str =
        "Quadav lie in wait in the underground passage! Defeat them all.";
    pub const CRESCENDO_WON: &str =
        "The Quadav are routed. The Republic's preparations can go ahead.";
    pub const MAW_BEGINS: &str =
        "Yagudo Theologists hold the passage beneath the baileys! Defeat them all.";
    pub const MAW_WON: &str = "The Yagudo are routed. The way leads back to the baileys.";
    /// Mission 37 (ENGINE text).
    pub const DARKNESS_BEGINS: &str = "The Shadow Lord rises from his throne! Defeat him.";
    pub const DARKNESS_WON: &str = "The Shadow Lord falls. The darkness in the throne room lifts.";
    /// Seekers of Adoulin 3-6-3 (ENGINE text).
    pub const STONEWALLED_BEGINS: &str =
        "The Primogenial Marolith and its Gargouille Drudges bar the cavern! Defeat them all.";
    pub const STONEWALLED_WON: &str =
        "The Marolith crumbles. The way through the caverns lies open.";
    pub const LOST: &str = "The instance battle is lost.";
    pub const NO_FLOOR: &str = "The instance battle cannot be fought here.";
}

/// An open instance battle (session state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battle {
    pub kind: Kind,
    /// Defeated monsters (bit `n`: the kind's `n`th spawn).
    defeated: u32,
    /// Ticks spent.
    spent: u32,
    /// Won: the quest has moved on; the monsters still standing stay.
    won: bool,
    /// Lost (the time limit or the character's fall): nothing more counts;
    /// the monsters stay until the character leaves.
    lost: bool,
}

impl Battle {
    pub fn open(kind: Kind) -> Self {
        Self {
            kind,
            defeated: 0,
            spent: 0,
            won: false,
            lost: false,
        }
    }
    fn index(self, id: u32) -> Option<usize> {
        self.kind.spawns().position(|s| s.id == id)
    }
    /// Whether quest monster `id` is up for this battle (one of its own,
    /// not yet defeated).
    pub fn calls(self, id: u32) -> bool {
        self.index(id)
            .is_some_and(|i| i < 32 && self.defeated & (1 << i) == 0)
    }
    /// `id` defeated: `true` when it counted.
    pub fn defeat(&mut self, id: u32) -> bool {
        if !self.calls(id) {
            return false;
        }
        let i = self.index(id).unwrap();
        self.defeated |= 1 << i;
        true
    }
    pub fn defeats(self) -> usize {
        self.defeated.count_ones() as usize
    }
    /// The goal reached, not yet credited (nor lost).
    pub fn winning(self) -> bool {
        !self.won && !self.lost && self.defeats() >= self.kind.goal()
    }
    pub fn lost(self) -> bool {
        self.lost
    }
    pub fn lose(&mut self) {
        if !self.won {
            self.lost = true;
        }
    }
    pub fn won(self) -> bool {
        self.won
    }
    pub fn credit(&mut self) {
        self.won = true;
    }
    /// One 60 Hz tick; `true` once, at the time limit (a won or lost
    /// battle never times out).
    pub fn tick(&mut self) -> bool {
        if self.won || self.lost {
            return false;
        }
        self.spent = self.spent.saturating_add(1);
        self.spent >= LIMIT
    }
    pub fn begins(self) -> &'static str {
        match self.kind {
            Kind::Light => text::LIGHT_BEGINS,
            Kind::Haze => text::HAZE_BEGINS,
            Kind::Nation => text::NATION_BEGINS,
            Kind::Bonds => text::BONDS_BEGINS,
            Kind::Sluices => text::SLUICES_BEGINS,
            Kind::Dancers => text::DANCERS_BEGINS,
            Kind::Distorter => text::DISTORTER_BEGINS,
            Kind::Heroes => text::HEROES_BEGINS,
            Kind::Fire => text::FIRE_BEGINS,
            Kind::Honor => text::HONOR_BEGINS,
            Kind::Loyalty => text::LOYALTY_BEGINS,
            Kind::Prelude => text::PRELUDE_BEGINS,
            Kind::Crescendo => text::CRESCENDO_BEGINS,
            Kind::Maw => text::MAW_BEGINS,
            Kind::Darkness => text::DARKNESS_BEGINS,
            Kind::Stonewalled => text::STONEWALLED_BEGINS,
        }
    }
    pub fn won_text(self) -> &'static str {
        match self.kind {
            Kind::Light => text::LIGHT_WON,
            Kind::Haze => text::HAZE_WON,
            Kind::Nation => text::NATION_WON,
            Kind::Bonds => text::BONDS_WON,
            Kind::Sluices => text::SLUICES_WON,
            Kind::Dancers => text::DANCERS_WON,
            Kind::Distorter => text::DISTORTER_WON,
            Kind::Heroes => text::HEROES_WON,
            Kind::Fire => text::FIRE_WON,
            Kind::Honor => text::HONOR_WON,
            Kind::Loyalty => text::LOYALTY_WON,
            Kind::Prelude => text::PRELUDE_WON,
            Kind::Crescendo => text::CRESCENDO_WON,
            Kind::Maw => text::MAW_WON,
            Kind::Darkness => text::DARKNESS_WON,
            Kind::Stonewalled => text::STONEWALLED_WON,
        }
    }
    /// The ticks of the time limit left.
    pub fn remaining(self) -> u32 {
        LIMIT.saturating_sub(self.spent)
    }
    /// re906: the whole minutes of the time limit left.
    pub fn minutes_left(self) -> u32 {
        LIMIT.saturating_sub(self.spent) / (60 * 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_battles_have_their_owned_rows_and_goals() {
        let light: Vec<_> = Kind::Light.spawns().collect();
        assert_eq!(light.len(), 10);
        assert_eq!(Kind::Light.goal(), 7);
        assert!(light.iter().all(|s| s.level() == 60 && s.model == 671));
        assert_eq!(light.iter().filter(|s| !s.troop).count(), 1);
        assert_eq!(light[9].name, "Sapphire Quadav");
        assert_eq!(light[0].id, 0x0105_d030);
        let haze: Vec<_> = Kind::Haze.spawns().collect();
        assert_eq!((haze.len(), Kind::Haze.goal()), (6, 6));
        assert!(haze.iter().all(|s| s.troop && s.zone == GHOYUS_REVERIE));
        let nation: Vec<_> = Kind::Nation.spawns().collect();
        assert_eq!((nation.len(), Kind::Nation.goal()), (8, 8));
        assert_eq!(nation.iter().filter(|s| !s.troop).count(), 2);
        for k in Kind::ALL {
            for s in k.spawns() {
                assert_eq!(Kind::of(s.id), Some(k));
                // Never a field spawn: the released field table stays.
                assert!(crate::field_spawns::spawn(s.id).is_none());
            }
        }
        assert_eq!(Kind::of(crate::wotg::GALARHIGG), None);
        // The doors stay undrawn markers in reach where a quest answers at
        // them too (the Wooden Crates are In a Haze of Glory's actor).
        use crate::gate_passages as gp;
        let crates = crate::lsb_npcs::site_model(gp::WOODEN_CRATES);
        assert!(crates.is_some());
        assert_eq!(crates, crate::lsb_npcs::site_model(gp::UNDERPASS_HATCH));
        assert_eq!(
            crate::lsb_npcs::talk_reach(gp::WOODEN_CRATES, glam::Vec3::ZERO),
            crate::lsb_npcs::TALK_REACH
        );
    }

    #[test]
    fn a_battle_counts_each_defeat_once_and_wins_at_its_goal() {
        let mut b = Battle::open(Kind::Light);
        let ids: Vec<u32> = Kind::Light.spawns().map(|s| s.id).collect();
        assert!(!b.defeat(0x0105_d0ff) && !b.defeat(crate::wotg::GALARHIGG));
        for (n, id) in ids.iter().take(6).enumerate() {
            assert!(b.calls(*id) && b.defeat(*id) && !b.defeat(*id));
            assert!(!b.calls(*id));
            assert_eq!(b.defeats(), n + 1);
            assert!(!b.winning());
        }
        assert!(b.defeat(ids[9]) && b.winning());
        b.credit();
        assert!(b.won() && !b.winning());
        // The three left stay up; a won battle never times out.
        assert!(b.calls(ids[6]));
        for _ in 0..LIMIT + 1 {
            assert!(!b.tick());
        }
        let mut t = Battle::open(Kind::Haze);
        for _ in 1..LIMIT {
            assert!(!t.tick());
        }
        assert!(t.tick());
        // Lost: nothing more counts, the monsters stay up.
        t.lose();
        let ids: Vec<u32> = Kind::Haze.spawns().map(|s| s.id).collect();
        for id in &ids {
            assert!(t.defeat(*id));
        }
        assert!(t.lost() && !t.winning() && !t.tick());
    }
}
