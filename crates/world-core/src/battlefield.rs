//! Generic battlefield instance (`docs/ZILART_INVENTORY.md` foundation 3):
//! a timed entry that ends in a win or a loss, with persisted wins. The
//! Rise of the Zilart battlefields are its first content. Names follow the
//! inventory; time limits are authored offline policy. No arena area exists,
//! so each Zilart battlefield is entered from an authored interactable in a
//! stand-in zone (`zilart_missions`).
//!
//! A battlefield with `opponents` is a real fight: entering it wakes those
//! authored hostiles (`zilart_zones::battlefield_foes`) in the stand-in zone,
//! and it is won only when every one of them has been defeated through the
//! ordinary combat round. A battlefield with an `arena` stages its opponents
//! in that separate battlefield zone instead (`zilart_zones::ARENA_ZONES`):
//! entering it at its entrance opens the record, the host then carries the
//! player into the arena through the typed `zilart_zones::ArenaPassage`
//! (`zilart_zones::battlefield_transfer`), the opponents are woken on that
//! arrival ([`wake_arena`]), and once the battlefield closes the host carries
//! the player back. The battlefield without opponents (Apocalypse Nigh) keeps
//! the 26S authored outcome (a second examine records the win) everywhere the
//! catalog lacks the 27R `zilart-paradox.rules` policy; with it, the appended
//! index 7 is its real fight in Empyreal Paradox (`zilart_paradox`). The timer is real (a 60 Hz tick
//! count); expiring it, or being knocked out inside, is a loss.
use crate::zilart_zones::{self as z, Hostile};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battlefield {
    pub name: &'static str,
    /// The Zilart mission step this battlefield gates.
    pub step: u8,
    /// Authored time limit (ticks).
    pub limit: u32,
    /// Authored opponents staged in the stand-in zone (or in `arena`); empty
    /// for an authored outcome. At most eight (one defeat bit each).
    pub opponents: &'static [Hostile],
    /// The separate battlefield zone (area ordinal) holding `opponents`, if
    /// they are not staged in the entrance's own zone.
    pub arena: Option<u16>,
}
const MINUTES: u32 = 60 * 60;
/// From checkpoint 27R, index 7 is Apocalypse Nigh's real fight in Empyreal
/// Paradox (`zilart_paradox`), appended so every earlier index keeps its
/// meaning. Index 6 stays the authored outcome for every catalog without the
/// `zilart-paradox.rules` policy and for a save that opened or won it. Both
/// gate step 19 and are late battlefields ([`ZILART_LATE`]): a save past
/// step 19 holds exactly one of their two wins. The BCF1 layout is
/// unchanged: index 7 fits its open-index byte and its 16 win bits.
pub const ZILART: [Battlefield; 8] = [
    Battlefield {
        name: "Sacrificial Chamber: The Temple of Uggalepih",
        step: 3,
        limit: 30 * MINUTES,
        opponents: &z::RANCOR_FOES,
        arena: None,
    },
    Battlefield {
        name: "Chamber of Oracles: Through the Quicksand Caves",
        step: 5,
        limit: 30 * MINUTES,
        opponents: &z::ORACLES_FOES,
        arena: None,
    },
    Battlefield {
        name: "Stellar Fulcrum: Return to Delkfutt's Tower",
        step: 7,
        limit: 30 * MINUTES,
        opponents: &z::FULCRUM_FOES,
        arena: Some(z::STELLAR_FULCRUM.area),
    },
    Battlefield {
        name: "La'Loff Amphitheater: Ark Angels",
        step: 13,
        limit: 30 * MINUTES,
        opponents: &z::LALOFF_FOES,
        arena: Some(z::LALOFF_AMPHITHEATER.area),
    },
    Battlefield {
        name: "The Celestial Nexus",
        step: 15,
        limit: 30 * MINUTES,
        opponents: &z::NEXUS_FOES,
        arena: None,
    },
    Battlefield {
        name: "Riverne - Site #B01: Storms of Fate",
        step: 17,
        limit: 30 * MINUTES,
        opponents: &z::RIVERNE_FOES,
        arena: Some(z::RIVERNE_B01.area),
    },
    // Authored outcome. BG-Wiki places retail Apocalypse Nigh later than this
    // line does: a quest that needs ZM17, Chains of Promathia 8-4 and Shadows
    // of the Departed, fought in Empyreal Paradox. Here it is the Sealed Shrine stand-in of step 20 (a
    // Ru'Aun Pincerstone); Empyreal Paradox is not registered (its arena
    // floors do not render in the owned bake).
    Battlefield {
        name: "Sealed Shrine: Apocalypse Nigh",
        step: 19,
        limit: 30 * MINUTES,
        opponents: &[],
        arena: None,
    },
    // Apocalypse Nigh's fight (27R): Kam'lanaut and Eald'narche together on
    // Empyreal Paradox's second arena (BG-Wiki "Apocalypse Nigh": both fought
    // at once), opened at the same Pincerstone where the catalog carries the
    // `zilart-paradox.rules` policy and CoP 8-4 Dawn is complete.
    Battlefield {
        name: "Empyreal Paradox: Apocalypse Nigh",
        step: 19,
        limit: 30 * MINUTES,
        opponents: &crate::zilart_paradox::NIGH_FOES,
        arena: Some(crate::landscapes::EMPYREAL_PARADOX),
    },
];
/// The two late Zilart battlefields of step 19 (27R): the authored outcome
/// (6) and the Empyreal Paradox fight (7). A save past step 19 holds exactly
/// one of their wins; one at or before it holds neither.
pub const ZILART_LATE: [usize; 2] = [6, 7];
/// The level cap of the open story battlefield, if LandSandBoat's scripts
/// give it one that its opponents here are made for: 75 for the Zilart line's
/// first five and for One to be Feared, The Warrior's Path, When Angels Fall
/// and Dawn. ENGINE: Promathia's lower caps (30 to 60) are not applied, since
/// the opponents of those fights are authored at levels 70 to 75.
pub fn level_cap(state: &crate::authority::State) -> Option<u8> {
    let zilart = state.battlefields.active_index();
    let promathia = state.cop_battlefields.active_index();
    (matches!(zilart, Some(0..=4)) || matches!(promathia, Some(14 | 17 | 22 | 26))).then_some(75)
}

/// The battlefield gating a Zilart step, if any.
pub fn for_step(step: u8) -> Option<usize> {
    ZILART.iter().position(|b| b.step == step)
}
impl Battlefield {
    /// Whether this battlefield is won by a real fight rather than an
    /// authored outcome.
    pub fn fought(&self) -> bool {
        !self.opponents.is_empty()
    }
    /// Whether the opponents wait in a separate battlefield zone.
    pub fn remote(&self) -> bool {
        self.arena.is_some()
    }
    /// Position of `actor` among this battlefield's opponents.
    pub fn opponent(&self, actor: u32) -> Option<usize> {
        self.opponents.iter().position(|o| o.id == actor)
    }
    /// The defeat bits of the opponents that must fall to win it: every
    /// opponent but a master's called pet (`crate::monster_pets`: Head
    /// Wind's Shikaree Z's Wyvern and Shikaree X's Rabbit, which their
    /// masters call and which, as LandSandBoat's battlefield has it, are no
    /// condition of the win).
    pub fn must_fall(&self) -> u32 {
        self.opponents
            .iter()
            .enumerate()
            .filter(|(_, o)| !crate::monster_pets::called(o.id))
            .fold(0, |mask, (i, _)| mask | 1 << i)
    }
}

/// Arrival in a battlefield arena while its battlefield is open wakes every
/// opponent still standing as a fresh instance at its home (as entering a
/// same-zone battlefield does), whatever the arena's saved visit held. The
/// host applies it to the arriving checkpoint before the one durable travel
/// commit. `Ok(false)` (nothing changed) for any other area or record.
pub fn wake_arena(
    area: Option<&crate::area::Definition>,
    fields: &Record,
    combat: &mut crate::area_combat::Population,
    motion: &mut crate::area_motion::Motion,
) -> Result<bool, String> {
    wake(
        area,
        fields.active().map(|(b, _)| b),
        |id| fields.standing(id),
        combat,
        motion,
    )
}
/// [`wake_arena`] for a later line's battlefield ledger (Chains of
/// Promathia's Spires, BCF2).
pub fn wake_line_arena<L: crate::mission_line::Line>(
    area: Option<&crate::area::Definition>,
    fields: &Ledger<L>,
    combat: &mut crate::area_combat::Population,
    motion: &mut crate::area_motion::Motion,
) -> Result<bool, String> {
    wake(
        area,
        fields.active().map(|(b, _)| b),
        |id| fields.standing(id),
        combat,
        motion,
    )
}
fn wake(
    area: Option<&crate::area::Definition>,
    open: Option<&Battlefield>,
    standing: impl Fn(u32) -> bool,
    combat: &mut crate::area_combat::Population,
    motion: &mut crate::area_motion::Motion,
) -> Result<bool, String> {
    let (Some(area), Some(b)) = (area, open) else {
        return Ok(false);
    };
    if b.arena != Some(area.binding().area_ordinal) {
        return Ok(false);
    }
    for o in b.opponents.iter().filter(|o| standing(o.id)) {
        let actor = area
            .actor(o.id)
            .ok_or("Battlefield arena opponent missing")?;
        combat.prepare_trial_actor(o.id)?;
        motion.prepare_trial_actor(actor)?;
    }
    Ok(true)
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 8] = b"FFXIBCF1";

/// A logged battlefield event (battle log only; not persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Entered,
    /// Every opponent was defeated in combat, or (battlefields without
    /// opponents) the authored resolution.
    Won,
    TimedOut,
    Fell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// (battlefield index, remaining ticks) while inside.
    active: Option<(u8, u32)>,
    /// Opponents of the open battlefield already defeated (bit per
    /// `opponents` index); zero outside a fight.
    defeated: u8,
    wins: u16,
}
impl Record {
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn active(&self) -> Option<(&'static Battlefield, u32)> {
        self.active.map(|(i, r)| (&ZILART[usize::from(i)], r))
    }
    pub fn won(&self, index: usize) -> bool {
        index < ZILART.len() && self.wins & (1 << index) != 0
    }
    /// Enter a battlefield (one at a time); `false` while inside one.
    pub fn enter(&mut self, index: usize) -> bool {
        if index >= ZILART.len() || self.active.is_some() {
            return false;
        }
        self.active = Some((index as u8, ZILART[index].limit));
        self.defeated = 0;
        true
    }
    /// Whether opponent `actor` of the open battlefield is still standing.
    pub fn standing(&self, actor: u32) -> bool {
        self.active().is_some_and(|(b, _)| {
            b.opponent(actor)
                .is_some_and(|i| self.defeated & (1 << i) == 0)
        })
    }
    /// Names of the open battlefield's opponents still standing.
    pub fn remaining(&self) -> Vec<&'static str> {
        self.active().map_or_else(Vec::new, |(b, _)| {
            b.opponents
                .iter()
                .enumerate()
                .filter(|(i, _)| self.defeated & (1 << i) == 0)
                .map(|(_, o)| o.name)
                .collect()
        })
    }
    /// Record the defeat of a standing opponent of the open battlefield.
    /// `Some(true)` once every opponent has fallen (the caller then resolves
    /// the win together with its mission step); `None` for anything else.
    pub fn defeat(&mut self, actor: u32) -> Option<bool> {
        if !self.standing(actor) {
            return None;
        }
        let (b, _) = self.active()?;
        self.defeated |= 1 << b.opponent(actor)?;
        Some(u32::from(self.defeated) == (1u32 << b.opponents.len()) - 1)
    }
    /// Resolve the active battlefield; a win is recorded permanently.
    pub fn resolve(&mut self, outcome: Outcome) -> Option<usize> {
        let (i, _) = self.active.take()?;
        self.defeated = 0;
        if outcome == Outcome::Won {
            self.wins |= 1 << i;
        }
        Some(usize::from(i))
    }
    /// The timer expiring is a loss.
    pub fn tick(&mut self) -> Option<Outcome> {
        let (_, remaining) = self.active.as_mut()?;
        *remaining -= 1;
        if *remaining == 0 {
            self.active = None;
            self.defeated = 0;
            return Some(Outcome::Lost);
        }
        None
    }
    /// Index of the battlefield currently entered, if any.
    pub fn active_index(&self) -> Option<usize> {
        self.active.map(|(i, _)| usize::from(i))
    }
    /// Wins and the open instance must agree with the Zilart line: a win is
    /// only recorded for a step already completed (wins and completion are
    /// committed together), and only the current step's battlefield may be
    /// open.
    pub fn consistent_with(&self, completed: u8) -> Result<(), String> {
        // The step in progress may hold its win: `crate::story_beats` may ask
        // for more after the fight.
        for (i, b) in ZILART.iter().enumerate() {
            if !ZILART_LATE.contains(&i)
                && self.won(i) != (completed > b.step)
                && !(completed == b.step && self.won(i))
            {
                return Err("Battlefield wins disagree with Zilart progress".into());
            }
        }
        // Step 19 (27R): exactly one of its two wins once it is complete,
        // at most one while it is in progress, none before. For every record
        // without index 7 this is the old rule for index 6.
        let late = ZILART_LATE.iter().filter(|i| self.won(**i)).count();
        let last = ZILART[ZILART_LATE[0]].step;
        if late != usize::from(completed > last) && !(completed == last && late == 1) {
            return Err("Battlefield wins disagree with Zilart progress".into());
        }
        if self
            .active
            .is_some_and(|(i, _)| ZILART[usize::from(i)].step != completed)
        {
            return Err("Open battlefield is not the current Zilart step's".into());
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        let ok = self.wins >> ZILART.len() == 0
            && match self.active {
                None => self.defeated == 0,
                Some((i, r)) => ZILART.get(usize::from(i)).is_some_and(|b| {
                    // A fight with every opponent down is already resolved.
                    let all = (1u32 << b.opponents.len()) - 1;
                    r > 0
                        && r <= b.limit
                        && u32::from(self.defeated) & !all == 0
                        && (!b.fought() || u32::from(self.defeated) != all)
                }),
            };
        if ok {
            Ok(())
        } else {
            Err("Invalid battlefield record".into())
        }
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        if let Some((i, r)) = self.active {
            b[8] = i + 1;
            b[9..13].copy_from_slice(&r.to_le_bytes());
            b[13] = self.defeated;
        }
        b[14..16].copy_from_slice(&self.wins.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid battlefield record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid battlefield record header".into());
        }
        let out = Self {
            active: (b[8] != 0)
                .then(|| (b[8] - 1, u32::from_le_bytes(b[9..13].try_into().unwrap()))),
            defeated: b[13],
            wins: u16::from_le_bytes(b[14..16].try_into().unwrap()),
        };
        if out.encode()? != b {
            return Err("Noncanonical battlefield record".into());
        }
        Ok(out)
    }
}

const MOTHERCRYSTALS: u8 = 2;
/// Chains of Promathia battlefields (`mission_line::Promathia`, BCF2: 16 win
/// bits, one open instance, an eight-opponent defeat mask). From checkpoint
/// 27C, the three Spire fights of 1-3 The Mothercrystals ("Ancient Flames
/// Beckon"), each a real fight against its boss in its Spire
/// (`promathia_zones::SPIRE_ZONES`), entered at its Promyvion's Memory Flux.
/// All three gate the same step; they may be won in any order, and the last
/// win completes it. From checkpoint 27D, 2-5 Ancient Vows: the three
/// Mammet-19 Epsilon in Monarch Linn (`promathia_zones::LINN_FOES`), entered
/// at Riverne - Site #A01's Spatial Displacement. From checkpoint 27E, 3-3
/// The Road Forks: Overgrown Ivy and Lioumere, each fought in its own field
/// zone (no arena) once its entrance opens it, both gating the same step in
/// any order; and 3-5 Darkness Named: Diabolos in The Shrouded Maw, entered
/// from Tahrongi Canyon. From checkpoint 27F, 4-2 The Savage: Ouryu in
/// Monarch Linn, entered at Misareaux Coast's Dilapidated Gate; and 4-3 The
/// Secrets of Worship: Old Professor Mariselle and her two pupils, fought in
/// the Sacrarium (no arena) once its "???" opens them. From checkpoint 27G,
/// 5-2 Desires of Emptiness: Procreator, Cumulator and Agonizer in the Spire
/// of Vahzl, entered at Promyvion - Vahzl's Memory Flux and fought one at a
/// time in that order ([`Ledger::in_turn`]). From checkpoint 27H, 5-3 Three
/// Paths, Louverance's path: A Century of Hardship, Movamuq, Chekochuk,
/// Trikotrak, Swipostik and Bugbby in Mine Shaft #2716, entered at Oldton
/// Movalpolos's Rusty Lever. Its win walks that path; the step is held open
/// (`mission_line::Line::HELD`) until every path is walked. From checkpoint
/// 27H2, Ulmia's path: Head Wind and Flames for the Dead. From checkpoint
/// 27I, chapters 6 and 7, all same-zone fights: 6-2 A Place to Return (the
/// three Warders on Misareaux Coast), 6-4 One to be Feared (five Mammet-22
/// Zeta, then Omega, then Ultima, in Sealion's Den; [`Ledger::in_wave`]),
/// 7-4 Calm Before the Storm (Boggelmann on Misareaux Coast and the
/// Cryptonberries in Carpenters' Landing, either order) and 7-5 The
/// Warrior's Path (Tenzen in Sealion's Den). The 17th and 18th battlefields
/// (indices 16 and 17) are the first the ledger writes in its wide (BCF3)
/// layout. From checkpoint 27J, chapter 8, all same-zone fights: 8-1 Garden
/// of Antiquity (three Ru'aern trios at Al'Taieu's three Rubious Crystals,
/// any order), 8-2 A Fate Decided (Ix'ghrah in the Grand Palace of Hu'Xzoi)
/// and 8-3 When Angels Fall (the Burning Circle's four Ix'zdei in The Garden
/// of Ru'Hmet). From checkpoint 27K, 8-4 Dawn: an **authored outcome** (no
/// opponents, no arena), opened at a Ru'Hmet Cermet Portal and settled by
/// a second examine, as Zilart's Apocalypse Nigh is, because its retail
/// arena (Empyreal Paradox) is not accepted and Promathia has no owned rig.
/// From checkpoint 27L, 7-4 Calm Before the Storm's third fight: Dalham in
/// Bibiki Bay (index 24, appended after Dawn so every earlier index keeps its
/// meaning). It is a late battlefield of its step
/// (`mission_line::Line::LATE`): a save that completed 7-4 before it existed
/// stays consistent without its win.
/// From checkpoint 27O, 5-1 The Enduring Tumult of War's fight: Nunyunuwi in
/// Pso'Xja (index 25, appended), opened at the Stone Door. It is a late
/// battlefield too: a save that completed 5-1 at the door's authored outcome
/// stays consistent without its win.
/// From checkpoint 27Q, 8-4 Dawn's real fight: Promathia in Empyreal Paradox
/// (index 26, appended, an arena battlefield). Dawn then has two
/// battlefields, its authored outcome (23) and the fight (26), and either
/// win completes it (`cop_actions::completion_fields`); both are late
/// battlefields, so a completed Dawn holds exactly one of the two wins.
pub const PROMATHIA: [Battlefield; 27] = [
    Battlefield {
        name: "Spire of Holla: Ancient Flames Beckon",
        step: MOTHERCRYSTALS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::HOLLA_SPIRE_FOES,
        arena: Some(crate::promathia_zones::SPIRE_OF_HOLLA.area),
    },
    Battlefield {
        name: "Spire of Dem: Ancient Flames Beckon",
        step: MOTHERCRYSTALS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::DEM_SPIRE_FOES,
        arena: Some(crate::promathia_zones::SPIRE_OF_DEM.area),
    },
    Battlefield {
        name: "Spire of Mea: Ancient Flames Beckon",
        step: MOTHERCRYSTALS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::MEA_SPIRE_FOES,
        arena: Some(crate::promathia_zones::SPIRE_OF_MEA.area),
    },
    Battlefield {
        name: "Monarch Linn: Ancient Vows",
        step: crate::promathia_zones::ANCIENT_VOWS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::LINN_FOES,
        arena: Some(crate::promathia_zones::MONARCH_LINN.area),
    },
    Battlefield {
        name: "Carpenters' Landing: The Road Forks",
        step: crate::promathia_zones::ROAD_FORKS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::IVY_FOES,
        arena: None,
    },
    Battlefield {
        name: "Attohwa Chasm: The Road Forks",
        step: crate::promathia_zones::ROAD_FORKS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::LIOUMERE_FOES,
        arena: None,
    },
    Battlefield {
        name: "The Shrouded Maw: Darkness Named",
        step: crate::promathia_zones::DARKNESS_NAMED,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::MAW_FOES,
        arena: Some(crate::promathia_zones::SHROUDED_MAW.area),
    },
    Battlefield {
        name: "Monarch Linn: The Savage",
        step: crate::promathia_zones::THE_SAVAGE,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::SAVAGE_FOES,
        arena: Some(crate::promathia_zones::MONARCH_LINN.area),
    },
    Battlefield {
        name: "Sacrarium: The Secrets of Worship",
        step: crate::promathia_zones::SECRETS_OF_WORSHIP,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::MARISELLE_FOES,
        arena: None,
    },
    Battlefield {
        name: "Spire of Vahzl: Desires of Emptiness",
        step: crate::promathia_zones::DESIRES_OF_EMPTINESS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::DESIRES_FOES,
        arena: Some(crate::promathia_zones::SPIRE_OF_VAHZL.area),
    },
    Battlefield {
        name: "Mine Shaft #2716: A Century of Hardship",
        step: crate::mission_line::THREE_PATHS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::CENTURY_FOES,
        arena: Some(crate::promathia_zones::MINE_SHAFT.area),
    },
    // Ulmia's path of 5-3 (27H2): same-zone fights in the walk-in battlefield
    // zones, opened at their entrance residents (the Dark Miasma, the Wind
    // Pillar) and fought where the player stands.
    Battlefield {
        name: "Boneyard Gully: Head Wind",
        step: crate::mission_line::THREE_PATHS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::HEAD_WIND_FOES,
        arena: None,
    },
    Battlefield {
        name: "Bearclaw Pinnacle: Flames for the Dead",
        step: crate::mission_line::THREE_PATHS,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::FLAMES_FOES,
        arena: None,
    },
    // Chapters 6 and 7 (27I): same-zone fights in existing zones, their
    // opponents hidden until opened.
    Battlefield {
        name: "Misareaux Coast: A Place to Return",
        step: crate::mission_line::A_PLACE_TO_RETURN,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::WARDER_FOES,
        arena: None,
    },
    // Retail's 45-minute limit (BG-Wiki), within the wide layout's 18 bits.
    Battlefield {
        name: "Sealion's Den: One to be Feared",
        step: crate::mission_line::ONE_TO_BE_FEARED,
        limit: 45 * MINUTES,
        opponents: &crate::promathia_zones::FEARED_FOES,
        arena: None,
    },
    Battlefield {
        name: "Misareaux Coast: Calm Before the Storm",
        step: crate::mission_line::CALM_BEFORE_THE_STORM,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::BOGGELMANN_FOES,
        arena: None,
    },
    Battlefield {
        name: "Carpenters' Landing: Calm Before the Storm",
        step: crate::mission_line::CALM_BEFORE_THE_STORM,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::CRYPTONBERRY_FOES,
        arena: None,
    },
    Battlefield {
        name: "Sealion's Den: The Warrior's Path",
        step: crate::mission_line::WARRIORS_PATH,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::TENZEN_FOES,
        arena: None,
    },
    // Chapter 8 (27J): same-zone fights in the chapter 8 zones, their
    // opponents hidden until opened.
    Battlefield {
        name: "Al'Taieu: Garden of Antiquity (west)",
        step: crate::mission_line::GARDEN_OF_ANTIQUITY,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::RUAERN_WEST,
        arena: None,
    },
    Battlefield {
        name: "Al'Taieu: Garden of Antiquity (south)",
        step: crate::mission_line::GARDEN_OF_ANTIQUITY,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::RUAERN_SOUTH,
        arena: None,
    },
    Battlefield {
        name: "Al'Taieu: Garden of Antiquity (east)",
        step: crate::mission_line::GARDEN_OF_ANTIQUITY,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::RUAERN_EAST,
        arena: None,
    },
    Battlefield {
        name: "Grand Palace of Hu'Xzoi: A Fate Decided",
        step: crate::mission_line::A_FATE_DECIDED,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::IXGHRAH_FOES,
        arena: None,
    },
    Battlefield {
        name: "The Garden of Ru'Hmet: When Angels Fall",
        step: crate::mission_line::WHEN_ANGELS_FALL,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::IXZDEI_FOES,
        arena: None,
    },
    // Authored outcome (27K): Empyreal Paradox is not registered.
    Battlefield {
        name: "The Garden of Ru'Hmet: Dawn (authored outcome)",
        step: crate::mission_line::DAWN,
        limit: 30 * MINUTES,
        opponents: &[],
        arena: None,
    },
    // 7-4's third fight (27L): a same-zone fight in Bibiki Bay, its opponent
    // hidden until opened.
    Battlefield {
        name: "Bibiki Bay: Calm Before the Storm",
        step: crate::mission_line::CALM_BEFORE_THE_STORM,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::DALHAM_FOES,
        arena: None,
    },
    // 5-1's fight (27O): a same-zone fight in Pso'Xja, its opponent hidden
    // until the Stone Door opens it.
    Battlefield {
        name: "Pso'Xja: The Enduring Tumult of War",
        step: crate::promathia_zones::ENDURING_TUMULT,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::NUNYUNUWI_FOES,
        arena: None,
    },
    // 8-4 Dawn's fight (27Q): Promathia in Empyreal Paradox's first arena,
    // opened at the same Cermet Portal where the catalog carries the arena
    // (`cop-paradox.rules`); appended so every earlier index keeps its
    // meaning. Index 23 stays Dawn's authored outcome for every other
    // catalog and for a save that opened or won it.
    Battlefield {
        name: "Empyreal Paradox: Dawn",
        step: crate::mission_line::DAWN,
        limit: 30 * MINUTES,
        opponents: &crate::promathia_zones::DAWN_FOES,
        arena: Some(crate::promathia_zones::EMPYREAL_PARADOX.area),
    },
];

/// The battlefield record of a [`crate::mission_line::Line`] after Rise of the
/// Zilart (whose BCF1 [`Record`] stays frozen): the same semantics as BCF1,
/// indexed into the line's own battlefield table, with up to
/// [`LEDGER_CAPACITY`] battlefields. Later chapters append battlefields to
/// that table.
///
/// Two canonical 16-byte layouts share the record's slot (checkpoint 27H):
/// - the narrow layout (the line's `FIELD_MAGIC`, BCF2 for Chains of
///   Promathia) is exactly BCF1's under the line's magic: open index + 1
///   (u8), remaining ticks (u32 LE), defeat mask (u8), wins (u16 LE). It is
///   written whenever every win and the open battlefield lie in the first 16,
///   so every record written before 27H (and every later one that fits) keeps
///   its exact bytes;
/// - the wide layout (`WIDE_FIELD_MAGIC`, BCF3) is written only when a win or
///   the open battlefield lies at index 16 or beyond: wins (u32 LE), then one
///   packed u32 LE of remaining ticks (bits 0-17), defeat mask (bits 18-25)
///   and open index + 1 (bits 26-31).
///
/// A decoder accepts either layout but only in its canonical use, so a BCF2
/// record loads into the widened ledger unchanged (and re-encodes to the same
/// bytes), and a wide record holding only narrow content is refused. The slot
/// size and the save and journal versions do not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger<L: crate::mission_line::Line> {
    active: Option<(u8, u32)>,
    defeated: u8,
    wins: u32,
    line: std::marker::PhantomData<L>,
}
/// Treasures of Aht Urhgan battlefields (`mission_line::AhtUrhgan`, BCF4
/// narrow / BCF5 wide). 28B left the table empty; 28D appends the first
/// fight, mission 13 Lost Kingdom's Jazaraat, a same-zone fight in Caedarva
/// Mire opened at Jazaraat's Headstone (BG-Wiki "Lost Kingdom", structure
/// only), its opponent hidden until opened.
///
/// 28E appends mission 15 The Black Coffin, opened at the Cutter in Arrapago
/// Reef and fought on the reef beside it (the Ashu Talif does not parse), its
/// opponent (Arrapago's one owned crew row) hidden until opened.
///
/// 28F appends mission 22 Shield of Diplomacy, opened at the Decorative Bronze
/// Gate in the Navukgo Execution Chamber (BG-Wiki "Shield of Diplomacy" and
/// "Navukgo Execution Chamber": 30 minutes), its opponent Khimaira 13 on the
/// owned `chim` rig, hidden until opened. Lady Karababa's help is not
/// modelled.
///
/// 28G appends missions 29 Puppet in Peril (the Ornamental Door in the Jade
/// Sepulcher: Lancelord Gaheel Ja on the owned `liza` rig), 31 Shades of
/// Vengeance (an Iron Gate in Periqia: three K23H1-LAMIA on the owned Lamia
/// rig; BG-Wiki: "up to 10", the fight ending after a random number) and 35
/// Legacy of the Lost (the Rock Slab in Talacca Cove: Gessho and three
/// clones on the Hume stand-in), each hidden until opened (BG-Wiki "Jade
/// Sepulcher" and "Aht Urhgan Mission 35": 30 minutes; mission 31 lists no
/// limit, so 30 minutes is authored). Six battlefields stay well inside the
/// narrow (BCF4) layout's sixteen; no record format changes.
///
/// 28H appends missions 42 Path of Darkness (four Imperial Gear, three
/// Imperial Gears, then Amnaf on the owned Soulflayer rig, fought in waves;
/// BG-Wiki lists no limit, so 30 minutes is authored) and 44 Nashmeira's
/// Plea (Raubahn, his re-raise and Razfahd on the Hume stand-in, then
/// Alexander on the owned `alex` rig, one at a time; BG-Wiki: 45 minutes),
/// both opened at Nyzul Isle's blank target (`toau_chapter_six`), each
/// opponent hidden until its wave or turn. Eight battlefields stay in the
/// narrow layout; no record format changes.
pub const AHT_URHGAN: [Battlefield; 8] = [
    Battlefield {
        name: "Caedarva Mire: Lost Kingdom",
        step: crate::mission_line::LOST_KINGDOM,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_two::JAZARAAT_FOES,
        arena: None,
    },
    Battlefield {
        name: "Arrapago Reef: The Black Coffin",
        step: crate::mission_line::THE_BLACK_COFFIN,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_three::BLACK_COFFIN_FOES,
        arena: None,
    },
    Battlefield {
        name: "Navukgo Execution Chamber: Shield of Diplomacy",
        step: crate::mission_line::SHIELD_OF_DIPLOMACY,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_four::SHIELD_FOES,
        arena: None,
    },
    Battlefield {
        name: "Jade Sepulcher: Puppet in Peril",
        step: crate::mission_line::PUPPET_IN_PERIL,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_five::PUPPET_FOES,
        arena: None,
    },
    Battlefield {
        name: "Periqia: Shades of Vengeance",
        step: crate::mission_line::SHADES_OF_VENGEANCE,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_five::LAMIA_FOES,
        arena: None,
    },
    Battlefield {
        name: "Talacca Cove: Legacy of the Lost",
        step: crate::mission_line::LEGACY_OF_THE_LOST,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_five::GESSHO_FOES,
        arena: None,
    },
    Battlefield {
        name: "Nyzul Isle: Path of Darkness",
        step: crate::mission_line::PATH_OF_DARKNESS,
        limit: 30 * MINUTES,
        opponents: &crate::toau_chapter_six::DARKNESS_FOES,
        arena: None,
    },
    Battlefield {
        name: "Nyzul Isle: Nashmeira's Plea",
        step: crate::mission_line::NASHMEIRAS_PLEA,
        limit: 45 * MINUTES,
        opponents: &crate::toau_chapter_six::PLEA_FOES,
        arena: None,
    },
];
/// Battlefields a [`Ledger`] can index (one win bit each in the wide layout).
pub const LEDGER_CAPACITY: usize = 32;
/// Battlefields the narrow (BCF2) layout can index.
pub const NARROW_CAPACITY: usize = 16;
/// The wide layout keeps 18 bits of remaining time (over an hour at 60 Hz).
pub const WIDE_TICKS: u32 = 1 << 18;
impl<L: crate::mission_line::Line> Ledger<L> {
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn active(&self) -> Option<(&'static Battlefield, u32)> {
        self.active
            .and_then(|(i, r)| L::BATTLEFIELDS.get(usize::from(i)).map(|b| (b, r)))
    }
    pub fn active_index(&self) -> Option<usize> {
        self.active.map(|(i, _)| usize::from(i))
    }
    pub fn won(&self, index: usize) -> bool {
        index < L::BATTLEFIELDS.len().min(LEDGER_CAPACITY) && self.wins & (1 << index) != 0
    }
    /// Whether the record fits the narrow (BCF2) layout: every win and the
    /// open battlefield lie in the first [`NARROW_CAPACITY`].
    pub fn narrow(&self) -> bool {
        self.wins >> NARROW_CAPACITY == 0
            && self
                .active
                .is_none_or(|(i, _)| usize::from(i) < NARROW_CAPACITY)
    }
    /// Enter a battlefield (one at a time); `false` while inside one.
    pub fn enter(&mut self, index: usize) -> bool {
        if index >= LEDGER_CAPACITY {
            return false;
        }
        let Some(b) = L::BATTLEFIELDS.get(index) else {
            return false;
        };
        if self.active.is_some() || self.won(index) {
            return false;
        }
        self.active = Some((index as u8, b.limit));
        self.defeated = 0;
        true
    }
    pub fn standing(&self, actor: u32) -> bool {
        self.active().is_some_and(|(b, _)| {
            b.opponent(actor)
                .is_some_and(|i| self.defeated & (1 << i) == 0)
        })
    }
    /// Whether `actor` stands and every opponent listed before it in the
    /// open battlefield has fallen: the one a battlefield fought one foe at a
    /// time (Desires of Emptiness) shows next.
    pub fn in_turn(&self, actor: u32) -> bool {
        self.active().is_some_and(|(b, _)| {
            b.opponent(actor).is_some_and(|i| {
                let mask = (1u32 << (i + 1)) - 1;
                u32::from(self.defeated) & mask == (1u32 << i) - 1
            })
        })
    }
    /// Whether `actor` stands and every opponent of the earlier waves has
    /// fallen: a battlefield fought in waves (One to be Feared: five
    /// Mammets, then Omega, then Ultima) shows a wave once the one before it
    /// is down. `waves` lists the wave sizes in opponent order.
    pub fn in_wave(&self, actor: u32, waves: &[usize]) -> bool {
        self.active().is_some_and(|(b, _)| {
            b.opponent(actor).is_some_and(|i| {
                let mut start = 0;
                for size in waves {
                    if i < start + size {
                        let before = (1u32 << start) - 1;
                        return self.defeated & (1 << i) == 0
                            && u32::from(self.defeated) & before == before;
                    }
                    start += size;
                }
                false
            })
        })
    }
    /// Record opponent `actor`'s defeat; `Some(true)` when every opponent
    /// that must fall ([`Battlefield::must_fall`]) has fallen. A master's
    /// called pet is no condition of the win: its fall is not recorded
    /// (`Some(false)`), so its master may call it again.
    pub fn defeat(&mut self, actor: u32) -> Option<bool> {
        let (b, _) = self.active()?;
        let i = b.opponent(actor)?;
        if b.must_fall() & 1 << i == 0 {
            return Some(false);
        }
        if !self.standing(actor) {
            return None;
        }
        self.defeated |= 1 << i;
        Some(self.settled())
    }
    /// Whether every opponent of the open battlefield that must fall has
    /// fallen. Only a record saved before Head Wind's pets were called
    /// (its three Shikaree down while a pet still stood) holds it open so:
    /// the authority wins it at its next tick
    /// (`authority::cop_actions::settle_won`).
    pub fn settled(&self) -> bool {
        // A battlefield of an authored outcome (no opponents) is settled
        // by its own rule, never here.
        self.active().is_some_and(|(b, _)| {
            let need = b.must_fall();
            need != 0 && u32::from(self.defeated) & need == need
        })
    }
    pub fn resolve(&mut self, outcome: Outcome) -> Option<usize> {
        let (i, _) = self.active.take()?;
        self.defeated = 0;
        if outcome == Outcome::Won {
            self.wins |= 1 << i;
        }
        Some(usize::from(i))
    }
    pub fn tick(&mut self) -> Option<Outcome> {
        let (_, remaining) = self.active.as_mut()?;
        *remaining -= 1;
        if *remaining == 0 {
            self.active = None;
            self.defeated = 0;
            return Some(Outcome::Lost);
        }
        None
    }
    /// A view of this record in which battlefield `index` counts as won,
    /// for deciding whether a step completes in a catalog that cannot stage
    /// that battlefield (27L: Dalham without Bibiki Bay). Never persisted:
    /// the caller commits the real record.
    pub fn waive(&self, index: usize) -> Self {
        let mut view = *self;
        if index < L::BATTLEFIELDS.len().min(LEDGER_CAPACITY) {
            view.wins |= 1 << index;
        }
        view
    }
    /// Whether every battlefield gating `step` is won (true for a step with
    /// none).
    pub fn step_won(&self, step: u8) -> bool {
        L::BATTLEFIELDS
            .iter()
            .enumerate()
            .all(|(i, b)| b.step != step || self.won(i))
    }
    /// Wins only for completed steps and the step in progress, which may hold
    /// any of its own: a step may ask for more after its fights
    /// (`Line::HELD`, 5-3 Three Paths; `crate::story_beats`). Only an unwon
    /// battlefield of the current step may be open.
    ///
    /// A late battlefield (`Line::LATE`, 27L) of a step already completed
    /// may be won or not: the step was completable without it before it was
    /// appended.
    pub fn consistent_with(&self, completed: u8) -> Result<(), String> {
        for (i, b) in L::BATTLEFIELDS.iter().enumerate() {
            let partial = b.step == completed;
            let late = completed > b.step && L::LATE.contains(&i);
            if self.won(i) != (completed > b.step) && !(partial && self.won(i)) && !late {
                return Err(format!(
                    "Battlefield wins disagree with {} progress",
                    L::NAME
                ));
            }
        }
        if self.active().is_some_and(|(b, _)| b.step != completed)
            || self.active_index().is_some_and(|i| self.won(i))
        {
            return Err(format!(
                "Open battlefield is not the current {} step's",
                L::NAME
            ));
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        let count = L::BATTLEFIELDS.len();
        let ok = count <= LEDGER_CAPACITY
            && (count >= LEDGER_CAPACITY || self.wins >> count == 0)
            && match self.active {
                None => self.defeated == 0,
                Some((i, r)) => L::BATTLEFIELDS.get(usize::from(i)).is_some_and(|b| {
                    let all = (1u32 << b.opponents.len()) - 1;
                    r > 0
                        && r <= b.limit
                        && (usize::from(i) < NARROW_CAPACITY || r < WIDE_TICKS)
                        && u32::from(self.defeated) & !all == 0
                        && (!b.fought() || u32::from(self.defeated) != all)
                }),
            };
        if ok {
            Ok(())
        } else {
            Err(format!("Invalid {} battlefield record", L::NAME))
        }
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        if self.narrow() {
            // BCF2: the exact pre-27H layout.
            b[..8].copy_from_slice(&L::FIELD_MAGIC);
            if let Some((i, r)) = self.active {
                b[8] = i + 1;
                b[9..13].copy_from_slice(&r.to_le_bytes());
                b[13] = self.defeated;
            }
            b[14..16].copy_from_slice(&(self.wins as u16).to_le_bytes());
            return Ok(b);
        }
        // BCF3: wins, then remaining | defeated << 18 | (index + 1) << 26.
        b[..8].copy_from_slice(&L::WIDE_FIELD_MAGIC);
        b[8..12].copy_from_slice(&self.wins.to_le_bytes());
        let packed = self.active.map_or(0, |(i, r)| {
            r | u32::from(self.defeated) << 18 | (u32::from(i) + 1) << 26
        });
        b[12..16].copy_from_slice(&packed.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid battlefield record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let out = if b[..8] == L::FIELD_MAGIC {
            Self {
                active: (b[8] != 0).then(|| (b[8] - 1, word(9))),
                defeated: b[13],
                wins: u32::from(u16::from_le_bytes([b[14], b[15]])),
                line: std::marker::PhantomData,
            }
        } else if b[..8] == L::WIDE_FIELD_MAGIC {
            let packed = word(12);
            let open = (packed >> 26) as u8;
            Self {
                active: (open != 0).then(|| (open - 1, packed & (WIDE_TICKS - 1))),
                defeated: (packed >> 18) as u8,
                wins: word(8),
                line: std::marker::PhantomData,
            }
        } else {
            return Err("Invalid battlefield record header".into());
        };
        if out.encode()? != b {
            return Err("Noncanonical battlefield record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battlefields_enter_time_out_win_and_round_trip() {
        let mut r = Record::default();
        assert!(r.enter(0));
        assert!(!r.enter(1), "one at a time");
        assert_eq!(Record::decode(&r.encode().unwrap()).unwrap(), r);
        assert_eq!(r.resolve(Outcome::Won), Some(0));
        assert!(r.won(0));
        assert!(r.enter(1));
        for _ in 0..ZILART[1].limit - 1 {
            assert_eq!(r.tick(), None);
        }
        assert_eq!(r.tick(), Some(Outcome::Lost));
        assert!(!r.won(1));
        assert_eq!(for_step(3), Some(0));
        assert_eq!(for_step(0), None);
        let mut bad = r.encode().unwrap();
        bad[15] = 0x80;
        assert!(Record::decode(&bad).is_err());
    }
    #[test]
    fn fought_battlefields_record_each_defeat_once_and_round_trip() {
        let oracles = &ZILART[1];
        assert!(oracles.fought() && !ZILART[6].fought());
        assert!(ZILART[2].fought() && ZILART[2].remote() && !oracles.remote());
        let [a, b, c] = [0, 1, 2].map(|i| oracles.opponents[i].id);
        let mut r = Record::default();
        assert_eq!(r.defeat(a), None, "nothing is open");
        assert!(r.enter(1));
        assert_eq!(r.remaining().len(), 3);
        assert_eq!(r.defeat(ZILART[0].opponents[0].id), None, "foreign foe");
        assert_eq!(r.defeat(b), Some(false));
        assert_eq!(r.defeat(b), None, "already down");
        assert!(!r.standing(b) && r.standing(a));
        // An in-progress fight is canonical BCF1 and restores exactly.
        let bytes = r.encode().unwrap();
        assert_eq!(bytes[13], 0b010);
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        assert_eq!(r.defeat(a), Some(false));
        assert_eq!(r.remaining(), vec![oracles.opponents[2].name]);
        assert_eq!(r.defeat(c), Some(true));
        // Every foe down is never saved unresolved; it resolves to a win.
        assert!(r.validate().is_err());
        assert_eq!(r.resolve(Outcome::Won), Some(1));
        assert!(r.won(1) && r.remaining().is_empty());
        assert_eq!(r.encode().unwrap()[13], 0);
        // Re-entry starts with every opponent standing; a loss clears them.
        let mut retry = Record::default();
        assert!(retry.enter(4));
        assert_eq!(retry.defeat(ZILART[4].opponents[0].id), Some(true));
        let mut lost = Record::default();
        assert!(lost.enter(1));
        lost.defeat(a);
        lost.resolve(Outcome::Lost);
        assert!(lost.enter(1) && lost.standing(a));
        // Defeat bits outside the open battlefield's foes are refused.
        let mut bytes = Record::default();
        assert!(bytes.enter(6));
        let mut raw = bytes.encode().unwrap();
        raw[13] = 1;
        assert!(Record::decode(&raw).is_err());
        let mut open = Record::default();
        assert!(open.enter(0));
        let mut raw = open.encode().unwrap();
        raw[13] = 0b100;
        assert!(Record::decode(&raw).is_err());
        raw[13] = 0b011;
        assert!(Record::decode(&raw).is_err(), "all down must be resolved");
    }
    /// A Zilart-shaped test line over the Zilart table exercises the generic
    /// BCF2 ledger with real battlefields, since Promathia's table is empty
    /// until 27C.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Probe;
    impl crate::mission_line::Line for Probe {
        const NAME: &'static str = "Probe";
        const MAGIC: [u8; 8] = *b"FFXIPRB1";
        const FIELD_MAGIC: [u8; 8] = *b"FFXIPRBF";
        const WIDE_FIELD_MAGIC: [u8; 8] = *b"FFXIPRBW";
        const STEPS: &'static [crate::mission_line::Step] = &crate::mission_line::ZILART;
        const BRANCHES: u16 = 0;
        const BATTLEFIELDS: &'static [Battlefield] = &ZILART;
    }
    /// A 20-battlefield probe line (Zilart's battlefields repeated, one step
    /// each, index 19 being the three-foe Oracles) for the wide layout, since Promathia's table has 11 (27H).
    const fn wide() -> [Battlefield; 20] {
        let mut a = [ZILART[0]; 20];
        let mut i = 0;
        while i < 20 {
            a[i] = ZILART[(i + 3) % 7];
            a[i].step = i as u8;
            i += 1;
        }
        a
    }
    const WIDE: [Battlefield; 20] = wide();
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct WideProbe;
    impl crate::mission_line::Line for WideProbe {
        const NAME: &'static str = "WideProbe";
        const MAGIC: [u8; 8] = *b"FFXIWPR1";
        const FIELD_MAGIC: [u8; 8] = *b"FFXIWPRF";
        const WIDE_FIELD_MAGIC: [u8; 8] = *b"FFXIWPRW";
        const STEPS: &'static [crate::mission_line::Step] = &crate::mission_line::ZILART;
        const BRANCHES: u16 = 0;
        const BATTLEFIELDS: &'static [Battlefield] = &WIDE;
    }
    #[test]
    fn a_bcf2_record_loads_into_the_widened_ledger_and_keeps_its_bytes() {
        type Cop = Ledger<crate::mission_line::Promathia>;
        // Every Promathia time limit fits the wide layout's 18 bits.
        assert!(PROMATHIA.iter().all(|b| b.limit < WIDE_TICKS));
        assert_eq!(
            PROMATHIA.len(),
            NARROW_CAPACITY + 11,
            "27I: two wide; 27J: five more; 27K: Dawn; 27L: Dalham; 27O: Nunyunuwi; 27Q: Dawn's fight"
        );
        // A pre-27H BCF2 record, written byte by byte in the old layout: the
        // first ten battlefields won except Desires of Emptiness, which is
        // open with Procreator down and 1234 ticks left.
        let mut old = [0u8; RECORD_SIZE];
        old[..8].copy_from_slice(b"FFXIBCF2");
        old[8] = 10;
        old[9..13].copy_from_slice(&1234u32.to_le_bytes());
        old[13] = 0b001;
        old[14..16].copy_from_slice(&0b01_1111_1111u16.to_le_bytes());
        let r = Cop::decode(&old).unwrap();
        assert!(r.narrow() && (0..9).all(|i| r.won(i)) && !r.won(9));
        assert_eq!(r.active_index(), Some(9));
        assert_eq!(r.active().unwrap().1, 1234);
        assert!(!r.standing(0x01017002) && r.standing(0x01017007));
        assert_eq!(r.encode().unwrap(), old, "the same bytes");
        assert!(r.consistent_with(18).is_ok());
        // Resolving it and winning the 27H battlefield stays narrow.
        let mut r = r;
        r.resolve(Outcome::Won);
        assert!(r.enter(10));
        r.resolve(Outcome::Won);
        let bytes = r.encode().unwrap();
        assert!(r.narrow() && bytes[..8] == *b"FFXIBCF2");
        assert_eq!(u16::from_le_bytes([bytes[14], bytes[15]]), 0b111_1111_1111);
        assert_eq!(Cop::decode(&bytes).unwrap(), r);
        // From 27H2 the two Ulmia's path fights (indices 11 and 12) stay
        // narrow too.
        assert!(r.enter(11));
        r.resolve(Outcome::Won);
        assert!(r.enter(12));
        r.resolve(Outcome::Won);
        let bytes = r.encode().unwrap();
        assert!(r.narrow() && bytes[..8] == *b"FFXIBCF2");
        assert_eq!(u16::from_le_bytes([bytes[14], bytes[15]]), 0x1fff);
        assert_eq!(Cop::decode(&bytes).unwrap(), r);
        assert!(r.consistent_with(19).is_ok() && r.consistent_with(20).is_ok());
        // 27I: the chapter 6 and 7 fights. A Place to Return, One to be
        // Feared and Boggelmann (indices 13 to 15) stay narrow; the
        // Cryptonberries (16) are the first wide battlefield.
        for i in [13, 14, 15] {
            assert!(r.enter(i));
            assert!(r.narrow());
            r.resolve(Outcome::Won);
        }
        let narrow = r.encode().unwrap();
        assert_eq!(&narrow[..8], b"FFXIBCF2");
        assert_eq!(u16::from_le_bytes([narrow[14], narrow[15]]), 0xffff);
        assert!(r.enter(16));
        let crypt = PROMATHIA[16].opponents;
        assert_eq!(r.defeat(crypt[0].id), Some(false));
        let open = r.encode().unwrap();
        assert_eq!(&open[..8], b"FFXIBCF3");
        assert_eq!(u32::from_le_bytes(open[8..12].try_into().unwrap()), 0xffff);
        assert_eq!(
            u32::from_le_bytes(open[12..16].try_into().unwrap()),
            PROMATHIA[16].limit | 0b0001 << 18 | 17 << 26
        );
        assert_eq!(Cop::decode(&open).unwrap(), r);
        assert!(r.consistent_with(27).is_ok() && r.consistent_with(26).is_err());
        for f in &crypt[1..] {
            r.defeat(f.id);
        }
        r.resolve(Outcome::Won);
        let won = r.encode().unwrap();
        assert_eq!(&won[..8], b"FFXIBCF3");
        assert_eq!(u32::from_le_bytes(won[8..12].try_into().unwrap()), 0x1ffff);
        assert_eq!(u32::from_le_bytes(won[12..16].try_into().unwrap()), 0);
        assert_eq!(Cop::decode(&won).unwrap(), r);
        assert!(r.consistent_with(28).is_ok(), "7-4 complete");
        // 27L: 7-4 completed before Dalham existed stays consistent, with or
        // without his late win (24); at 7-4 itself all three may be held
        // (`crate::story_beats` may ask for more after them).
        let mut dalham = won;
        dalham[11] |= 0x01;
        assert!(Cop::decode(&dalham).unwrap().consistent_with(28).is_ok());
        assert!(Cop::decode(&dalham).unwrap().consistent_with(27).is_ok());
        assert!(Cop::decode(&dalham).unwrap().consistent_with(26).is_err());
        // Both 27I wins with 7-4 open is a valid r14 record (Dalham is due).
        assert!(Cop::decode(&won).unwrap().consistent_with(27).is_ok());
        // 27O: 5-1 completed at the Stone Door's authored outcome stays
        // consistent with or without Nunyunuwi's late win (25); a save still
        // at 5-1 never holds it (his defeat completes the step).
        let mut nunyunuwi = won;
        nunyunuwi[11] |= 0x02;
        assert!(Cop::decode(&nunyunuwi).unwrap().consistent_with(28).is_ok());
        let mut at_tumult = Cop::default();
        assert!(at_tumult.enter(25));
        at_tumult.resolve(Outcome::Won);
        assert!(at_tumult.consistent_with(17).is_err());
        assert!(
            at_tumult.consistent_with(18).is_err(),
            "earlier wins missing"
        );
        // The wide record refuses a win bit beyond the 27-battlefield table
        // and a narrow header over its content.
        let mut beyond = won;
        beyond[11] |= 0x08;
        assert!(Cop::decode(&beyond).is_err(), "win 27 is beyond the table");
        // 27Q: win 26 (Dawn's fight) is in the table but not consistent at 7-4.
        let mut fought = won;
        fought[11] |= 0x04;
        assert!(Cop::decode(&fought).unwrap().consistent_with(28).is_err());
        // 27K: win 23 (Dawn) is in the table but not consistent at 7-4.
        let mut dawn = won;
        dawn[10] |= 0x80;
        assert!(Cop::decode(&dawn).unwrap().consistent_with(28).is_err());
        // 27J: win 18 (the first chapter 8 trio) is in the table but not
        // consistent at 7-4.
        let mut early = won;
        early[10] |= 0x04;
        assert!(Cop::decode(&early).unwrap().consistent_with(28).is_err());
        let mut narrow_header = won;
        narrow_header[..8].copy_from_slice(b"FFXIBCF2");
        assert!(Cop::decode(&narrow_header).is_err());
        // A BCF3 header carrying narrow content is noncanonical.
        let mut wide = [0u8; RECORD_SIZE];
        wide[..8].copy_from_slice(b"FFXIBCF3");
        wide[8..12].copy_from_slice(&0b111_1111_1111u32.to_le_bytes());
        assert_eq!(
            Cop::decode(&wide).unwrap_err(),
            "Noncanonical battlefield record"
        );
        // An unused ledger is still sixteen zero bytes.
        assert_eq!(Cop::default().encode().unwrap(), [0; RECORD_SIZE]);
    }
    #[test]
    fn the_wide_layout_carries_battlefields_past_sixteen_and_refuses_tampering() {
        type W = Ledger<WideProbe>;
        let mut r = W::default();
        for i in 0..16 {
            assert!(r.enter(i));
            r.resolve(Outcome::Won);
        }
        // Sixteen wins still fit BCF2's layout under this line's magic.
        let narrow = r.encode().unwrap();
        assert_eq!(&narrow[..8], b"FFXIWPRF");
        assert_eq!(W::decode(&narrow).unwrap(), r);
        // The 17th win switches to the wide layout, exactly.
        assert!(r.enter(16));
        let open = r.encode().unwrap();
        assert_eq!(
            &open[..8],
            b"FFXIWPRW",
            "open index 16 needs the wide layout"
        );
        assert_eq!(u32::from_le_bytes(open[8..12].try_into().unwrap()), 0xffff);
        let packed = u32::from_le_bytes(open[12..16].try_into().unwrap());
        assert_eq!(packed, WIDE[16].limit | 17 << 26);
        assert_eq!(W::decode(&open).unwrap(), r);
        assert!(r.consistent_with(16).is_ok() && r.consistent_with(17).is_err());
        r.resolve(Outcome::Won);
        // A real fight past sixteen: defeat bits and time survive the record.
        assert!(r.enter(19));
        let foes = WIDE[19].opponents;
        assert_eq!(foes.len(), 3, "Oracles");
        assert_eq!(r.defeat(foes[1].id), Some(false));
        for _ in 0..100 {
            assert_eq!(r.tick(), None);
        }
        let mid = r.encode().unwrap();
        let packed = u32::from_le_bytes(mid[12..16].try_into().unwrap());
        assert_eq!(packed, (WIDE[19].limit - 100) | 0b010 << 18 | 20 << 26);
        let back = W::decode(&mid).unwrap();
        assert_eq!(back, r);
        assert!(!back.standing(foes[1].id) && back.standing(foes[0].id));
        assert!(back.won(16) && !back.won(17) && !back.won(19));
        assert!(back.consistent_with(19).is_err(), "17 and 18 are not won");
        // Tampering is refused: an unknown header, a narrow header on wide
        // content, an open index beyond the table, time beyond the limit or
        // zero, defeat bits beyond the open battlefield's foes, all foes down
        // unresolved, a win bit beyond the table, stray bits while closed.
        let word = |b: &mut [u8; RECORD_SIZE], at: usize, v: u32| {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes())
        };
        let mut bad = mid;
        bad[..8].copy_from_slice(b"FFXIBCF3");
        assert!(W::decode(&bad).is_err());
        let mut bad = mid;
        bad[..8].copy_from_slice(b"FFXIWPRF");
        assert!(W::decode(&bad).is_err());
        for packed in [
            (WIDE[19].limit - 100) | 0b010 << 18 | 21 << 26,
            (WIDE[19].limit - 100) | 0b010 << 18 | 63 << 26,
            (WIDE[19].limit + 1) | 0b010 << 18 | 20 << 26,
            0b010 << 18 | 20 << 26,
            (WIDE[19].limit - 100) | 0b1010 << 18 | 20 << 26,
            (WIDE[19].limit - 100) | 0b111 << 18 | 20 << 26,
            0b010 << 18,
            5,
        ] {
            let mut bad = mid;
            word(&mut bad, 12, packed);
            assert!(W::decode(&bad).is_err(), "{packed:#x}");
        }
        let mut bad = mid;
        word(&mut bad, 8, 0x1_ffff | 1 << 20);
        assert!(W::decode(&bad).is_err(), "win beyond the table");
        // A wide record never narrows: wins only grow.
        r.resolve(Outcome::Won);
        assert!(!r.narrow() && r.won(19));
        assert_eq!(W::decode(&r.encode().unwrap()).unwrap(), r);
        assert!(!r.enter(LEDGER_CAPACITY));
    }
    #[test]
    fn the_generic_ledger_mirrors_bcf1_under_its_own_magic() {
        let mut r = Ledger::<Probe>::default();
        assert_eq!(r.encode().unwrap(), [0; RECORD_SIZE]);
        // Wins and the open instance must agree with the line's progress.
        assert!(r.enter(0));
        assert!(!r.enter(1), "one at a time");
        assert!(r.consistent_with(3).is_ok() && r.consistent_with(4).is_err());
        assert_eq!(r.resolve(Outcome::Won), Some(0));
        assert!(r.won(0) && r.consistent_with(4).is_ok());
        assert!(r.consistent_with(3).is_ok(), "won, its step in progress");
        assert!(r.consistent_with(2).is_err());
        // A real fight: each defeat once, canonical mid-fight, all down resolves.
        assert!(r.enter(1));
        let oracles = ZILART[1].opponents;
        assert_eq!(r.defeat(oracles[0].id), Some(false));
        assert_eq!(r.defeat(oracles[0].id), None, "already down");
        let bytes = r.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIPRBF");
        assert_eq!(bytes[13], 1);
        assert_eq!(Ledger::<Probe>::decode(&bytes).unwrap(), r);
        assert!(Record::decode(&bytes).is_err(), "not a BCF1 record");
        assert!(r.consistent_with(5).is_ok());
        assert_eq!(r.defeat(oracles[1].id), Some(false));
        assert_eq!(r.defeat(oracles[2].id), Some(true));
        assert!(r.validate().is_err(), "all down must be resolved");
        assert_eq!(r.resolve(Outcome::Won), Some(1));
        assert!(r.won(1) && r.consistent_with(6).is_ok());
        assert!(r.enter(4));
        for _ in 0..ZILART[4].limit - 1 {
            assert_eq!(r.tick(), None);
        }
        assert_eq!(r.tick(), Some(Outcome::Lost));
        // A won battlefield is never entered again.
        assert!(!r.enter(0));
    }
    #[test]
    fn the_three_spires_gate_the_mothercrystals_in_any_order() {
        type Cop = Ledger<crate::mission_line::Promathia>;
        assert_eq!(PROMATHIA.len(), 27);
        // 8-4 Dawn (27K): the last one, an authored outcome.
        let dawn = PROMATHIA[23];
        assert_eq!(dawn.step, crate::mission_line::DAWN);
        assert!(!dawn.fought() && !dawn.remote());
        assert!(dawn.name.contains("authored outcome"));
        for (i, b) in PROMATHIA[..3].iter().enumerate() {
            assert_eq!(b.step, 2, "{}", b.name);
            assert!(b.fought() && b.remote() && b.opponents.len() == 1);
            assert_eq!(
                b.arena,
                Some(crate::promathia_zones::SPIRE_ZONES[i].area),
                "{}",
                b.name
            );
        }
        assert_eq!(
            PROMATHIA[..23]
                .iter()
                .map(|b| b.opponents[0].id)
                .collect::<Vec<_>>(),
            [
                0x01011001, 0x01013001, 0x01015001, 0x0101f001, 0x0100212d, 0x0100708f, 0x0100a001,
                0x0101f00a, 0x0101c042, 0x01017002, 0x0100d001, 0x01008001, 0x01006001, 0x01019115,
                0x01020001, 0x01019119, 0x0100212e, 0x01020016, 0x010211bd, 0x010211c0, 0x010211c3,
                0x0102214d, 0x010231b3
            ]
        );
        // 5-2 Desires of Emptiness (27G): the Spire of Vahzl, three Empty
        // fought one at a time, Procreator, then Cumulator, then Agonizer.
        let desires = PROMATHIA[9];
        assert_eq!(desires.step, 18);
        assert!(desires.remote() && desires.opponents.len() == 3);
        assert_eq!(
            desires.opponents.iter().map(|o| o.id).collect::<Vec<_>>(),
            [0x01017002, 0x01017007, 0x01017001]
        );
        let mut d = Cop::default();
        assert!(!d.in_turn(0x01017002), "nothing open");
        assert!(d.enter(9));
        let [first, second, third] = [0x01017002, 0x01017007, 0x01017001];
        assert!(d.in_turn(first) && !d.in_turn(second) && !d.in_turn(third));
        assert!(d.standing(second), "it stands, but waits its turn");
        assert_eq!(d.defeat(first), Some(false));
        assert!(!d.in_turn(first) && d.in_turn(second) && !d.in_turn(third));
        assert_eq!(d.defeat(second), Some(false));
        assert!(d.in_turn(third));
        let mid = d.encode().unwrap();
        assert_eq!(mid[13], 0b011);
        assert_eq!(Cop::decode(&mid).unwrap(), d);
        assert_eq!(d.defeat(third), Some(true));
        // 6-4 One to be Feared (27I): five Mammets together, then Omega, then
        // Ultima (`Ledger::in_wave`); Sealion's Den, no arena, 45 minutes.
        let feared = PROMATHIA[14];
        assert_eq!((feared.step, feared.opponents.len()), (23, 7));
        assert!(!feared.remote() && feared.limit == 45 * MINUTES);
        let waves = [5, 1, 1];
        let ids = feared.opponents.iter().map(|o| o.id).collect::<Vec<_>>();
        let mut f = Cop::default();
        assert!(!f.in_wave(ids[0], &waves), "nothing open");
        assert!(f.enter(14));
        let shown = |f: &Cop| {
            ids.iter()
                .map(|id| f.in_wave(*id, &waves))
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(&f), [true, true, true, true, true, false, false]);
        for id in [ids[3], ids[0], ids[4], ids[1]] {
            assert_eq!(f.defeat(id), Some(false));
            assert!(!f.in_wave(ids[5], &waves), "Omega waits for every Mammet");
        }
        assert_eq!(f.defeat(ids[2]), Some(false));
        assert_eq!(shown(&f), [false, false, false, false, false, true, false]);
        let mid = f.encode().unwrap();
        assert_eq!((&mid[..8], mid[13]), (&b"FFXIBCF2"[..], 0b001_1111));
        assert_eq!(Cop::decode(&mid).unwrap(), f);
        assert_eq!(f.defeat(ids[5]), Some(false));
        assert_eq!(shown(&f), [false, false, false, false, false, false, true]);
        assert_eq!(f.defeat(ids[6]), Some(true));
        assert!(!f.in_wave(ids[6], &waves));
        // 4-2 The Savage (27F): Ouryu in Monarch Linn, the Ancient Vows
        // arena; 4-3 The Secrets of Worship: Mariselle's class in place.
        assert_eq!((PROMATHIA[7].step, PROMATHIA[8].step), (14, 15));
        assert_eq!(PROMATHIA[7].arena, PROMATHIA[3].arena);
        assert!(!PROMATHIA[8].remote() && PROMATHIA[8].opponents.len() == 3);
        // 3-3 The Road Forks (27E): two same-zone fights on one step; 3-5
        // Darkness Named in The Shrouded Maw.
        assert_eq!(
            (PROMATHIA[4].step, PROMATHIA[5].step, PROMATHIA[6].step),
            (10, 10, 12)
        );
        assert!(!PROMATHIA[4].remote() && !PROMATHIA[5].remote() && PROMATHIA[6].remote());
        // 2-5 Ancient Vows (27D): three Mammets in Monarch Linn, one step.
        let vows = PROMATHIA[3];
        assert_eq!((vows.step, vows.opponents.len()), (7, 3));
        assert_eq!(vows.arena, Some(crate::promathia_zones::MONARCH_LINN.area));
        let mut r = Cop::default();
        assert_eq!(r.encode().unwrap(), [0; RECORD_SIZE]);
        assert!(!r.enter(27), "beyond the table");
        // Mea first, then Holla: partial wins are consistent only while 1-3
        // is current; an open fight only on an unwon Spire of that step.
        assert!(r.enter(2));
        assert!(r.consistent_with(2).is_ok() && r.consistent_with(1).is_err());
        let mea = PROMATHIA[2].opponents[0].id;
        assert_eq!(r.defeat(PROMATHIA[0].opponents[0].id), None, "not open");
        let bytes = r.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIBCF2");
        assert_eq!(Cop::decode(&bytes).unwrap(), r);
        assert_eq!(r.defeat(mea), Some(true));
        assert!(r.validate().is_err(), "all down must be resolved");
        assert_eq!(r.resolve(Outcome::Won), Some(2));
        assert!(!r.enter(2), "won");
        assert!(r.consistent_with(2).is_ok());
        assert!(r.consistent_with(3).is_err() && r.consistent_with(1).is_err());
        assert!(!r.step_won(2));
        assert!(r.enter(0));
        assert_eq!(r.resolve(Outcome::Won), Some(0));
        // A loss on Dem leaves its win open; the timer runs out.
        assert!(r.enter(1));
        for _ in 0..PROMATHIA[1].limit - 1 {
            assert_eq!(r.tick(), None);
        }
        assert_eq!(r.tick(), Some(Outcome::Lost));
        assert!(!r.won(1) && r.consistent_with(2).is_ok());
        assert!(r.enter(1));
        assert_eq!(r.resolve(Outcome::Won), Some(1));
        // All three won: 1-3 in progress or complete.
        assert!(r.step_won(2));
        assert!(r.consistent_with(1).is_err());
        assert!(r.consistent_with(2).is_ok() && r.consistent_with(3).is_ok());
        assert_eq!(Cop::decode(&r.encode().unwrap()).unwrap(), r);
        // An open fight on a won Spire, a win bit past the table or a BCF1
        // header are refused.
        let mut raw = r.encode().unwrap();
        raw[8] = 1;
        raw[9] = 1;
        assert!(Cop::decode(&raw).unwrap().consistent_with(3).is_err());
        let mut raw = r.encode().unwrap();
        raw[15] |= 0b10_0000;
        assert!(
            Cop::decode(&raw).unwrap().consistent_with(3).is_err(),
            "A Place to Return is not won at 1-3"
        );
        // Ancient Vows: wins only after its own step; three defeats in any
        // order resolve it, and a partial mask survives the record.
        assert!(r.consistent_with(8).is_err(), "Ancient Vows is not won");
        assert!(r.consistent_with(7).is_ok(), "its step is current");
        assert!(r.enter(3));
        assert!(r.consistent_with(7).is_ok() && r.consistent_with(6).is_err());
        assert_eq!(r.defeat(vows.opponents[1].id), Some(false));
        assert_eq!(Cop::decode(&r.encode().unwrap()).unwrap(), r);
        assert_eq!(r.defeat(vows.opponents[1].id), None, "already down");
        assert_eq!(r.defeat(vows.opponents[0].id), Some(false));
        assert_eq!(r.defeat(vows.opponents[2].id), Some(true));
        assert_eq!(r.resolve(Outcome::Won), Some(3));
        assert!(r.step_won(7) && r.consistent_with(8).is_ok());
        let mut raw = r.encode().unwrap();
        raw[..8].copy_from_slice(MAGIC);
        assert!(Cop::decode(&raw).is_err());
    }
}
