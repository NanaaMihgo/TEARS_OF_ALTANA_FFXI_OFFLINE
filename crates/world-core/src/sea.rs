//! The Sea's Jailers: the ??? of Al'Taieu, the Grand Palace of Hu'Xzoi and
//! The Garden of Ru'Hmet that call the Jailers and the notorious monsters
//! whose drops call them, and the field monsters whose falls call two of
//! them (Jailer of Temperance and the Garden's dragoon Ix'aern).
//!
//! Behaviour reference: LandSandBoat's `scripts/zones/AlTaieu`,
//! `Grand_Palace_of_HuXzoi` and `The_Garden_of_RuHmet` `npcs/qm_*.lua`,
//! their monster scripts (`Ixaern_MNK`, `Awaern`, `Eozdei_Still`,
//! `Jailer_of_Temperance`, `Jailer_of_Fortitude`, `Jailer_of_Prudence`,
//! `Jailer_of_Love`), the palace's and the Garden's `Zone.lua`, `IDs.lua`
//! and `globals.lua` (GPL-3.0-or-later; read as a reference, never copied).
//! The data taken from them, re-expressed here: which items each ??? takes,
//! which monsters it calls, the ??? ids and spots (`npcs.yaml`, and
//! `sql/npc_list.sql` at commit 8b86eb22 for the ??? of Hope, Prudence,
//! Love and Faith), the Aw'aern groups whose falls stir the Garden's ??? or
//! hold the dragoon Ix'aern, the five Eo'zdei that hold Jailer of
//! Temperance, the chances (one in eight, one in four) and times (ten and
//! fifteen minutes) and the palace Ix'aern's chance by organs handed over.
//! The called monsters' spawn rows are `content/lsb/quest-spawns.tsv`
//! (caller `sea`), their drop lists `content/lsb/mob-drops.tsv` (paid by
//! `crate::field_drops` as any field monster's).
//!
//! The chains the engine carries end to end:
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
//! - **Jailer of Hope** (??? `qm_jailer_of_hope`): the First Virtue, a Deed
//!   of Placidity and a high-quality Phuabo organ (Al'Taieu's Phuabo drop
//!   it). The First Virtue drops from **Jailer of Temperance**, held by one
//!   of the palace's five still Eo'zdei ([`TEMPERANCE_PLACEHOLDERS`]), drawn
//!   anew every fifteen minutes: that Eo'zdei's fall calls him at its spot,
//!   at most once in fifteen minutes after his own fall. He drops the Fifth
//!   Virtue.
//! - **Jailer of Prudence** (??? `qm_jailer_of_prudence`, two of him): the
//!   Third Virtue, a Deed of Sensibility and a high-quality Hpemde organ
//!   (Al'Taieu's Hpemde drop it). The Third Virtue drops from **Jailer of
//!   Faith**, whom the Garden's ??? `qm_jailer_of_faith` calls for a
//!   high-quality Euvhi organ (the Garden's Aw'euvhi drop it). The Deed
//!   drops from the Garden's dragoon **Ix'aern** (`Ixaern_drg`, 85 %; else
//!   a Vice of Aspersion), held by one of twelve Aw'aern (the first three of
//!   each of the four [`DRG_GROUPS`]), drawn once and kept until he comes:
//!   that Aw'aern's fall calls him at its group's spot ([`DRG_SPOTS`]). Only
//!   the second Jailer of Prudence to fall drops (LandSandBoat gives the
//!   first no drops); he drops the Sixth Virtue.
//! - **Jailer of Love** (??? `qm_jailer_of_love`): the Fourth, Fifth and
//!   Sixth Virtues. His fall calls **Absolute Virtue** one time in four, at
//!   his spot.
//!
//! ENGINE readings:
//! - There is no trade window: examining a ??? while holding its items
//!   hands them over and calls its monsters, as the Sky's ??? do. The
//!   palace's ??? takes as many high-quality Aern organs as are held, up to
//!   three; but the bag holds one copy of a one-stack drop item, so in play
//!   one organ is held and he comes alone, at 33 %.
//! - The ??? stay at their LandSandBoat spots (LandSandBoat moves the
//!   Garden's to one of four or five spots at each start and each call).
//!   The Garden's Ix'aern ??? answers the group of Aw'aern of its spot
//!   (LandSandBoat's first group).
//! - The called monsters stand at the nearest spot that bears them to
//!   their quest spawn rows (beside their ???), Jailer of Temperance at the
//!   spot of the Eo'zdei that held him, the dragoon Ix'aern at his group's
//!   spot, until defeated or the area is left; Jailer of Fortitude's fall
//!   sends his Kf'ghrah away and the palace Ix'aern's his Qn'aern, as
//!   LandSandBoat's scripts do. While a ???'s monsters stand (for Jailer of
//!   Love's, Absolute Virtue too) it answers nothing. Their statistics are
//!   the engine's notorious level profile at the top of LandSandBoat's
//!   level range, at most 75 (engine policy). The Jailers', the Ix'aern's
//!   and Absolute Virtue's fight scripts (pets, charms, forms, Perfect
//!   Dodge, the Wynav, Absolute Virtue's minions, the stronger second
//!   Jailer of Prudence, Jailer of Love's regen) are not carried, but for
//!   the Garden's Ix'aern's reraise ([`reraise`]), Jailer of Justice's six
//!   Qn'xzomit, his pets, which he calls in his fight, and Jailer of
//!   Love's 27 minions, which he calls in waves (`crate::monster_pets`).
//! - **The Garden's Ix'aern rises again** (`Ixaern_DRK.lua` at commit
//!   8b86eb22, a behaviour reference): nine falls in ten raise him where he
//!   fell, at full HP, 9 seconds later, set on the character again; a
//!   rising fall pays its EXP and no drop, and he stays called (his Deed
//!   drops only at his last fall). LandSandBoat sets no limit;
//!   ENGINE-AUTHORED: at most [`crate::monster_reraise::MAX_TIMES`] (99)
//!   rises a call, the rule's bound (the 100th fall is his last; nine
//!   falls in ten make 99 rises about one call in 34,000). The general
//!   rule (`crate::monster_reraise`) and the field monsters' rises
//!   (`authority::field_reraise_actions`) carry it; his rising stun is not
//!   carried.
//! - The placeholders' draws are session state: an arrival or a restore
//!   draws them anew (LandSandBoat keeps them on the server). The
//!   placeholders respawn as any field monster does.
//! - Absolute Virtue comes at once (LandSandBoat waits ten seconds).
//! - The lines the ??? and the calls write are engine text.
use glam::Vec3;

/// The Sea's areas.
pub const AL_TAIEU: u16 = 33;
pub const GRAND_PALACE: u16 = 34;
pub const GARDEN: u16 = 35;

/// The items (LandSandBoat item ids).
pub const FIFTH_VIRTUE: u16 = 1847;
pub const FOURTH_VIRTUE: u16 = 1848;
pub const SIXTH_VIRTUE: u16 = 1849;
pub const FIRST_VIRTUE: u16 = 1850;
pub const DEED_OF_PLACIDITY: u16 = 1851;
pub const HQ_PHUABO_ORGAN: u16 = 1852;
pub const SECOND_VIRTUE: u16 = 1853;
pub const DEED_OF_MODERATION: u16 = 1854;
pub const HQ_XZOMIT_ORGAN: u16 = 1855;
pub const THIRD_VIRTUE: u16 = 1856;
pub const DEED_OF_SENSIBILITY: u16 = 1870;
pub const HQ_HPEMDE_ORGAN: u16 = 1871;
pub const GHRAH_M_CHIP: u16 = 1872;
pub const HQ_EUVHI_ORGAN: u16 = 1899;
pub const HQ_AERN_ORGAN: u16 = 1900;
pub const VICE_OF_ANTIPATHY: u16 = 1901;
pub const VICE_OF_AVARICE: u16 = 1902;
pub const VICE_OF_ASPERSION: u16 = 1903;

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
pub const JAILER_OF_TEMPERANCE: u32 = 16_916_814;
pub const JAILER_OF_HOPE: u32 = 16_912_838;
pub const JAILER_OF_FAITH: u32 = 16_921_021;
/// The Garden's dragoon Ix'aern (`Ixaern_drg`; his Wynav are not carried).
pub const IXAERN_DRG: u32 = 16_921_022;
/// The two Jailers of Prudence.
pub const JAILER_OF_PRUDENCE: [u32; 2] = [16_912_846, 16_912_847];
pub const JAILER_OF_LOVE: u32 = 16_912_848;
pub const ABSOLUTE_VIRTUE: u32 = 16_912_876;

/// Every monster a ??? (or a fall) calls, in [`Session`] bit order.
pub const CALLED: [u32; 18] = [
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
    JAILER_OF_TEMPERANCE,
    JAILER_OF_HOPE,
    JAILER_OF_FAITH,
    IXAERN_DRG,
    JAILER_OF_PRUDENCE[0],
    JAILER_OF_PRUDENCE[1],
    JAILER_OF_LOVE,
    ABSOLUTE_VIRTUE,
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
    /// A monster the leader's fall may call (Absolute Virtue after Jailer
    /// of Love); while it stands the ??? answers nothing.
    pub then: Option<u32>,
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
pub const ALTARS: [Altar; 8] = [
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
        then: None,
    },
    Altar {
        zone: GARDEN,
        id: 16_921_027,
        at: [-260.0, 0.0, 45.0],
        needs: Needs::Items(&[(GHRAH_M_CHIP, 12)]),
        calls: &[JAILER_OF_FORTITUDE, KFGHRAH_WHM, KFGHRAH_BLM],
        leader_dismisses: true,
        then: None,
    },
    Altar {
        zone: GARDEN,
        id: 16_921_028,
        at: [-560.0, 5.0, 239.0],
        needs: Needs::Animosity,
        calls: &[IXAERN_DRK, QNAERN_DRK[0], QNAERN_DRK[1]],
        leader_dismisses: false,
        then: None,
    },
    Altar {
        zone: GRAND_PALACE,
        id: 16_916_819,
        at: [460.0, 0.0, 540.0],
        needs: Needs::Organs,
        calls: &[IXAERN_MNK, QNAERN_RDM, QNAERN_WHM],
        leader_dismisses: true,
        then: None,
    },
    Altar {
        zone: AL_TAIEU,
        id: 16_912_884,
        at: [-693.430, -1.696, -62.040],
        needs: Needs::Items(&[
            (FIRST_VIRTUE, 1),
            (DEED_OF_PLACIDITY, 1),
            (HQ_PHUABO_ORGAN, 1),
        ]),
        calls: &[JAILER_OF_HOPE],
        leader_dismisses: false,
        then: None,
    },
    Altar {
        zone: AL_TAIEU,
        id: 16_912_886,
        at: [706.881, -1.037, 22.059],
        needs: Needs::Items(&[
            (THIRD_VIRTUE, 1),
            (DEED_OF_SENSIBILITY, 1),
            (HQ_HPEMDE_ORGAN, 1),
        ]),
        calls: &JAILER_OF_PRUDENCE,
        leader_dismisses: false,
        then: None,
    },
    Altar {
        zone: AL_TAIEU,
        id: 16_912_887,
        at: [431.522, -0.912, -603.503],
        needs: Needs::Items(&[(FOURTH_VIRTUE, 1), (FIFTH_VIRTUE, 1), (SIXTH_VIRTUE, 1)]),
        calls: &[JAILER_OF_LOVE],
        leader_dismisses: false,
        then: Some(ABSOLUTE_VIRTUE),
    },
    Altar {
        zone: GARDEN,
        id: 16_921_029,
        at: [-580.0, 0.0, -645.0],
        needs: Needs::Items(&[(HQ_EUVHI_ORGAN, 1)]),
        calls: &[JAILER_OF_FAITH],
        leader_dismisses: false,
        then: None,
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

/// The five still Eo'zdei of the palace one of which holds Jailer of
/// Temperance (LandSandBoat's `JAILER_OF_TEMPERANCE_PH`: the first five
/// `Eozdei_Still`).
pub const TEMPERANCE_PLACEHOLDERS: [u32; 5] =
    [16_916_489, 16_916_508, 16_916_525, 16_916_541, 16_916_560];
/// Fifteen minutes (60 Hz ticks): how long a drawn placeholder holds him,
/// and how long after his fall he cannot come.
pub const TEMPERANCE_TICKS: u64 = 15 * 60 * 60;

/// The first Aw'aern of each of the four groups that hold the dragoon
/// Ix'aern (LandSandBoat's `AWAERN_DRG_GROUPS`); the first three of each
/// may be drawn.
pub const DRG_GROUPS: [u32; 4] = [16_920_777, 16_920_781, 16_920_785, 16_920_789];
/// Where he comes, by group (LandSandBoat's spots, server frame).
pub const DRG_SPOTS: [[f32; 3]; 4] = [
    [-520.0, 5.0, -520.0],
    [-520.0, 5.0, -359.0],
    [-319.0, 5.0, -359.0],
    [-319.0, 5.0, -520.0],
];

/// The Garden's Ix'aern's reraise: nine falls in ten raise him (LandSandBoat
/// draws 1 to 10 and raises him below 10), at full HP, 9 seconds later.
/// LandSandBoat sets no limit; ENGINE-AUTHORED: the rule's most, 99.
pub const IXAERN_DRK_RERAISE: crate::monster_reraise::Reraise = crate::monster_reraise::Reraise {
    times: crate::monster_reraise::MAX_TIMES,
    chance: 90,
    hp: 100,
    seconds: 9,
};

/// The reraise rule of called monster `monster` (the Garden's Ix'aern).
pub fn reraise(monster: u32) -> Option<crate::monster_reraise::Reraise> {
    (monster == IXAERN_DRK).then_some(IXAERN_DRK_RERAISE)
}

/// Jailer of Love's fall calls Absolute Virtue one time in this many.
pub const VIRTUE_ODDS: u64 = 4;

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

/// The drop list template of a called monster whose name another shares in
/// its zone (the Garden's two Ix'aern): LandSandBoat's template.
pub fn template(monster: u32) -> Option<&'static str> {
    (monster == IXAERN_DRG).then_some("Ixaern_drg")
}

/// The Aw'aern that may hold the dragoon Ix'aern, in draw order.
fn drg_placeholders() -> impl Iterator<Item = u32> {
    DRG_GROUPS.into_iter().flat_map(|g| g..g + 3)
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
/// called monsters, the animosity and the placeholders' draws).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// Bits in [`CALLED`] order: called and not yet defeated.
    called: u32,
    /// The tick the character's animosity ends (0: none).
    animosity: u64,
    /// The organs handed over for the palace's Ix'aern standing now.
    organs: u8,
    /// Jailer of Temperance's drawn placeholder (1 to 5; 0: none drawn) and
    /// the tick its turn ends.
    temperance_pick: u8,
    temperance_until: u64,
    /// The tick before which he cannot come again (fifteen minutes after
    /// his fall).
    temperance_back: u64,
    /// The placeholder he came from.
    temperance_from: u32,
    /// The dragoon Ix'aern's drawn placeholder (1 to 12; 0: none drawn) and
    /// the group he came at.
    drg_pick: u8,
    drg_group: u8,
}

fn bit(monster: u32) -> Option<u32> {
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
    /// An arrival sends every called monster away, ends the animosity and
    /// forgets the placeholders' draws.
    pub fn arrive(&mut self) {
        *self = Self::default();
    }
    /// Examining ??? `id` of `zone` at tick `now`; `held` counts an item
    /// the character holds. The session records a call.
    pub fn examine(&mut self, zone: u16, id: u32, held: impl Fn(u16) -> u16, now: u64) -> Examined {
        let Some(altar) = altar(zone, id) else {
            return Examined::Nothing;
        };
        if altar.calls.iter().chain(&altar.then).any(|m| self.up(*m)) {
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
    /// A field monster `monster` of `zone` fell at tick `now` (uniform draw
    /// `draw`): when it held Jailer of Temperance or the dragoon Ix'aern,
    /// he is called (returned). A placeholder is drawn when none is (or,
    /// for Jailer of Temperance, when the drawn one's fifteen minutes are
    /// over), from the same draw.
    pub fn rose(&mut self, zone: u16, monster: u32, now: u64, draw: u64) -> Option<u32> {
        match zone {
            GRAND_PALACE if TEMPERANCE_PLACEHOLDERS.contains(&monster) => {
                if self.up(JAILER_OF_TEMPERANCE) {
                    return None;
                }
                if self.temperance_pick == 0 || now >= self.temperance_until {
                    self.temperance_pick = (draw % TEMPERANCE_PLACEHOLDERS.len() as u64) as u8 + 1;
                    self.temperance_until = now + TEMPERANCE_TICKS;
                }
                let held = TEMPERANCE_PLACEHOLDERS[usize::from(self.temperance_pick - 1)];
                if held != monster || now < self.temperance_back {
                    return None;
                }
                self.temperance_from = monster;
                self.called |= bit(JAILER_OF_TEMPERANCE)?;
                Some(JAILER_OF_TEMPERANCE)
            }
            GARDEN if drg_placeholders().any(|p| p == monster) => {
                if self.up(IXAERN_DRG) {
                    return None;
                }
                if self.drg_pick == 0 {
                    self.drg_pick = (draw % 12) as u8 + 1;
                }
                let index = drg_placeholders().position(|p| p == monster)?;
                if index + 1 != usize::from(self.drg_pick) {
                    return None;
                }
                self.drg_pick = 0;
                self.drg_group = (index / 3) as u8;
                self.called |= bit(IXAERN_DRG)?;
                Some(IXAERN_DRG)
            }
            _ => None,
        }
    }
    /// Where a monster a fall called stands (engine frame): Jailer of
    /// Temperance at his placeholder's spot, the dragoon Ix'aern at his
    /// group's; `None` for the others (their quest spawn rows).
    pub fn spot(self, monster: u32) -> Option<Vec3> {
        match monster {
            JAILER_OF_TEMPERANCE => {
                crate::field_spawns::spawn(self.temperance_from).map(|s| s.home)
            }
            IXAERN_DRG => {
                let [x, y, z] = DRG_SPOTS[usize::from(self.drg_group)];
                Some(Vec3::new(x, -y, z))
            }
            _ => None,
        }
    }
    /// Whether `monster`'s fall pays nothing: the first Jailer of Prudence
    /// to fall while the other stands (LandSandBoat gives him no drops).
    pub fn withholds(self, monster: u32) -> bool {
        JAILER_OF_PRUDENCE.contains(&monster)
            && JAILER_OF_PRUDENCE
                .iter()
                .any(|m| *m != monster && self.up(*m))
    }
    /// A defeated monster at tick `now` (uniform draw `draw`): no longer
    /// called (a leader that sends the others away sends them; Jailer of
    /// Love's fall calls Absolute Virtue one time in [`VIRTUE_ODDS`];
    /// Jailer of Temperance cannot come for fifteen minutes). Returns the
    /// organs handed over when it is the palace's Ix'aern (its Deed's
    /// chance), else `None`.
    pub fn defeated(&mut self, monster: u32, now: u64, draw: u64) -> Option<u8> {
        let b = bit(monster)?;
        if self.called & b == 0 {
            return None;
        }
        self.called &= !b;
        if monster == JAILER_OF_TEMPERANCE {
            self.temperance_back = now + TEMPERANCE_TICKS;
            self.temperance_pick = 0;
        }
        let altar = altar_of(monster);
        if let Some(altar) = altar {
            if altar.leader() == monster && altar.leader_dismisses {
                for m in altar.calls {
                    self.forget(*m);
                }
            }
            if let Some(then) = altar.then {
                if altar.leader() == monster && draw.is_multiple_of(VIRTUE_ODDS) {
                    self.called |= bit(then).unwrap_or(0);
                }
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
                // Beside its ??? (engine frame; Jailer of Love at his own
                // row, where LandSandBoat spawns him).
                assert!(s.at.distance(a.spot()) < 10., "{} {:?}", s.name, s.at);
                assert_eq!(s.level(), 75, "{}", s.name);
            }
            assert_eq!(a.id >> 12, 0x0100_0000 >> 12 | u32::from(a.zone));
            assert!(altar_of(a.leader()) == Some(&a));
        }
        // The monsters a fall calls are quest spawns of their zones too.
        for (m, zone) in [
            (JAILER_OF_TEMPERANCE, GRAND_PALACE),
            (IXAERN_DRG, GARDEN),
            (ABSOLUTE_VIRTUE, AL_TAIEU),
        ] {
            let s = spawn(m).unwrap();
            assert_eq!((s.caller, s.zone, s.level()), (Caller::Sea, zone, 75));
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
                "Qn'aern",
                "Jailer of Temperance",
                "Jailer of Hope",
                "Jailer of Faith",
                "Ix'aern",
                "Jailer of Prudence",
                "Jailer of Prudence",
                "Jailer of Love",
                "Absolute Virtue"
            ]
        );
        assert_eq!(spawn(JAILER_OF_JUSTICE).unwrap().model, 529);
        assert_eq!(spawn(JAILER_OF_FORTITUDE).unwrap().model, 1169);
        // Their looks: Jailer of Hope the Phuabo's, Prudence the
        // Qn'hpemde's, Love the Yovra's, Faith the Euvhi's, Temperance his
        // own Zdei, the dragoon Ix'aern and Absolute Virtue their own Aern.
        for (m, model) in [
            (JAILER_OF_HOPE, 1154),
            (JAILER_OF_PRUDENCE[0], 1152),
            (JAILER_OF_LOVE, 1148),
            (JAILER_OF_FAITH, 526),
            (JAILER_OF_TEMPERANCE, 1158),
            (IXAERN_DRG, 1376),
            (ABSOLUTE_VIRTUE, 1378),
        ] {
            assert_eq!(spawn(m).unwrap().model, model, "{m}");
        }
        // The Aw'aern that stir the Garden's ??? are field spawns.
        for id in ANIMOSITY_GROUP {
            let s = crate::field_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (GARDEN, "Aw'aern"));
            assert!(s.home.distance(ALTARS[2].spot()) < 30., "{id}");
        }
        // So are the Eo'zdei and Aw'aern that hold Jailer of Temperance and
        // the dragoon Ix'aern, the Aw'aern each near its group's spot.
        for id in TEMPERANCE_PLACEHOLDERS {
            let s = crate::field_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (GRAND_PALACE, "Eo'zdei"));
        }
        for (i, id) in drg_placeholders().enumerate() {
            let s = crate::field_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (GARDEN, "Aw'aern"));
            let [x, y, z] = DRG_SPOTS[i / 3];
            assert!(s.home.distance(Vec3::new(x, -y, z)) < 30., "{id}");
        }
        assert_eq!(drg_placeholders().count(), 12);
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
            FIRST_VIRTUE,
            THIRD_VIRTUE,
            FIFTH_VIRTUE,
            SIXTH_VIRTUE,
            HQ_PHUABO_ORGAN,
            HQ_HPEMDE_ORGAN,
            HQ_EUVHI_ORGAN,
            DEED_OF_SENSIBILITY,
            VICE_OF_ASPERSION,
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
        assert_eq!(gives(34, "Jailer_of_Temperance", FIRST_VIRTUE), Some(1000));
        assert_eq!(gives(33, "Jailer_of_Hope", FIFTH_VIRTUE), Some(1000));
        assert_eq!(gives(35, "Jailer_of_Faith", THIRD_VIRTUE), Some(1000));
        assert_eq!(gives(35, "Ixaern_drg", DEED_OF_SENSIBILITY), Some(1000));
        assert_eq!(gives(35, "Ixaern_drg", VICE_OF_ASPERSION), Some(1000));
        assert_eq!(gives(33, "Jailer_of_Prudence", SIXTH_VIRTUE), Some(1000));
        assert_eq!(gives(33, "Omphuabo", HQ_PHUABO_ORGAN), Some(10));
        assert_eq!(gives(33, "Ulphuabo", HQ_PHUABO_ORGAN), Some(50));
        assert_eq!(gives(33, "Omhpemde", HQ_HPEMDE_ORGAN), Some(100));
        assert_eq!(gives(35, "Aweuvhi", HQ_EUVHI_ORGAN), Some(50));
        assert!(!rolls(33, "Absolute_Virtue").is_empty());
        assert!(!rolls(33, "Jailer_of_Love").is_empty());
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
        assert_eq!(s.defeated(JAILER_OF_JUSTICE, 0, 1), None);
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
        s.defeated(KFGHRAH_WHM, 0, 1);
        assert_eq!(s.examine(GARDEN, qm, &twelve, 0), Examined::Nothing);
        s.defeated(JAILER_OF_FORTITUDE, 0, 1);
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
        s.defeated(IXAERN_DRK, 0, 1);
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
            assert_eq!(s.defeated(IXAERN_MNK, 0, 1), Some(called as u8));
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
    fn the_placed_markers_are_the_eight_altars() {
        assert_eq!(markers(AL_TAIEU).count(), 4);
        assert_eq!(markers(GRAND_PALACE).count(), 1);
        assert_eq!(markers(GARDEN).count(), 3);
        assert!(actor(GARDEN, ALTARS[2].id));
        assert!(!actor(AL_TAIEU, ALTARS[2].id));
        // The ??? of Hope (16912884), Prudence (16912886), Love (16912887)
        // and Faith (16921029).
        for id in [16_912_884, 16_912_886, 16_912_887] {
            assert!(actor(AL_TAIEU, id));
        }
        assert!(actor(GARDEN, 16_921_029));
        assert_eq!(template(IXAERN_DRG), Some("Ixaern_drg"));
        assert_eq!(template(IXAERN_DRK), None);
    }

    #[test]
    fn hope_prudence_love_and_faith_take_their_items() {
        let mut s = Session::default();
        let hope = ALTARS[4];
        let two = holding(&[(FIRST_VIRTUE, 1), (DEED_OF_PLACIDITY, 1)]);
        assert_eq!(s.examine(AL_TAIEU, hope.id, &two, 0), Examined::Nothing);
        let all = holding(&[
            (FIRST_VIRTUE, 1),
            (DEED_OF_PLACIDITY, 1),
            (HQ_PHUABO_ORGAN, 1),
        ]);
        assert_eq!(s.examine(AL_TAIEU, hope.id, &all, 0).takes().len(), 3);
        assert!(s.up(JAILER_OF_HOPE));
        // Prudence: both Jailers.
        let prudence = holding(&[
            (THIRD_VIRTUE, 1),
            (DEED_OF_SENSIBILITY, 1),
            (HQ_HPEMDE_ORGAN, 1),
        ]);
        let e = s.examine(AL_TAIEU, ALTARS[5].id, &prudence, 0);
        assert_eq!(e.takes().len(), 3);
        assert!(JAILER_OF_PRUDENCE.iter().all(|m| s.up(*m)));
        // Faith: one high-quality Euvhi organ.
        let e = s.examine(GARDEN, ALTARS[7].id, holding(&[(HQ_EUVHI_ORGAN, 1)]), 0);
        assert_eq!(e.takes(), [(HQ_EUVHI_ORGAN, 1)]);
        assert!(s.up(JAILER_OF_FAITH));
        // Love: the three Virtues.
        let virtues = holding(&[(FOURTH_VIRTUE, 1), (FIFTH_VIRTUE, 1), (SIXTH_VIRTUE, 1)]);
        assert_eq!(
            s.examine(AL_TAIEU, ALTARS[6].id, holding(&[(FOURTH_VIRTUE, 1)]), 0),
            Examined::Nothing
        );
        assert_eq!(
            s.examine(AL_TAIEU, ALTARS[6].id, &virtues, 0).takes().len(),
            3
        );
        assert!(s.up(JAILER_OF_LOVE));
    }

    #[test]
    fn only_the_second_jailer_of_prudence_to_fall_drops() {
        let mut s = Session::default();
        let items = holding(&[
            (THIRD_VIRTUE, 1),
            (DEED_OF_SENSIBILITY, 1),
            (HQ_HPEMDE_ORGAN, 1),
        ]);
        s.examine(AL_TAIEU, ALTARS[5].id, &items, 0);
        let [a, b] = JAILER_OF_PRUDENCE;
        assert!(s.withholds(b));
        assert!(s.withholds(a));
        s.defeated(b, 0, 1);
        assert!(!s.withholds(a));
        assert!(!s.withholds(JAILER_OF_LOVE));
    }

    #[test]
    fn jailer_of_loves_fall_calls_absolute_virtue_one_time_in_four() {
        let virtues = holding(&[(FOURTH_VIRTUE, 1), (FIFTH_VIRTUE, 1), (SIXTH_VIRTUE, 1)]);
        let mut came = 0;
        for draw in 0..400u64 {
            let mut s = Session::default();
            assert!(matches!(
                s.examine(AL_TAIEU, ALTARS[6].id, &virtues, 0),
                Examined::Calls { .. }
            ));
            s.defeated(JAILER_OF_LOVE, 0, draw);
            if s.up(ABSOLUTE_VIRTUE) {
                came += 1;
                // While he stands the ??? answers nothing.
                assert_eq!(
                    s.examine(AL_TAIEU, ALTARS[6].id, &virtues, 0),
                    Examined::Nothing
                );
                s.defeated(ABSOLUTE_VIRTUE, 0, 0);
                assert!(!s.up(ABSOLUTE_VIRTUE));
            }
        }
        assert_eq!(came, 100);
    }

    #[test]
    fn a_drawn_eozdei_holds_jailer_of_temperance_for_fifteen_minutes() {
        let mut s = Session::default();
        // The first fall draws the placeholder: the third.
        let third = TEMPERANCE_PLACEHOLDERS[2];
        assert_eq!(
            s.rose(GRAND_PALACE, TEMPERANCE_PLACEHOLDERS[0], 10, 2),
            None
        );
        // Another Eo'zdei or another zone does nothing.
        assert_eq!(s.rose(GRAND_PALACE, 16_916_490, 20, 0), None);
        assert_eq!(s.rose(GARDEN, third, 20, 0), None);
        // Within its fifteen minutes the draw holds.
        assert_eq!(
            s.rose(GRAND_PALACE, third, 20, 0),
            Some(JAILER_OF_TEMPERANCE)
        );
        assert!(s.up(JAILER_OF_TEMPERANCE));
        let at = s.spot(JAILER_OF_TEMPERANCE).unwrap();
        assert!(at.distance(crate::field_spawns::spawn(third).unwrap().home) < 0.01);
        // While he stands no placeholder calls him.
        assert_eq!(s.rose(GRAND_PALACE, third, 30, 2), None);
        s.defeated(JAILER_OF_TEMPERANCE, 100, 0);
        // For fifteen minutes after his fall he cannot come.
        assert_eq!(s.rose(GRAND_PALACE, third, 200, 2), None);
        assert_eq!(
            s.rose(GRAND_PALACE, third, 100 + TEMPERANCE_TICKS, 2),
            Some(JAILER_OF_TEMPERANCE)
        );
        s.defeated(JAILER_OF_TEMPERANCE, 200 + TEMPERANCE_TICKS, 0);
        // A draw past its fifteen minutes is drawn anew.
        let now = 300 + 2 * TEMPERANCE_TICKS;
        assert_eq!(s.rose(GRAND_PALACE, third, now, 0), None);
        assert_eq!(
            s.rose(GRAND_PALACE, TEMPERANCE_PLACEHOLDERS[0], now + 1, 3),
            Some(JAILER_OF_TEMPERANCE)
        );
    }

    #[test]
    fn a_drawn_awaern_holds_the_dragoon_ixaern_at_its_groups_spot() {
        let mut s = Session::default();
        let all: Vec<u32> = drg_placeholders().collect();
        // The first fall draws the eighth (the third group's second).
        assert_eq!(s.rose(GARDEN, all[0], 0, 7), None);
        // The fourth of a group never holds him.
        assert_eq!(s.rose(GARDEN, DRG_GROUPS[2] + 3, 0, 0), None);
        assert_eq!(s.rose(GARDEN, all[7], 0, 0), Some(IXAERN_DRG));
        let [x, y, z] = DRG_SPOTS[2];
        assert_eq!(s.spot(IXAERN_DRG), Some(Vec3::new(x, -y, z)));
        // While he stands none calls him; his fall draws anew.
        assert_eq!(s.rose(GARDEN, all[7], 0, 7), None);
        s.defeated(IXAERN_DRG, 0, 0);
        assert_eq!(s.rose(GARDEN, all[3], 0, 3), Some(IXAERN_DRG));
        assert_eq!(s.spot(IXAERN_DRG), Some(Vec3::new(-520., -5., -359.)));
        s.arrive();
        assert_eq!(s, Session::default());
    }
}
