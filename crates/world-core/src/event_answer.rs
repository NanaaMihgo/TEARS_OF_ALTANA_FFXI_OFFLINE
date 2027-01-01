//! re828: an offer event's answer. Retail's server reads the option the
//! player picked in an event menu when the event finishes (LandSandBoat's
//! `onEventFinish(player, csid, option)`): the client hands back zone work
//! 0x1001 at the event's end, which the owned scripts set from the picked
//! option (checked on the owned events: Mainchelite's 7 "Yes." leaves 0,
//! "No." 1; Adelbrecht's 139 "I'm your man." 1, "Not today." 0).
//!
//! A talk step applies the outcome of the answer that takes the offer (so a
//! build or test that cannot play the event keeps it, as the mission offers
//! do) and records a [`Pending`] answer; the host reports the answer when the
//! event ends ([`crate::authority::Command::EventAnswer`]), and any other
//! answer replaces that outcome with the step's alternative (a declined
//! quest stays available, a "quit" answer abandons it).

/// The answers that keep the outcome a talk applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// Only this option (`if option == n then quest:begin`).
    Is(i32),
    /// Every option but this one (`if option == n then delQuest`).
    IsNot(i32),
    /// Every option from the first to the second.
    Between(i32, i32),
}

impl Keeps {
    pub fn holds(self, option: i32) -> bool {
        match self {
            Self::Is(n) => option == n,
            Self::IsNot(n) => option != n,
            Self::Between(a, b) => (a..=b).contains(&option),
        }
    }
}

/// What another answer leaves instead of the applied outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Otherwise {
    /// A Crystal War step's offer (its other answers' logs and page).
    CrystalWar(crate::crystal_war::Offer),
    /// A Trust giver's offer: the record before it (the quest not
    /// accepted), and the Institute card the kept answer hands over (its
    /// battle line waits for the answer).
    Trust {
        before: Box<crate::trust::Record>,
        card: &'static str,
    },
    /// re833: a Cavernous Maw's passage, taken from its warp or add event:
    /// another answer withdraws the warp and restores the WotG progress
    /// before it (a past maw registers its pair as the passage is taken).
    MawPassage { before: Box<crate::wotg::Progress> },
    /// A scene of WotG missions 38-54 whose answer settles its row
    /// (`crate::wotg::Progress::settle_epilogue`).
    Epilogue(u8),
    /// re835: a Seekers of Adoulin offer (Flavors of Our Lives at Berghent,
    /// Arciela Appears Again at Levil): the record another answer leaves
    /// (the quest refused, the mission at status 1).
    /// The lines of the kept outcome wait for the answer.
    Adoulin {
        record: Box<crate::soa::Record>,
        lines: Vec<crate::soa::Event>,
    },
    /// re847: a title changer's menu (`crate::title_changers`): the answer
    /// (group * 256 + index, LandSandBoat's `xi.titleChanger`) names the
    /// title chosen; it is made current and its cost paid. The pending
    /// answer's serial is the resident talk's, not the maw channel's.
    TitleChanger,
    /// A map vendor's menu (`crate::map_vendors`): each answer is one
    /// confirmed purchase (an event update's option); an answer that buys
    /// nothing closes the menu. Named on the resident channel.
    MapVendor,
    /// The circle inside an arena (`crate::arenas`): the kept answer runs
    /// away from the fight.
    LeaveArena,
    /// Shami's seal menu (`crate::seals`): an exchange answer (1 to 5)
    /// buys its orb with Beastmen's Seals. Named on the resident channel.
    OrbSeller,
    /// Garlaige Citadel's ??? (`crate::dungeon_gates`): another answer than
    /// picking the pouch up leaves it there. Named on the resident channel.
    Pouch,
    /// The Magicked Astrolabe's sale (`crate::dungeon_gates`): the answer
    /// settles it; the talk applied nothing. Named on the resident channel.
    Astrolabe,
    /// Assault (`crate::assault`): Rytaal's tag menu or a commander's
    /// orders and shop menu. Named on the resident channel.
    Assault,
    /// Nyzul Isle (`crate::nyzul`): the Sorrowful Sage's orders, the entry
    /// room rune's floor menu or a Rune of Transfer's menu. Named on the
    /// resident channel.
    Nyzul,
    /// A chocobo stable renter's menu (`crate::chocobo`): the answer 0
    /// rents (the price paid, the ride begun). Named on the resident
    /// channel.
    ChocoboRental,
    /// re861: a Regal Pawprints minigame (WotG mission 18): the answer
    /// wins its status bit when the event ran long enough
    /// (`crate::wotg::Pawprint::wins`); the talk applied nothing.
    Pawprint(crate::wotg::Pawprint),
    /// re871: Seekers of Adoulin 2-7-1's instance menu (Rala Waterways'
    /// 5511): the kept answer (8, the instance entered) keeps the crank
    /// spent and the passage into Rala Waterways [U]; another restores
    /// the record (the crank held) and withdraws the passage. The lines of
    /// the kept outcome wait for the answer.
    SluiceEntry {
        record: Box<crate::soa::Record>,
        lines: Vec<crate::soa::Event>,
    },
    /// re906: an event the server starts as this one ends (LandSandBoat's
    /// `startEvent` in `onEventFinish`): it plays next on the maw channel,
    /// whatever the answer.
    FollowUp {
        zone: u16,
        event: u16,
        params: Option<[i32; 8]>,
    },
    /// re907: Masad's dice game (Western Adoulin's 134, Seekers of Adoulin
    /// 3-4-0/3-4-1): the answer settles the missions
    /// (`crate::soa::Record::settle_boom_or_bust`); the talk applied
    /// nothing.
    BoomOrBust,
    /// re870: WotG mission 21's quizzes, RPS training, Gnole Claw trade and
    /// petition (`crate::wotg::Progress::settle`): option 1 keeps.
    Wings(crate::wotg::Answer),
    /// re905: a gate passage's door event (Xarcabard [S]'s Zvahl
    /// Portcullis, 29): the kept answer goes through as the event ends;
    /// another withdraws the passage.
    GatePassage,
    /// A resident whose event leads to another area (`crate::event_exits`):
    /// the kept answer asks for the warp to destination `to`; another, or an
    /// event that could not play, leaves the character where it stands.
    /// Named on the resident channel.
    Exit { to: u8 },
    /// A gate or embassy guard's conquest event (`crate::conquest`): the
    /// kept answer (1) keeps the Signet the talk bestowed; another brings
    /// back the Signet of the record before it. Named on the resident
    /// channel.
    Signet { before: crate::conquest::Record },
    /// Maat's offer of a limit break (`crate::limit_break`): another answer
    /// leaves the quest not accepted. Named on the resident channel.
    LimitBreak {
        before: Box<crate::limit_break::Progress>,
    },
    /// A Moogle Kupo d'Etat step settled by its event's answer
    /// (`crate::amk`): another answer brings back the record, the key items
    /// and the gil before the talk, and closes a confrontation it opened.
    /// The kept outcome's lines wait for the answer.
    Moogle {
        record: Box<crate::amk::Record>,
        ledger: Box<crate::quest_log::Ledger>,
        gil: u32,
        lines: Vec<crate::amk::Log>,
    },
    /// Joachim's stone menu (`crate::abyssea`): the kept answer takes the
    /// Traverser Stones that are ready.
    TraverserStones,
    /// A way inside the area that its event asks about
    /// (the row of `crate::story_beats::passages`): the kept answer takes it.
    StoryPassage(usize),
    /// The teleporter pad of an expansion mission's fight (the row of
    /// `crate::story_beats::beats`): the kept answer opens the fight.
    StoryFight(usize),
    /// A Rhapsodies of Vana'diel step settled by its event's answer
    /// (`crate::rov`): another answer brings back the record and the key
    /// items before the talk. The kept outcome's lines wait for the answer,
    /// and The Beginning's kept answer sends the character to Norg.
    Rhapsodies {
        record: Box<crate::rov::Record>,
        ledger: Box<crate::quest_log::Ledger>,
        lines: Vec<crate::rov::Log>,
        to_norg: bool,
    },
}

/// An offer event waiting for its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub zone: u16,
    pub event: u16,
    /// The maw-channel serial the event was named with.
    pub serial: u64,
    /// The actor spoken to (its page follows the answer).
    pub actor: u32,
    pub keeps: Keeps,
    pub otherwise: Otherwise,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_reads_the_option_as_the_server_scripts_do() {
        assert!(Keeps::Is(0).holds(0) && !Keeps::Is(0).holds(1));
        assert!(Keeps::Is(2).holds(2) && !Keeps::Is(2).holds(0));
        assert!(Keeps::IsNot(1).holds(0) && Keeps::IsNot(1).holds(2));
        assert!(!Keeps::IsNot(1).holds(1));
    }
}
