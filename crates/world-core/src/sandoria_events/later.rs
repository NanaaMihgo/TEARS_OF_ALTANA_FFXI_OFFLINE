//! re781: San d'Oria 6-1 to 9-2 on their owned events.
//!
//! The engine keeps these missions in their own records
//! (`nation_mission::royal` for 6-1 and 6-2, `rank_seven` for 7-1 and 7-2,
//! `finale` for 8-1 to 9-2) with their own routes; this table only names the
//! owned event of each transition, as [`super::step`] does for 1-1 to 5-2.
//! A transition retail has no event for (a battle, a key item picked up, the
//! engine's deciphering wait) names none. Behaviour reference: LandSandBoat's
//! `scripts/missions/sandoria/6_1_*.lua` to `9_2_*.lua` (GPL-3.0-or-later; the event
//! ids and the step each plays at, re-expressed, not copied;
//! docs/research/provenance.md).
use super::{
    cue, menu, Cue, Offered, BOOK, CHATEAU, CRYSTAL_DOWSER, DREAMROSE, DROPS_OF_AMNIO, NORTHERN,
    SOUTHERN, TOMB,
};
use crate::nation_events::Outcome;
use crate::nation_mission::{
    finale::{self, Mission as F},
    journey, rank_seven,
    rank_seven::Mission as S,
    rank_three, royal,
    royal::Mission as R,
    shadow_lord, ENDRACION, PAPAL_CHAMBERS,
};

/// Temple of Uggalepih, Valley of Sorrows, Xarcabard, Batallia Downs,
/// Fei'Yin.
pub const UGGALEPIH: u16 = 159;
pub const SORROWS: u16 = 128;
pub const XARCABARD: u16 = 112;
pub const BATALLIA: u16 = 105;
pub const FEIYIN: u16 = 204;

/// The mission's option in the owned mission list (event 1009, msg 7194;
/// LandSandBoat accepts 6-1 on option 16 ... 9-2 on 23).
pub fn menu_index(offered: Offered) -> Option<u32> {
    Some(match offered {
        Offered::Royal(R::LeautesLastWishes) => 16,
        Offered::Royal(R::RanperresFinalRest) => 17,
        Offered::RankSeven(S::PrestigeOfThePapsque) => 18,
        Offered::RankSeven(S::TheSecretWeapon) => 19,
        Offered::Finale(F::ComingOfAge) => 20,
        Offered::Finale(F::Lightbringer) => 21,
        Offered::Finale(F::BreakingBarriers) => 22,
        Offered::Finale(F::HeirToTheLight) => 23,
        Offered::Nation(_) => return None,
    })
}

/// The gate guard offers a 6-1..9-2 mission: the list showing only it; the
/// option (or 100 + option) accepts ([`super::confirmed`]), "None." (31)
/// declines.
pub fn offer(offered: Offered) -> Option<Cue> {
    let m = menu_index(offered)?;
    Some(Cue {
        outcome: Outcome::Equals(100 + m as i32),
        confirms: Some(offered),
        ..cue(SOUTHERN, 1009, menu(m))
    })
}

/// A key item named through event parameter 2 (the owned text's `6`/`3`
/// segment with third byte 0x80; `formats::event::text`).
const fn naming(key_item: i32) -> [i32; 8] {
    [0, 0, key_item, 0, 0, 0, 0, 0]
}

/// 6-1 and 6-2 (`royal::Progress`), on the engine's route:
/// - 6-1: Halver 233/25 (the late queen's request), the Great Hall 233/87
///   (King Destin), Halver 233/24 (retail's reminder: "You are to retrieve
///   the dreamrose from an oasis in the Altepa Desert"), Halver with the
///   rose 233/22, Chalvatot's garden 233/111 (retail: the garden's trigger
///   area).
/// - 6-2: Prince Trion's door 233/81, the tomb's Heavy Stone Door 190/8
///   (retail: the lower tombstone, the ancient book), Endracion 230/1035
///   (the book for deciphering), Prince Trion's door after the wait 233/21
///   (the Great Hall announcement), the Heavy Stone Door 190/5 (King Destin
///   at Ranperre's tomb), Endracion's rank 7 230/1033.
///
/// The skeletons' fight, the passage and the rose's pickup have no event.
pub fn royal(before: royal::Progress, after: royal::Progress, actor: u32) -> Option<Cue> {
    if after == before {
        return None;
    }
    let at = |zone, event| Some(cue(zone, event, [0; 8]));
    let done = |m| after.active().is_none() && after.completed(m);
    match (before.active()?, before.stage(), after.stage(), actor) {
        (R::LeautesLastWishes, 0, 1, journey::HALVER) => at(CHATEAU, 25),
        (R::LeautesLastWishes, 1, 2, a) if shadow_lord::GREAT_HALL.contains(&a) => at(CHATEAU, 87),
        (R::LeautesLastWishes, 2, 3, journey::HALVER) => Some(cue(CHATEAU, 24, naming(DREAMROSE))),
        (R::LeautesLastWishes, 6, 7, journey::HALVER) => at(CHATEAU, 22),
        (R::LeautesLastWishes, 7, _, royal::GARDENER) if done(R::LeautesLastWishes) => {
            at(CHATEAU, 111)
        }
        (R::RanperresFinalRest, 0, 1, rank_three::PRINCE_DOOR) => at(CHATEAU, 81),
        (R::RanperresFinalRest, 4, 5, royal::TOMB) => Some(cue(TOMB, 8, book())),
        (R::RanperresFinalRest, 5, 6, ENDRACION) => at(SOUTHERN, 1035),
        (R::RanperresFinalRest, 6, 7, rank_three::PRINCE_DOOR) => at(CHATEAU, 21),
        (R::RanperresFinalRest, 7, 8, royal::STONE_DOOR) => at(TOMB, 5),
        (R::RanperresFinalRest, 8, _, ENDRACION) if done(R::RanperresFinalRest) => {
            at(SOUTHERN, 1033)
        }
        _ => None,
    }
}

/// 190/8's message names the book through parameter 7 (`6`, third byte
/// 0x87).
const fn book() -> [i32; 8] {
    [0, 0, 0, 0, 0, 0, 0, BOOK]
}

/// 7-1 and 7-2 (`rank_seven::Progress`):
/// - 7-1: the Papal Chambers 231/7 (Shamonde's request), the tablet
///   returned 231/8.
/// - 7-2: the garden 233/0 (Claidie and the flowers), Endracion's rank 8
///   230/1043 (the crystal dowser).
///
/// The marauder's and the Horlais Peak fights, the tablet's pickup and the
/// guard's orders have no event; retail's invitation 230/1041 is the
/// guard's reminder before the garden ([`reminder`]).
pub fn rank_seven(
    before: rank_seven::Progress,
    after: rank_seven::Progress,
    actor: u32,
) -> Option<Cue> {
    if after == before {
        return None;
    }
    let at = |zone, event| Some(cue(zone, event, [0; 8]));
    let done = |m| after.active().is_none() && after.completed(m);
    match (before.active()?, before.stage(), after.stage(), actor) {
        (S::PrestigeOfThePapsque, 0, 1, PAPAL_CHAMBERS) => at(NORTHERN, 7),
        (S::PrestigeOfThePapsque, 4, _, PAPAL_CHAMBERS) if done(S::PrestigeOfThePapsque) => {
            at(NORTHERN, 8)
        }
        (S::TheSecretWeapon, 0, 1, royal::GARDENER) => at(CHATEAU, 0),
        (S::TheSecretWeapon, 4, _, ENDRACION) if done(S::TheSecretWeapon) => {
            Some(cue(SOUTHERN, 1043, naming(CRYSTAL_DOWSER)))
        }
        _ => None,
    }
}

/// The gate guard talked to with 7-2 accepted and the garden not yet
/// visited: 230/1041 ("The fair Claidie I d'Oraguille has invited you to the
/// chateau").
pub fn reminder(rank_seven: rank_seven::Progress) -> Option<Cue> {
    (rank_seven.active() == Some(S::TheSecretWeapon) && rank_seven.stage() == 0)
        .then(|| cue(SOUTHERN, 1041, [0; 8]))
}

/// 8-1 to 9-2 (`finale::Progress`) at an NPC or object:
/// - 8-1: Halver 233/58 (the Fountain of Kings), Halver with the drops of
///   Amnio 233/102.
/// - 8-2: the Great Hall 233/100, Rahal 233/106 (the crystal dowser), the
///   Nio's room 159/65 ("You could not find Lightbringer here"), the Great
///   Hall's rank 9 233/104.
/// - 9-1: the Great Hall 233/32, the Valley of Sorrows 128/0 (the figure of
///   Titan), Xarcabard 112/12 (Garuda), Batallia Downs 904 (Leviathan, after
///   the birds), the Great Hall's report 233/76.
/// - 9-2: the Great Hall 233/8, the tomb's door 190/14 (King Ranperre's
///   spirit), Halver 233/9 (the king's address).
pub fn finale(before: finale::Progress, after: finale::Progress, actor: u32) -> Option<Cue> {
    use finale::{GARUDA_TRIGGER, ISLAND_TRIGGER, NIO_TRIGGER, RAHAL, TITAN_TRIGGER};
    if after == before {
        return None;
    }
    let at = |zone, event| Some(cue(zone, event, [0; 8]));
    let done = |m| after.active().is_none() && after.completed(m);
    let hall = shadow_lord::GREAT_HALL.contains(&actor);
    match (before.active()?, before.stage(), after.stage(), actor) {
        (F::ComingOfAge, 1, 2, journey::HALVER) => Some(cue(CHATEAU, 58, naming(DROPS_OF_AMNIO))),
        (F::ComingOfAge, 5, _, journey::HALVER) if done(F::ComingOfAge) => {
            Some(cue(CHATEAU, 102, naming(DROPS_OF_AMNIO)))
        }
        (F::Lightbringer, 0, 1, _) if hall => at(CHATEAU, 100),
        (F::Lightbringer, 1, 2, RAHAL) => Some(cue(CHATEAU, 106, naming(CRYSTAL_DOWSER))),
        (F::Lightbringer, 9, 10, NIO_TRIGGER) => at(UGGALEPIH, 65),
        (F::Lightbringer, 10, _, _) if hall && done(F::Lightbringer) => at(CHATEAU, 104),
        (F::BreakingBarriers, 0, 1, _) if hall => at(CHATEAU, 32),
        (F::BreakingBarriers, _, _, TITAN_TRIGGER) => at(SORROWS, 0),
        (F::BreakingBarriers, _, _, GARUDA_TRIGGER) => at(XARCABARD, 12),
        (F::BreakingBarriers, 3, _, ISLAND_TRIGGER) => at(BATALLIA, 904),
        (F::BreakingBarriers, 4, _, _) if hall && done(F::BreakingBarriers) => at(CHATEAU, 76),
        (F::HeirToTheLight, 7, 8, _) if hall => at(CHATEAU, 8),
        (F::HeirToTheLight, 8, 9, royal::STONE_DOOR) => at(TOMB, 14),
        (F::HeirToTheLight, 9, 10, journey::HALVER) => at(CHATEAU, 9),
        _ => None,
    }
}

/// 8-1 to 9-2 on a host-confirmed arrival in area `ordinal`:
/// - 8-1: the chateau 233/116 (Claidie at her mother's grave); the
///   ceremony in Northern San d'Oria 231/16 after the next midnight.
/// - 9-2: Northern San d'Oria 231/1 (the Rites of Succession), the chateau
///   233/10, Fei'Yin 204/23 (the Orcs at Qu'Bia), Northern San d'Oria 231/0
///   after the arena, Southern San d'Oria 230/0 (Claidie seeks
///   Rochefogne) when the mission ends.
pub fn arrival(before: finale::Progress, after: finale::Progress, ordinal: u16) -> Option<Cue> {
    if after == before {
        return None;
    }
    let at = |zone, event| Some(cue(zone, event, [0; 8]));
    if !before.ceremony_done() && after.ceremony_done() && ordinal == NORTHERN {
        return at(NORTHERN, 16);
    }
    match (before.active()?, before.stage(), after.stage(), ordinal) {
        (F::ComingOfAge, 0, 1, CHATEAU) => at(CHATEAU, 116),
        (F::HeirToTheLight, 0, 1, NORTHERN) => at(NORTHERN, 1),
        (F::HeirToTheLight, 1, 2, CHATEAU) => at(CHATEAU, 10),
        (F::HeirToTheLight, 2, 3, FEIYIN) => at(FEIYIN, 23),
        (F::HeirToTheLight, 6, 7, NORTHERN) => at(NORTHERN, 0),
        (F::HeirToTheLight, 10, _, SOUTHERN) if after.completed(F::HeirToTheLight) => {
            at(SOUTHERN, 0)
        }
        _ => None,
    }
}

/// Every owned event of 6-1..9-2 (zone, event, parameters), for the census.
pub const SCENES: &[(u16, u16, [i32; 8])] = &[
    (CHATEAU, 25, [0; 8]),
    (CHATEAU, 87, [0; 8]),
    (CHATEAU, 24, naming(DREAMROSE)),
    (CHATEAU, 22, [0; 8]),
    (CHATEAU, 111, [0; 8]),
    (CHATEAU, 81, [0; 8]),
    (TOMB, 8, book()),
    (SOUTHERN, 1035, [0; 8]),
    (CHATEAU, 21, [0; 8]),
    (TOMB, 5, [0; 8]),
    (SOUTHERN, 1033, [0; 8]),
    (NORTHERN, 7, [0; 8]),
    (NORTHERN, 8, [0; 8]),
    (CHATEAU, 0, [0; 8]),
    (SOUTHERN, 1041, [0; 8]),
    (SOUTHERN, 1043, naming(CRYSTAL_DOWSER)),
    (CHATEAU, 116, [0; 8]),
    (CHATEAU, 58, naming(DROPS_OF_AMNIO)),
    (CHATEAU, 102, naming(DROPS_OF_AMNIO)),
    (NORTHERN, 16, [0; 8]),
    (CHATEAU, 100, [0; 8]),
    (CHATEAU, 106, naming(CRYSTAL_DOWSER)),
    (UGGALEPIH, 65, [0; 8]),
    (CHATEAU, 104, [0; 8]),
    (CHATEAU, 32, [0; 8]),
    (SORROWS, 0, [0; 8]),
    (XARCABARD, 12, [0; 8]),
    (BATALLIA, 904, [0; 8]),
    (CHATEAU, 76, [0; 8]),
    (NORTHERN, 1, [0; 8]),
    (CHATEAU, 10, [0; 8]),
    (FEIYIN, 23, [0; 8]),
    (NORTHERN, 0, [0; 8]),
    (CHATEAU, 8, [0; 8]),
    (TOMB, 14, [0; 8]),
    (CHATEAU, 9, [0; 8]),
    (SOUTHERN, 0, [0; 8]),
];
