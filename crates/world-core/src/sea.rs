//! The Sea's Jailers: the ??? of Al'Taieu, the Grand Palace of Hu'Xzoi and
//! The Garden of Ru'Hmet that call the Jailers and the notorious monsters
//! whose drops call them.
//!
//! Behaviour reference: LandSandBoat's `scripts/zones/AlTaieu`,
//! `Grand_Palace_of_HuXzoi` and `The_Garden_of_RuHmet` `npcs/qm_*.lua`,
//! their monster scripts (`Ixaern_MNK`, `Awaern`, `Jailer_of_Fortitude`)
//! and the Garden's `Zone.lua` and `globals.lua` (GPL-3.0-or-later; read as
//! a reference, never copied). The data taken from them, re-expressed here:
//! which items each ??? takes, which monsters it calls, the ??? ids and
//! spots (`data/zones/*/npcs.yaml`), the Aw'aern group whose fall can stir
//! the Garden's ???, its one chance in eight and ten minutes, and the
//! palace Ix'aern's chance by organs handed over. The called monsters'
//! spawn rows are `content/lsb/quest-spawns.tsv` (caller `sea`), their drop
//! lists `content/lsb/mob-drops.tsv` (paid by `crate::field_drops` as any
//! field monster's).
//!
//! The chain the engine carries end to end:
//! - **Jailer of Justice** (Al'Taieu, ??? `qm_jailer_of_justice`): the
//!   Second Virtue, a Deed of Moderation and a high-quality Xzomit organ.
//!   The Virtue drops from Jailer of Fortitude, whom the Garden's ???
//!   `qm_jailer_of_fortitude` calls (with his two Kf'ghrah) for twelve
//!   Ghrah M chips (Eo'ghrah and Aw'ghrah drop them). The Deed drops from
//!   the Garden's Ix'aern (`Ixaern_drk`, 85 %; else a Vice of Avarice),
//!   whom ??? `qm_ixaern_drk` calls (with his two Qn'aern) for a character
//!   in sheer animosity: an Aw'aern of the group beside that ??? stirs it
//!   one fall in eight, for ten minutes. The organ drops from the Xzomit of
//!   Al'Taieu. Jailer of Justice drops the Fourth Virtue.
//! - **The palace's Ix'aern** (`Ixaern_mnk`, ??? `qm_ixaern_mnk`): one to
//!   three high-quality Aern organs (the palace's Eo'aern drop them) call
//!   him, with one Qn'aern for a second organ and another for a third; he
//!   drops a Deed of Placidity (85 %, else a Vice of Antipathy) at 33, 66
//!   or 100 % by the organs handed over ([`placidity`]).
//!
//! Left out (their ??? are not placed): **Jailer of Hope** (the Deed of
//! Placidity, the First Virtue from Jailer of Temperance, a lottery on the
//! palace's Eo'zdei, and a high-quality Phuabo organ: the Zdei and Phuabo
//! are not placed, and his own look is the Phuabo's, 1154, whose body lies
//! below its rig's origin); **Jailer of Prudence** (the Third Virtue from
//! Jailer of Faith, called with a high-quality Euvhi organ, a Deed of
//! Sensibility from the Garden's other Ix'aern, a lottery on the Aw'aern,
//! and a high-quality Hpemde organ: the Euvhi and Hpemde are not placed);
//! so **Jailer of Love**, whose ??? takes the Fourth, Fifth and Sixth
//! Virtues (his look 1148 converts only as an NPC rig), and **Absolute
//! Virtue**, whom his fall calls one time in four.
//!
//! ENGINE readings:
//! - There is no trade window: examining a ??? while holding its items
//!   hands them over and calls its monsters, as the Sky's ??? do. The
//!   palace's ??? takes as many high-quality Aern organs as are held, up to
//!   three; but the bag holds one copy of a one-stack drop item, so in play
//!   one organ is held and he comes alone, at 33 %.
//! - The ??? stay at their `npcs.yaml` spots (LandSandBoat moves the
//!   Garden's to one of four or five spots at each start and each call).
//!   The Garden's Ix'aern ??? answers the group of Aw'aern of its spot
//!   (LandSandBoat's first group).
//! - The called monsters stand at the nearest spot that bears them to
//!   their quest spawn rows (beside their ???) until defeated or the area
//!   is left; Jailer of Fortitude's fall sends his Kf'ghrah away and the
//!   palace Ix'aern's his Qn'aern, as LandSandBoat's scripts do. While a
//!   ???'s monsters stand it answers nothing. Their statistics are the
//!   engine's notorious level profile at the top of LandSandBoat's level
//!   range, at most 75 (engine policy). The Jailers' and the Ix'aern's
//!   fight scripts (pets, charms, Perfect Dodge, reraises) are not carried.
//! - The lines the ??? and the calls write are engine text.
use glam::Vec3;

/// The Sea's areas.
pub const AL_TAIEU: u16 = 33;
pub const GRAND_PALACE: u16 = 34;
pub const GARDEN: u16 = 35;

/// The items (LandSandBoat item ids).
pub const FOURTH_VIRTUE: u16 = 1848;
pub const DEED_OF_PLACIDITY: u16 = 1851;
pub const SECOND_VIRTUE: u16 = 1853;
pub const DEED_OF_MODERATION: u16 = 1854;
pub const HQ_XZOMIT_ORGAN: u16 = 1855;
pub const GHRAH_M_CHIP: u16 = 1872;
pub const HQ_AERN_ORGAN: u16 = 1900;
pub const VICE_OF_ANTIPATHY: u16 = 1901;
pub const VICE_OF_AVARICE: u16 = 1902;

/// The monsters (LandSandBoat spawn ids = owned entity ids).
pub const JAILER_OF_JUSTICE: u32 = 16_912_839;
pub const JAILER_OF_FORTITUDE: u32 = 16_921_015;
pub const KFGHRAH_WHM: u32 = 16_921_016;
pub const KFGHRAH_BLM: u32 = 16_921_017;
/// The Garden's Ix'aern (`Ixaern_drk`) and his two Qn'aern.
pub const IXAERN_DRK: u32 = 16_921_018;
pub const QNAERN_DRK: [u32; 2] = [16_921_019, 16_921_020];
/// The palace's Ix'aern (`Ixaern_mnk`) and his two Qn'aern.
pub const IXAERN_MNK: u32 = 16_916_815;
pub const QNAERN_RDM: u32 = 16_916_816;
pub const QNAERN_WHM: u32 = 16_916_817;

/// Every monster a ??? calls, in [`Session`] bit order.
pub const CALLED: [u32; 10] = [
    JAILER_OF_JUSTICE,
    JAILER_OF_FORTITUDE,
    KFGHRAH_WHM,
    KFGHRAH_BLM,
    IXAERN_DRK,
    QNAERN_DRK[0],
    QNAERN_DRK[1],
    IXAERN_MNK,
    QNAERN_RDM,
    QNAERN_WHM,
];

/// What a ??? asks of the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Every item, each in its count.
    Items(&'static [(u16, u16)]),
    /// One to three high-quality Aern organs (the palace's Ix'aern: each
    /// one held, up to three, is handed over and calls one more monster).
    Organs,
    /// Sheer animosity (the Garden's Ix'aern).
    Animosity,
}

/// A ??? that calls monsters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Altar {
    pub zone: u16,
    /// Its owned entity id (LandSandBoat's npc id).
    pub id: u32,
    /// LandSandBoat's spot (server frame: y is down).
    pub at: [f32; 3],
    pub needs: Needs,
    /// The monsters it calls, the leader first.
    pub calls: &'static [u32],
    /// Whether the leader's fall sends the others away.
    pub leader_dismisses: bool,
}

impl Altar {
    /// Its spot in the engine frame (x, -y, z).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
    /// The leader of its monsters.
    pub fn leader(&self) -> u32 {
        self.calls[0]
    }
}

/// The calling ??? (LandSandBoat's npc rows: ids = the owned rows', spots,
/// items and monsters).
pub const ALTARS: [Altar; 4] = [
    Altar {
        zone: AL_TAIEU,
        id: 16_912_885,
        at: [-278.387, 0.0, -463.111],
        needs: Needs::Items(&[
            (SECOND_VIRTUE, 1),
            (DEED_OF_MODERATION, 1),
            (HQ_XZOMIT_ORGAN, 1),
        ]),
        calls: &[JAILER_OF_JUSTICE],
        leader_dismisses: false,
    },
    Altar {
        zone: GARDEN,
        id: 16_921_027,
        at: [-260.0, 0.0, 45.0],
        needs: Needs::Items(&[(GHRAH_M_CHIP, 12)]),
        calls: &[JAILER_OF_FORTITUDE, KFGHRAH_WHM, KFGHRAH_BLM],
        leader_dismisses: true,
    },
    Altar {
        zone: GARDEN,
        id: 16_921_028,
        at: [-560.0, 5.0, 239.0],
        needs: Needs::Animosity,
        calls: &[IXAERN_DRK, QNAERN_DRK[0], QNAERN_DRK[1]],
        leader_dismisses: false,
    },
    Altar {
        zone: GRAND_PALACE,
        id: 16_916_819,
        at: [460.0, 0.0, 540.0],
        needs: Needs::Organs,
        calls: &[IXAERN_MNK, QNAERN_RDM, QNAERN_WHM],
        leader_dismisses: true,
    },
];

/// The Aw'aern whose fall can stir the Garden's Ix'aern ??? (LandSandBoat's
/// first `AWAERN_DRK_GROUPS` entry and the two after it: the group beside
/// the ???'s spot).
pub const ANIMOSITY_GROUP: [u32; 3] = [16_920_646, 16_920_647, 16_920_648];
/// One fall in this many stirs it.
pub const ANIMOSITY_ODDS: u64 = 8;
/// How long the animosity lasts (60 Hz ticks: ten minutes).
pub const ANIMOSITY_TICKS: u64 = 10 * 60 * 60;

/// How far below its spot a ??? may find its floor (metres).
pub const FLOOR_REACH: f32 = 2.5;

/// Every ??? of `zone` the engine places, with its spot (server frame).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, [f32; 3])> {
    ALTARS
        .iter()
        .filter(move |a| a.zone == zone)
        .map(|a| (a.id, a.at))
}

/// Whether `id` of `zone` is one of the ??? the engine places (an undrawn
/// session object).
pub fn actor(zone: u16, id: u32) -> bool {
    markers(zone).any(|(m, _)| m == id)
}

/// The calling ??? `id` of `zone`.
pub fn altar(zone: u16, id: u32) -> Option<&'static Altar> {
    ALTARS.iter().find(|a| a.zone == zone && a.id == id)
}

/// The ??? whose monsters `monster` is one of.
pub fn altar_of(monster: u32) -> Option<&'static Altar> {
    ALTARS.iter().find(|a| a.calls.contains(&monster))
}

/// The called monster's name (its quest spawn row's).
pub fn name(monster: u32) -> String {
    crate::quest_spawns::spawn(monster).map_or_else(|| "Something".into(), |s| s.name.clone())
}

/// The palace Ix'aern's Deed group: its chance per mille by the organs
/// handed over (LandSandBoat's 33, 66 and 100 %), then a Deed of Placidity
/// 850 times in 1000, else a Vice of Antipathy. `draw` is a uniform draw.
pub fn placidity(organs: u8, draw: u64) -> Option<u16> {
    let rate = match organs {
        0 => return None,
        1 => 330,
        2 => 660,
        _ => 1000,
    };
    if draw % 1000 >= rate {
        return None;
    }
    Some(if (draw / 1000) % 1000 < 850 {
        DEED_OF_PLACIDITY
    } else {
        VICE_OF_ANTIPATHY
    })
}

/// A line of the battle log (engine text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// Items handed over at a ??? (the item and how many).
    Handed(u16, u16),
    /// A monster called.
    Called(u32),
    /// An Aw'aern's fall stirred the Garden's ???.
    Animosity,
    /// Items of a called monster's loot the engine does not carry.
    LeftOut(u8),
}

fn label(item: u16) -> &'static str {
    crate::inventory::Item::decode(u32::from(item)).map_or("item", |i| i.label())
}

impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Handed(item, 1) => format!("You hand over the {}.", label(item)),
            Self::Handed(item, n) => format!("You hand over {n} {}.", label(item)),
            Self::Called(monster) => format!("{} appears!", name(monster)),
            Self::Animosity => "You are enveloped in sheer animosity!".into(),
            Self::LeftOut(1) => "1 item of the loot the engine does not carry is left out.".into(),
            Self::LeftOut(n) => {
                format!("{n} items of the loot the engine does not carry are left out.")
            }
        }
    }
}

/// What examining a ??? does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// Nothing happens (its items are not all held, the character is not in
    /// animosity, or its monsters stand).
    Nothing,
    /// It takes `items` (each with its count) and calls the first `count`
    /// of its monsters.
    Calls { altar: &'static Altar, count: u8 },
}

impl Examined {
    /// The items a call hands over, each with its count.
    pub fn takes(&self) -> Vec<(u16, u16)> {
        match *self {
            Self::Nothing => Vec::new(),
            Self::Calls { altar, count } => match altar.needs {
                Needs::Items(items) => items.to_vec(),
                Needs::Organs => vec![(HQ_AERN_ORGAN, u16::from(count))],
                Needs::Animosity => Vec::new(),
            },
        }
    }
}

/// The session's calls (never saved: an arrival or a restore clears the
/// called monsters and the animosity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// Bits in [`CALLED`] order: called and not yet defeated.
    called: u16,
    /// The tick the character's animosity ends (0: none).
    animosity: u64,
    /// The organs handed over for the palace's Ix'aern standing now.
    organs: u8,
}

fn bit(monster: u32) -> Option<u16> {
    CALLED.iter().position(|m| *m == monster).map(|i| 1 << i)
}

impl Session {
    /// Whether `monster` is called and not yet defeated.
    pub fn up(self, monster: u32) -> bool {
        bit(monster).is_some_and(|b| self.called & b != 0)
    }
    /// The called monsters still standing.
    pub fn called(self) -> impl Iterator<Item = u32> {
        CALLED.into_iter().filter(move |m| self.up(*m))
    }
    /// Whether the character is in animosity at tick `now`.
    pub fn animosity(self, now: u64) -> bool {
        now < self.animosity
    }
    /// An arrival sends every called monster away and ends the animosity.
    pub fn arrive(&mut self) {
        *self = Self::default();
    }
    /// Examining ??? `id` of `zone` at tick `now`; `held` counts an item
    /// the character holds. The session records a call.
    pub fn examine(&mut self, zone: u16, id: u32, held: impl Fn(u16) -> u16, now: u64) -> Examined {
        let Some(altar) = altar(zone, id) else {
            return Examined::Nothing;
        };
        if altar.calls.iter().any(|m| self.up(*m)) {
            return Examined::Nothing;
        }
        let count = match altar.needs {
            Needs::Items(items) => {
                if items.iter().any(|(i, n)| held(*i) < *n) {
                    return Examined::Nothing;
                }
                altar.calls.len() as u8
            }
            Needs::Organs => {
                let n = held(HQ_AERN_ORGAN).min(altar.calls.len() as u16) as u8;
                if n == 0 {
                    return Examined::Nothing;
                }
                self.organs = n;
                n
            }
            Needs::Animosity => {
                if !self.animosity(now) {
                    return Examined::Nothing;
                }
                self.animosity = 0;
                altar.calls.len() as u8
            }
        };
        for m in &altar.calls[..usize::from(count)] {
            self.called |= bit(*m).unwrap_or(0);
        }
        Examined::Calls { altar, count }
    }
    /// A call that cannot stand (no owned floor bears the monster) is
    /// dropped.
    pub fn forget(&mut self, monster: u32) {
        if let Some(b) = bit(monster) {
            self.called &= !b;
        }
    }
    /// An Aw'aern of [`ANIMOSITY_GROUP`] fell at tick `now` with uniform
    /// draw `draw`: one fall in [`ANIMOSITY_ODDS`] stirs the animosity for
    /// [`ANIMOSITY_TICKS`], unless it holds already or the Ix'aern stands.
    /// `true` when it was stirred.
    pub fn stir(&mut self, monster: u32, now: u64, draw: u64) -> bool {
        if !ANIMOSITY_GROUP.contains(&monster)
            || self.animosity(now)
            || self.up(IXAERN_DRK)
            || !draw.is_multiple_of(ANIMOSITY_ODDS)
        {
            return false;
        }
        self.animosity = now + ANIMOSITY_TICKS;
        true
    }
    /// A defeated monster: no longer called (a leader that sends the others
    /// away sends them). Returns the organs handed over when it is the
    /// palace's Ix'aern (its Deed's chance), else `None`.
    pub fn defeated(&mut self, monster: u32) -> Option<u8> {
        let b = bit(monster)?;
        if self.called & b == 0 {
            return None;
        }
        self.called &= !b;
        let altar = altar_of(monster)?;
        if altar.leader() == monster && altar.leader_dismisses {
            for m in altar.calls {
                self.forget(*m);
            }
        }
        (monster == IXAERN_MNK).then(|| std::mem::take(&mut self.organs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(items: &'static [(u16, u16)]) -> impl Fn(u16) -> u16 {
        move |i| items.iter().find(|(h, _)| *h == i).map_or(0, |(_, n)| *n)
    }

    #[test]
    fn every_called_monster_is_a_sea_quest_spawn_of_its_zone() {
        use crate::quest_spawns::{spawn, Caller};
        for a in ALTARS {
            for m in a.calls {
                let s = spawn(*m).unwrap_or_else(|| panic!("{m}"));
                assert_eq!(s.caller, Caller::Sea);
                assert_eq!(s.zone, a.zone, "{}", s.name);
                // Beside its ??? (engine frame).
                assert!(s.at.distance(a.spot()) < 5., "{} {:?}", s.name, s.at);
                assert_eq!(s.level(), 75, "{}", s.name);
            }
            assert_eq!(a.id >> 12, 0x0100_0000 >> 12 | u32::from(a.zone));
            assert!(altar_of(a.leader()) == Some(&a));
        }
        let names: Vec<String> = CALLED.iter().map(|m| name(*m)).collect();
        assert_eq!(
            names,
            [
                "Jailer of Justice",
                "Jailer of Fortitude",
                "Kf'ghrah",
                "Kf'ghrah",
                "Ix'aern",
                "Qn'aern",
                "Qn'aern",
                "Ix'aern",
                "Qn'aern",
                "Qn'aern"
            ]
        );
        assert_eq!(spawn(JAILER_OF_JUSTICE).unwrap().model, 529);
        assert_eq!(spawn(JAILER_OF_FORTITUDE).unwrap().model, 1169);
        // The Jailers of Hope, Prudence and Love and Absolute Virtue are
        // not called.
        for id in [16_912_838, 16_912_846, 16_912_848, 16_912_876] {
            assert!(spawn(id).is_none(), "{id}");
        }
        // The Aw'aern that stir the Garden's ??? are field spawns.
        for id in ANIMOSITY_GROUP {
            let s = crate::field_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (GARDEN, "Aw'aern"));
            assert!(s.home.distance(ALTARS[2].spot()) < 30., "{id}");
        }
    }

    #[test]
    fn every_item_the_chains_use_is_carried_in_the_bag() {
        use crate::inventory::Item;
        for item in [
            FOURTH_VIRTUE,
            DEED_OF_PLACIDITY,
            SECOND_VIRTUE,
            DEED_OF_MODERATION,
            HQ_XZOMIT_ORGAN,
            GHRAH_M_CHIP,
            HQ_AERN_ORGAN,
            VICE_OF_ANTIPATHY,
            VICE_OF_AVARICE,
        ] {
            let i = Item::decode(u32::from(item)).unwrap();
            assert!(crate::inventory::drop_item(i).is_some(), "{item}");
            assert!(crate::crafting::item(item).is_none(), "{item}");
            assert!(crate::lsb_shops::value(i).is_some(), "{item}");
            assert!(crate::lsb_shops::auction_row(i).is_some(), "{item}");
        }
        assert_eq!(Item::GhrahMChip.label(), "Ghrah M Chip");
        assert_eq!(Item::HQXzomitOrgan.label(), "H.Q. Xzomit Organ");
        // Twelve chips share a stack.
        assert_eq!(
            crate::inventory::drop_item(Item::GhrahMChip).unwrap().stack,
            12
        );
    }

    /// The LandSandBoat drop rolls that supply the chains.
    #[test]
    fn the_drop_lists_supply_every_chain() {
        use crate::field_drops::rolls;
        let gives = |zone: u16, template: &str, item: u16| {
            rolls(zone, template)
                .iter()
                .filter(|r| r.items.iter().any(|(i, _)| *i == item))
                .map(|r| r.rate)
                .max()
        };
        assert_eq!(gives(35, "Jailer_of_Fortitude", SECOND_VIRTUE), Some(1000));
        assert_eq!(gives(35, "Ix'aern", DEED_OF_MODERATION), Some(1000));
        assert_eq!(gives(35, "Ix'aern", VICE_OF_AVARICE), Some(1000));
        assert_eq!(gives(33, "Ulxzomit_4088", HQ_XZOMIT_ORGAN), Some(100));
        assert_eq!(gives(33, "Omxzomit_2978", HQ_XZOMIT_ORGAN), Some(100));
        assert_eq!(gives(35, "Awghrah", GHRAH_M_CHIP), Some(10));
        assert_eq!(gives(34, "Eoghrah", GHRAH_M_CHIP), Some(50));
        assert_eq!(gives(34, "Indoor_aern_war", HQ_AERN_ORGAN), Some(50));
        assert_eq!(gives(33, "Jailer_of_Justice", FOURTH_VIRTUE), Some(1000));
        // The Kf'ghrah, the Qn'aern and the palace's Ix'aern list nothing.
        assert!(rolls(35, "Kf'ghrah").is_empty());
        assert!(rolls(35, "Qn'aern").is_empty());
        assert!(rolls(34, "Ix'aern").is_empty());
    }

    #[test]
    fn justice_takes_all_three_items_and_answers_nothing_while_he_stands() {
        let mut s = Session::default();
        let justice = ALTARS[0];
        let two = holding(&[(SECOND_VIRTUE, 1), (DEED_OF_MODERATION, 1)]);
        assert_eq!(s.examine(AL_TAIEU, justice.id, &two, 0), Examined::Nothing);
        let all = holding(&[
            (SECOND_VIRTUE, 1),
            (DEED_OF_MODERATION, 1),
            (HQ_XZOMIT_ORGAN, 1),
        ]);
        let e = s.examine(AL_TAIEU, justice.id, &all, 0);
        assert_eq!(
            e,
            Examined::Calls {
                altar: &ALTARS[0],
                count: 1
            }
        );
        assert_eq!(e.takes().len(), 3);
        assert!(s.up(JAILER_OF_JUSTICE));
        assert_eq!(s.examine(AL_TAIEU, justice.id, &all, 0), Examined::Nothing);
        // Not another zone's ???.
        assert_eq!(s.examine(GARDEN, justice.id, &all, 0), Examined::Nothing);
        assert_eq!(s.defeated(JAILER_OF_JUSTICE), None);
        assert!(!s.up(JAILER_OF_JUSTICE));
        s.arrive();
        assert_eq!(s.called().count(), 0);
    }

    #[test]
    fn fortitude_takes_twelve_chips_and_his_fall_sends_the_kfghrah_away() {
        let mut s = Session::default();
        let qm = ALTARS[1].id;
        assert_eq!(
            s.examine(GARDEN, qm, holding(&[(GHRAH_M_CHIP, 11)]), 0),
            Examined::Nothing
        );
        let twelve = holding(&[(GHRAH_M_CHIP, 12)]);
        let e = s.examine(GARDEN, qm, &twelve, 0);
        assert_eq!(e.takes(), [(GHRAH_M_CHIP, 12)]);
        assert_eq!(
            s.called().collect::<Vec<_>>(),
            [JAILER_OF_FORTITUDE, KFGHRAH_WHM, KFGHRAH_BLM]
        );
        // A Kf'ghrah falls: the ??? still answers nothing.
        s.defeated(KFGHRAH_WHM);
        assert_eq!(s.examine(GARDEN, qm, &twelve, 0), Examined::Nothing);
        s.defeated(JAILER_OF_FORTITUDE);
        assert_eq!(s.called().count(), 0);
    }

    #[test]
    fn an_awaern_of_the_group_stirs_the_animosity_one_fall_in_eight() {
        let mut s = Session::default();
        let qm = ALTARS[2].id;
        let none = holding(&[]);
        assert_eq!(s.examine(GARDEN, qm, &none, 0), Examined::Nothing);
        // Another Aw'aern does nothing; a draw that is not one in eight
        // does nothing.
        assert!(!s.stir(16_920_651, 10, 0));
        assert!(!s.stir(ANIMOSITY_GROUP[0], 10, 3));
        assert!(s.stir(ANIMOSITY_GROUP[1], 10, 16));
        assert!(s.animosity(10 + ANIMOSITY_TICKS - 1));
        assert!(!s.animosity(10 + ANIMOSITY_TICKS));
        // Too late: it answers nothing.
        assert_eq!(
            s.examine(GARDEN, qm, &none, 10 + ANIMOSITY_TICKS),
            Examined::Nothing
        );
        assert!(s.stir(ANIMOSITY_GROUP[2], 20 + ANIMOSITY_TICKS, 0));
        assert_eq!(
            s.examine(GARDEN, qm, &none, 30 + ANIMOSITY_TICKS),
            Examined::Calls {
                altar: &ALTARS[2],
                count: 3
            }
        );
        // The call spends it; the Ix'aern's fall leaves his Qn'aern.
        assert!(!s.animosity(30 + ANIMOSITY_TICKS));
        assert!(!s.stir(ANIMOSITY_GROUP[0], 40 + ANIMOSITY_TICKS, 0));
        s.defeated(IXAERN_DRK);
        assert_eq!(s.called().collect::<Vec<_>>(), QNAERN_DRK);
        // An arrival ends it all.
        assert!(s.stir(ANIMOSITY_GROUP[0], 50 + ANIMOSITY_TICKS, 0));
        s.arrive();
        assert_eq!(s, Session::default());
    }

    #[test]
    fn the_palace_ixaern_takes_up_to_three_organs_and_calls_a_qnaern_for_each_more() {
        for (held, called) in [(1u16, 1usize), (2, 2), (3, 3), (5, 3)] {
            let mut s = Session::default();
            let h = move |i: u16| if i == HQ_AERN_ORGAN { held } else { 0 };
            let e = s.examine(GRAND_PALACE, ALTARS[3].id, h, 0);
            assert_eq!(e.takes(), [(HQ_AERN_ORGAN, called as u16)]);
            assert_eq!(s.called().count(), called);
            assert_eq!(s.defeated(IXAERN_MNK), Some(called as u8));
            // His fall sends the Qn'aern away.
            assert_eq!(s.called().count(), 0);
        }
        let mut s = Session::default();
        assert_eq!(
            s.examine(GRAND_PALACE, ALTARS[3].id, holding(&[]), 0),
            Examined::Nothing
        );
    }

    #[test]
    fn the_palace_ixaern_drops_his_deed_by_the_organs_handed_over() {
        let rate = |organs: u8| {
            let (mut deed, mut vice) = (0u32, 0u32);
            for draw in 0..1_000_000u64 {
                let d = draw.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 11;
                match placidity(organs, d) {
                    Some(DEED_OF_PLACIDITY) => deed += 1,
                    Some(VICE_OF_ANTIPATHY) => vice += 1,
                    Some(other) => panic!("{other}"),
                    None => {}
                }
            }
            (deed, vice)
        };
        assert_eq!(rate(0), (0, 0));
        for (organs, per_mille) in [(1, 330u32), (2, 660), (3, 1000)] {
            let (deed, vice) = rate(organs);
            let all = deed + vice;
            assert!(all.abs_diff(per_mille * 1000) < 5000, "{organs}: {all}");
            assert!(deed.abs_diff(all * 85 / 100) < 5000, "{organs}: {deed}");
        }
    }

    #[test]
    fn the_placed_markers_are_the_four_altars() {
        assert_eq!(markers(AL_TAIEU).count(), 1);
        assert_eq!(markers(GRAND_PALACE).count(), 1);
        assert_eq!(markers(GARDEN).count(), 2);
        assert!(actor(GARDEN, ALTARS[2].id));
        assert!(!actor(AL_TAIEU, ALTARS[2].id));
        // The ??? of Hope (16912884), Prudence (16912886), Love (16912887)
        // and Faith (16921029) are not placed.
        for id in [16_912_884, 16_912_886, 16_912_887] {
            assert!(!actor(AL_TAIEU, id));
        }
        assert!(!actor(GARDEN, 16_921_029));
    }
}
