//! The steps added to the lines since they were first saved
//! ([`super::routes`] says where each one belongs). They are numbered from
//! [`EXTRA_STAGE`](super::EXTRA_STAGE) in the order written here: append,
//! never insert or remove.
use super::*;

/// How many defeats the School of Magic asks for (Windurst 2-2).
pub const TALLY: usize = 30;

/// The steps added to a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extra {
    pub nation: Nation,
    pub rank: u8,
    pub steps: &'static [Step],
}

pub const EXTRAS: &[Extra] = &[
    Extra {
        nation: Nation::Bastok,
        rank: 5,
        steps: &NAJI_OPENS,
    },
    Extra {
        nation: Nation::Windurst,
        rank: 2,
        steps: &DOLL_COUNT,
    },
    Extra {
        nation: Nation::Windurst,
        rank: 5,
        steps: &SIBYL_OPENS,
    },
    Extra {
        nation: Nation::Windurst,
        rank: 6,
        steps: &LABORATORY,
    },
    Extra {
        nation: Nation::Windurst,
        rank: 8,
        steps: &RINGS,
    },
    Extra {
        nation: Nation::Windurst,
        rank: 10,
        steps: &HOMECOMING,
    },
];

const NAJI_OPENS: [Step; 1] = [st(
    "5-1",
    "Darkness Rising",
    Trigger::Talk(&[talk(NAJI, 720)]),
    NONE,
    Outcome::Equals(0),
    "Take the embassy's dispatch to Naji at the President's Office, or ask a gate guard for your next mission.",
    "Mission accepted: Darkness Rising. Obtained key item: New Fei'Yin Seal.",
    &[],
    "237/720 (player block; Lucius, Karst, Cid, Naji, Volker, Ayame, Iron Eater, Cornelia) msgs 7802-7856; LandSandBoat: option 0 begins 5-1",
    NEW_SEAL,
    DISPATCH,
)];

const SIBYL_OPENS: [Step; 1] = [st(
    "5-1",
    "The Final Seal",
    Trigger::Talk(&[talk(VESTAL_CHAMBER, 166)]),
    NONE,
    Outcome::Always,
    "Take the dispatch to the Star Sibyl in Heavens Tower, or ask a gatehouse captain for your next mission.",
    "Mission accepted: The Final Seal. Obtained key item: New Fei'Yin Seal.",
    &[],
    "242/166 (Door:Vestal Chamber; Semih Lafihna, Star Sibyl, Rukususu) msgs 389-414; LandSandBoat: it begins 5-1",
    NEW_SEAL,
    DISPATCH,
)];

/// One of the thirty defeats, numbered.
macro_rules! doll_count {
    ($($n:literal $m:literal),*) => {
        [$(Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Defeat { zone: 117, name: "" },
            params: NONE,
            outcome: Outcome::Always,
            journal: concat!("Defeat thirty monsters in Tahrongi Canyon before the Vana'diel day is over (", $n, " of 30)."),
            log: concat!("The magic doll counts a defeat (", $m, " of 30)."),
            reminders: &[talk(MORENO_TOENO, 183)],
            evidence: "238/183; LandSandBoat: thirty defeats in Tahrongi Canyon within one Vana'diel day; ENGINE: the day is the calendar day of the first defeat, and when it ends the count starts again without a new acceptance",
            grant: K,
            take: K,
        }),*]
    };
}
const DOLL_COUNT: [Step; TALLY] = doll_count!(
    "0" "1", "1" "2", "2" "3", "3" "4", "4" "5", "5" "6", "6" "7", "7" "8", "8" "9", "9" "10",
    "10" "11", "11" "12", "12" "13", "13" "14", "14" "15", "15" "16", "16" "17", "17" "18",
    "18" "19", "19" "20", "20" "21", "21" "22", "22" "23", "23" "24", "24" "25", "25" "26",
    "26" "27", "27" "28", "28" "29", "29" "30"
);

const LABORATORY: [Step; 2] = [
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Defeat {
            zone: 194,
            name: "Jack of",
        },
        NONE,
        Outcome::Always,
        "Find the laboratory below West Sarutabaruta's southwest tower, examine its gate and defeat the four Jacks that guard it.",
        "The four Jacks fall, and the laboratory's gate is free.",
        &[talk(HAKKURU_RINKURU, 457)],
        "LandSandBoat: the gate `_5eb` calls the Jacks of Cups, Batons, Swords and Coins, and plays 194/68 once all four have fallen (formation 26)",
        K,
        K,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Scene(&[talk(AJIDO_FOUNTAIN, 50)]),
        NONE,
        Outcome::Always,
        "Go on to Full Moon Fountain, through the towers the laboratory's switch woke.",
        "Mission complete: Full Moon Fountain. Semih Lafihna takes Ajido-Marujido into custody.",
        &[talk(HAKKURU_RINKURU, 459)],
        "170/50 (DIRECTOR; Ajido-Marujido, Semih Lafihna, the Sibyl Guards) msgs 7208-7219; LandSandBoat plays it on entering the fountain and ends 6-1 with it",
        K,
        K,
    ),
];

const RING_REMINDER: &[Talk] = &[talk(APURURU, 589)];
const RINGS: [Step; 8] = [
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(TOSUKA_PORIKA, 801)]),
        NONE,
        Outcome::Always,
        "Borrow Minister Tosuka-Porika's ring at the Optistery.",
        "Tosuka-Porika lends you the Optistery's ring. Obtained key item: Optistery Ring.",
        RING_REMINDER,
        "238/801 (Tosuka-Porika); 239/396 msg 8807 names the Optistery's ring",
        OPTISTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(RUKUSUSU_DOOR, 22), talk(RUKUSUSU_FEIYIN, 22)]),
        NONE,
        Outcome::Always,
        "Find Minister Rukususu in Fei'Yin for the Rhinostery's ring.",
        "Rukususu gives you the Rhinostery's ring. Obtained key item: Rhinostery Ring.",
        RING_REMINDER,
        "204/22 (Rukususu, Cermet Door)",
        RHINOSTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(SEDAL_GODJAL, 122)]),
        NONE,
        Outcome::Always,
        "Ask Sedal-Godjal in Davoi for the Aurastery's ring.",
        "Sedal-Godjal gives you the Aurastery's ring for safekeeping. Obtained key item: Aurastery Ring.",
        RING_REMINDER,
        "149/122 (Sedal-Godjal)",
        AURASTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(APURURU, 601)]),
        NONE,
        Outcome::Always,
        "Take the rings to Apururu at the Manustery.",
        "Apururu asks you to find out what became of the Orastery's ring.",
        &[
            talk(TOSUKA_PORIKA, 802),
            talk(SEDAL_GODJAL, 123),
        ],
        "241/601 (Apururu); 238/802 and 149/123 reminders",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(KUPIPI, 326)]),
        NONE,
        Outcome::Always,
        "Ask Kupipi in Heavens Tower about the Orastery's confiscated ring.",
        "Kupipi says Semih Lafihna took the ring to the Horutoto Ruins' northwest tower.",
        RING_REMINDER,
        "242/326 (Kupipi) msgs 8183 ff. (every answer of msg 8183 reaches the hint; 0x1001 is not read)",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Defeat {
            zone: 194,
            name: "Queen of",
        },
        NONE,
        Outcome::Always,
        "Examine the Cracked Wall in the Horutoto Ruins' northwest tower and defeat the two Queens that guard it.",
        "The Queens of Swords and Coins fall.",
        &[talk(KUPIPI, 327)],
        "LandSandBoat: the wall `_5e5` calls the Queens of Swords and Coins, and plays 194/71 once both have fallen (formation 27)",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(CRACKED_WALL, 71)]),
        NONE,
        Outcome::Always,
        "Examine the Cracked Wall in the Horutoto Ruins' northwest tower again.",
        "The Cardians' Joker makes Semih Lafihna hand you the Orastery's ring. Obtained key item: Orastery Ring.",
        &[talk(KUPIPI, 327)],
        "194/71 (Cracked Wall; Semih Lafihna, Joker, the Cardians); 242/327 reminder",
        ORASTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(APURURU, 590)]),
        NONE,
        Outcome::Always,
        "Show the five rings to Apururu at the Manustery.",
        "Apururu sends you to Shantotto with the five rings.",
        &[],
        "241/590 (Apururu)",
        K,
        K,
    ),
];

/// The last scene of the nation's story. Any entity of the area names the
/// area to play it in; the event brings its own cast.
const HOMECOMING: [Step; 1] = [st(
    "9-2",
    "Moon Reading",
    Trigger::Scene(&[talk(SHANTOTTO, 443)]),
    NONE,
    Outcome::Always,
    "Walk into Windurst Walls.",
    "Mission complete: Moon Reading. You are now Windurst rank 10.",
    &[talk(KUPIPI, 408)],
    "239/443; LandSandBoat plays it on entering Windurst Walls and ends 9-2 with it",
    K,
    K,
)];
