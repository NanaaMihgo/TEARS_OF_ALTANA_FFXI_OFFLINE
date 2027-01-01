//! Rise of the Zilart's Apocalypse Nigh fought in Empyreal Paradox
//! (checkpoint 27R).
//!
//! BG-Wiki "Apocalypse Nigh" (structure only, fetched 2026-11-04): the fight
//! is in Empyreal Paradox, against Kam'lanaut and Eald'narche together, and
//! its quest needs Zilart Mission 17 and Chains of Promathia 8-4. Here:
//! - the opponents are Empyreal Paradox's owned name-table rows 9
//!   (Kam'lanaut) and 10 (Eald'narche), the second arena's pair of the
//!   interleaved rows 7-12 (one Kam'lanaut and Eald'narche per arena), both
//!   on the bundled Hume stand-in already used for Kam'lanaut at the Stellar
//!   Fulcrum (26Y) and Eald'narche at the Celestial Nexus (26U);
//! - they stand on the second arena's floor (centre -520, 120, 520), not on
//!   Promathia's first arena;
//! - the battlefield is `battlefield::ZILART[7]`, appended beside the
//!   authored outcome (index 6), both gating step 19;
//! - the real fight needs the exact `zilart-paradox.rules` policy beside a
//!   catalog with Empyreal Paradox holding Promathia and this pair (27Q's
//!   `cop-paradox.rules` with it), and, as retail does, Chains of Promathia
//!   8-4 Dawn complete. Without the policy Apocalypse Nigh keeps its 26S
//!   authored outcome exactly;
//! - it is entered at the line's existing entrance, Ru'Aun Gardens'
//!   Pincerstone: the host carries the player through the typed
//!   [`NighPassage`] (Ru'Aun Gardens <-> Empyreal Paradox, host-only, refused
//!   on foot) and carries them back once the battlefield closes.
use crate::landscapes as l;
use crate::norg::{Axis, Exit};
use crate::zilart_zones::{Hostile, HUME_STANDIN};
use glam::Vec3;

/// The Zilart step both battlefields gate (Apocalypse Nigh).
pub const STEP: u8 = 19;
/// The 26S authored outcome (`battlefield::ZILART[6]`).
pub const AUTHORED: usize = 6;
/// The Empyreal Paradox fight (`battlefield::ZILART[7]`).
pub const FOUGHT: usize = 7;

/// Centre of Empyreal Paradox's second arena floor (from the 27Q effect
/// bake's spin pivots; the floor is about y = 120).
pub const ARENA_CENTRE: Vec3 = Vec3::new(-520., 120., 520.);
/// Where the host sets the player down on the second arena, 25 m south of
/// its centre, facing north toward the pair.
pub const ARRIVAL: Vec3 = Vec3::new(-520., 120., 495.);

/// Apocalypse Nigh's opponents: owned rows 9 and 10 of Empyreal Paradox's
/// name table (slot 6756), 10 m north of the second arena's centre and 10 m
/// apart, on the Hume stand-in. Authored levels, HP, damage and placement;
/// no EXP or gil.
pub const NIGH_FOES: [Hostile; 2] = [
    Hostile {
        id: 0x01024009,
        row: 9,
        name: "Kam'lanaut",
        enemy: 3240,
        home: Vec3::new(-525., 120., 530.),
        model: HUME_STANDIN,
    },
    Hostile {
        id: 0x0102400a,
        row: 10,
        name: "Eald'narche",
        enemy: 3241,
        home: Vec3::new(-515., 120., 530.),
        model: HUME_STANDIN,
    },
];

/// Whether `p` stands on (or over) the second arena's 80 m square: the
/// arena Apocalypse Nigh is fought on. Promathia's first arena, the third
/// arena and the entrance hall lie in other quadrants.
pub fn on_arena(p: Vec3) -> bool {
    (p.x - ARENA_CENTRE.x).abs() <= 60. && (p.z - ARENA_CENTRE.z).abs() <= 60. && p.y > 60.
}

/// How the Pincerstone plays Apocalypse Nigh for a catalog and save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nigh {
    /// No `zilart-paradox.rules` (every catalog before `cop-working-r20`):
    /// the 26S authored outcome, unchanged.
    #[default]
    Authored,
    /// The policy is present but Chains of Promathia 8-4 Dawn is not
    /// complete: the Pincerstone waits.
    AwaitingDawn,
    /// The policy is present and Dawn is complete: the real fight.
    Fought,
}
impl Nigh {
    /// The mode for a catalog with (`policy`) or without the capability and
    /// a save whose Chains of Promathia line has (`dawn`) completed 8-4.
    pub fn of(policy: bool, dawn: bool) -> Self {
        match (policy, dawn) {
            (false, _) => Self::Authored,
            (true, false) => Self::AwaitingDawn,
            (true, true) => Self::Fought,
        }
    }
}

/// The battlefield the Pincerstone opens or settles: the Empyreal Paradox
/// fight where the catalog carries it, unless the save already holds the
/// authored record open (an earlier catalog's), which the Pincerstone still
/// settles; otherwise the authored outcome.
pub fn index(nigh: Nigh, active: Option<usize>) -> usize {
    if nigh != Nigh::Authored && active != Some(AUTHORED) {
        FOUGHT
    } else {
        AUTHORED
    }
}

/// The Pincerstone's arena passage (27R): Ru'Aun Gardens <-> Empyreal
/// Paradox's second arena, both directions. Like `zilart_zones::ArenaPassage`
/// it is a walking-exit row authored on collision-supported samples (not a
/// decoded retail zone line); the host takes it itself ([`transfer`]) and
/// refuses it on foot ([`passage_blocker`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NighPassage {
    RuAunToParadox,
    ParadoxToRuAun,
}
impl NighPassage {
    pub const ALL: [Self; 2] = [Self::RuAunToParadox, Self::ParadoxToRuAun];
    pub fn inward(self) -> bool {
        self == Self::RuAunToParadox
    }
    fn ends(self) -> ((u16, u64), (u16, u64)) {
        let ruaun = (l::RU_AUN_GARDENS, l::RU_AUN_GARDENS_SCENE);
        let paradox = (l::EMPYREAL_PARADOX, l::EMPYREAL_PARADOX_SCENE);
        if self.inward() {
            (ruaun, paradox)
        } else {
            (paradox, ruaun)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0 .0
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0 .1
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1 .0
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1 .1
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::ParadoxToRuAun
        } else {
            Self::RuAunToParadox
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // The east wall of the Ru'Aun tower's southern room (floor
            // y = 45), south of the Pincerstone, walking +X. Arrival on the
            // second arena's floor, facing the pair (+Z).
            Self::RuAunToParadox => Exit {
                axis: Axis::X,
                plane: 9.,
                outward: 1.,
                lateral: [-130., -126.],
                height: [44., 46.],
                arrival: ARRIVAL,
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // The second arena's south floor (y ~ 120), walking -Z. Arrival
            // in the tower room west of the Pincerstone, facing north (+Z).
            Self::ParadoxToRuAun => Exit {
                axis: Axis::Z,
                plane: 488.,
                outward: -1.,
                lateral: [-524., -516.],
                height: [119., 121.],
                arrival: Vec3::new(-4., 45., -128.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// Whether the open Zilart battlefield is Apocalypse Nigh's fight.
fn open(fields: &crate::battlefield::Record) -> bool {
    fields.active_index() == Some(FOUGHT)
}

/// Whether Apocalypse Nigh's open fight holds a player standing in `area`:
/// in Empyreal Paradox while it is open, no other passage is taken (the
/// host then also skips 27Q's way back to Ru'Hmet).
pub fn holds(area: u16, fields: &crate::battlefield::Record) -> bool {
    area == l::EMPYREAL_PARADOX && open(fields)
}

/// The passage the host takes on its own for a player standing at
/// `position` in `area`: into the arena from Ru'Aun Gardens while the fight
/// is open; out of the second arena back to the Pincerstone whenever it is
/// not. `None` everywhere else, including Promathia's arena (27Q's
/// `promathia_zones::paradox_transfer` leads from there).
pub fn transfer(
    area: u16,
    position: Vec3,
    fields: &crate::battlefield::Record,
) -> Option<NighPassage> {
    if area == l::RU_AUN_GARDENS && open(fields) {
        Some(NighPassage::RuAunToParadox)
    } else if area == l::EMPYREAL_PARADOX && !open(fields) && on_arena(position) {
        Some(NighPassage::ParadoxToRuAun)
    } else {
        None
    }
}

/// Apocalypse Nigh's passages refused on foot: the arena opens only through
/// the Pincerstone, and the fight keeps the player until it is won or lost.
pub fn passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Record,
) -> Option<&'static str> {
    let p = NighPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("Empyreal Paradox opens to the Zilart slivers only through the Pincerstone; examine it to enter.")
    } else if open(fields) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// Whether an Empyreal Paradox population stages Apocalypse Nigh's pair
/// (any of them; `promathia_zones::validate_population` then requires the
/// exact pair beside Promathia).
pub fn holds_nigh(area: &crate::area::Definition) -> bool {
    area.binding().area_ordinal == l::EMPYREAL_PARADOX
        && NIGH_FOES.iter().any(|f| area.actor(f.id).is_some())
}

/// Whether a catalog's Empyreal Paradox stages Apocalypse Nigh: `Ok(false)`
/// without Empyreal Paradox or with 27Q's Promathia-only shape
/// (`cop-working-r19`), `Ok(true)` with Promathia and exactly this pair; an
/// error for any other shape or a duplicate.
pub fn validate(areas: &[crate::area::Definition]) -> Result<bool, String> {
    if !crate::promathia_zones::validate_paradox(areas)? {
        return Ok(false);
    }
    Ok(areas.iter().any(holds_nigh))
}

/// Authored rows checked whenever the capability is enabled.
pub fn validate_definition() -> Result<(), String> {
    let fields = &crate::battlefield::ZILART;
    let (authored, fought) = (&fields[AUTHORED], &fields[FOUGHT]);
    if fields.len() != FOUGHT + 1
        || crate::battlefield::ZILART_LATE != [AUTHORED, FOUGHT]
        || authored.step != STEP
        || authored.fought()
        || authored.remote()
        || fought.step != STEP
        || fought.arena != Some(l::EMPYREAL_PARADOX)
        || fought.opponents != NIGH_FOES
        || crate::battlefield::for_step(STEP) != Some(AUTHORED)
        || crate::mission_line::ZILART[usize::from(STEP)].name != "Apocalypse Nigh"
        || NIGH_FOES.iter().any(|f| {
            f.id >> 12 != 0x01000 | u32::from(l::EMPYREAL_PARADOX)
                || f.row != f.id & 0xfff
                || f.model != HUME_STANDIN
                || f.home.distance(ARENA_CENTRE) > 40.
                || f.home.distance(ARRIVAL) < 15.
        })
        || NIGH_FOES.map(|f| (f.row, f.name)) != [(9, "Kam'lanaut"), (10, "Eald'narche")]
        || index(Nigh::Fought, None) != FOUGHT
        || index(Nigh::Fought, Some(AUTHORED)) != AUTHORED
        || index(Nigh::Authored, None) != AUTHORED
        || !NighPassage::ALL.iter().all(|p| p.arrival_clear_of_return())
        || !on_arena(ARRIVAL)
        || on_arena(crate::promathia_zones::EMPYREAL_PARADOX.spawn)
        || crate::promathia_zones::DAWN_FOES
            .iter()
            .any(|f| on_arena(f.home))
    {
        return Err("Zilart Apocalypse Nigh drifted from Empyreal Paradox".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::{Outcome, Record};

    #[test]
    fn the_fight_is_the_appended_late_battlefield_of_step_nineteen() {
        validate_definition().unwrap();
        // The pages and pincerstone resolve the right index.
        assert_eq!(Nigh::of(false, true), Nigh::Authored);
        assert_eq!(Nigh::of(true, false), Nigh::AwaitingDawn);
        assert_eq!(Nigh::of(true, true), Nigh::Fought);
        assert_eq!(index(Nigh::AwaitingDawn, None), FOUGHT);
        // An open fight encodes in the unchanged BCF1 layout (index + 1 = 8),
        // beside the six earlier wins.
        let mut r = Record::default();
        for i in 0..AUTHORED {
            assert!(r.enter(i));
            r.resolve(Outcome::Won);
        }
        assert!(r.enter(FOUGHT));
        let b = r.encode().unwrap();
        assert_eq!(&b[..8], b"FFXIBCF1");
        assert_eq!(b[8], 8);
        assert_eq!(Record::decode(&b).unwrap(), r);
        assert!(r.consistent_with(STEP).is_ok());
        assert!(r.consistent_with(STEP + 1).is_err());
        assert_eq!(r.defeat(NIGH_FOES[0].id), Some(false));
        assert_eq!(r.encode().unwrap()[13], 0b01);
        assert_eq!(r.defeat(NIGH_FOES[1].id), Some(true));
        r.resolve(Outcome::Won);
        assert_eq!(
            r.encode().unwrap()[14..16],
            (0x3fu16 | 1 << FOUGHT).to_le_bytes()
        );
        assert!(r.consistent_with(STEP + 1).is_ok());
    }

    #[test]
    fn a_completed_step_nineteen_holds_exactly_one_of_its_two_wins() {
        let wins = |mask: u16| {
            let mut b = [0u8; crate::battlefield::RECORD_SIZE];
            b[..8].copy_from_slice(b"FFXIBCF1");
            b[14..16].copy_from_slice(&mask.to_le_bytes());
            Record::decode(&b).unwrap()
        };
        let before = 0b11_1111u16;
        for (mask, completed, ok) in [
            (before, STEP, true),
            (before | 1 << AUTHORED, STEP + 1, true),
            (before | 1 << FOUGHT, STEP + 1, true),
            (before | 1 << AUTHORED | 1 << FOUGHT, STEP + 1, false),
            (before, STEP + 1, false),
            // The step in progress may hold its win (`crate::story_beats`).
            (before | 1 << FOUGHT, STEP, true),
            (before | 1 << AUTHORED, STEP, true),
            (before | 1 << AUTHORED | 1 << FOUGHT, STEP, false),
            (before | 1 << FOUGHT, STEP - 1, false),
        ] {
            assert_eq!(
                wins(mask).consistent_with(completed).is_ok(),
                ok,
                "{mask:#x} at {completed}"
            );
        }
        // Bits beyond the eight battlefields stay refused.
        let mut b = wins(before).encode().unwrap();
        b[15] = 0x01;
        assert!(Record::decode(&b).is_err());
    }

    #[test]
    fn the_host_carries_the_player_in_and_back_and_walking_is_refused() {
        let mut r = Record::default();
        let (ruaun, paradox) = (l::RU_AUN_GARDENS, l::EMPYREAL_PARADOX);
        assert_eq!(transfer(ruaun, Vec3::ZERO, &r), None);
        assert_eq!(
            transfer(paradox, ARRIVAL, &r),
            Some(NighPassage::ParadoxToRuAun)
        );
        // Promathia's arena is left to 27Q's passage.
        assert_eq!(
            transfer(paradox, crate::promathia_zones::EMPYREAL_PARADOX.spawn, &r),
            None
        );
        assert!(!holds(paradox, &r));
        let blocked = |p: NighPassage, r: &Record| {
            passage_blocker(p.source_scene(), p.destination_scene(), r)
        };
        assert!(blocked(NighPassage::RuAunToParadox, &r).is_some());
        assert_eq!(blocked(NighPassage::ParadoxToRuAun, &r), None);
        assert!(r.enter(FOUGHT));
        assert_eq!(
            transfer(ruaun, Vec3::ZERO, &r),
            Some(NighPassage::RuAunToParadox)
        );
        assert_eq!(transfer(paradox, ARRIVAL, &r), None);
        assert!(holds(paradox, &r) && !holds(ruaun, &r));
        assert!(blocked(NighPassage::ParadoxToRuAun, &r).is_some());
        // The authored outcome open never carries anyone.
        let mut a = Record::default();
        assert!(a.enter(AUTHORED));
        assert_eq!(transfer(ruaun, Vec3::ZERO, &a), None);
        for p in NighPassage::ALL {
            assert!(p.arrival_clear_of_return());
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(NighPassage::touching(p.source_scene()).count(), 2);
        }
    }
}
