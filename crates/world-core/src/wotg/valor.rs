//! re870: Wings of the Goddess missions 21-30 (LandSandBoat's mission
//! scripts `21_Proof_of_Valor.lua` .. `30_The_Battle_of_Xarcabard.lua` read
//! as a reference; every event id and parameter is its data, every event
//! is in the owned banks; `content/lsb/story-steps.tsv`).
//!
//! - **21, Proof of Valor** (Southern San d'Oria [S]): the North-bound
//!   Petition's signatures. Ten knights sign once each (their owned event,
//!   one signature); four quiz the character (125-128, the owned quizzes:
//!   the event sends each answer as an update and asks the server for the
//!   tally; the engine answers it, [`quiz_replies`]); Coucheutand signs for
//!   an Orcish item (5-15 signatures); Rongelouts N Distaud's RPS training
//!   (138, or 144 after a Gnole Claw) gives 35. Eumielle, Hauberliond and
//!   Sabiliont introduce their trades (131/130/129, then their reminders);
//!   re906: their trades are served ([`Progress::petition_trade`]: an
//!   Angler's Cassoulet from Beans Ahoy, Crossbow Bolts and Gysahl Greens
//!   from the crafting satchel). With twenty, Raustigne's 148
//!   gives LandSandBoat's reward by the count and completes it; below
//!   twenty he says how many are held (once per zone).
//! - **22**: any arrival in Beaucedine Glacier [S] plays 17 (the Aroma
//!   Bug).
//! - **23, Dungeons and Dancers**: the eighth Regal Pawprints plays 20
//!   (status 1); the Everbloom Hollow battle (ENGINE: LandSandBoat has no
//!   instance) spends the Aroma Bug; won, status 2 and LandSandBoat's
//!   `setPos` into Beaucedine Glacier [S], whose arrival plays 18 (the
//!   Umbra Bug). A lost battle: the first Regal Pawprints gives the bug
//!   again from the next day (25; LandSandBoat's `Timer` note).
//! - **24, Distorter of Time**: likewise in Ruhotz Silvermines with the
//!   Umbra Bug (26 gives it again); won, status 1 and the `setPos`, whose
//!   arrival plays 19.
//! - **25**: Raustigne's 149. **26, Fate in Haze**, behind its Crystal War
//!   gate (What Price Loyalty, Blood of Heroes or Howl from the Heavens):
//!   the Lion Springs door's 151 (status 1) and the arrivals' 154 (status
//!   2) and 155, each with LandSandBoat's `setPos` re-entry. **27**: the
//!   Bulwark Gate's 9. **28, Another World**: arriving in today's Southern
//!   San d'Oria from East Ronfaure plays 945 (status 1); Halver's 566
//!   completes it. **29, A Hawk in Repose**: Batallia Downs' Weathered
//!   Gravestone (502, status 1; a Lilac: 503). **30, The Battle of
//!   Xarcabard**: any arrival in Xarcabard [S] at status 0 plays 17
//!   (status 1); Rally Point: Red's 18 completes it. Mission 31, Prelude to
//!   a Storm, is then current.
//!
//! The engine plays an event with its parameters and answers no update but
//! the quizzes' tally, so an arrival event whose update LandSandBoat
//! answers starts with that reply (154, 155).
use super::*;
use crate::inventory::Item;

/// The petition's knights who sign once (LandSandBoat's script names; the
/// owned rows of Southern San d'Oria [S], one below LandSandBoat's ids):
/// owned row, event, status bit.
pub const AISSAVILLE: u32 = 0x0105_01ed;
pub const ILLEUSE: u32 = 0x0105_0203;
pub const ANDAGGE: u32 = 0x0105_01eb;
pub const DAIGRAFFEAUX: u32 = 0x0105_0201;
pub const LOUXIARD: u32 = 0x0105_01fb;
pub const MACHIONAGE: u32 = 0x0105_01ff;
pub const ELNONDE: u32 = 0x0105_0202;
pub const LOILLIE: u32 = 0x0105_0200;
pub const REMIOTTE: u32 = 0x0105_01e9;
pub const MAILLERONCE: u32 = 0x0105_024b;
pub const SIGNERS: [(u32, u16, u8); 10] = [
    (AISSAVILLE, 123, 0),
    (ILLEUSE, 115, 1),
    (ANDAGGE, 121, 2),
    (DAIGRAFFEAUX, 118, 3),
    (LOUXIARD, 119, 4),
    (MACHIONAGE, 120, 5),
    (ELNONDE, 116, 6),
    (LOILLIE, 117, 7),
    (REMIOTTE, 124, 8),
    (MAILLERONCE, 122, 9),
];
/// The quizzing knights.
pub const FAROUEL: u32 = 0x0105_01f2;
pub const VICHAUXDAT: u32 = 0x0105_01f0;
pub const AURFET: u32 = 0x0105_01ea;
pub const CORSEIHAUT: u32 = 0x0105_01fc;
/// The trading knights.
pub const COUCHEUTAND: u32 = 0x0105_01e8;
pub const EUMIELLE: u32 = 0x0105_01e7;
pub const HAUBERLIOND: u32 = 0x0105_0266;
pub const SABILIONT: u32 = 0x0105_01f4;
pub const RONGELOUTS: u32 = 0x0105_01ec;

/// A quiz: its owner, event, status bit and LandSandBoat's tally rule
/// (`onEventUpdate`: the tally starts at `start`; an answer equal to the
/// round's correct option adds one and moves to the next round; the update
/// whose option is `last` asks for the tally).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quiz {
    pub actor: u32,
    pub event: u16,
    pub bit: u8,
    pub replies: QuizReplies,
}
/// The tally rule the event player answers a quiz's updates with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuizReplies {
    pub start: i32,
    pub correct: &'static [i32],
    pub last: i32,
}
impl QuizReplies {
    /// re870, ENGINE: the signatures a passed quiz gives (LandSandBoat's
    /// `onEventFinish` reads a mission variable no script sets, so it would
    /// give none): the full tally.
    pub fn award(self) -> u8 {
        (self.start + self.correct.len() as i32).clamp(0, 255) as u8
    }
}
pub const QUIZZES: [Quiz; 4] = [
    Quiz {
        actor: FAROUEL,
        event: 125,
        bit: 10,
        replies: QuizReplies {
            start: 3,
            correct: &[1, 4, 8],
            last: 9,
        },
    },
    Quiz {
        actor: VICHAUXDAT,
        event: 126,
        bit: 13,
        replies: QuizReplies {
            start: 3,
            correct: &[1, 4, 6],
            last: 9,
        },
    },
    Quiz {
        actor: AURFET,
        event: 127,
        bit: 11,
        replies: QuizReplies {
            start: 2,
            correct: &[1, 5, 7, 10],
            last: 12,
        },
    },
    // ENGINE: LandSandBoat starts Corseihaut's tally at 0, but the owned
    // event passes only a tally of 9 or more (checked headless: 8 fails, 9
    // passes), which six questions never reach from 0; the engine starts
    // it at 3, as Farouel's and Vichauxdat's.
    Quiz {
        actor: CORSEIHAUT,
        event: 128,
        bit: 12,
        replies: QuizReplies {
            start: 3,
            correct: &[2, 5, 6, 11, 13, 16],
            last: 18,
        },
    },
];
/// The tally rule of `zone`/`event`, when the engine answers its updates.
pub fn quiz_replies(zone: u16, event: u16) -> Option<QuizReplies> {
    (zone == SOUTHERN_SAN_DORIA_S)
        .then(|| QUIZZES.iter().find(|q| q.event == event).map(|q| q.replies))
        .flatten()
}

/// re906: the trades' satchel items (LandSandBoat's item ids; crafting
/// items outside the bag catalog, `crafting`).
pub const CROSSBOW_BOLT: u16 = 17336;
pub const GYSAHL_GREENS: u16 = 4545;

/// Coucheutand's Orcish items and the signatures each gives (LandSandBoat's
/// `orcItems`), most first.
pub const ORC_ITEMS: [(Item, u8); 4] = [
    (Item::GoldOrcmask, 15),
    (Item::OrcHelmet, 10),
    (Item::OrcPauldron, 10),
    (Item::OrcishAxe, 5),
];
/// The petition's status bits (LandSandBoat's `Status` 0-18), `Remind`
/// bits (19-23) and `Prog` (24).
const REMIND: u32 = 19;
const PROG: u32 = 1 << 24;
pub const PETITION_BITS: u32 = (1 << 25) - 1;
pub const SIGNATURES_NEEDED: u8 = 20;
/// Rongelouts N Distaud's 35 signatures (his RPS training won).
pub const RPS_SIGNATURES: u8 = 35;
pub const RPS_EVENT: u16 = 138;
pub const RPS_PARAMS: [i32; 8] = [80, 60, 0, 0, 0, 0, 0, 0];
pub const CLAW_EVENT: u16 = 144;
pub const PETITION_EVENT: u16 = 148;
/// Raustigne's reward by the signatures held (LandSandBoat's
/// `itemRewards`: the best one reached).
pub const REWARDS: [(Item, u8); 5] = [
    (Item::MolybdenumIngot, 120),
    (Item::OrichalcumIngot, 100),
    (Item::AngelSkinOrb, 81),
    (Item::SquareOfFoulard, 41),
    (Item::OxbloodOrb, 30),
];
/// Mission 22-24's key items (LandSandBoat's rewards).
pub const AROMA_BUG: &str = "Aroma Bug";
pub const UMBRA_BUG: &str = "Umbra Bug";
const GOT_AROMA_BUG: &str = "Obtained key item: Aroma Bug.";
const GOT_UMBRA_BUG: &str = "Obtained key item: Umbra Bug.";
/// Mission 22-30's events and parameters.
pub const SANGUINARY_EVENT: u16 = 17;
pub const DANCERS_EVENT_PAWPRINT: u16 = 20;
pub const DANCERS_PAWPRINT_PARAMS: [i32; 8] = [36, 5, 1756, 0, 0, 0, 0, 0];
pub const AROMA_AGAIN: u16 = 25;
pub const AROMA_AGAIN_PARAMS: [i32; 8] = [136, 23, 1756, 0, 0, 7_995_412, 0, 0];
pub const DANCERS_DONE: u16 = 18;
pub const UMBRA_AGAIN: u16 = 26;
pub const UMBRA_AGAIN_PARAMS: [i32; 8] = [136, 23, 1756, 0, 0, 0, 0, 0];
pub const DISTORTER_DONE: u16 = 19;
pub const WILL_EVENT: u16 = 149;
pub const FATE_DOOR: u16 = 151;
pub const FATE_SECOND: u16 = 154;
pub const FATE_DONE: u16 = 155;
pub const SCENT_EVENT: u16 = 9;
/// LandSandBoat's `utils.MAX_UINT32 - 1611137536` and `- 41990201` read as
/// the signed words they are on the wire.
pub const SCENT_PARAMS: [i32; 8] = [98, 5, 0, 0, -1_611_137_537, -41_990_202, 3, 1];
pub const EAST_RONFAURE: u16 = 101;
pub const CHATEAU_DORAGUILLE: u16 = 233;
pub const ANOTHER_WORLD_ARRIVAL: u16 = 945;
pub const HALVER: u32 = 0x010e_9007;
pub const HALVER_EVENT: u16 = 566;
pub const HALVER_PARAMS: [i32; 8] = [233, 23, 1756, 0, 0, 0, 1, 1];
pub const BATALLIA_DOWNS: u16 = 105;
/// Batallia Downs' Weathered Gravestone (the zone's only row of that name;
/// LandSandBoat's id is seven above it) at LandSandBoat's spot (engine
/// frame, y up).
pub const WEATHERED_GRAVESTONE: u32 = 0x0106_9252;
pub const GRAVESTONE_AT: [f32; 3] = [149.728, 5.109, -395.121];
pub const GRAVESTONE_FIRST: u16 = 502;
pub const GRAVESTONE_FIRST_PARAMS: [i32; 8] = [105, 2, 300_000, 0, 0, 0, 1, 22_262];
pub const GRAVESTONE_LILAC: u16 = 503;
pub const GRAVESTONE_LILAC_PARAMS: [i32; 8] = [0, 23, 1753, 0, 0, 0, 1, 3871];
pub const XARCABARD_S: u16 = 137;
/// Xarcabard [S]'s Rally Point: Red (the owned row one below
/// LandSandBoat's) at LandSandBoat's spot (engine frame).
pub const RALLY_POINT_RED: u32 = 0x0108_9352;
pub const RALLY_POINT_AT: [f32; 3] = [-106.071, 25.5, -52.841];
pub const XARCABARD_ARRIVAL: u16 = 17;
pub const XARCABARD_RALLY: u16 = 18;
pub const XARCABARD_RALLY_PARAMS: [i32; 8] = [0, 5, 0, 0, 0, 0, 0, 1];
/// The eighth Regal Pawprints (mission 23; the owned row one below
/// LandSandBoat's 17335153) at LandSandBoat's spot (engine frame).
pub const REGAL_PAWPRINTS_EIGHT: (u32, [f32; 3]) = (0x0108_8370, [-145.266, 61.851, -174.171]);
/// LandSandBoat's `setPos` into Beaucedine Glacier [S] after the two
/// instances (server frame and facing).
pub const DANCERS_RETURN: ([f32; 3], u8) = ([-148.078, -61.320, -176.608], 32);
pub const DISTORTER_RETURN: ([f32; 3], u8) = ([51.641, -41.230, 98.680], 0);
/// Mission 23 and 24: the bug was spent entering the instance (until the
/// first pawprint gives it again).
pub(super) const BUG_SPENT: u8 = 16;

/// Southern San d'Oria [S]'s messages 13996-13997, 14268 (LandSandBoat's
/// `MUST_GATHER_SIGNATURES`, `CURRENT_PETITIONS`, `HAVE_GATHERED_SIGNATURE`,
/// its ids 29 above the owned table's): `MUST_GATHER` is LandSandBoat's
/// quote (`IDs.lua` comment, GPL-3.0-or-later, see NOTICE) with its
/// `<number>` filled in; the markers' pages are the engine's.
pub mod valor_text {
    pub const MUST_GATHER: &str =
        "You must gather signatures from at least 20 knights of the Kingdom.";
    pub const PETITION: &str = "North-bound Petition";
    pub const GRAVESTONE: &str = "A weathered gravestone stands here.";
    pub const RALLY_POINT: &str = "Rally Point: Red.";
}

/// What a read-back answer settles (`crate::event_answer::Otherwise::Wings`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// A quiz or the RPS training: option 1 signs (`count`, the bit).
    Signatures { bit: u8, count: u8 },
    /// Rongelouts' Gnole Claw (144): option 1 signs (35, bit 18); another
    /// answer leaves the RPS training to finish (`Prog`).
    ClawTrade,
    /// Raustigne's 148: option 1 gives the reward and completes mission
    /// 21; another answer waits for a zone.
    Petition,
}
/// What a settled answer gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    pub log: Vec<crate::battle::Kind>,
    pub give: Option<Item>,
    pub completed: Option<u8>,
}

/// The highest status mission `m` (21-30) uses.
pub(super) fn last_status(m: u8) -> u8 {
    match m {
        // re906: missions 31 (0-2) and 32 (0-4).
        PRELUDE_TO_A_STORM => 2,
        STORMS_CRESCENDO => 4,
        INTO_THE_BEASTS_MAW => 5,
        // Mission 37 (0-2).
        DARKNESS_DESCENDS => 2,
        m if m > ADIEU_LILISETTE => epilogue::last_status(m),
        DUNGEONS_AND_DANCERS | FATE_IN_HAZE => 2,
        DISTORTER_OF_TIME | ANOTHER_WORLD | A_HAWK_IN_REPOSE | THE_BATTLE_OF_XARCABARD => 1,
        _ => 0,
    }
}

impl Progress {
    /// re870: missions 21-30's variables where they are used.
    pub(super) fn later_vars_fit(self, m: u8) -> bool {
        match m {
            // re906.
            m if m >= PRELUDE_TO_A_STORM => self.storm_vars_fit(m),
            PROOF_OF_VALOR => {
                self.day == 0
                    && self.flags & !(MUST_ZONE | ONCE) == 0
                    && self.petition & !PETITION_BITS == 0
            }
            DUNGEONS_AND_DANCERS | DISTORTER_OF_TIME => {
                self.option == 0 && self.petition == 0 && self.flags & !BUG_SPENT == 0
            }
            _ => self.option == 0 && self.flags == 0 && self.day == 0 && self.petition == 0,
        }
    }
    /// re870: the whole progress `.extras`' wings entry holds (a mission
    /// past Proof of Valor, or that one with any petition progress): the
    /// mission, status, `option`, flags, day and petition bits, and the
    /// Crystal War quests no older record holds (Songbirds in a Snowstorm,
    /// Blood of Heroes: `crystal_war::Log::heroes_story`).
    pub fn wings_story(self) -> Option<[u8; 12]> {
        let m = self.mission?;
        let used = m > LAST_DEEPER
            || (m == LAST_DEEPER && (self.option != 0 || self.flags != 0 || self.petition != 0));
        if !used {
            return None;
        }
        let mut b = [0; 12];
        // re906: past what v127-v132 read there, mission 31 at status 0
        // (the rest in the nation entry, [`Progress::storm_story`]).
        if self.storm_story().is_some() {
            b[0] = LAST_WINGS;
            b[10..12].copy_from_slice(&self.quests.heroes_story());
            return Some(b);
        }
        b[0] = m;
        b[1] = self.status;
        b[2] = self.option;
        b[3] = self.flags;
        b[4..6].copy_from_slice(&self.day.to_le_bytes());
        b[6..10].copy_from_slice(&self.petition.to_le_bytes());
        b[10..12].copy_from_slice(&self.quests.heroes_story());
        Some(b)
    }
    /// re870: the progress with its wings entry applied: only onto Proof
    /// of Valor at status 0 with no variables (as the deeper story bytes
    /// hold a later state) and only when valid; else unchanged.
    pub fn with_wings_story(self, b: [u8; 12], keys: &KeyItems) -> Self {
        if self.mission != Some(LAST_DEEPER)
            || self.status != 0
            || self.option != 0
            || self.flags != 0
            || self.day != 0
            || self.petition != 0
        {
            return self;
        }
        let quests = self.quests.with_heroes_story([b[10], b[11]]);
        if quests.heroes_story() != [b[10], b[11]] {
            return self;
        }
        let p = Self {
            quests,
            mission: Some(b[0]),
            status: b[1],
            option: b[2],
            flags: b[3],
            day: u16::from_le_bytes([b[4], b[5]]),
            petition: u32::from_le_bytes(b[6..10].try_into().unwrap()),
            ..self
        };
        if p.wings_story() == Some(b) && p.validate(keys).is_ok() {
            p
        } else {
            self
        }
    }
    /// re870: a trusted verification seed (the viewer's `petition:N`, after
    /// `wings:200`): mission 21 with `n` signatures. Never a gameplay path.
    pub fn petition_seed(self, n: u8, keys: &KeyItems) -> Result<Self, String> {
        if self.mission != Some(PROOF_OF_VALOR) {
            return Err("The petition seed needs Proof of Valor current".into());
        }
        let p = Self { option: n, ..self };
        p.validate(keys)?;
        Ok(p)
    }
    /// re870: the petition's signatures.
    pub fn signatures(self) -> u8 {
        if self.mission == Some(PROOF_OF_VALOR) {
            self.option
        } else {
            0
        }
    }
    fn signed(self, bit: u8) -> bool {
        self.petition & (1 << bit) != 0
    }
    fn reminded(self, n: u32) -> bool {
        self.petition & (1 << (REMIND + n)) != 0
    }
    /// LandSandBoat's `completePetition`: the bit, the count and its line.
    fn sign(&mut self, bit: u8, count: u8) -> crate::battle::Kind {
        self.petition |= 1 << bit;
        self.option = self.option.saturating_add(count);
        crate::battle::Kind::WingsSignatures(self.option)
    }
    /// re870: a knight of mission 21 spoken to (`carried`: what the bag
    /// holds, for a trade). `None`: nothing for the mission.
    pub fn petition_knight(
        &mut self,
        keys: &KeyItems,
        actor: u32,
        carried: impl Fn(Item) -> bool,
    ) -> Option<Step> {
        if self.later(keys)? != PROOF_OF_VALOR {
            return None;
        }
        let z = SOUTHERN_SAN_DORIA_S;
        let a = i32::from(self.quests.allegiance());
        if let Some((_, event, bit)) = SIGNERS.iter().copied().find(|s| s.0 == actor) {
            if self.signed(bit) {
                return None;
            }
            let params = match actor {
                ILLEUSE => Some([a, 22, 0, 0, 0, 0, 0, 0]),
                DAIGRAFFEAUX => Some([a, 19, 6, 0, 0, 0, 8, 0]),
                ELNONDE => Some([a, 23, 2964, 32747, 1_073_741_823, 3, 10, 0]),
                _ => None,
            };
            let line = self.sign(bit, 1);
            return Some(Step {
                log: vec![line],
                ..Self::play(z, event, params)
            });
        }
        if let Some(q) = QUIZZES.iter().find(|q| q.actor == actor) {
            if self.signed(q.bit) {
                return None;
            }
            return Some(Step {
                answer: Some(Answer::Signatures {
                    bit: q.bit,
                    count: q.replies.award(),
                }),
                ..Self::play(z, q.event, None)
            });
        }
        // The trades' introductions (LandSandBoat's `Remind` bits) and
        // reminders.
        let intro = |me: &mut Self, bit: u8, remind: u32, first: u16, again: u16| {
            if me.signed(bit) {
                return None;
            }
            Some(if me.reminded(remind) {
                Self::play(z, again, None)
            } else {
                me.petition |= 1 << (REMIND + remind);
                Self::play(z, first, None)
            })
        };
        match actor {
            COUCHEUTAND => {
                if self.signed(15) {
                    return None;
                }
                if let Some((item, n)) = ORC_ITEMS.iter().copied().find(|(i, _)| carried(*i)) {
                    let line = self.sign(15, n);
                    return Some(Step {
                        take: Some(item),
                        log: vec![line],
                        ..Self::play(z, 136, Some([item as i32, 0, 0, 0, 0, 0, 0, 0]))
                    });
                }
                intro(self, 15, 1, 132, 142)
            }
            EUMIELLE => intro(self, 14, 0, 131, 141),
            HAUBERLIOND => intro(self, 16, 2, 130, 140),
            SABILIONT => intro(self, 17, 3, 129, 139),
            RONGELOUTS => {
                if self.signed(18) {
                    return (self.flags & ONCE == 0).then(|| {
                        self.flags |= ONCE;
                        Self::play(z, 150, None)
                    });
                }
                if carried(Item::GnoleClaw) {
                    return Some(Step {
                        take: Some(Item::GnoleClaw),
                        answer: Some(Answer::ClawTrade),
                        ..Self::play(z, CLAW_EVENT, None)
                    });
                }
                if self.petition & PROG != 0 {
                    return Some(Step {
                        answer: Some(Answer::Signatures {
                            bit: 18,
                            count: RPS_SIGNATURES,
                        }),
                        ..Self::play(z, RPS_EVENT, Some(RPS_PARAMS))
                    });
                }
                if !self.reminded(4) {
                    self.petition |= 1 << (REMIND + 4);
                    return Some(Self::play(z, 137, None));
                }
                (self.flags & ONCE == 0).then(|| {
                    self.flags |= ONCE;
                    Self::play(z, 143, None)
                })
            }
            _ => None,
        }
    }
    /// re906: Eumielle's, Hauberliond's and Sabiliont's trades (their
    /// introductions seen; a trade is speaking while carrying the items):
    /// an Angler's Cassoulet (135, twelve signatures), Crossbow Bolts by
    /// the stack of 99 (134, eight and one more per stack, at most twelve)
    /// and Gysahl Greens (133, five and one more per stack of 99, at most
    /// twelve; LandSandBoat's estimates). `bolts` and `greens`: the counts
    /// held (crafting-satchel items). ENGINE: only whole stacks are taken
    /// (a single bunch of greens when no stack is held), the fewest that
    /// give the most signatures. `None`: no trade here.
    pub fn petition_trade(
        &mut self,
        keys: &KeyItems,
        actor: u32,
        cassoulet: bool,
        bolts: u16,
        greens: u16,
    ) -> Option<Step> {
        if self.later(keys)? != PROOF_OF_VALOR {
            return None;
        }
        let z = SOUTHERN_SAN_DORIA_S;
        let (bit, remind) = match actor {
            EUMIELLE => (14, 0),
            HAUBERLIOND => (16, 2),
            SABILIONT => (17, 3),
            _ => return None,
        };
        if self.signed(bit) || !self.reminded(remind) {
            return None;
        }
        let (event, count, take, satchel) = match actor {
            EUMIELLE if cassoulet => (135, 12, Some(Item::AnglersCassoulet), None),
            HAUBERLIOND if bolts >= 99 => {
                let stacks = (bolts / 99).min(4);
                (
                    134,
                    8 + stacks as u8,
                    None,
                    Some((CROSSBOW_BOLT, stacks * 99)),
                )
            }
            SABILIONT if greens >= 1 => {
                let stacks = (greens / 99).min(7);
                (
                    133,
                    5 + stacks as u8,
                    None,
                    Some((GYSAHL_GREENS, (stacks * 99).max(1))),
                )
            }
            _ => return None,
        };
        let line = self.sign(bit, count.min(12));
        Some(Step {
            take,
            take_satchel: satchel,
            log: vec![line],
            ..Self::play(z, event, None)
        })
    }
    /// re870: whether `actor` is one of mission 21's knights.
    pub fn petition_actor(actor: u32) -> bool {
        SIGNERS.iter().any(|s| s.0 == actor)
            || QUIZZES.iter().any(|q| q.actor == actor)
            || [COUCHEUTAND, EUMIELLE, HAUBERLIOND, SABILIONT, RONGELOUTS].contains(&actor)
    }
    /// re870: Raustigne on mission 21: below twenty signatures LandSandBoat's
    /// two messages (once per zone); with twenty 148, whose answer settles
    /// it ([`Answer::Petition`]).
    pub(super) fn petition_raustigne(&mut self) -> Option<Step> {
        if self.flags & MUST_ZONE != 0 {
            return None;
        }
        if self.option < SIGNATURES_NEEDED {
            self.flags |= MUST_ZONE;
            return Some(Step {
                log: vec![crate::battle::Kind::WingsPetition(self.option)],
                ..Self::page(valor_text::MUST_GATHER)
            });
        }
        let a = i32::from(self.quests.allegiance());
        Some(Step {
            answer: Some(Answer::Petition),
            ..Self::play(
                SOUTHERN_SAN_DORIA_S,
                PETITION_EVENT,
                Some([a, i32::from(self.option), 0, 0, 0, 0, 0, 0]),
            )
        })
    }
    /// re870: Raustigne's reward for `n` signatures (the best reached).
    pub fn petition_reward(n: u8) -> Option<Item> {
        REWARDS.iter().find(|(_, need)| n >= *need).map(|(i, _)| *i)
    }
    /// re870: a read-back answer settled: `keep` (option 1, or the event
    /// could not play). `bag_room`: whether a reward fits.
    pub fn settle(
        &mut self,
        keys: &KeyItems,
        a: Answer,
        keep: bool,
        bag_room: impl Fn(Item) -> bool,
    ) -> Settled {
        let mut out = Settled::default();
        if self.later(keys) != Some(PROOF_OF_VALOR) {
            return out;
        }
        match a {
            Answer::Signatures { bit, count } => {
                if keep && !self.signed(bit) {
                    out.log.push(self.sign(bit, count));
                }
            }
            Answer::ClawTrade => {
                if self.signed(18) {
                } else if keep {
                    out.log.push(self.sign(18, RPS_SIGNATURES));
                } else {
                    self.petition |= PROG;
                }
            }
            Answer::Petition => {
                if !keep {
                    self.flags |= MUST_ZONE;
                    return out;
                }
                let reward = Self::petition_reward(self.option);
                if reward.is_some_and(|i| !bag_room(i)) {
                    out.log.push(crate::battle::Kind::LimitBreakEvent(
                        "You cannot carry any more items.",
                    ));
                    return out;
                }
                out.give = reward;
                let done = self.advance(SOUTHERN_SAN_DORIA_S, PETITION_EVENT, None, Vec::new());
                out.completed = done.completed;
            }
        }
        out
    }

    /// re870: the arrivals of missions 22-30 (`zone` reached from `from`).
    pub(super) fn later_arrival(&mut self, m: u8, from: Option<u16>, zone: u16) -> Option<Step> {
        let a = i32::from(self.quests.allegiance());
        match (m, zone) {
            (A_SANGUINARY_PRELUDE, BEAUCEDINE_GLACIER_S) => {
                Some(self.advance(zone, SANGUINARY_EVENT, None, vec![GOT_AROMA_BUG]))
            }
            (DUNGEONS_AND_DANCERS, BEAUCEDINE_GLACIER_S) if self.status == 2 => {
                Some(self.advance(zone, DANCERS_DONE, None, vec![GOT_UMBRA_BUG]))
            }
            (DISTORTER_OF_TIME, BEAUCEDINE_GLACIER_S) if self.status == 1 => {
                Some(self.advance(zone, DISTORTER_DONE, None, Vec::new()))
            }
            // LandSandBoat's update replies (option 1) as the parameters.
            (FATE_IN_HAZE, SOUTHERN_SAN_DORIA_S) if self.status == 1 => {
                self.status = 2;
                Some(Step {
                    reenter: Some(QUEEN_REENTRY),
                    ..Self::play(zone, FATE_SECOND, Some([a, 0, 1756, 0, 0, 0, 0, 0]))
                })
            }
            (FATE_IN_HAZE, SOUTHERN_SAN_DORIA_S) if self.status == 2 => Some(self.advance(
                zone,
                FATE_DONE,
                Some([a, 0, 1756, 0, 0, 0, 0, 0]),
                Vec::new(),
            )),
            (ANOTHER_WORLD, SOUTHERN_SAN_DORIA) if from == Some(EAST_RONFAURE) => {
                (self.status == 0).then(|| {
                    self.status = 1;
                    Self::play(zone, ANOTHER_WORLD_ARRIVAL, None)
                })
            }
            (THE_BATTLE_OF_XARCABARD, XARCABARD_S) if self.status == 0 => {
                self.status = 1;
                Some(Self::play(zone, XARCABARD_ARRIVAL, None))
            }
            // re906: missions 31 and 32.
            _ => self.storm_arrival(m, zone),
        }
    }
    /// re870: mission 25's 149 and mission 21's petition at Raustigne.
    pub(super) fn later_raustigne(&mut self, m: u8) -> Option<Step> {
        let a = i32::from(self.quests.allegiance());
        match m {
            PROOF_OF_VALOR => self.petition_raustigne(),
            THE_WILL_OF_THE_WORLD => Some(self.advance(
                SOUTHERN_SAN_DORIA_S,
                WILL_EVENT,
                Some([a, 5, 2964, 0, 0, 0, 1, 4095]),
                Vec::new(),
            )),
            _ => None,
        }
    }
    /// re870: the Lion Springs door on mission 26, past its gate: 151
    /// (status 1) and LandSandBoat's `setPos` re-entry.
    pub(super) fn fate_door(&mut self) -> Option<Step> {
        if !self.quests.mission_twenty_six_met() {
            return None;
        }
        let a = i32::from(self.quests.allegiance());
        self.status = 1;
        Some(Step {
            reenter: Some(QUEEN_REENTRY),
            ..Self::play(
                SOUTHERN_SAN_DORIA_S,
                FATE_DOOR,
                Some([a, 0, 1, 0, 0, 0, 0, 0]),
            )
        })
    }
    /// re870: the Bulwark Gate on mission 27 (9 completes it).
    pub(super) fn scent_gate(&mut self) -> Step {
        self.advance(
            SAUROMUGUE_CHAMPAIGN_S,
            SCENT_EVENT,
            Some(SCENT_PARAMS),
            Vec::new(),
        )
    }
    /// re870: Halver (Chateau d'Oraguille) on mission 28 after 945: 566
    /// completes it. `None`: his own talk answers.
    pub fn halver(&mut self, keys: &KeyItems) -> Option<Step> {
        (self.later(keys)? == ANOTHER_WORLD && self.status == 1).then(|| {
            self.advance(
                CHATEAU_DORAGUILLE,
                HALVER_EVENT,
                Some(HALVER_PARAMS),
                Vec::new(),
            )
        })
    }
    /// re870: the Weathered Gravestone (Batallia Downs) on mission 29: 502
    /// (status 1); then with a Lilac (taken) 503, which completes it.
    pub fn gravestone(&mut self, keys: &KeyItems, lilac: bool) -> Option<Step> {
        if self.later(keys)? != A_HAWK_IN_REPOSE {
            return None;
        }
        match self.status {
            0 => {
                self.status = 1;
                Some(Self::play(
                    BATALLIA_DOWNS,
                    GRAVESTONE_FIRST,
                    Some(GRAVESTONE_FIRST_PARAMS),
                ))
            }
            _ if lilac => {
                let mut step = self.advance(
                    BATALLIA_DOWNS,
                    GRAVESTONE_LILAC,
                    Some(GRAVESTONE_LILAC_PARAMS),
                    Vec::new(),
                );
                step.take = Some(Item::Lilac);
                Some(step)
            }
            _ => None,
        }
    }
    /// re870: Rally Point: Red (Xarcabard [S]) on mission 30 at status 1:
    /// 18 completes it.
    pub fn rally_point(&mut self, keys: &KeyItems) -> Option<Step> {
        (self.later(keys)? == THE_BATTLE_OF_XARCABARD && self.status == 1).then(|| {
            self.advance(
                XARCABARD_S,
                XARCABARD_RALLY,
                Some(XARCABARD_RALLY_PARAMS),
                Vec::new(),
            )
        })
    }
    /// re870: missions 23 and 24 at the Regal Pawprints (`n`: 1 or 8) on
    /// Vana'diel day `today`.
    pub(super) fn bug_pawprints(&mut self, m: u8, n: u8, today: u32) -> Option<Step> {
        let z = BEAUCEDINE_GLACIER_S;
        match (m, n) {
            (DUNGEONS_AND_DANCERS, 8) if self.status == 0 => {
                self.status = 1;
                Some(Self::play(
                    z,
                    DANCERS_EVENT_PAWPRINT,
                    Some(DANCERS_PAWPRINT_PARAMS),
                ))
            }
            (DUNGEONS_AND_DANCERS, 1) if self.bug_again(today) => {
                self.flags &= !BUG_SPENT;
                Some(Step {
                    notes: vec![GOT_AROMA_BUG],
                    ..Self::play(z, AROMA_AGAIN, Some(AROMA_AGAIN_PARAMS))
                })
            }
            (DISTORTER_OF_TIME, 1) if self.bug_again(today) => {
                self.flags &= !BUG_SPENT;
                Some(Step {
                    notes: vec![GOT_UMBRA_BUG],
                    ..Self::play(z, UMBRA_AGAIN, Some(UMBRA_AGAIN_PARAMS))
                })
            }
            _ => None,
        }
    }
    fn bug_again(self, today: u32) -> bool {
        self.flags & BUG_SPENT != 0 && self.day_reached(today)
    }
    /// re870: whether mission 23's (Everbloom Hollow, status 1) or 24's
    /// (Ruhotz Silvermines, status 0) battle opens on arrival: its bug
    /// held.
    pub fn bug_battle_wanted(self, keys: &KeyItems, mission: u8) -> bool {
        let status = if mission == DUNGEONS_AND_DANCERS {
            1
        } else {
            0
        };
        matches!(mission, DUNGEONS_AND_DANCERS | DISTORTER_OF_TIME)
            && self.later(keys) == Some(mission)
            && self.status == status
            && self.flags & BUG_SPENT == 0
    }
    /// re870: whether that battle was entered (its bug spent, not won).
    pub fn bug_battle_entered(self, keys: &KeyItems, mission: u8) -> bool {
        let status = if mission == DUNGEONS_AND_DANCERS {
            1
        } else {
            0
        };
        self.later(keys) == Some(mission) && self.status == status && self.flags & BUG_SPENT != 0
    }
    /// re870: entering that battle spends the bug; LandSandBoat's `Timer`
    /// note (a failed instance waits a day) is set now, as a won battle
    /// moves the mission on.
    pub fn spend_bug(&mut self, today: u32) {
        self.flags |= BUG_SPENT;
        self.day = (today.wrapping_add(1) & 0xffff) as u16;
    }
    /// re870: that battle won: status 2 (23) or 1 (24).
    pub fn bug_battle_won(&mut self, keys: &KeyItems, mission: u8) -> bool {
        if !self.bug_battle_entered(keys, mission) {
            return false;
        }
        self.status += 1;
        self.flags &= !BUG_SPENT;
        true
    }
    /// re870: missions 22-24's key items held.
    pub(super) fn bug_key_items(self, m: u8, out: &mut Vec<&'static str>) {
        let spent = self.flags & BUG_SPENT != 0;
        if m == DUNGEONS_AND_DANCERS && !spent {
            out.push(AROMA_BUG);
        }
        if m == DISTORTER_OF_TIME && !spent {
            out.push(UMBRA_BUG);
        }
    }
}

/// re870: the owned events missions 21-30 play, with the parameters the
/// engine sends (San d'Oria allegiance; the certification candidates).
pub fn later_scenes() -> Vec<(u16, u16, [i32; 8])> {
    let z = SOUTHERN_SAN_DORIA_S;
    let mut out: Vec<(u16, u16, [i32; 8])> = Vec::new();
    for (actor, event, _) in SIGNERS {
        let params = match actor {
            ILLEUSE => [1, 22, 0, 0, 0, 0, 0, 0],
            DAIGRAFFEAUX => [1, 19, 6, 0, 0, 0, 8, 0],
            ELNONDE => [1, 23, 2964, 32747, 1_073_741_823, 3, 10, 0],
            _ => [0; 8],
        };
        out.push((z, event, params));
    }
    for q in QUIZZES {
        out.push((z, q.event, [0; 8]));
    }
    for e in [129, 130, 131, 132, 137, 139, 140, 141, 142, 143, 150] {
        out.push((z, e, [0; 8]));
    }
    // re906: the three trades.
    for e in [133, 134, 135] {
        out.push((z, e, [0; 8]));
    }
    out.push((z, 136, [Item::GoldOrcmask as i32, 0, 0, 0, 0, 0, 0, 0]));
    out.push((z, CLAW_EVENT, [0; 8]));
    out.push((z, RPS_EVENT, RPS_PARAMS));
    out.push((z, PETITION_EVENT, [1, 20, 0, 0, 0, 0, 0, 0]));
    out.push((z, WILL_EVENT, [1, 5, 2964, 0, 0, 0, 1, 4095]));
    out.push((z, FATE_DOOR, [1, 0, 1, 0, 0, 0, 0, 0]));
    out.push((z, FATE_SECOND, [1, 0, 1756, 0, 0, 0, 0, 0]));
    out.push((z, FATE_DONE, [1, 0, 1756, 0, 0, 0, 0, 0]));
    let b = BEAUCEDINE_GLACIER_S;
    out.push((b, SANGUINARY_EVENT, [0; 8]));
    out.push((b, DANCERS_EVENT_PAWPRINT, DANCERS_PAWPRINT_PARAMS));
    out.push((b, AROMA_AGAIN, AROMA_AGAIN_PARAMS));
    out.push((b, DANCERS_DONE, [0; 8]));
    out.push((b, UMBRA_AGAIN, UMBRA_AGAIN_PARAMS));
    out.push((b, DISTORTER_DONE, [0; 8]));
    out.push((SAUROMUGUE_CHAMPAIGN_S, SCENT_EVENT, SCENT_PARAMS));
    out.push((SOUTHERN_SAN_DORIA, ANOTHER_WORLD_ARRIVAL, [0; 8]));
    out.push((CHATEAU_DORAGUILLE, HALVER_EVENT, HALVER_PARAMS));
    out.push((BATALLIA_DOWNS, GRAVESTONE_FIRST, GRAVESTONE_FIRST_PARAMS));
    out.push((BATALLIA_DOWNS, GRAVESTONE_LILAC, GRAVESTONE_LILAC_PARAMS));
    out.push((XARCABARD_S, XARCABARD_ARRIVAL, [0; 8]));
    out.push((XARCABARD_S, XARCABARD_RALLY, XARCABARD_RALLY_PARAMS));
    out
}

#[cfg(test)]
#[path = "valor_tests.rs"]
mod tests;
