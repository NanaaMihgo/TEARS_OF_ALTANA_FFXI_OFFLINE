//! re906: the Bastok route to WotG mission 26 (Bastok's fifth to eleventh
//! Crystal War quests, LandSandBoat's `WOTG_BAS_4` .. `WOTG_BAS_10` read
//! as references), Windurst's fourth (Knot Quite There, `WOTG_WIN_3`) and
//! Beans Ahoy (Thierride's `Southern_San_dOria_[S]/npcs/Thierride.lua`),
//! the way to the Angler's Cassoulet that Proof of Valor's Eumielle wants.
//! Every event id and parameter is LandSandBoat's data, every event is in
//! the owned banks.
//!
//! **Burden of Suspicion** (after Light in the Darkness, a day and a zone
//! later): Gentle Tiger 30 (the quest; the Warning Letter taken), Engelhart
//! 32 (`Prog` 1; 33 after), the Sarcophagus of The Eldieme Necropolis [S]
//! 17 (`Prog` 2), Gentle Tiger 34 (complete: the title Assistant
//! Detective); 28 / 31 / 36 her and his reminders.
//!
//! **Storm on the Horizon**: Blatherix 37 (an Elixir, `Prog` 1, a day and
//! a zone), entering Bastok Markets [S] from North Gustaberg [S] 56 (the
//! quest, `Prog` 2), Gentle Tiger 57 (3; 58 after), North Gustaberg [S]'s
//! Monument 4 (4), Grauberg [S]'s ??? 16 (complete: an Icarus Wing).
//!
//! **Fire in the Hole** (WotG mission 8 or later current): entering
//! Bastok Markets [S] from North Gustaberg [S] 60, then 77 (the quest, the
//! Silvermine Key); the Stonehoused Adit 5 (`Prog` 1); **ENGINE**: the Adit
//! with the key leads into Ruhotz Silvermines (LandSandBoat: "instance is
//! not implemented"), whose battle spends the key (`Prog` 2); won, `Prog`
//! 3 and the way back to the Adit, whose arrival plays 6 (4); lost, the
//! Solitary Ant's 8 gives the key again (`Prog` 1; 7 while held); Bastok
//! Markets [S] from North Gustaberg [S] 62 (5), Gentle Tiger 63 (6) and 65
//! (complete: the Republican Silver Medal, the title Mythril Musketeer No.
//! 6). It is WotG mission 8's Bastok gate (`meetsMission8Reqs`).
//!
//! **Quelling the Storm** (mission 15 or later): Bastok Markets [S] from
//! North Gustaberg [S] 179 (the quest), Gentle Tiger 180 (1; 186), Paul
//! 193, Biggorf 194, Wilhelmina 192 (once each; 196 / 197 / 195 after; all
//! three: `Prog` 2), Gentle Tiger 181 (3; 187), Blatherix 182 (4; 188),
//! his trade of a Goblin Mess Tin, a Goblin Mushpot and a Pinch of Twinkle
//! Powder 183 (5; 189), Gentle Tiger 184 (6; 190), Vunkerl Inlet [S]'s ???
//! 113 (7; 191), Blatherix 185 (complete: a Goblin Belt).
//!
//! **Honor Under Fire** (mission 15 or later): Gentle Tiger 66 (the quest;
//! 67), Vunkerl Inlet [S]'s ??? 114 (1), the Beastman Ensign 115 (2),
//! Gentle Tiger 68 (the Flare Grenade, 3; 69), the Ensign 116 (4);
//! **ENGINE**: the Ensign with the grenade leads into Everbloom Hollow,
//! whose battle spends it (Gentle Tiger's 70 gives it again); won, `Prog` 5
//! and LandSandBoat's `setPos` into Vunkerl Inlet [S], whose arrival plays
//! 117 (6); Gentle Tiger 71 (complete: an Elixir Tank). It is WotG mission
//! 15's Bastok gate (`meetsMission15Reqs`).
//!
//! **Beneath the Mask** (mission 26 or later): Gentle Tiger 345 (the
//! quest; 351), Beadeaux [S]'s arrival 1 (`Prog` 1), Gentle Tiger 346 (2;
//! 352),
//! Red Axe of The Eldieme Necropolis [S] 42 (3; 44), Leadavox's trade of a
//! Lump of Beeswax and a Jar of Red Textile Dye 2 (the Wax Seal, 4), Red
//! Axe 43 (5; the seal taken; 45), Gentle Tiger 347 (6; 353), Hoarfang of
//! Beaucedine Glacier [S] 7 (complete: a Super Reraiser).
//!
//! **What Price Loyalty** (mission 26 or later): Gentle Tiger 348 (the
//! quest, the Sack of Victuals; 354), Roderich 10 (1, the sack taken; 11),
//! Gentle Tiger 349 (2; 355), any arrival in Xarcabard [S] 8 (3, the
//! Commander's Endorsement), the Forbidding Portal 9 (4); **ENGINE**: the
//! Portal with the endorsement leads into Everbloom Hollow, whose battle
//! spends it (Gentle Tiger's 357 gives it again); won, `Prog` 5 and
//! LandSandBoat's `setPos` into Xarcabard [S], whose arrival from Everbloom
//! Hollow plays 10 (6); Gentle Tiger 350 (complete: a Fourth Staff; 356
//! after). It is WotG mission 26's Bastok gate (`meetsMission26Reqs`).
//!
//! **Knot Quite There** (The Tigress Strikes complete, WotG mission 2
//! complete): the Acolyte Hostel's lower door 151 (the quest; 152), the
//! Bulwark Gate of Sauromugue Champaign [S] 105 (1; 107), its trade of a
//! 108-Knot Quipu 106 (2; 108), entering Southern San d'Oria [S] from East
//! Ronfaure [S] 62 (3), the Door:House 63 (complete: a Platinum
//! Beastcoin). Windurst's next quest, A Manifest Problem, has no
//! LandSandBoat script: the Windurst route stops there.
//!
//! **Beans Ahoy**: Thierride 334 (the quest; 335), a Chunk of Lufet Salt
//! traded 337 (a zone), traded again 340 (complete: an Angler's
//! Cassoulet); later 342 gives another once per week (**ENGINE**: 175
//! Vana'diel days, a real week; LandSandBoat's conquest tally), 341 within
//! it; a trade of anything else 339.
//!
//! None of these is ever in CWQ1 or `.coalition` (both checked byte for byte
//! by older builds): their state rides in `.extras`' nation entry
//! ([`Log::nation_story`]).
use super::*;

pub const KNOT_QUITE_THERE: u8 = 27;
pub const BEANS_AHOY: u8 = 29;
pub const STORM_ON_THE_HORIZON: u8 = 35;
pub const QUELLING_THE_STORM: u8 = 42;
pub const HONOR_UNDER_FIRE: u8 = 43;
pub const BENEATH_THE_MASK: u8 = 49;
/// The Bastok route after Light in the Darkness, in order (each needs the
/// one before it complete).
pub const BASTOK_ROUTE: [u8; 7] = [
    BURDEN_OF_SUSPICION,
    STORM_ON_THE_HORIZON,
    FIRE_IN_THE_HOLE,
    QUELLING_THE_STORM,
    HONOR_UNDER_FIRE,
    BENEATH_THE_MASK,
    WHAT_PRICE_LOYALTY,
];
/// Every quest this module serves.
pub const NATION_QUESTS: [u8; 9] = [
    BURDEN_OF_SUSPICION,
    STORM_ON_THE_HORIZON,
    FIRE_IN_THE_HOLE,
    QUELLING_THE_STORM,
    HONOR_UNDER_FIRE,
    BENEATH_THE_MASK,
    WHAT_PRICE_LOYALTY,
    KNOT_QUITE_THERE,
    BEANS_AHOY,
];
/// Their status bits.
pub(super) const NATION_GATE: u128 = {
    let mut g = 0u128;
    let mut i = 0;
    while i < NATION_QUESTS.len() {
        g |= 1u128 << NATION_QUESTS[i];
        i += 1;
    }
    g
};
/// The completions CWQ1 never holds: all of them but Fire in the Hole's,
/// which earlier builds already read there (their verification seeds and
/// WotG mission 8's gate hold it complete) and validate.
pub(super) const NATION_DONE_GATE: u128 = NATION_GATE & !(1u128 << FIRE_IN_THE_HOLE);
/// The Bastok route's status bits.
const BASTOK_BITS: u128 = {
    let mut g = 0u128;
    let mut i = 0;
    while i < BASTOK_ROUTE.len() {
        g |= 1u128 << BASTOK_ROUTE[i];
        i += 1;
    }
    g
};
/// [`Log::nation`]'s bytes and the `.extras` story bytes the quests take.
pub const NATION_SIZE: usize = 7;
pub const NATION_STORY_SIZE: usize = 8;

/// Areas.
pub const BEADEAUX_S: u16 = 92;
pub const EVERBLOOM_HOLLOW: u16 = 86;
pub const SAUROMUGUE_CHAMPAIGN_S: u16 = 98;

/// The owned rows (each zone's own name table) of the Sauromugue
/// Champaign [S] Bulwark Gate (a WotG marker; Knot Quite There answers
/// there when no mission step does).
pub const BULWARK_GATE: u32 = 0x0106_22c0;

/// [`Log::nation`]: the current Bastok quest's `Prog`, its flags, the
/// Storm on the Horizon `Timer` day, the Windurst and San d'Oria bits and
/// Beans Ahoy's claim day.
const N_PROG: usize = 0;
const N_FLAGS: usize = 1;
const N_DAY: usize = 2;
const N_WIN: usize = 4;
const N_BEANS_DAY: usize = 5;
/// The Bastok flags: a must-zone mark and a day's wait (Burden of
/// Suspicion and Storm on the Horizon before they begin), the current
/// quest's key item held, its instance entered (Honor Under Fire, What
/// Price Loyalty: the key spent, the battle not won), and Quelling the
/// Storm's three townsfolk.
const F_MUST_ZONE: u8 = 0x01;
const F_WAIT: u8 = 0x02;
const F_KEY: u8 = 0x04;
const F_ENTERED: u8 = 0x08;
const F_PAUL: u8 = 0x10;
const F_BIGGORF: u8 = 0x20;
const F_WILHELMINA: u8 = 0x40;
const F_TOWNSFOLK: u8 = F_PAUL | F_BIGGORF | F_WILHELMINA;
/// Knot Quite There's `Prog` (bits 0-1); Beans Ahoy's salt traded once
/// and its must-zone mark.
const W_KNOT: u8 = 0x03;
const W_BEANS_TRADED: u8 = 0x04;
const W_BEANS_MUST_ZONE: u8 = 0x08;
/// ENGINE: Beans Ahoy's repeat wait, a real week (7 x 24 h of 57.6 min
/// Vana'diel days).
pub const BEANS_WEEK: u32 = 175;

/// Key items (LandSandBoat's `xi.keyItem` names).
pub const SILVERMINE_KEY: &str = "Silvermine Key";
pub const FLARE_GRENADE: &str = "Flare Grenade";
pub const WAX_SEAL: &str = "Wax Seal";
pub const SACK_OF_VICTUALS: &str = "Sack of Victuals";
pub const COMMANDERS_ENDORSEMENT: &str = "Commander's Endorsement";

/// The way back (server frame) after the three ENGINE battles:
/// LandSandBoat's `setPos` into Vunkerl Inlet [S] (Honor Under Fire);
/// ENGINE: What Price Loyalty's `setPos` (320.000, -10.835, 158.699) is the
/// Forbidding Portal's own spot, with no owned floor under it (the owned
/// collision check), so it returns to Blood of Heroes' `setPos` in front
/// of the Portal ([`HEROES_RETURN`]); Fire in the Hole has none, so back to
/// the Stonehoused Adit's own spot.
pub const HONOR_RETURN: ([f32; 3], u8) = ([241.000, -31.995, 242.999], 0);
pub const LOYALTY_RETURN: ([f32; 3], u8) = HEROES_RETURN;
pub const FIRE_RETURN: ([f32; 3], u8) = ([-434.655, 36.708, 279.983], 3);
/// The rows' spots (LandSandBoat's `npcs.yaml`, server frame).
pub const STONEHOUSED_ADIT_AT: [f32; 3] = [-434.655, 36.708, 279.983];
pub const BEASTMAN_ENSIGN_AT: [f32; 3] = [241.000, -31.995, 242.999];

/// ENGINE text of the three ENGINE passages.
pub const ADIT_PASSAGE: &str =
    "The Silvermine Key turns in the old adit's lock. The way leads down into the silvermines.";
pub const ENSIGN_PASSAGE: &str =
    "The Flare Grenade lights the way the Beastman Ensign showed you into the hollow.";
pub const PORTAL_PASSAGE: &str =
    "The Commander's Endorsement opens a way beyond the Forbidding Portal.";
/// Beneath the Mask's first errand (Beadeaux [S], beyond Pashhow
/// Marshlands [S]).
pub const BEADEAUX_ERRAND: &str =
    "Gentle Tiger sends you to the Quadav stronghold of Beadeaux in the past, beyond the Pashhow Marshlands.";

impl Log {
    /// The Bastok route's position: its first quest not complete (in route
    /// order; an earlier build's verification seed may hold Fire in the
    /// Hole complete alone), and whether it is accepted.
    pub fn bastok_stage(self) -> (Option<u8>, bool) {
        let q = BASTOK_ROUTE.iter().copied().find(|q| !self.completed(*q));
        (q, q.is_some_and(|q| self.accepted(q)))
    }
    /// The route's current quest (the first not complete).
    pub fn bastok_current(self) -> Option<u8> {
        self.bastok_stage().0
    }
    /// The current Bastok quest's `Prog`.
    pub fn bastok_prog(self) -> u8 {
        self.nation[N_PROG]
    }
    fn set_bastok_prog(&mut self, p: u8) {
        self.nation[N_PROG] = p;
    }
    fn bastok_flags(self) -> u8 {
        self.nation[N_FLAGS]
    }
    fn bastok_day(self) -> u16 {
        u16::from_le_bytes([self.nation[N_DAY], self.nation[N_DAY + 1]])
    }
    /// The current quest's key item held.
    fn bastok_key(self) -> bool {
        self.bastok_flags() & F_KEY != 0
    }
    fn set_key(&mut self, held: bool) {
        if held {
            self.nation[N_FLAGS] |= F_KEY;
        } else {
            self.nation[N_FLAGS] &= !F_KEY;
        }
    }
    /// LandSandBoat's `Timer = VanadielUniqueDay() + 1` and `setMustZone`
    /// (Light in the Darkness's completion for Burden of Suspicion; Storm on
    /// the Horizon's 37).
    pub(super) fn set_bastok_wait(&mut self, today: u32) {
        let d = ((today.wrapping_add(1)) & 0xffff).max(1) as u16;
        self.nation[N_FLAGS] |= F_WAIT | F_MUST_ZONE;
        self.nation[N_DAY..N_DAY + 2].copy_from_slice(&d.to_le_bytes());
    }
    /// `not getMustZone and Timer <= VanadielUniqueDay()`.
    fn bastok_wait_over(self, today: u32) -> bool {
        let f = self.bastok_flags();
        f & F_MUST_ZONE == 0
            && (f & F_WAIT == 0
                || ((today & 0xffff) as u16).wrapping_sub(self.bastok_day()) < 0x8000)
    }
    fn knot_prog(self) -> u8 {
        self.nation[N_WIN] & W_KNOT
    }
    fn set_knot_prog(&mut self, p: u8) {
        self.nation[N_WIN] = (self.nation[N_WIN] & !W_KNOT) | (p & W_KNOT);
    }
    fn beans_day(self) -> u16 {
        u16::from_le_bytes([self.nation[N_BEANS_DAY], self.nation[N_BEANS_DAY + 1]])
    }
    fn set_beans_day(&mut self, today: u32) {
        let d = ((today & 0xffff) as u16).max(1);
        self.nation[N_BEANS_DAY..N_BEANS_DAY + 2].copy_from_slice(&d.to_le_bytes());
    }
    /// Beans Ahoy's repeat ready (the claim at least [`BEANS_WEEK`] days
    /// old, or never made).
    fn beans_ready(self, today: u32) -> bool {
        self.beans_day() == 0
            || u32::from(((today & 0xffff) as u16).wrapping_sub(self.beans_day())) >= BEANS_WEEK
    }
    /// The route's quest beginning: the previous one's variables end.
    fn begin_bastok(&mut self, q: u8) {
        self.begin(q);
        self.nation[N_PROG] = 0;
        self.nation[N_FLAGS] = 0;
        self.nation[N_DAY] = 0;
        self.nation[N_DAY + 1] = 0;
    }
    fn complete_bastok(&mut self, q: u8) {
        self.complete(q);
        self.nation[N_PROG] = 0;
        self.nation[N_FLAGS] = 0;
        self.nation[N_DAY] = 0;
        self.nation[N_DAY + 1] = 0;
    }
    /// re906: zoning clears the must-zone marks (Burden of Suspicion's and
    /// Storm on the Horizon's before they begin, Beans Ahoy's).
    pub(super) fn nation_zoned(&mut self) {
        let (_, accepted) = self.bastok_stage();
        if !accepted {
            self.nation[N_FLAGS] &= !F_MUST_ZONE;
        }
        self.nation[N_WIN] &= !W_BEANS_MUST_ZONE;
    }
    /// The quests' key items held, by name.
    pub fn nation_keys(self) -> Vec<&'static str> {
        let (_, accepted) = self.bastok_stage();
        let Some(q) = self
            .bastok_current()
            .filter(|_| accepted && self.bastok_key())
        else {
            return Vec::new();
        };
        let p = self.bastok_prog();
        vec![match q {
            FIRE_IN_THE_HOLE => SILVERMINE_KEY,
            HONOR_UNDER_FIRE => FLARE_GRENADE,
            BENEATH_THE_MASK => WAX_SEAL,
            WHAT_PRICE_LOYALTY if p == 0 => SACK_OF_VICTUALS,
            _ => COMMANDERS_ENDORSEMENT,
        }]
    }
    /// The quests' variables against their statuses.
    pub(super) fn nation_valid(self) -> bool {
        let n = self.nation;
        let (q, accepted) = self.bastok_stage();
        // Only the current quest accepted; the route only after Light in
        // the Darkness.
        let others_idle = BASTOK_ROUTE
            .iter()
            .all(|r| Some(*r) == q || !self.accepted(*r));
        let started = accepted
            || n[N_PROG] != 0
            || n[N_FLAGS] != 0
            || self.completed & NATION_DONE_GATE & BASTOK_BITS != 0;
        if !others_idle || (started && !self.completed(LIGHT_IN_THE_DARKNESS)) {
            return false;
        }
        let (p, f) = (n[N_PROG], n[N_FLAGS]);
        let wait_day_ok = f & F_WAIT != 0 || n[N_DAY..N_DAY + 2] == [0, 0];
        let bastok_ok = match (q, accepted) {
            (None, _) => p == 0 && f == 0 && wait_day_ok,
            (Some(BURDEN_OF_SUSPICION), false) => p == 0 && f & !(F_MUST_ZONE | F_WAIT) == 0,
            (Some(STORM_ON_THE_HORIZON), false) => p <= 1 && f & !(F_MUST_ZONE | F_WAIT) == 0,
            (Some(_), false) => p == 0 && f == 0,
            (Some(q), true) => {
                let max = match q {
                    BURDEN_OF_SUSPICION => 2,
                    STORM_ON_THE_HORIZON => 4,
                    FIRE_IN_THE_HOLE => 6,
                    _ => 7,
                };
                let key_ok = f & F_KEY == 0
                    || match q {
                        FIRE_IN_THE_HOLE => p <= 1,
                        HONOR_UNDER_FIRE => (3..=4).contains(&p),
                        BENEATH_THE_MASK => p == 4,
                        WHAT_PRICE_LOYALTY => p == 0 || (3..=4).contains(&p),
                        _ => false,
                    };
                let entered_ok = f & F_ENTERED == 0
                    || (matches!(q, HONOR_UNDER_FIRE | WHAT_PRICE_LOYALTY)
                        && p == 4
                        && f & F_KEY == 0);
                let town_ok = f & F_TOWNSFOLK == 0 || (q == QUELLING_THE_STORM && p == 1);
                p <= max
                    && f & !(F_KEY | F_ENTERED | F_TOWNSFOLK) == 0
                    && key_ok
                    && entered_ok
                    && town_ok
            }
        };
        let knot = self.status(KNOT_QUITE_THERE);
        let beans = self.status(BEANS_AHOY);
        let w = n[N_WIN];
        bastok_ok
            && wait_day_ok
            && w & !(W_KNOT | W_BEANS_TRADED | W_BEANS_MUST_ZONE) == 0
            && (knot == Status::Accepted || w & W_KNOT == 0)
            && (knot == Status::Available || self.completed(THE_TIGRESS_STRIKES))
            && (beans == Status::Accepted || w & (W_BEANS_TRADED | W_BEANS_MUST_ZONE) == 0)
            && (beans == Status::Completed || n[N_BEANS_DAY..] == [0, 0])
    }
    /// Whether any of these quests is touched (beyond what CWQ1 holds).
    pub fn nation_used(self) -> bool {
        self.nation != [0; NATION_SIZE]
            || self.accepted & NATION_GATE != 0
            || self.completed & NATION_DONE_GATE != 0
    }
    /// The quests' state for `.extras`' nation entry (bytes 4-11 of it):
    /// the Storm on the Horizon `Timer` day, the Bastok route (bit `n`: its
    /// `n`th quest complete; bit 7: the current one accepted), its `Prog`
    /// and flags, Knot Quite There's status (bits 0-1) and `Prog` (2-3),
    /// Beans Ahoy's status (4-5), traded (6) and must-zone (7) bits, and
    /// Beans Ahoy's claim day.
    pub fn nation_story(self) -> [u8; NATION_STORY_SIZE] {
        let s = |q| match self.status(q) {
            Status::Available => 0u8,
            Status::Accepted => 1,
            Status::Completed => 2,
        };
        let n = self.nation;
        let (_, accepted) = self.bastok_stage();
        let route = BASTOK_ROUTE
            .iter()
            .enumerate()
            .filter(|(_, q)| self.completed(**q))
            .fold(0u8, |b, (i, _)| b | 1 << i);
        let w = n[N_WIN];
        [
            n[N_DAY],
            n[N_DAY + 1],
            route | u8::from(accepted) << 7,
            n[N_PROG],
            n[N_FLAGS],
            s(KNOT_QUITE_THERE)
                | (w & W_KNOT) << 2
                | s(BEANS_AHOY) << 4
                | u8::from(w & W_BEANS_TRADED != 0) << 6
                | u8::from(w & W_BEANS_MUST_ZONE != 0) << 7,
            n[N_BEANS_DAY],
            n[N_BEANS_DAY + 1],
        ]
    }
    /// The log with the nation entry's quest bytes applied (only onto a
    /// log holding none of these quests, and only when valid); else
    /// unchanged.
    pub fn with_nation_story(self, b: [u8; NATION_STORY_SIZE]) -> Self {
        if b == [0; NATION_STORY_SIZE] {
            return self;
        }
        if self.nation_used() {
            return self;
        }
        let mut r = self;
        for (i, q) in BASTOK_ROUTE.iter().enumerate() {
            if b[2] & (1 << i) != 0 {
                r.completed |= 1 << q;
            } else if self.completed(*q) {
                // CWQ1's Fire in the Hole and the entry disagree.
                return self;
            }
        }
        if b[2] & 0x80 != 0 {
            let Some(q) = r.bastok_current() else {
                return self;
            };
            r.accepted |= 1 << q;
        }
        for (q, st) in [(KNOT_QUITE_THERE, b[5] & 3), (BEANS_AHOY, (b[5] >> 4) & 3)] {
            match st {
                0 => {}
                1 => r.accepted |= 1 << q,
                2 => r.completed |= 1 << q,
                _ => return self,
            }
        }
        r.nation = [
            b[3],
            b[4],
            b[0],
            b[1],
            (b[5] >> 2) & W_KNOT
                | if b[5] & 0x40 != 0 { W_BEANS_TRADED } else { 0 }
                | if b[5] & 0x80 != 0 {
                    W_BEANS_MUST_ZONE
                } else {
                    0
                },
            b[6],
            b[7],
        ];
        if r.validate().is_err() || r.nation_story() != b {
            return self;
        }
        r
    }
    /// A trusted verification seed (the viewer's `bastok:QP`, `knot:P`,
    /// `beans:P` warp seeds, after a WotG seed): `quest` (a route quest,
    /// Knot Quite There or Beans Ahoy) accepted at `Prog` `n` with its key
    /// item where that step holds one (`n` 9: available, not begun), every
    /// quest it needs complete. Never a gameplay path.
    pub fn nation_seed(self, quest: u8, n: u8) -> Result<Self, String> {
        let mut log = self;
        let done = |log: &mut Self, q: u8| {
            if !log.completed(q) {
                log.begin(q);
                log.complete(q);
            }
        };
        let route = BASTOK_ROUTE.iter().position(|q| *q == quest);
        if let Some(i) = route {
            for q in [
                THE_FIGHTING_FOURTH,
                BETTER_PART_OF_VALOR,
                FIRES_OF_DISCONTENT,
                LIGHT_IN_THE_DARKNESS,
            ]
            .iter()
            .chain(&BASTOK_ROUTE[..i])
            {
                done(&mut log, *q);
            }
            if n != 9 {
                // A WotG seed holds Fire in the Hole complete (mission 8's
                // gate): the seed takes it back to run it again.
                log.completed &= !(1u128 << quest);
                log.begin_bastok(quest);
                log.set_bastok_prog(n);
                let key = match quest {
                    FIRE_IN_THE_HOLE => n <= 1,
                    HONOR_UNDER_FIRE => (3..=4).contains(&n),
                    BENEATH_THE_MASK => n == 4,
                    WHAT_PRICE_LOYALTY => n == 0 || (3..=4).contains(&n),
                    _ => false,
                };
                log.set_key(key);
            }
        } else if quest == KNOT_QUITE_THERE {
            for q in [SNAKE_ON_THE_PLAINS, THE_TIGRESS_STIRS, THE_TIGRESS_STRIKES] {
                done(&mut log, q);
            }
            if n != 9 {
                log.begin(KNOT_QUITE_THERE);
                log.set_knot_prog(n);
            }
        } else if quest == BEANS_AHOY {
            if n != 9 {
                log.begin(BEANS_AHOY);
                if n == 1 {
                    log.nation[N_WIN] |= W_BEANS_TRADED;
                }
            }
        } else {
            return Err("Unknown nation quest seed".into());
        }
        log.validate()?;
        Ok(log)
    }
    /// Fire in the Hole's battle opens on the arrival in Ruhotz Silvermines
    /// (`Prog` 1, the key held: spent, `Prog` 2).
    pub fn enter_fire_instance(&mut self) -> bool {
        if !self.accepted(FIRE_IN_THE_HOLE) || self.bastok_prog() != 1 || !self.bastok_key() {
            return false;
        }
        self.set_key(false);
        self.set_bastok_prog(2);
        true
    }
    /// The battle entered and not yet won.
    pub fn fire_entered(self) -> bool {
        self.accepted(FIRE_IN_THE_HOLE) && self.bastok_prog() == 2
    }
    pub fn fire_instance_won(&mut self) -> bool {
        if !self.fire_entered() {
            return false;
        }
        self.set_bastok_prog(3);
        true
    }
    /// Honor Under Fire's and What Price Loyalty's Everbloom Hollow battles
    /// open on the arrival (`Prog` 4, the key item held: spent).
    pub fn enter_nation_instance(&mut self, q: u8) -> bool {
        if !matches!(q, HONOR_UNDER_FIRE | WHAT_PRICE_LOYALTY)
            || !self.accepted(q)
            || self.bastok_prog() != 4
            || !self.bastok_key()
        {
            return false;
        }
        self.nation[N_FLAGS] = (self.nation[N_FLAGS] & !F_KEY) | F_ENTERED;
        true
    }
    pub fn nation_entered(self, q: u8) -> bool {
        self.accepted(q) && self.bastok_prog() == 4 && self.bastok_flags() & F_ENTERED != 0
    }
    pub fn nation_instance_won(&mut self, q: u8) -> bool {
        if !self.nation_entered(q) {
            return false;
        }
        self.nation[N_FLAGS] &= !F_ENTERED;
        self.set_bastok_prog(5);
        true
    }
    /// The arrivals of these quests (`zone` from `from`, WotG mission
    /// `mission` current).
    pub(super) fn nation_arrival(
        &mut self,
        from: Option<u16>,
        zone: u16,
        mission: u8,
        today: u32,
    ) -> Option<Answer> {
        // Knot Quite There: Southern San d'Oria [S] from East Ronfaure [S].
        if zone == SOUTHERN_SAN_DORIA_S
            && from == Some(EAST_RONFAURE_S)
            && self.accepted(KNOT_QUITE_THERE)
            && self.knot_prog() == 2
        {
            self.set_knot_prog(3);
            return Some(event(62, "Pattna-Ottna waits by the door of the house."));
        }
        let q = self.bastok_current()?;
        let (_, accepted) = self.bastok_stage();
        let p = self.bastok_prog();
        let from_gustaberg = from == Some(NORTH_GUSTABERG_S);
        Some(match (q, accepted, zone) {
            (STORM_ON_THE_HORIZON, false, BASTOK_MARKETS_S)
                if from_gustaberg && p == 1 && self.bastok_wait_over(today) =>
            {
                self.begin_bastok(STORM_ON_THE_HORIZON);
                self.set_bastok_prog(2);
                event(56, "Quest accepted: Storm on the Horizon.")
            }
            (FIRE_IN_THE_HOLE, false, BASTOK_MARKETS_S)
                if from_gustaberg && mission >= crate::wotg::IN_THE_NAME_OF_THE_FATHER =>
            {
                self.begin_bastok(FIRE_IN_THE_HOLE);
                self.set_key(true);
                let mut a = event(
                    60,
                    format!(
                        "Quest accepted: Fire in the Hole. Obtained key item: {SILVERMINE_KEY}."
                    ),
                );
                a.follow = Some((77, None));
                a
            }
            (FIRE_IN_THE_HOLE, true, NORTH_GUSTABERG_S)
                if p == 3 && from == Some(RUHOTZ_SILVERMINES) =>
            {
                self.set_bastok_prog(4);
                event(6, "Report to Gentle Tiger in Bastok Markets.")
            }
            (FIRE_IN_THE_HOLE, true, BASTOK_MARKETS_S) if p == 4 && from_gustaberg => {
                self.set_bastok_prog(5);
                event(62, "Gentle Tiger has news of the silvermines.")
            }
            (QUELLING_THE_STORM, false, BASTOK_MARKETS_S)
                if from_gustaberg && mission >= crate::wotg::CROSSROADS_OF_TIME =>
            {
                self.begin_bastok(QUELLING_THE_STORM);
                event(179, "Quest accepted: Quelling the Storm.")
            }
            (HONOR_UNDER_FIRE, true, VUNKERL_INLET_S)
                if p == 5 && from == Some(EVERBLOOM_HOLLOW) =>
            {
                self.set_bastok_prog(6);
                event(117, "Report to Gentle Tiger in Bastok Markets.")
            }
            (BENEATH_THE_MASK, true, BEADEAUX_S) if p == 0 => {
                self.set_bastok_prog(1);
                event(1, "Report to Gentle Tiger in Bastok Markets.")
            }
            (WHAT_PRICE_LOYALTY, true, XARCABARD_S) if p == 2 => {
                self.set_bastok_prog(3);
                self.set_key(true);
                event(8, format!("Obtained key item: {COMMANDERS_ENDORSEMENT}."))
            }
            (WHAT_PRICE_LOYALTY, true, XARCABARD_S) if p == 5 && from == Some(EVERBLOOM_HOLLOW) => {
                self.set_bastok_prog(6);
                event(10, "Report to Gentle Tiger in Bastok Markets.")
            }
            _ => return None,
        })
    }
}

/// What the Bastok, Windurst and San d'Oria steps here read besides the
/// log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NationHeld {
    /// The current WotG mission (LandSandBoat's id; 0 without the feather's
    /// progress).
    pub mission: u8,
    /// WotG mission 2 complete (Knot Quite There's requirement).
    pub mission_two_done: bool,
    /// Quelling the Storm's three items, Beneath the Mask's two, Knot Quite
    /// There's quipu, Beans Ahoy's salt.
    pub mess_tin: bool,
    pub mushpot: bool,
    pub twinkle_powder: bool,
    pub beeswax: bool,
    pub red_dye: bool,
    pub quipu: bool,
    pub lufet_salt: bool,
}

/// LandSandBoat's item ids of the satchel items these trades take
/// (`crafting` items outside the bag catalog).
pub const GOBLIN_MUSHPOT: u16 = 4543;
pub const PINCH_OF_TWINKLE_POWDER: u16 = 1241;
pub const LUMP_OF_BEESWAX: u16 = 913;
pub const JAR_OF_RED_TEXTILE_DYE: u16 = 2712;
/// The two rewards that are satchel items.
pub const ELIXIR_TANK: u16 = 16249;
pub const PLATINUM_BEASTCOIN: u16 = 751;

/// The steps of these quests at their actors. `None`: not theirs.
pub(super) fn nation(actor: Actor, log: &mut Log, all: Held) -> Option<Answer> {
    use Actor::*;
    let held = all.nation;
    match actor {
        AcolyteHostelDoor | BulwarkGate | HouseDoor => return knot(actor, log, held),
        Thierride => return beans(log, held, all.day),
        _ => {}
    }
    let Some(q) = log.bastok_current() else {
        return loyalty_after(actor, *log);
    };
    let (_, accepted) = log.bastok_stage();
    let p = log.bastok_prog();
    let day = all.day;
    if !accepted {
        return Some(match (q, actor) {
            (BURDEN_OF_SUSPICION, GentleTiger)
                if log.completed(LIGHT_IN_THE_DARKNESS) && log.bastok_wait_over(day) =>
            {
                log.begin_bastok(BURDEN_OF_SUSPICION);
                log.take(Key::WarningLetter);
                event(30, "Quest accepted: Burden of Suspicion.")
            }
            (STORM_ON_THE_HORIZON, Blatherix) if p == 0 => {
                log.set_bastok_prog(1);
                log.set_bastok_wait(day);
                let mut a = event(37, "Obtained: Elixir.");
                a.give = Some((Item::Elixir, 1));
                a
            }
            (STORM_ON_THE_HORIZON, Blatherix) => event(38, "Blatherix has nothing more to say."),
            (HONOR_UNDER_FIRE, GentleTiger) if held.mission >= crate::wotg::CROSSROADS_OF_TIME => {
                log.begin_bastok(HONOR_UNDER_FIRE);
                event(66, "Quest accepted: Honor Under Fire.")
            }
            (BENEATH_THE_MASK, GentleTiger) if held.mission >= crate::wotg::FATE_IN_HAZE => {
                log.begin_bastok(BENEATH_THE_MASK);
                event(
                    345,
                    format!("Quest accepted: Beneath the Mask. {BEADEAUX_ERRAND}"),
                )
            }
            (WHAT_PRICE_LOYALTY, GentleTiger) if held.mission >= crate::wotg::FATE_IN_HAZE => {
                log.begin_bastok(WHAT_PRICE_LOYALTY);
                log.set_key(true);
                event(
                    348,
                    format!(
                        "Quest accepted: What Price Loyalty. Obtained key item: {SACK_OF_VICTUALS}."
                    ),
                )
            }
            _ => return None,
        });
    }
    let key = log.bastok_key();
    Some(match (q, actor) {
        // Burden of Suspicion.
        (BURDEN_OF_SUSPICION, GentleTiger) if p == 2 => {
            log.complete_bastok(BURDEN_OF_SUSPICION);
            completes(
                event(34, "Quest complete: Burden of Suspicion."),
                BURDEN_OF_SUSPICION,
            )
        }
        (BURDEN_OF_SUSPICION, GentleTiger) if p == 1 => event(28, "Gentle Tiger waits."),
        (BURDEN_OF_SUSPICION, GentleTiger) => event(31, "Speak with Engelhart."),
        (BURDEN_OF_SUSPICION, Engelhart) if p == 0 => {
            log.set_bastok_prog(1);
            event(32, "Engelhart sends you to The Eldieme Necropolis.")
        }
        (BURDEN_OF_SUSPICION, Engelhart) if p == 2 => event(36, "Report to Gentle Tiger."),
        (BURDEN_OF_SUSPICION, Engelhart) => event(33, "Search The Eldieme Necropolis."),
        (BURDEN_OF_SUSPICION, Sarcophagus) if p == 1 => {
            log.set_bastok_prog(2);
            event(17, "Report to Gentle Tiger in Bastok Markets.")
        }
        // Storm on the Horizon.
        (STORM_ON_THE_HORIZON, GentleTiger) if p == 2 => {
            log.set_bastok_prog(3);
            event(57, "Gentle Tiger sends you to the monument in North Gustaberg.")
        }
        (STORM_ON_THE_HORIZON, GentleTiger) if p == 3 => event(58, "Find the monument."),
        (STORM_ON_THE_HORIZON, Monument) if p == 3 => {
            log.set_bastok_prog(4);
            event(4, "The trail leads into Grauberg.")
        }
        (STORM_ON_THE_HORIZON, GraubergMarker) if p == 4 => {
            log.complete_bastok(STORM_ON_THE_HORIZON);
            let mut a = completes(
                event(16, "Quest complete: Storm on the Horizon. Obtained: Icarus Wing."),
                STORM_ON_THE_HORIZON,
            );
            a.give = Some((Item::IcarusWing, 1));
            a
        }
        // Fire in the Hole.
        (FIRE_IN_THE_HOLE, StonehousedAdit) if p == 0 && key => {
            log.set_bastok_prog(1);
            event(5, "The Stonehoused Adit leads into the silvermines.")
        }
        // ENGINE-AUTHORED: the way into Ruhotz Silvermines.
        (FIRE_IN_THE_HOLE, StonehousedAdit) if p == 1 && key => {
            let mut a = page(ADIT_PASSAGE);
            a.passage = Some(crate::gate_passages::ADIT_INDEX);
            a
        }
        (FIRE_IN_THE_HOLE, SolitaryAnt) if p <= 1 && key => event(7, "The Solitary Ant keeps watch."),
        (FIRE_IN_THE_HOLE, SolitaryAnt) if p >= 2 && !key => {
            log.set_key(true);
            log.set_bastok_prog(1);
            event(8, format!("Obtained key item: {SILVERMINE_KEY}."))
        }
        (FIRE_IN_THE_HOLE, GentleTiger) if p == 5 => {
            log.set_bastok_prog(6);
            event(63, "Gentle Tiger has one more word for you.")
        }
        (FIRE_IN_THE_HOLE, GentleTiger) if p == 6 => {
            log.complete_bastok(FIRE_IN_THE_HOLE);
            let mut a = completes(
                event(
                    65,
                    "Quest complete: Fire in the Hole. Obtained: Republican Silver Medal.",
                ),
                FIRE_IN_THE_HOLE,
            );
            a.give = Some((Item::RepublicanSilverMedal, 1));
            a
        }
        // Quelling the Storm.
        (QUELLING_THE_STORM, GentleTiger) => match p {
            0 => {
                log.set_bastok_prog(1);
                event(180, "Speak with the townsfolk of Bastok Markets.")
            }
            1 => event(186, "Speak with Paul, Biggorf and Wilhelmina."),
            2 => {
                log.set_bastok_prog(3);
                event(181, "Gentle Tiger sends you to Blatherix.")
            }
            3 | 4 => event(187, "Speak with Blatherix."),
            5 => {
                log.set_bastok_prog(6);
                event(184, "Search Vunkerl Inlet.")
            }
            6 => event(190, "Search Vunkerl Inlet."),
            _ => event(191, "Report to Blatherix."),
        },
        (QUELLING_THE_STORM, who @ (Paul | Biggorf | Wilhelmina)) => {
            let (bit, first, again) = match who {
                Paul => (F_PAUL, 193, 196),
                Biggorf => (F_BIGGORF, 194, 197),
                _ => (F_WILHELMINA, 192, 195),
            };
            if p != 1 || log.bastok_flags() & bit != 0 {
                return Some(event(again, "They have nothing more to say."));
            }
            log.nation[N_FLAGS] |= bit;
            if log.bastok_flags() & F_TOWNSFOLK == F_TOWNSFOLK {
                log.nation[N_FLAGS] &= !F_TOWNSFOLK;
                log.set_bastok_prog(2);
            }
            event(first, "You hear what the townsfolk know.")
        }
        (QUELLING_THE_STORM, Blatherix) => match p {
            3 => {
                log.set_bastok_prog(4);
                event(182, "Blatherix wants goblin wares.")
            }
            4 if held.mess_tin && held.mushpot && held.twinkle_powder => {
                log.set_bastok_prog(5);
                let mut a = event(183, "You hand over the goblin wares.");
                a.take = Some((Item::GoblinMessTin, 1));
                a.take_satchel = vec![(GOBLIN_MUSHPOT, 1), (PINCH_OF_TWINKLE_POWDER, 1)];
                a
            }
            4 => event(
                188,
                "Blatherix wants a Goblin Mess Tin, a Goblin Mushpot and a Pinch of Twinkle Powder.",
            ),
            5 | 6 => event(189, "Report to Gentle Tiger."),
            7 => {
                log.complete_bastok(QUELLING_THE_STORM);
                let mut a = completes(
                    event(185, "Quest complete: Quelling the Storm. Obtained: Goblin Belt."),
                    QUELLING_THE_STORM,
                );
                a.give = Some((Item::GoblinBelt, 1));
                a
            }
            _ => return None,
        },
        (QUELLING_THE_STORM, VunkerlQuestMarker) if p == 6 => {
            log.set_bastok_prog(7);
            event(113, "Report to Blatherix in Bastok Markets.")
        }
        // Honor Under Fire.
        (HONOR_UNDER_FIRE, GentleTiger) => match p {
            0 | 1 => event(67, "Search Vunkerl Inlet."),
            2 => {
                log.set_bastok_prog(3);
                log.set_key(true);
                event(68, format!("Obtained key item: {FLARE_GRENADE}."))
            }
            3 => event(69, "Return to the Beastman Ensign."),
            4 if key || log.bastok_flags() & F_ENTERED != 0 => {
                event(69, "Return to the Beastman Ensign.")
            }
            4 => {
                log.set_key(true);
                event(70, format!("Obtained key item: {FLARE_GRENADE}."))
            }
            6 => {
                log.complete_bastok(HONOR_UNDER_FIRE);
                let mut a = completes(
                    event(71, "Quest complete: Honor Under Fire. Obtained: Elixir Tank."),
                    HONOR_UNDER_FIRE,
                );
                a.give_satchel = Some((ELIXIR_TANK, 1));
                a
            }
            _ => return None,
        },
        (HONOR_UNDER_FIRE, VunkerlQuestMarker) if p == 0 => {
            log.set_bastok_prog(1);
            event(114, "A Beastman Ensign has been seen nearby.")
        }
        (HONOR_UNDER_FIRE, BeastmanEnsign) => match p {
            1 => {
                log.set_bastok_prog(2);
                event(115, "Report to Gentle Tiger in Bastok Markets.")
            }
            3 => {
                log.set_bastok_prog(4);
                event(116, "The Beastman Ensign shows you the way.")
            }
            // ENGINE-AUTHORED: the way into Everbloom Hollow.
            4 if key => {
                let mut a = page(ENSIGN_PASSAGE);
                a.passage = Some(crate::gate_passages::ENSIGN_INDEX);
                a
            }
            _ => return None,
        },
        // Beneath the Mask.
        (BENEATH_THE_MASK, GentleTiger) => match p {
            0 => event(351, BEADEAUX_ERRAND),
            1 => {
                log.set_bastok_prog(2);
                event(346, "Gentle Tiger sends you to Red Axe.")
            }
            5 => {
                log.set_bastok_prog(6);
                event(347, "Gentle Tiger sends you to Beaucedine Glacier.")
            }
            6 => event(353, "Find Hoarfang."),
            _ => event(352, "Speak with Red Axe."),
        },
        (BENEATH_THE_MASK, RedAxe) => match p {
            2 => {
                log.set_bastok_prog(3);
                event(42, "Red Axe wants a seal of wax.")
            }
            3 => event(44, "Bring a seal of wax."),
            4 if key => {
                log.set_key(false);
                log.set_bastok_prog(5);
                event(43, "You hand over the Wax Seal.")
            }
            5 => event(45, "Report to Gentle Tiger."),
            _ => return None,
        },
        (BENEATH_THE_MASK, Leadavox) if p == 3 && held.beeswax && held.red_dye => {
            log.set_bastok_prog(4);
            log.set_key(true);
            let mut a = event(2, format!("Obtained key item: {WAX_SEAL}."));
            a.take_satchel = vec![(LUMP_OF_BEESWAX, 1), (JAR_OF_RED_TEXTILE_DYE, 1)];
            a
        }
        (BENEATH_THE_MASK, Hoarfang) if p == 6 => {
            log.complete_bastok(BENEATH_THE_MASK);
            let mut a = completes(
                event(7, "Quest complete: Beneath the Mask. Obtained: Super Reraiser."),
                BENEATH_THE_MASK,
            );
            a.give = Some((Item::SuperReraiser, 1));
            a
        }
        // What Price Loyalty.
        (WHAT_PRICE_LOYALTY, GentleTiger) => match p {
            1 => {
                log.set_bastok_prog(2);
                event(349, "Gentle Tiger sends you to Xarcabard.")
            }
            4 if !key && log.bastok_flags() & F_ENTERED == 0 => {
                log.set_key(true);
                event(357, format!("Obtained key item: {COMMANDERS_ENDORSEMENT}."))
            }
            6 => {
                log.complete_bastok(WHAT_PRICE_LOYALTY);
                let mut a = completes(
                    event(350, "Quest complete: What Price Loyalty. Obtained: Fourth Staff."),
                    WHAT_PRICE_LOYALTY,
                );
                a.give = Some((Item::FourthStaff, 1));
                a
            }
            0 => event(354, "Take the victuals to Roderich."),
            _ => event(355, "Make for Xarcabard."),
        },
        (WHAT_PRICE_LOYALTY, Roderich) if p == 0 && key => {
            log.set_key(false);
            log.set_bastok_prog(1);
            event(10, format!("You hand over the {SACK_OF_VICTUALS}."))
        }
        (WHAT_PRICE_LOYALTY, Roderich) if p == 1 => event(11, "Report to Gentle Tiger."),
        (WHAT_PRICE_LOYALTY, ForbiddingPortal) if p == 3 && key => {
            log.set_bastok_prog(4);
            event(9, "The Forbidding Portal shimmers.")
        }
        // ENGINE-AUTHORED: the way into Everbloom Hollow.
        (WHAT_PRICE_LOYALTY, ForbiddingPortal) if p == 4 && key => {
            let mut a = page(PORTAL_PASSAGE);
            a.passage = Some(crate::gate_passages::LOYALTY_PORTAL_INDEX);
            a
        }
        _ => return None,
    })
}

/// What Price Loyalty complete: Gentle Tiger's 356.
fn loyalty_after(actor: Actor, log: Log) -> Option<Answer> {
    (actor == Actor::GentleTiger && log.completed(WHAT_PRICE_LOYALTY))
        .then(|| event(356, "Gentle Tiger nods to you."))
}

/// Knot Quite There.
fn knot(actor: Actor, log: &mut Log, held: NationHeld) -> Option<Answer> {
    use Actor::*;
    let status = log.status(KNOT_QUITE_THERE);
    let p = log.knot_prog();
    Some(match (actor, status) {
        (AcolyteHostelDoor, Status::Available)
            if log.completed(THE_TIGRESS_STRIKES) && held.mission_two_done =>
        {
            log.begin(KNOT_QUITE_THERE);
            event(151, "Quest accepted: Knot Quite There.")
        }
        (AcolyteHostelDoor, Status::Accepted) => event(152, "Make for Sauromugue Champaign."),
        (BulwarkGate, Status::Accepted) => match p {
            0 => {
                log.set_knot_prog(1);
                event(105, "The guards at the Bulwark Gate want a 108-Knot Quipu.")
            }
            1 if held.quipu => {
                log.set_knot_prog(2);
                let mut a = event(106, "You hand over the 108-Knot Quipu.");
                a.take = Some((Item::Item108KnotQuipu, 1));
                a
            }
            1 => event(107, "Bring a 108-Knot Quipu."),
            _ => event(108, "Make for Southern San d'Oria."),
        },
        (HouseDoor, Status::Accepted) if p == 3 => {
            log.complete(KNOT_QUITE_THERE);
            log.set_knot_prog(0);
            let mut a = completes(
                event(
                    63,
                    "Quest complete: Knot Quite There. Obtained: Platinum Beastcoin.",
                ),
                KNOT_QUITE_THERE,
            );
            a.give_satchel = Some((PLATINUM_BEASTCOIN, 1));
            a
        }
        _ => return None,
    })
}

/// Beans Ahoy at Thierride (a trade is speaking while carrying the salt).
fn beans(log: &mut Log, held: NationHeld, day: u32) -> Option<Answer> {
    let w = log.nation[N_WIN];
    Some(match log.status(BEANS_AHOY) {
        Status::Available => {
            log.begin(BEANS_AHOY);
            event(334, "Quest accepted: Beans Ahoy.")
        }
        Status::Accepted if held.lufet_salt && w & W_BEANS_TRADED == 0 => {
            log.nation[N_WIN] |= W_BEANS_TRADED | W_BEANS_MUST_ZONE;
            let mut a = event(337, "You hand over the Lufet Salt.");
            a.take = Some((Item::LufetSalt, 1));
            a
        }
        Status::Accepted if held.lufet_salt && w & W_BEANS_MUST_ZONE == 0 => {
            log.complete(BEANS_AHOY);
            log.nation[N_WIN] &= !(W_BEANS_TRADED | W_BEANS_MUST_ZONE);
            log.set_beans_day(day);
            let mut a = completes(
                event(
                    340,
                    "Quest complete: Beans Ahoy. Obtained: Angler's Cassoulet.",
                ),
                BEANS_AHOY,
            );
            a.take = Some((Item::LufetSalt, 1));
            a.give = Some((Item::AnglersCassoulet, 1));
            a
        }
        Status::Accepted => event(335, "Thierride wants Lufet Salt."),
        Status::Completed if log.beans_ready(day) => {
            log.set_beans_day(day);
            let mut a = event(342, "Obtained: Angler's Cassoulet.");
            a.give = Some((Item::AnglersCassoulet, 1));
            a
        }
        Status::Completed => event(341, "Thierride has nothing more for you this week."),
    })
}

/// These quests' owned events (the certification candidates).
pub fn nation_scenes() -> Vec<(u16, u16, [i32; 8])> {
    let z = [0; 8];
    let mut out = Vec::new();
    for e in [
        30, 28, 34, 31, 32, 36, 33, 37, 38, 56, 57, 58, 60, 77, 62, 63, 65, 179, 180, 186, 193,
        196, 194, 197, 192, 195, 181, 187, 182, 188, 183, 189, 184, 190, 191, 185, 66, 67, 68, 69,
        70, 71, 345, 351, 346, 352, 347, 353, 348, 354, 349, 355, 357, 350, 356,
    ] {
        out.push((BASTOK_MARKETS_S, e, z));
    }
    for e in [17, 42, 44, 43, 45] {
        out.push((ELDIEME_NECROPOLIS_S, e, z));
    }
    for e in [4, 5, 7, 8, 6, 10, 11] {
        out.push((NORTH_GUSTABERG_S, e, z));
    }
    out.push((GRAUBERG_S, 16, z));
    // Beneath the Mask's arrival in Beadeaux [S].
    out.push((BEADEAUX_S, 1, z));
    for e in [113, 114, 115, 116, 117, 2] {
        out.push((VUNKERL_INLET_S, e, z));
    }
    out.push((BEAUCEDINE_GLACIER_S, 7, z));
    for e in [8, 9, 10] {
        out.push((XARCABARD_S, e, z));
    }
    for e in [151, 152] {
        out.push((WINDURST_WATERS_S, e, z));
    }
    for e in [105, 107, 108, 106] {
        out.push((SAUROMUGUE_CHAMPAIGN_S, e, z));
    }
    for e in [62, 63, 334, 335, 337, 340, 341, 342] {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    out
}

#[cfg(test)]
#[path = "nation_tests.rs"]
mod tests;
