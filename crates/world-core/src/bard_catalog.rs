//! Gated Bard candidate dictionary: native metadata plus qualified target policy.
//!
//! This module grants no casting, job access, scroll, resource or live effect.
//! See docs/BARD_CENSUS.md and docs/BARD_WAVE_E_CONTRACT.md for provenance,
//! unresolved era evidence and the separate runtime/admission obligations.
use std::collections::BTreeSet;

/// Frozen prospective BKN1 ordering. Future songs need a versioned extension.
const CENSUS: [(u16, u8); 78] = [
    (368, 7),
    (369, 17),
    (370, 37),
    (371, 47),
    (372, 57),
    (373, 67),
    (376, 27),
    (378, 5),
    (379, 15),
    (380, 35),
    (381, 45),
    (382, 65),
    (386, 25),
    (387, 55),
    (389, 1),
    (390, 21),
    (391, 41),
    (392, 61),
    (394, 3),
    (395, 23),
    (396, 43),
    (397, 63),
    (399, 11),
    (400, 51),
    (401, 31),
    (402, 71),
    (403, 13),
    (404, 53),
    (405, 33),
    (406, 9),
    (408, 56),
    (409, 19),
    (410, 69),
    (412, 54),
    (414, 73),
    (415, 49),
    (419, 29),
    (420, 60),
    (421, 39),
    (422, 59),
    (424, 34),
    (425, 32),
    (426, 30),
    (427, 28),
    (428, 26),
    (429, 24),
    (430, 22),
    (431, 74),
    (432, 72),
    (433, 70),
    (434, 68),
    (435, 66),
    (436, 64),
    (437, 62),
    (438, 44),
    (439, 46),
    (440, 42),
    (441, 38),
    (442, 48),
    (443, 40),
    (444, 36),
    (445, 50),
    (454, 20),
    (455, 22),
    (456, 18),
    (457, 14),
    (458, 24),
    (459, 16),
    (460, 10),
    (461, 12),
    (462, 33),
    (463, 16),
    (464, 71),
    (465, 73),
    (466, 75),
    (467, 37),
    (468, 75),
    (469, 75),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SongId(u16);

impl SongId {
    pub const ALL: [Self; 78] = dictionary();

    /// Accept only the complete candidate dictionary, never resource placeholders.
    pub fn new(native: u16) -> Option<Self> {
        Self::ALL
            .binary_search(&Self(native))
            .ok()
            .map(|i| Self::ALL[i])
    }
    pub const fn native(self) -> u16 {
        self.0
    }
    pub fn index(self) -> usize {
        Self::ALL
            .binary_search(&self)
            .expect("closed Bard song dictionary")
    }
}

const fn dictionary() -> [SongId; 78] {
    let mut values = [SongId(0); 78];
    let mut i = 0;
    while i < values.len() {
        values[i] = SongId(CENSUS[i].0);
        i += 1;
    }
    values
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    Requiem,
    Lullaby,
    Paeon,
    Ballad,
    Minne,
    Minuet,
    Madrigal,
    Prelude,
    Mambo,
    AilmentResistance,
    March,
    Elegy,
    Etude,
    Carol,
    Threnody,
    Finale,
    Hymnus,
    Mazurka,
    Virelai,
    Sirvente,
    Dirge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetKind {
    PartyArea,
    FriendlySingle,
    EnemySingle,
    EnemyArea,
}

/// A casting accuracy element, or a separately named elemental payload.
/// These variants are not existing status/Spell ordinals or a saved dictionary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Element {
    Fire,
    Ice,
    Wind,
    Earth,
    Lightning,
    Water,
    Light,
    Dark,
}
impl Element {
    pub const ALL: [Self; 8] = [
        Self::Fire,
        Self::Ice,
        Self::Wind,
        Self::Earth,
        Self::Lightning,
        Self::Water,
        Self::Light,
        Self::Dark,
    ];
}

/// Only the actual eight candidate resistance songs' seven named ailments.
/// Quarantined Hum/Fugue add neither Paralyze nor Slow payloads here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ailment {
    Sleep,
    Poison,
    Blind,
    Silence,
    Petrify,
    Curse,
    Bind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeritSong {
    FoeSirvente,
    AdventurersDirge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Learning {
    Scroll,
    Merit(MeritSong),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentKind {
    Wind,
    String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub id: SongId,
    pub level: u8,
    pub name: &'static str,
    pub family: Family,
    pub tier: u8,
    pub target: TargetKind,
    pub cast_element: Element,
    pub affected_element: Option<Element>,
    pub ailment: Option<Ailment>,
    pub learning: Learning,
}

// Fields stay explicit: the casting element does not name Carol/Threnody's
// affected element, and a resource's target mask alone does not establish AoE.
macro_rules! song {
    ($id:literal, $level:literal, $name:literal, $family:ident, $tier:literal,
     $target:ident, $cast:ident, $affected:expr, $ailment:expr, $learning:expr) => {
        Definition {
            id: SongId($id),
            level: $level,
            name: $name,
            family: Family::$family,
            tier: $tier,
            target: TargetKind::$target,
            cast_element: Element::$cast,
            affected_element: $affected,
            ailment: $ailment,
            learning: $learning,
        }
    };
}

pub const SONGS: [Definition; 78] = [
    song!(
        368,
        7,
        "Foe Requiem",
        Requiem,
        1,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        369,
        17,
        "Foe Requiem II",
        Requiem,
        2,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        370,
        37,
        "Foe Requiem III",
        Requiem,
        3,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        371,
        47,
        "Foe Requiem IV",
        Requiem,
        4,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        372,
        57,
        "Foe Requiem V",
        Requiem,
        5,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        373,
        67,
        "Foe Requiem VI",
        Requiem,
        6,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        376,
        27,
        "Horde Lullaby",
        Lullaby,
        1,
        EnemyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        378,
        5,
        "Army's Paeon",
        Paeon,
        1,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        379,
        15,
        "Army's Paeon II",
        Paeon,
        2,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        380,
        35,
        "Army's Paeon III",
        Paeon,
        3,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        381,
        45,
        "Army's Paeon IV",
        Paeon,
        4,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        382,
        65,
        "Army's Paeon V",
        Paeon,
        5,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        386,
        25,
        "Mage's Ballad",
        Ballad,
        1,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        387,
        55,
        "Mage's Ballad II",
        Ballad,
        2,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        389,
        1,
        "Knight's Minne",
        Minne,
        1,
        PartyArea,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        390,
        21,
        "Knight's Minne II",
        Minne,
        2,
        PartyArea,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        391,
        41,
        "Knight's Minne III",
        Minne,
        3,
        PartyArea,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        392,
        61,
        "Knight's Minne IV",
        Minne,
        4,
        PartyArea,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        394,
        3,
        "Valor Minuet",
        Minuet,
        1,
        PartyArea,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        395,
        23,
        "Valor Minuet II",
        Minuet,
        2,
        PartyArea,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        396,
        43,
        "Valor Minuet III",
        Minuet,
        3,
        PartyArea,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        397,
        63,
        "Valor Minuet IV",
        Minuet,
        4,
        PartyArea,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        399,
        11,
        "Sword Madrigal",
        Madrigal,
        1,
        PartyArea,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        400,
        51,
        "Blade Madrigal",
        Madrigal,
        2,
        PartyArea,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        401,
        31,
        "Hunter's Prelude",
        Prelude,
        1,
        FriendlySingle,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        402,
        71,
        "Archer's Prelude",
        Prelude,
        2,
        FriendlySingle,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        403,
        13,
        "Sheepfoe Mambo",
        Mambo,
        1,
        PartyArea,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        404,
        53,
        "Dragonfoe Mambo",
        Mambo,
        2,
        PartyArea,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        405,
        33,
        "Fowl Aubade",
        AilmentResistance,
        1,
        PartyArea,
        Light,
        None,
        Some(Ailment::Sleep),
        Learning::Scroll
    ),
    song!(
        406,
        9,
        "Herb Pastoral",
        AilmentResistance,
        1,
        PartyArea,
        Lightning,
        None,
        Some(Ailment::Poison),
        Learning::Scroll
    ),
    song!(
        408,
        56,
        "Shining Fantasia",
        AilmentResistance,
        1,
        PartyArea,
        Light,
        None,
        Some(Ailment::Blind),
        Learning::Scroll
    ),
    song!(
        409,
        19,
        "Scop's Operetta",
        AilmentResistance,
        1,
        PartyArea,
        Ice,
        None,
        Some(Ailment::Silence),
        Learning::Scroll
    ),
    song!(
        410,
        69,
        "Puppet's Operetta",
        AilmentResistance,
        2,
        PartyArea,
        Ice,
        None,
        Some(Ailment::Silence),
        Learning::Scroll
    ),
    song!(
        412,
        54,
        "Gold Capriccio",
        AilmentResistance,
        1,
        PartyArea,
        Wind,
        None,
        Some(Ailment::Petrify),
        Learning::Scroll
    ),
    song!(
        414,
        73,
        "Warding Round",
        AilmentResistance,
        1,
        PartyArea,
        Light,
        None,
        Some(Ailment::Curse),
        Learning::Scroll
    ),
    song!(
        415,
        49,
        "Goblin Gavotte",
        AilmentResistance,
        1,
        PartyArea,
        Fire,
        None,
        Some(Ailment::Bind),
        Learning::Scroll
    ),
    song!(
        419,
        29,
        "Advancing March",
        March,
        1,
        PartyArea,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        420,
        60,
        "Victory March",
        March,
        2,
        PartyArea,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        421,
        39,
        "Battlefield Elegy",
        Elegy,
        1,
        EnemySingle,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        422,
        59,
        "Carnage Elegy",
        Elegy,
        2,
        EnemySingle,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        424,
        34,
        "Sinewy Etude",
        Etude,
        1,
        FriendlySingle,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        425,
        32,
        "Dextrous Etude",
        Etude,
        1,
        FriendlySingle,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        426,
        30,
        "Vivacious Etude",
        Etude,
        1,
        FriendlySingle,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        427,
        28,
        "Quick Etude",
        Etude,
        1,
        FriendlySingle,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        428,
        26,
        "Learned Etude",
        Etude,
        1,
        FriendlySingle,
        Ice,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        429,
        24,
        "Spirited Etude",
        Etude,
        1,
        FriendlySingle,
        Water,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        430,
        22,
        "Enchanting Etude",
        Etude,
        1,
        FriendlySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        431,
        74,
        "Herculean Etude",
        Etude,
        2,
        FriendlySingle,
        Fire,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        432,
        72,
        "Uncanny Etude",
        Etude,
        2,
        FriendlySingle,
        Lightning,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        433,
        70,
        "Vital Etude",
        Etude,
        2,
        FriendlySingle,
        Earth,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        434,
        68,
        "Swift Etude",
        Etude,
        2,
        FriendlySingle,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        435,
        66,
        "Sage Etude",
        Etude,
        2,
        FriendlySingle,
        Ice,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        436,
        64,
        "Logical Etude",
        Etude,
        2,
        FriendlySingle,
        Water,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        437,
        62,
        "Bewitching Etude",
        Etude,
        2,
        FriendlySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        438,
        44,
        "Fire Carol",
        Carol,
        1,
        PartyArea,
        Water,
        Some(Element::Fire),
        None,
        Learning::Scroll
    ),
    song!(
        439,
        46,
        "Ice Carol",
        Carol,
        1,
        PartyArea,
        Fire,
        Some(Element::Ice),
        None,
        Learning::Scroll
    ),
    song!(
        440,
        42,
        "Wind Carol",
        Carol,
        1,
        PartyArea,
        Ice,
        Some(Element::Wind),
        None,
        Learning::Scroll
    ),
    song!(
        441,
        38,
        "Earth Carol",
        Carol,
        1,
        PartyArea,
        Wind,
        Some(Element::Earth),
        None,
        Learning::Scroll
    ),
    song!(
        442,
        48,
        "Lightning Carol",
        Carol,
        1,
        PartyArea,
        Earth,
        Some(Element::Lightning),
        None,
        Learning::Scroll
    ),
    song!(
        443,
        40,
        "Water Carol",
        Carol,
        1,
        PartyArea,
        Lightning,
        Some(Element::Water),
        None,
        Learning::Scroll
    ),
    song!(
        444,
        36,
        "Light Carol",
        Carol,
        1,
        PartyArea,
        Dark,
        Some(Element::Light),
        None,
        Learning::Scroll
    ),
    song!(
        445,
        50,
        "Dark Carol",
        Carol,
        1,
        PartyArea,
        Light,
        Some(Element::Dark),
        None,
        Learning::Scroll
    ),
    song!(
        454,
        20,
        "Fire Threnody",
        Threnody,
        1,
        EnemySingle,
        Water,
        Some(Element::Fire),
        None,
        Learning::Scroll
    ),
    song!(
        455,
        22,
        "Ice Threnody",
        Threnody,
        1,
        EnemySingle,
        Fire,
        Some(Element::Ice),
        None,
        Learning::Scroll
    ),
    song!(
        456,
        18,
        "Wind Threnody",
        Threnody,
        1,
        EnemySingle,
        Ice,
        Some(Element::Wind),
        None,
        Learning::Scroll
    ),
    song!(
        457,
        14,
        "Earth Threnody",
        Threnody,
        1,
        EnemySingle,
        Wind,
        Some(Element::Earth),
        None,
        Learning::Scroll
    ),
    song!(
        458,
        24,
        "Ltng. Threnody",
        Threnody,
        1,
        EnemySingle,
        Earth,
        Some(Element::Lightning),
        None,
        Learning::Scroll
    ),
    song!(
        459,
        16,
        "Water Threnody",
        Threnody,
        1,
        EnemySingle,
        Lightning,
        Some(Element::Water),
        None,
        Learning::Scroll
    ),
    song!(
        460,
        10,
        "Light Threnody",
        Threnody,
        1,
        EnemySingle,
        Dark,
        Some(Element::Light),
        None,
        Learning::Scroll
    ),
    song!(
        461,
        12,
        "Dark Threnody",
        Threnody,
        1,
        EnemySingle,
        Light,
        Some(Element::Dark),
        None,
        Learning::Scroll
    ),
    song!(
        462,
        33,
        "Magic Finale",
        Finale,
        1,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        463,
        16,
        "Foe Lullaby",
        Lullaby,
        1,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        464,
        71,
        "Goddess's Hymnus",
        Hymnus,
        1,
        PartyArea,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        465,
        73,
        "Chocobo Mazurka",
        Mazurka,
        2,
        PartyArea,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        466,
        75,
        "Maiden's Virelai",
        Virelai,
        1,
        EnemySingle,
        Light,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        467,
        37,
        "Raptor Mazurka",
        Mazurka,
        1,
        PartyArea,
        Wind,
        None,
        None,
        Learning::Scroll
    ),
    song!(
        468,
        75,
        "Foe Sirvente",
        Sirvente,
        1,
        FriendlySingle,
        Light,
        None,
        None,
        Learning::Merit(MeritSong::FoeSirvente)
    ),
    song!(
        469,
        75,
        "Adventurer's Dirge",
        Dirge,
        1,
        FriendlySingle,
        Light,
        None,
        None,
        Learning::Merit(MeritSong::AdventurersDirge)
    ),
];

pub fn definition(id: SongId) -> &'static Definition {
    &SONGS[id.index()]
}

pub fn validate_definition() -> Result<(), String> {
    let mut names = BTreeSet::new();
    let mut carols = BTreeSet::new();
    let mut threnodies = BTreeSet::new();
    let mut ordinary = 0;
    let mut merit = 0;
    for (index, row) in SONGS.iter().enumerate() {
        if (row.id.native(), row.level) != CENSUS[index]
            || row.id != SongId::ALL[index]
            || row.id.index() != index
            || !(1..=75).contains(&row.level)
            || row.name.is_empty()
            || !row.name.is_ascii()
            || !names.insert(row.name)
            || row.tier == 0
            || row.cast_element != casting_element(row.id.native())
        {
            return Err("Bard candidate dictionary/order/level/name differs".into());
        }
        let expected = semantics(row.id.native());
        if (
            row.family,
            row.tier,
            row.target,
            row.affected_element,
            row.ailment,
        ) != expected
        {
            return Err(format!(
                "Bard song {} has inconsistent family/payload",
                row.id.native()
            ));
        }
        match row.learning {
            Learning::Scroll if row.id.native() < 468 => ordinary += 1,
            Learning::Merit(MeritSong::FoeSirvente) if row.id.native() == 468 => merit += 1,
            Learning::Merit(MeritSong::AdventurersDirge) if row.id.native() == 469 => merit += 1,
            _ => return Err("Bard merit song cannot use scroll learning".into()),
        }
        if row.family == Family::Carol {
            carols.insert(row.affected_element.unwrap());
        }
        if row.family == Family::Threnody {
            threnodies.insert(row.affected_element.unwrap());
        }
    }
    let all = Element::ALL.into_iter().collect::<BTreeSet<_>>();
    if ordinary != 76 || merit != 2 || carols != all || threnodies != all {
        return Err("Bard ordinary/merit/eight-element census differs".into());
    }
    Ok(())
}

// Independent structural constraints prevent family/target/payload drift. These
// are dictionary validation only: they neither resolve nor grant any effect.
type Semantics = (Family, u8, TargetKind, Option<Element>, Option<Ailment>);

fn semantics(native: u16) -> Semantics {
    use Family::*;
    use TargetKind::*;
    let (family, tier, target) = match native {
        368..=373 => (Requiem, (native - 367) as u8, EnemySingle),
        376 => (Lullaby, 1, EnemyArea),
        378..=382 => (Paeon, (native - 377) as u8, PartyArea),
        386..=387 => (Ballad, (native - 385) as u8, PartyArea),
        389..=392 => (Minne, (native - 388) as u8, PartyArea),
        394..=397 => (Minuet, (native - 393) as u8, PartyArea),
        399..=400 => (Madrigal, (native - 398) as u8, PartyArea),
        401..=402 => (Prelude, (native - 400) as u8, FriendlySingle),
        403..=404 => (Mambo, (native - 402) as u8, PartyArea),
        405 | 406 | 408 | 409 | 412 | 414 | 415 => (AilmentResistance, 1, PartyArea),
        410 => (AilmentResistance, 2, PartyArea),
        419..=420 => (March, (native - 418) as u8, PartyArea),
        421..=422 => (Elegy, (native - 420) as u8, EnemySingle),
        424..=430 => (Etude, 1, FriendlySingle),
        431..=437 => (Etude, 2, FriendlySingle),
        438..=445 => (Carol, 1, PartyArea),
        454..=461 => (Threnody, 1, EnemySingle),
        462 => (Finale, 1, EnemySingle),
        463 => (Lullaby, 1, EnemySingle),
        464 => (Hymnus, 1, PartyArea),
        465 => (Mazurka, 2, PartyArea),
        466 => (Virelai, 1, EnemySingle),
        467 => (Mazurka, 1, PartyArea),
        468 => (Sirvente, 1, FriendlySingle),
        469 => (Dirge, 1, FriendlySingle),
        _ => unreachable!("closed candidate dictionary"),
    };
    let affected = match native {
        438..=445 => Some(Element::ALL[usize::from(native - 438)]),
        454..=461 => Some(Element::ALL[usize::from(native - 454)]),
        _ => None,
    };
    let ailment = match native {
        405 => Some(Ailment::Sleep),
        406 => Some(Ailment::Poison),
        408 => Some(Ailment::Blind),
        409 | 410 => Some(Ailment::Silence),
        412 => Some(Ailment::Petrify),
        414 => Some(Ailment::Curse),
        415 => Some(Ailment::Bind),
        _ => None,
    };
    (family, tier, target, affected, ailment)
}

fn casting_element(native: u16) -> Element {
    match native {
        394..=397 | 415 | 424 | 431 | 439 | 455 => Element::Fire,
        409 | 410 | 428 | 435 | 440 | 456 => Element::Ice,
        403 | 404 | 412 | 427 | 434 | 441 | 457 | 465 | 467 => Element::Wind,
        389..=392 | 421 | 422 | 426 | 433 | 442 | 458 => Element::Earth,
        399..=402 | 406 | 419 | 420 | 425 | 432 | 443 | 459 => Element::Lightning,
        429 | 436 | 438 | 454 => Element::Water,
        444 | 460 => Element::Dark,
        368..=373
        | 376
        | 378..=382
        | 386
        | 387
        | 405
        | 408
        | 414
        | 430
        | 437
        | 445
        | 461..=464
        | 466
        | 468
        | 469 => Element::Light,
        _ => unreachable!("closed candidate dictionary"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bard_catalog_closed_dictionary_rejects_placeholders_later_and_unknown_rows() {
        validate_definition().unwrap();
        for native in [
            0,
            367,
            374,
            375,
            377,
            383,
            384,
            385,
            388,
            393,
            398,
            407,
            411,
            413,
            416,
            417,
            418,
            423,
            446,
            453,
            470,
            u16::MAX,
        ] {
            assert_eq!(SongId::new(native), None, "resource/later ID {native}");
        }
        for (index, id) in SongId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), index);
            assert_eq!(SongId::new(id.native()), Some(id));
            assert_eq!(definition(id).id, id);
        }
        assert_eq!(SongId::ALL[76].native(), 468);
        assert_eq!(SongId::ALL[77].native(), 469);
    }

    #[test]
    fn bard_catalog_casting_elements_are_distinct_from_named_resistance_payloads() {
        let fire_carol = definition(SongId::new(438).unwrap());
        let fire_threnody = definition(SongId::new(454).unwrap());
        for row in [fire_carol, fire_threnody] {
            assert_eq!(row.cast_element, Element::Water);
            assert_eq!(row.affected_element, Some(Element::Fire));
        }
        let dark_carol = definition(SongId::new(445).unwrap());
        assert_eq!(dark_carol.cast_element, Element::Light);
        assert_eq!(dark_carol.affected_element, Some(Element::Dark));
        assert_eq!(
            definition(SongId::new(405).unwrap()).ailment,
            Some(Ailment::Sleep)
        );
        assert_eq!(
            definition(SongId::new(406).unwrap()).ailment,
            Some(Ailment::Poison)
        );
        assert_eq!(
            definition(SongId::new(409).unwrap()).ailment,
            Some(Ailment::Silence)
        );
        assert_eq!(
            definition(SongId::new(415).unwrap()).ailment,
            Some(Ailment::Bind)
        );
    }

    #[test]
    fn bard_catalog_targets_keep_era_single_etudes_preludes_merits_and_distinct_lullabies() {
        for native in 424..=437 {
            assert_eq!(
                definition(SongId::new(native).unwrap()).target,
                TargetKind::FriendlySingle
            );
        }
        // December2012 changed all four families to area songs. The milestone
        // retains their earlier single-recipient behavior, including merits.
        for native in [401, 402, 468, 469] {
            assert_eq!(
                definition(SongId::new(native).unwrap()).target,
                TargetKind::FriendlySingle
            );
        }
        assert_eq!(
            definition(SongId::new(376).unwrap()).target,
            TargetKind::EnemyArea
        );
        assert_eq!(
            definition(SongId::new(463).unwrap()).target,
            TargetKind::EnemySingle
        );
        assert_eq!(
            definition(SongId::new(468).unwrap()).learning,
            Learning::Merit(MeritSong::FoeSirvente)
        );
        assert_eq!(
            definition(SongId::new(469).unwrap()).learning,
            Learning::Merit(MeritSong::AdventurersDirge)
        );
    }
}
