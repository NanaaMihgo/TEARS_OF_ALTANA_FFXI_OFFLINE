//! Frozen starter definitions/codec plus typed IDs for the wider magic batch.
//! Definitions use owned client observations and the dated July2013 Stone timing
//! revision. This does not assert current live rules or implement effect formulas.
//! Legacy magic::Spell has a different namespace and must not decode these IDs.
use crate::jobs::Job;

pub const COOLDOWN_RECORD_SIZE: usize = 16;
pub const SPELL_SLOT_COUNT: usize = Spell::EXTENDED.len();
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Spell {
    Barfire = 60,
    Barblizzard = 61,
    Baraero = 62,
    Barstone = 63,
    Barthunder = 64,
    Barwater = 65,
    Barfira = 66,
    Barblizzara = 67,
    Baraera = 68,
    Barstonra = 69,
    Barthundra = 70,
    Barwatera = 71,
    Barsleep = 72,
    Barpoison = 73,
    Barparalyze = 74,
    Barblind = 75,
    Barsilence = 76,
    Barpetrify = 77,
    Barvirus = 78,
    RecallJugner = 81,
    RecallPashh = 82,
    RecallMeriph = 83,
    Barsleepra = 86,
    Barpoisonra = 87,
    Barparalyzra = 88,
    Barblindra = 89,
    Barsilencera = 90,
    Barpetra = 91,
    Barvira = 92,
    Auspice = 96,
    Phalanx = 106,
    PhalanxII = 107,
    TeleportYhoat = 120,
    TeleportAltep = 121,
    TeleportHolla = 122,
    TeleportDem = 123,
    TeleportMea = 124,
    Protectra = 125,
    ProtectraII = 126,
    ProtectraIII = 127,
    ProtectraIV = 128,
    ProtectraV = 129,
    Shellra = 130,
    ShellraII = 131,
    ShellraIII = 132,
    ShellraIV = 133,
    ShellraV = 134,
    Reraise = 135,
    Invisible = 136,
    Sneak = 137,
    Deodorize = 138,
    TeleportVahzl = 139,
    RaiseIII = 140,
    ReraiseII = 141,
    ReraiseIII = 142,
    Flare = 204,
    FlareII = 205,
    Freeze = 206,
    FreezeII = 207,
    Tornado = 208,
    TornadoII = 209,
    Quake = 210,
    QuakeII = 211,
    Burst = 212,
    BurstII = 213,
    Flood = 214,
    FloodII = 215,
    BioIII = 232,
    Burn = 235,
    Frost = 236,
    Choke = 237,
    Rasp = 238,
    Shock = 239,
    Drown = 240,
    Retrace = 241,
    BlazeSpikes = 249,
    IceSpikes = 250,
    ShockSpikes = 251,
    Warp = 261,
    WarpII = 262,
    Escape = 263,
    Tractor = 264,
    BlindII = 276,

    Holy = 21,
    Stoneskin = 54,
    Banish = 28,
    BanishII = 29,
    BanishIII = 30,
    Banishga = 38,
    BanishgaII = 39,
    Poisona = 14,
    Blindna = 16,
    Paralyna = 15,
    Silena = 17,
    Stona = 18,
    Viruna = 19,
    Cursna = 20,
    Dia = 23,
    DiaII = 24,
    DiaIII = 25,
    SlowII = 79,
    ParalyzeII = 80,
    Diaga = 33,
    Slow = 56,
    Paralyze = 58,
    Silence = 59,
    Gravity = 216,
    Poison = 220,
    PoisonII = 221,
    Bio = 230,
    BioII = 231,
    Drain = 245,
    Aspir = 247,
    Sleep = 253,
    Blind = 254,
    Bind = 258,
    SleepII = 259,
    Dispel = 260,
    Sleepga = 273,
    SleepgaII = 274,
    Repose = 98,
    Poisonga = 225,
    Esuna = 95,
    Sacrifice = 94,
    Erase = 143,
    Blink = 53,
    Aquaveil = 55,
    Stun = 252,
    Flash = 112,
    Enfire = 100,
    Enblizzard = 101,
    Enaero = 102,
    Enstone = 103,
    Enthunder = 104,
    Enwater = 105,
    EnfireII = 312,
    EnblizzardII = 313,
    EnaeroII = 314,
    EnstoneII = 315,
    EnthunderII = 316,
    EnwaterII = 317,

    Protect = 43,
    ProtectII = 44,
    ProtectIII = 45,
    ProtectIV = 46,
    Shell = 48,
    ShellII = 49,
    ShellIII = 50,
    ShellIV = 51,
    Regen = 108,
    RegenII = 110,
    RegenIII = 111,
    Refresh = 109,
    Haste = 57,

    Curaga = 7,
    CuragaII = 8,
    CuragaIII = 9,
    CuragaIV = 10,
    Cura = 93,
    Raise = 12,
    RaiseII = 13,
    Cure = 1,
    Stone = 159,
    CureII = 2,
    CureIII = 3,
    CureIV = 4,
    CureV = 5,
    Fire = 144,
    FireII = 145,
    FireIII = 146,
    FireIV = 147,
    Blizzard = 149,
    BlizzardII = 150,
    BlizzardIII = 151,
    BlizzardIV = 152,
    Aero = 154,
    AeroII = 155,
    AeroIII = 156,
    AeroIV = 157,
    StoneII = 160,
    StoneIII = 161,
    StoneIV = 162,
    Thunder = 164,
    ThunderII = 165,
    ThunderIII = 166,
    ThunderIV = 167,
    Water = 169,
    WaterII = 170,
    WaterIII = 171,
    WaterIV = 172,
    Firaga = 174,
    FiragaII = 175,
    FiragaIII = 176,
    Blizzaga = 179,
    BlizzagaII = 180,
    BlizzagaIII = 181,
    Aeroga = 184,
    AerogaII = 185,
    AerogaIII = 186,
    Stonega = 189,
    StonegaII = 190,
    StonegaIII = 191,
    Thundaga = 194,
    ThundagaII = 195,
    ThundagaIII = 196,
    Waterga = 199,
    WatergaII = 200,
    WatergaIII = 201,
    // re801: shared spells past the frozen 208 slots (expansion_magic).
    ShellV = 52,
    Baramnesia = 84,
    Baramnesra = 85,
    PoisongaII = 226,
    AspirII = 248,
    Crusade = 476,
    RegenIV = 477,
    Fira = 828,
    FiraII = 829,
    Blizzara = 830,
    BlizzaraII = 831,
    Aera = 832,
    AeraII = 833,
    Stonera = 834,
    StoneraII = 835,
    Thundara = 836,
    ThundaraII = 837,
    Watera = 838,
    WateraII = 839,
    // The level 76-99 tiers of the engine's existing families.
    CureVI = 6,
    CuragaV = 11,
    HolyII = 22,
    ProtectV = 47,
    FireV = 148,
    BlizzardV = 153,
    AeroV = 158,
    StoneV = 163,
    ThunderV = 168,
    WaterV = 173,
    RefreshII = 473,
    CuraII = 474,
    CuraIII = 475,
    Firaja = 496,
    Blizzaja = 497,
    Aeroja = 498,
    Stoneja = 499,
    Thundaja = 500,
    Waterja = 501,
    RegenV = 504,
    Sandstorm = 99,
    Rainstorm = 113,
    Windstorm = 114,
    Firestorm = 115,
    Hailstorm = 116,
    Thunderstorm = 117,
    Voidstorm = 118,
    Aurorastorm = 119,
    Klimaform = 287,
    Distract = 841,
    Frazzle = 843,
    Flurry = 845,
    Addle = 286,
    GravityII = 217,
    HasteII = 511,
    Temper = 493,
    Enlight = 310,
    Endark = 311,
    DistractII = 842,
    FrazzleII = 844,
    FlurryII = 846,
    Break = 255,
    AbsorbAttri = 243,
    Arise = 494,
    BoostStr = 479,
    BoostDex = 480,
    BoostVit = 481,
    BoostAgi = 482,
    BoostInt = 483,
    BoostMnd = 484,
    BoostChr = 485,
    GainStr = 486,
    GainDex = 487,
    GainVit = 488,
    GainAgi = 489,
    GainInt = 490,
    GainMnd = 491,
    GainChr = 492,
}
impl Spell {
    /// How far off its target may be, in the units of the target bar's
    /// distance (BG-Wiki's range of each spell: 21 for elemental damage,
    /// Banish and Aspir, 20 for the rest; LandSandBoat's table has 20 for all).
    pub fn range(self) -> f32 {
        if self.elemental_attack() && !self.ra()
            || matches!(
                self,
                Self::Aspir
                    | Self::Banish
                    | Self::BanishII
                    | Self::BanishIII
                    | Self::Banishga
                    | Self::BanishgaII
            )
        {
            21.
        } else {
            20.
        }
    }
    pub fn elemental_attack(self) -> bool {
        crate::complete_magic::ancient(self)
            || self.elemental_area()
            || self.ra()
            || crate::expansion_magic::ja(self)
            || crate::expansion_magic::nuke(self) && self != Self::HolyII
            || matches!(
                self,
                Self::Fire
                    | Self::FireII
                    | Self::FireIII
                    | Self::FireIV
                    | Self::Blizzard
                    | Self::BlizzardII
                    | Self::BlizzardIII
                    | Self::BlizzardIV
                    | Self::Aero
                    | Self::AeroII
                    | Self::AeroIII
                    | Self::AeroIV
                    | Self::Stone
                    | Self::StoneII
                    | Self::StoneIII
                    | Self::StoneIV
                    | Self::Thunder
                    | Self::ThunderII
                    | Self::ThunderIII
                    | Self::ThunderIV
                    | Self::Water
                    | Self::WaterII
                    | Self::WaterIII
                    | Self::WaterIV
            )
    }
    pub fn elemental_area(self) -> bool {
        crate::elemental_area_magic::SPELLS.contains(&self)
    }
    pub fn area_damage(self) -> bool {
        self.elemental_area()
            || self.ra()
            || crate::expansion_magic::ja(self)
            || matches!(self, Self::Banishga | Self::BanishgaII)
    }
    /// re801: a Geomancer -ra spell (centred on the target).
    pub fn ra(self) -> bool {
        self.expansion() && crate::expansion_magic::kind(self) == crate::expansion_magic::Kind::Ra
    }
    pub fn divine_attack(self) -> bool {
        matches!(
            self,
            Self::Banish
                | Self::BanishII
                | Self::BanishIII
                | Self::Banishga
                | Self::BanishgaII
                | Self::Holy
                | Self::HolyII
        )
    }
    /// Immutable legacy enumeration; wider content must use State::spells.
    pub const ALL: [Self; 2] = [Self::Cure, Self::Stone];
    pub const SUPPORTED: [Self; 29] = [
        Self::Cure,
        Self::Stone,
        Self::CureII,
        Self::CureIII,
        Self::CureIV,
        Self::CureV,
        Self::Fire,
        Self::FireII,
        Self::FireIII,
        Self::FireIV,
        Self::Blizzard,
        Self::BlizzardII,
        Self::BlizzardIII,
        Self::BlizzardIV,
        Self::Aero,
        Self::AeroII,
        Self::AeroIII,
        Self::AeroIV,
        Self::StoneII,
        Self::StoneIII,
        Self::StoneIV,
        Self::Thunder,
        Self::ThunderII,
        Self::ThunderIII,
        Self::ThunderIV,
        Self::Water,
        Self::WaterII,
        Self::WaterIII,
        Self::WaterIV,
    ];
    pub const PARTY_SUPPORTED: [Self; 36] = [
        Self::Cure,
        Self::Stone,
        Self::CureII,
        Self::CureIII,
        Self::CureIV,
        Self::CureV,
        Self::Fire,
        Self::FireII,
        Self::FireIII,
        Self::FireIV,
        Self::Blizzard,
        Self::BlizzardII,
        Self::BlizzardIII,
        Self::BlizzardIV,
        Self::Aero,
        Self::AeroII,
        Self::AeroIII,
        Self::AeroIV,
        Self::StoneII,
        Self::StoneIII,
        Self::StoneIV,
        Self::Thunder,
        Self::ThunderII,
        Self::ThunderIII,
        Self::ThunderIV,
        Self::Water,
        Self::WaterII,
        Self::WaterIII,
        Self::WaterIV,
        Self::Raise,
        Self::Curaga,
        Self::CuragaII,
        Self::CuragaIII,
        Self::CuragaIV,
        Self::Cura,
        Self::RaiseII,
    ];
    /// New support catalog; immutable predecessor arrays retain their order.
    pub const SUPPORT_NEW: [Self; 27] = [
        Self::Protect,
        Self::ProtectII,
        Self::ProtectIII,
        Self::ProtectIV,
        Self::Shell,
        Self::ShellII,
        Self::ShellIII,
        Self::ShellIV,
        Self::Regen,
        Self::RegenII,
        Self::RegenIII,
        Self::Refresh,
        Self::Haste,
        Self::Blink,
        Self::Aquaveil,
        Self::Enfire,
        Self::Enblizzard,
        Self::Enaero,
        Self::Enstone,
        Self::Enthunder,
        Self::Enwater,
        Self::EnfireII,
        Self::EnblizzardII,
        Self::EnaeroII,
        Self::EnstoneII,
        Self::EnthunderII,
        Self::EnwaterII,
    ];
    pub const ENSPELL_NEW: [Self; 12] = [
        Self::Enfire,
        Self::Enblizzard,
        Self::Enaero,
        Self::Enstone,
        Self::Enthunder,
        Self::Enwater,
        Self::EnfireII,
        Self::EnblizzardII,
        Self::EnaeroII,
        Self::EnstoneII,
        Self::EnthunderII,
        Self::EnwaterII,
    ];
    pub const COMPLETE: [Self; 63] = {
        let mut v = [Self::Cure; 63];
        let mut i = 0;
        while i < 31 {
            v[i] = Self::PARTY_SUPPORTED[i];
            i += 1;
        }
        while i < 43 {
            v[i] = Self::SUPPORT_NEW[i - 31];
            i += 1;
        }
        v[43] = Self::CuragaII;
        v[44] = Self::CuragaIII;
        v[45] = Self::CuragaIV;
        v[46] = Self::Cura;
        v[47] = Self::RaiseII;
        // New support spells append after the pre-existing complete catalog.
        v[48] = Self::Haste;
        v[49] = Self::Blink;
        v[50] = Self::Aquaveil;
        v[51] = Self::Enfire;
        v[52] = Self::Enblizzard;
        v[53] = Self::Enaero;
        v[54] = Self::Enstone;
        v[55] = Self::Enthunder;
        v[56] = Self::Enwater;
        v[57] = Self::EnfireII;
        v[58] = Self::EnblizzardII;
        v[59] = Self::EnaeroII;
        v[60] = Self::EnstoneII;
        v[61] = Self::EnthunderII;
        v[62] = Self::EnwaterII;
        v
    };
    pub const CONTROL_NEW: [Self; 26] = [
        Self::Dia,
        Self::DiaII,
        Self::Diaga,
        Self::Slow,
        Self::Paralyze,
        Self::Silence,
        Self::Gravity,
        Self::Poison,
        Self::PoisonII,
        Self::Bio,
        Self::BioII,
        Self::Drain,
        Self::Aspir,
        Self::Sleep,
        Self::Blind,
        Self::Bind,
        Self::SleepII,
        Self::Sleepga,
        Self::SleepgaII,
        Self::Repose,
        Self::DiaIII,
        Self::Poisonga,
        Self::Stun,
        Self::Flash,
        Self::SlowII,
        Self::ParalyzeII,
    ];
    /// Control catalog additions use the stable extended-spell record until a
    /// dedicated control-book revision is introduced.
    pub const CONTROL_CATALOG: [Self; 27] = [
        Self::Dia,
        Self::DiaII,
        Self::Diaga,
        Self::Slow,
        Self::Paralyze,
        Self::Silence,
        Self::Gravity,
        Self::Poison,
        Self::PoisonII,
        Self::Bio,
        Self::BioII,
        Self::Drain,
        Self::Aspir,
        Self::Sleep,
        Self::Blind,
        Self::Bind,
        Self::SleepII,
        Self::Sleepga,
        Self::SleepgaII,
        Self::Dispel,
        Self::Repose,
        Self::DiaIII,
        Self::Poisonga,
        Self::Stun,
        Self::Flash,
        Self::SlowII,
        Self::ParalyzeII,
    ];
    pub const CONTROL_COMPLETE: [Self; 89] = {
        let mut v = [Self::Cure; 89];
        let mut i = 0;
        while i < 43 {
            v[i] = Self::COMPLETE[i];
            i += 1;
        }
        while i < 63 {
            v[i] = Self::CONTROL_NEW[i - 43];
            i += 1;
        }
        v[63] = Self::CuragaII;
        v[64] = Self::CuragaIII;
        v[65] = Self::CuragaIV;
        v[66] = Self::Cura;
        v[67] = Self::RaiseII;
        v[68] = Self::DiaIII;
        v[69] = Self::Haste;
        // New indexed spells append to keep every saved cooldown slot stable.
        v[70] = Self::Poisonga;
        v[71] = Self::Blink;
        v[72] = Self::Aquaveil;
        v[73] = Self::Stun;
        v[74] = Self::Flash;
        v[75] = Self::Enfire;
        v[76] = Self::Enblizzard;
        v[77] = Self::Enaero;
        v[78] = Self::Enstone;
        v[79] = Self::Enthunder;
        v[80] = Self::Enwater;
        v[81] = Self::EnfireII;
        v[82] = Self::EnblizzardII;
        v[83] = Self::EnaeroII;
        v[84] = Self::EnstoneII;
        v[85] = Self::EnthunderII;
        v[86] = Self::EnwaterII;
        v[87] = Self::SlowII;
        v[88] = Self::ParalyzeII;
        v
    };
    pub const EXTENDED: [Self; 208] = {
        let mut v = [Self::Cure; 208];
        let mut i = 0;
        while i < 62 {
            v[i] = Self::CONTROL_COMPLETE[i];
            i += 1;
        }
        v[62] = Self::Paralyna;
        v[63] = Self::Silena;
        v[64] = Self::Poisona;
        v[65] = Self::Blindna;
        v[66] = Self::Stoneskin;
        v[67] = Self::CuragaII;
        v[68] = Self::CuragaIII;
        v[69] = Self::CuragaIV;
        v[70] = Self::Dispel;
        v[71] = Self::Banish;
        v[72] = Self::BanishII;
        v[73] = Self::BanishIII;
        v[74] = Self::Stona;
        v[75] = Self::Viruna;
        v[76] = Self::Cursna;
        v[77] = Self::Holy;
        // Append without shifting saved spellbook indices from earlier records.
        v[78] = Self::Repose;
        v[79] = Self::Cura;
        v[80] = Self::RaiseII;
        v[81] = Self::DiaIII;
        v[82] = Self::Haste;
        v[83] = Self::Poisonga;
        v[84] = Self::Esuna;
        // Preserve every existing cooldown index when adding the area Banish
        // spells to the learned-spell catalog.
        v[85] = Self::Banishga;
        v[86] = Self::BanishgaII;
        v[87] = Self::Sacrifice;
        // Preserve every existing cooldown index when adding Blink.
        v[88] = Self::Blink;
        v[89] = Self::Aquaveil;
        v[90] = Self::Stun;
        v[91] = Self::Flash;
        v[92] = Self::Enfire;
        v[93] = Self::Enblizzard;
        v[94] = Self::Enaero;
        v[95] = Self::Enstone;
        v[96] = Self::Enthunder;
        v[97] = Self::Enwater;
        v[98] = Self::EnfireII;
        v[99] = Self::EnblizzardII;
        v[100] = Self::EnaeroII;
        v[101] = Self::EnstoneII;
        v[102] = Self::EnthunderII;
        v[103] = Self::EnwaterII;
        // Keep every previously saved spell cooldown index unchanged.
        v[104] = Self::Erase;
        v[105] = Self::SlowII;
        v[106] = Self::ParalyzeII;
        v[107] = Self::Firaga;
        v[108] = Self::FiragaII;
        v[109] = Self::FiragaIII;
        v[110] = Self::Blizzaga;
        v[111] = Self::BlizzagaII;
        v[112] = Self::BlizzagaIII;
        v[113] = Self::Aeroga;
        v[114] = Self::AerogaII;
        v[115] = Self::AerogaIII;
        v[116] = Self::Stonega;
        v[117] = Self::StonegaII;
        v[118] = Self::StonegaIII;
        v[119] = Self::Thundaga;
        v[120] = Self::ThundagaII;
        v[121] = Self::ThundagaIII;
        v[122] = Self::Waterga;
        v[123] = Self::WatergaII;
        v[124] = Self::WatergaIII;
        v[125] = Self::Barfire;
        v[126] = Self::Barblizzard;
        v[127] = Self::Baraero;
        v[128] = Self::Barstone;
        v[129] = Self::Barthunder;
        v[130] = Self::Barwater;
        v[131] = Self::Barfira;
        v[132] = Self::Barblizzara;
        v[133] = Self::Baraera;
        v[134] = Self::Barstonra;
        v[135] = Self::Barthundra;
        v[136] = Self::Barwatera;
        v[137] = Self::Barsleep;
        v[138] = Self::Barpoison;
        v[139] = Self::Barparalyze;
        v[140] = Self::Barblind;
        v[141] = Self::Barsilence;
        v[142] = Self::Barpetrify;
        v[143] = Self::Barvirus;
        v[144] = Self::RecallJugner;
        v[145] = Self::RecallPashh;
        v[146] = Self::RecallMeriph;
        v[147] = Self::Barsleepra;
        v[148] = Self::Barpoisonra;
        v[149] = Self::Barparalyzra;
        v[150] = Self::Barblindra;
        v[151] = Self::Barsilencera;
        v[152] = Self::Barpetra;
        v[153] = Self::Barvira;
        v[154] = Self::Auspice;
        v[155] = Self::Phalanx;
        v[156] = Self::PhalanxII;
        v[157] = Self::TeleportYhoat;
        v[158] = Self::TeleportAltep;
        v[159] = Self::TeleportHolla;
        v[160] = Self::TeleportDem;
        v[161] = Self::TeleportMea;
        v[162] = Self::Protectra;
        v[163] = Self::ProtectraII;
        v[164] = Self::ProtectraIII;
        v[165] = Self::ProtectraIV;
        v[166] = Self::ProtectraV;
        v[167] = Self::Shellra;
        v[168] = Self::ShellraII;
        v[169] = Self::ShellraIII;
        v[170] = Self::ShellraIV;
        v[171] = Self::ShellraV;
        v[172] = Self::Reraise;
        v[173] = Self::Invisible;
        v[174] = Self::Sneak;
        v[175] = Self::Deodorize;
        v[176] = Self::TeleportVahzl;
        v[177] = Self::RaiseIII;
        v[178] = Self::ReraiseII;
        v[179] = Self::ReraiseIII;
        v[180] = Self::Flare;
        v[181] = Self::FlareII;
        v[182] = Self::Freeze;
        v[183] = Self::FreezeII;
        v[184] = Self::Tornado;
        v[185] = Self::TornadoII;
        v[186] = Self::Quake;
        v[187] = Self::QuakeII;
        v[188] = Self::Burst;
        v[189] = Self::BurstII;
        v[190] = Self::Flood;
        v[191] = Self::FloodII;
        v[192] = Self::BioIII;
        v[193] = Self::Burn;
        v[194] = Self::Frost;
        v[195] = Self::Choke;
        v[196] = Self::Rasp;
        v[197] = Self::Shock;
        v[198] = Self::Drown;
        v[199] = Self::Retrace;
        v[200] = Self::BlazeSpikes;
        v[201] = Self::IceSpikes;
        v[202] = Self::ShockSpikes;
        v[203] = Self::Warp;
        v[204] = Self::WarpII;
        v[205] = Self::Escape;
        v[206] = Self::Tractor;
        v[207] = Self::BlindII;
        v
    };
    /// re801: the shared spells past the frozen 208 slots. EXTENDED never
    /// grows (its order is hashed into the Bard tempo and Puppetmaster damage
    /// identities); these spells keep their knowledge, recasts, effects and
    /// in-flight cast in their own expansion_magic record, keyed by spell id,
    /// so a later spell joins this list without another migration.
    pub const EXPANSION: [Self; 77] = crate::expansion_magic::EVERY;
    /// The whole learned-spell catalog once additional magic is adopted: the
    /// frozen 208 slots, then the expansion spells.
    pub const SHARED: [Self; 285] = {
        let mut v = [Self::Cure; 285];
        let mut i = 0;
        while i < 208 {
            v[i] = Self::EXTENDED[i];
            i += 1;
        }
        while i < 285 {
            v[i] = Self::EXPANSION[i - 208];
            i += 1;
        }
        v
    };
    pub fn expansion(self) -> bool {
        Self::EXPANSION.contains(&self)
    }
    pub fn additional(self) -> bool {
        crate::additional_magic::ALL.contains(&self)
    }
    pub fn control(self) -> bool {
        self == Self::Dispel || Self::CONTROL_NEW.contains(&self)
    }
    pub fn enfeebling_control(self) -> bool {
        matches!(
            self,
            Self::Dispel
                | Self::Dia
                | Self::DiaII
                | Self::DiaIII
                | Self::Diaga
                | Self::Slow
                | Self::SlowII
                | Self::ParalyzeII
                | Self::Paralyze
                | Self::Silence
                | Self::Gravity
                | Self::Poison
                | Self::PoisonII
                | Self::Bio
                | Self::BioII
                | Self::Sleep
                | Self::Blind
                | Self::Bind
                | Self::SleepII
                | Self::Sleepga
                | Self::SleepgaII
                | Self::Repose
                | Self::Poisonga
                | Self::Stun
                | Self::Flash
        )
    }
    pub fn support(self) -> bool {
        Self::SUPPORT_NEW.contains(&self) || (125..=134).contains(&(self as u16))
    }
    pub fn friendly(self) -> bool {
        if self.expansion() {
            return crate::expansion_magic::friendly(self);
        }
        if crate::complete_magic::contains(self) {
            return crate::complete_magic::friendly(self);
        }
        self.healing()
            || matches!(self, Self::Raise | Self::RaiseII)
            || self == Self::Esuna
            || self == Self::Sacrifice
            || self.support()
            || self.additional()
                && !self.elemental_area()
                && !matches!(
                    self,
                    Self::Dispel
                        | Self::Banish
                        | Self::BanishII
                        | Self::BanishIII
                        | Self::Banishga
                        | Self::BanishgaII
                        | Self::Holy
                )
    }
    pub fn legacy(self) -> bool {
        Self::ALL.contains(&self)
    }
    pub fn healing(self) -> bool {
        matches!(
            self.definition().effect,
            Effect::RestoreHp | Effect::RestorePartyHp
        )
    }
    pub fn decode(id: u16) -> Result<Self, String> {
        match id {
            60 => Ok(Self::Barfire),
            61 => Ok(Self::Barblizzard),
            62 => Ok(Self::Baraero),
            63 => Ok(Self::Barstone),
            64 => Ok(Self::Barthunder),
            65 => Ok(Self::Barwater),
            66 => Ok(Self::Barfira),
            67 => Ok(Self::Barblizzara),
            68 => Ok(Self::Baraera),
            69 => Ok(Self::Barstonra),
            70 => Ok(Self::Barthundra),
            71 => Ok(Self::Barwatera),
            72 => Ok(Self::Barsleep),
            73 => Ok(Self::Barpoison),
            74 => Ok(Self::Barparalyze),
            75 => Ok(Self::Barblind),
            76 => Ok(Self::Barsilence),
            77 => Ok(Self::Barpetrify),
            78 => Ok(Self::Barvirus),
            81 => Ok(Self::RecallJugner),
            82 => Ok(Self::RecallPashh),
            83 => Ok(Self::RecallMeriph),
            86 => Ok(Self::Barsleepra),
            87 => Ok(Self::Barpoisonra),
            88 => Ok(Self::Barparalyzra),
            89 => Ok(Self::Barblindra),
            90 => Ok(Self::Barsilencera),
            91 => Ok(Self::Barpetra),
            92 => Ok(Self::Barvira),
            96 => Ok(Self::Auspice),
            106 => Ok(Self::Phalanx),
            107 => Ok(Self::PhalanxII),
            120 => Ok(Self::TeleportYhoat),
            121 => Ok(Self::TeleportAltep),
            122 => Ok(Self::TeleportHolla),
            123 => Ok(Self::TeleportDem),
            124 => Ok(Self::TeleportMea),
            125 => Ok(Self::Protectra),
            126 => Ok(Self::ProtectraII),
            127 => Ok(Self::ProtectraIII),
            128 => Ok(Self::ProtectraIV),
            129 => Ok(Self::ProtectraV),
            130 => Ok(Self::Shellra),
            131 => Ok(Self::ShellraII),
            132 => Ok(Self::ShellraIII),
            133 => Ok(Self::ShellraIV),
            134 => Ok(Self::ShellraV),
            135 => Ok(Self::Reraise),
            136 => Ok(Self::Invisible),
            137 => Ok(Self::Sneak),
            138 => Ok(Self::Deodorize),
            139 => Ok(Self::TeleportVahzl),
            140 => Ok(Self::RaiseIII),
            141 => Ok(Self::ReraiseII),
            142 => Ok(Self::ReraiseIII),
            204 => Ok(Self::Flare),
            205 => Ok(Self::FlareII),
            206 => Ok(Self::Freeze),
            207 => Ok(Self::FreezeII),
            208 => Ok(Self::Tornado),
            209 => Ok(Self::TornadoII),
            210 => Ok(Self::Quake),
            211 => Ok(Self::QuakeII),
            212 => Ok(Self::Burst),
            213 => Ok(Self::BurstII),
            214 => Ok(Self::Flood),
            215 => Ok(Self::FloodII),
            232 => Ok(Self::BioIII),
            235 => Ok(Self::Burn),
            236 => Ok(Self::Frost),
            237 => Ok(Self::Choke),
            238 => Ok(Self::Rasp),
            239 => Ok(Self::Shock),
            240 => Ok(Self::Drown),
            241 => Ok(Self::Retrace),
            249 => Ok(Self::BlazeSpikes),
            250 => Ok(Self::IceSpikes),
            251 => Ok(Self::ShockSpikes),
            261 => Ok(Self::Warp),
            262 => Ok(Self::WarpII),
            263 => Ok(Self::Escape),
            264 => Ok(Self::Tractor),
            276 => Ok(Self::BlindII),

            174 => Ok(Self::Firaga),
            175 => Ok(Self::FiragaII),
            176 => Ok(Self::FiragaIII),
            179 => Ok(Self::Blizzaga),
            180 => Ok(Self::BlizzagaII),
            181 => Ok(Self::BlizzagaIII),
            184 => Ok(Self::Aeroga),
            185 => Ok(Self::AerogaII),
            186 => Ok(Self::AerogaIII),
            189 => Ok(Self::Stonega),
            190 => Ok(Self::StonegaII),
            191 => Ok(Self::StonegaIII),
            194 => Ok(Self::Thundaga),
            195 => Ok(Self::ThundagaII),
            196 => Ok(Self::ThundagaIII),
            199 => Ok(Self::Waterga),
            200 => Ok(Self::WatergaII),
            201 => Ok(Self::WatergaIII),
            52 => Ok(Self::ShellV),
            84 => Ok(Self::Baramnesia),
            85 => Ok(Self::Baramnesra),
            226 => Ok(Self::PoisongaII),
            248 => Ok(Self::AspirII),
            476 => Ok(Self::Crusade),
            477 => Ok(Self::RegenIV),
            828 => Ok(Self::Fira),
            829 => Ok(Self::FiraII),
            830 => Ok(Self::Blizzara),
            831 => Ok(Self::BlizzaraII),
            832 => Ok(Self::Aera),
            833 => Ok(Self::AeraII),
            834 => Ok(Self::Stonera),
            835 => Ok(Self::StoneraII),
            836 => Ok(Self::Thundara),
            837 => Ok(Self::ThundaraII),
            838 => Ok(Self::Watera),
            839 => Ok(Self::WateraII),
            6 => Ok(Self::CureVI),
            11 => Ok(Self::CuragaV),
            22 => Ok(Self::HolyII),
            47 => Ok(Self::ProtectV),
            148 => Ok(Self::FireV),
            153 => Ok(Self::BlizzardV),
            158 => Ok(Self::AeroV),
            163 => Ok(Self::StoneV),
            168 => Ok(Self::ThunderV),
            173 => Ok(Self::WaterV),
            473 => Ok(Self::RefreshII),
            474 => Ok(Self::CuraII),
            475 => Ok(Self::CuraIII),
            496 => Ok(Self::Firaja),
            497 => Ok(Self::Blizzaja),
            498 => Ok(Self::Aeroja),
            499 => Ok(Self::Stoneja),
            500 => Ok(Self::Thundaja),
            501 => Ok(Self::Waterja),
            504 => Ok(Self::RegenV),
            99 => Ok(Self::Sandstorm),
            113 => Ok(Self::Rainstorm),
            114 => Ok(Self::Windstorm),
            115 => Ok(Self::Firestorm),
            116 => Ok(Self::Hailstorm),
            117 => Ok(Self::Thunderstorm),
            118 => Ok(Self::Voidstorm),
            119 => Ok(Self::Aurorastorm),
            287 => Ok(Self::Klimaform),
            841 => Ok(Self::Distract),
            843 => Ok(Self::Frazzle),
            845 => Ok(Self::Flurry),
            286 => Ok(Self::Addle),
            217 => Ok(Self::GravityII),
            511 => Ok(Self::HasteII),
            493 => Ok(Self::Temper),
            310 => Ok(Self::Enlight),
            311 => Ok(Self::Endark),
            842 => Ok(Self::DistractII),
            844 => Ok(Self::FrazzleII),
            846 => Ok(Self::FlurryII),
            255 => Ok(Self::Break),
            243 => Ok(Self::AbsorbAttri),
            494 => Ok(Self::Arise),
            479 => Ok(Self::BoostStr),
            480 => Ok(Self::BoostDex),
            481 => Ok(Self::BoostVit),
            482 => Ok(Self::BoostAgi),
            483 => Ok(Self::BoostInt),
            484 => Ok(Self::BoostMnd),
            485 => Ok(Self::BoostChr),
            486 => Ok(Self::GainStr),
            487 => Ok(Self::GainDex),
            488 => Ok(Self::GainVit),
            489 => Ok(Self::GainAgi),
            490 => Ok(Self::GainInt),
            491 => Ok(Self::GainMnd),
            492 => Ok(Self::GainChr),
            21 => Ok(Self::Holy),
            28 => Ok(Self::Banish),
            29 => Ok(Self::BanishII),
            30 => Ok(Self::BanishIII),
            38 => Ok(Self::Banishga),
            39 => Ok(Self::BanishgaII),
            100 => Ok(Self::Enfire),
            101 => Ok(Self::Enblizzard),
            102 => Ok(Self::Enaero),
            103 => Ok(Self::Enstone),
            104 => Ok(Self::Enthunder),
            105 => Ok(Self::Enwater),
            312 => Ok(Self::EnfireII),
            313 => Ok(Self::EnblizzardII),
            314 => Ok(Self::EnaeroII),
            315 => Ok(Self::EnstoneII),
            316 => Ok(Self::EnthunderII),
            317 => Ok(Self::EnwaterII),
            54 => Ok(Self::Stoneskin),
            14 => Ok(Self::Poisona),
            16 => Ok(Self::Blindna),
            15 => Ok(Self::Paralyna),
            17 => Ok(Self::Silena),
            18 => Ok(Self::Stona),
            19 => Ok(Self::Viruna),
            20 => Ok(Self::Cursna),
            23 => Ok(Self::Dia),
            24 => Ok(Self::DiaII),
            25 => Ok(Self::DiaIII),
            79 => Ok(Self::SlowII),
            80 => Ok(Self::ParalyzeII),
            33 => Ok(Self::Diaga),
            56 => Ok(Self::Slow),
            58 => Ok(Self::Paralyze),
            59 => Ok(Self::Silence),
            216 => Ok(Self::Gravity),
            220 => Ok(Self::Poison),
            221 => Ok(Self::PoisonII),
            230 => Ok(Self::Bio),
            231 => Ok(Self::BioII),
            245 => Ok(Self::Drain),
            247 => Ok(Self::Aspir),
            253 => Ok(Self::Sleep),
            254 => Ok(Self::Blind),
            258 => Ok(Self::Bind),
            259 => Ok(Self::SleepII),
            260 => Ok(Self::Dispel),
            273 => Ok(Self::Sleepga),
            274 => Ok(Self::SleepgaII),
            98 => Ok(Self::Repose),
            225 => Ok(Self::Poisonga),
            95 => Ok(Self::Esuna),
            143 => Ok(Self::Erase),
            94 => Ok(Self::Sacrifice),
            53 => Ok(Self::Blink),
            55 => Ok(Self::Aquaveil),
            252 => Ok(Self::Stun),
            112 => Ok(Self::Flash),
            93 => Ok(Self::Cura),
            43 => Ok(Self::Protect),
            44 => Ok(Self::ProtectII),
            45 => Ok(Self::ProtectIII),
            46 => Ok(Self::ProtectIV),
            48 => Ok(Self::Shell),
            49 => Ok(Self::ShellII),
            50 => Ok(Self::ShellIII),
            51 => Ok(Self::ShellIV),
            108 => Ok(Self::Regen),
            110 => Ok(Self::RegenII),
            111 => Ok(Self::RegenIII),
            109 => Ok(Self::Refresh),
            57 => Ok(Self::Haste),
            7 => Ok(Self::Curaga),
            8 => Ok(Self::CuragaII),
            9 => Ok(Self::CuragaIII),
            10 => Ok(Self::CuragaIV),
            12 => Ok(Self::Raise),
            13 => Ok(Self::RaiseII),
            1 => Ok(Self::Cure),
            159 => Ok(Self::Stone),
            2 => Ok(Self::CureII),
            3 => Ok(Self::CureIII),
            4 => Ok(Self::CureIV),
            5 => Ok(Self::CureV),
            144 => Ok(Self::Fire),
            145 => Ok(Self::FireII),
            146 => Ok(Self::FireIII),
            147 => Ok(Self::FireIV),
            149 => Ok(Self::Blizzard),
            150 => Ok(Self::BlizzardII),
            151 => Ok(Self::BlizzardIII),
            152 => Ok(Self::BlizzardIV),
            154 => Ok(Self::Aero),
            155 => Ok(Self::AeroII),
            156 => Ok(Self::AeroIII),
            157 => Ok(Self::AeroIV),
            160 => Ok(Self::StoneII),
            161 => Ok(Self::StoneIII),
            162 => Ok(Self::StoneIV),
            164 => Ok(Self::Thunder),
            165 => Ok(Self::ThunderII),
            166 => Ok(Self::ThunderIII),
            167 => Ok(Self::ThunderIV),
            169 => Ok(Self::Water),
            170 => Ok(Self::WaterII),
            171 => Ok(Self::WaterIII),
            172 => Ok(Self::WaterIV),
            _ => Err("Unknown supported spell.".into()),
        }
    }
    /// The slot in [`Self::SHARED`]: below 208 for the frozen catalog. The
    /// frozen per-slot arrays (`Cooldowns`, the learned bitsets) never index an
    /// expansion spell; those live in `expansion_magic::Book`.
    pub(crate) fn index(self) -> usize {
        Self::SHARED.iter().position(|s| *s == self).unwrap()
    }
    /// Frozen Cure/Stone policy. Runtime presentation must use State::definition
    /// so explicitly adopted campaigns receive their selected timing revision.
    pub fn definition(self) -> &'static Definition {
        if self.expansion() {
            crate::expansion_magic::definition(self)
        } else if self.additional() {
            crate::additional_magic::definition(self)
        } else if self.control() {
            crate::control_magic::definition(self)
        } else if self.support() {
            crate::support_magic::definition(self)
        } else if self.legacy() {
            &DEFINITIONS[self.index()]
        } else if Self::SUPPORTED.contains(&self) {
            crate::campaign_magic::definition(self)
        } else {
            crate::party_magic::definition(self)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Scroll {
    Barfire = 4668,
    Barblizzard = 4669,
    Baraero = 4670,
    Barstone = 4671,
    Barthunder = 4672,
    Barwater = 4673,
    Barfira = 4674,
    Barblizzara = 4675,
    Baraera = 4676,
    Barstonra = 4677,
    Barthundra = 4678,
    Barwatera = 4679,
    Barsleep = 4680,
    Barpoison = 4681,
    Barparalyze = 4682,
    Barblind = 4683,
    Barsilence = 4684,
    Barpetrify = 4685,
    Barvirus = 4686,
    RecallJugner = 4687,
    RecallPashh = 4688,
    RecallMeriph = 4689,
    Barsleepra = 4694,
    Barpoisonra = 4695,
    Barparalyzra = 4696,
    Barblindra = 4697,
    Barsilencera = 4698,
    Barpetra = 4699,
    Barvira = 4700,
    Auspice = 4704,
    Phalanx = 4714,
    PhalanxII = 6571,
    TeleportYhoat = 4728,
    TeleportAltep = 4729,
    TeleportHolla = 4730,
    TeleportDem = 4731,
    TeleportMea = 4732,
    Protectra = 4733,
    ProtectraII = 4734,
    ProtectraIII = 4735,
    ProtectraIV = 4736,
    ProtectraV = 4737,
    Shellra = 4738,
    ShellraII = 4739,
    ShellraIII = 4740,
    ShellraIV = 4741,
    ShellraV = 4742,
    Reraise = 4743,
    Invisible = 4744,
    Sneak = 4745,
    Deodorize = 4746,
    TeleportVahzl = 4747,
    RaiseIII = 4748,
    ReraiseII = 4749,
    ReraiseIII = 4750,
    Flare = 4812,
    FlareII = 4813,
    Freeze = 4814,
    FreezeII = 4815,
    Tornado = 4816,
    TornadoII = 4817,
    Quake = 4818,
    QuakeII = 4819,
    Burst = 4820,
    BurstII = 4821,
    Flood = 4822,
    FloodII = 4823,
    BioIII = 4840,
    Burn = 4843,
    Frost = 4844,
    Choke = 4845,
    Rasp = 4846,
    Shock = 4847,
    Drown = 4848,
    Retrace = 4873,
    BlazeSpikes = 4857,
    IceSpikes = 4858,
    ShockSpikes = 4859,
    Warp = 4869,
    WarpII = 4870,
    Escape = 4871,
    Tractor = 4872,
    BlindII = 4884,

    Banishga = 4646,
    BanishgaII = 4647,
    Esuna = 4703,
    Sacrifice = 4702,
    /// Provisional community-roster identity; not owned-client verified.
    Erase = 4751,
    Repose = 4721,
    Cura = 4701,
    RaiseII = 4621,
    Holy = 4629,
    Stoneskin = 4662,
    Banish = 4636,
    BanishII = 4637,
    BanishIII = 4638,
    Poisona = 4622,
    Blindna = 4624,
    Paralyna = 4623,
    Silena = 4625,
    Stona = 4626,
    Viruna = 4627,
    Cursna = 4628,
    Dia = 4631,
    DiaII = 4632,
    DiaIII = 4633,
    SlowII = 6569,
    ParalyzeII = 6570,
    Diaga = 4641,
    Slow = 4664,
    Paralyze = 4666,
    Silence = 4667,
    Gravity = 4824,
    Poison = 4828,
    PoisonII = 4829,
    Bio = 4838,
    BioII = 4839,
    Drain = 4853,
    Aspir = 4855,
    Sleep = 4861,
    Blind = 4862,
    Bind = 4866,
    SleepII = 4867,
    Dispel = 4868,
    Sleepga = 4881,
    SleepgaII = 4882,
    Poisonga = 4833,

    Protect = 4651,
    ProtectII = 4652,
    ProtectIII = 4653,
    ProtectIV = 4654,
    Shell = 4656,
    ShellII = 4657,
    ShellIII = 4658,
    ShellIV = 4659,
    Regen = 4716,
    RegenII = 4718,
    RegenIII = 4719,
    Refresh = 4717,
    Haste = 4665,
    Blink = 4661,
    Aquaveil = 4663,
    Stun = 4860,
    Flash = 4720,
    Enfire = 4708,
    Enblizzard = 4709,
    Enaero = 4710,
    Enstone = 4711,
    Enthunder = 4712,
    Enwater = 4713,
    EnfireII = 4722,
    EnblizzardII = 4723,
    EnaeroII = 4724,
    EnstoneII = 4725,
    EnthunderII = 4726,
    EnwaterII = 4727,

    Curaga = 4615,
    CuragaII = 4616,
    CuragaIII = 4617,
    CuragaIV = 4618,
    Raise = 4620,
    Cure = 4609,
    Stone = 4767,
    CureII = 4610,
    CureIII = 4611,
    CureIV = 4612,
    CureV = 4613,
    Fire = 4752,
    FireII = 4753,
    FireIII = 4754,
    FireIV = 4755,
    Blizzard = 4757,
    BlizzardII = 4758,
    BlizzardIII = 4759,
    BlizzardIV = 4760,
    Aero = 4762,
    AeroII = 4763,
    AeroIII = 4764,
    AeroIV = 4765,
    StoneII = 4768,
    StoneIII = 4769,
    StoneIV = 4770,
    Thunder = 4772,
    ThunderII = 4773,
    ThunderIII = 4774,
    ThunderIV = 4775,
    Water = 4777,
    WaterII = 4778,
    WaterIII = 4779,
    WaterIV = 4780,
    Firaga = 4782,
    FiragaII = 4783,
    FiragaIII = 4784,
    Blizzaga = 4787,
    BlizzagaII = 4788,
    BlizzagaIII = 4789,
    Aeroga = 4792,
    AerogaII = 4793,
    AerogaIII = 4794,
    Stonega = 4797,
    StonegaII = 4798,
    StonegaIII = 4799,
    Thundaga = 4802,
    ThundagaII = 4803,
    ThundagaIII = 4804,
    Waterga = 4807,
    WatergaII = 4808,
    WatergaIII = 4809,
    // re801: the expansion spells' scrolls.
    ShellV = 4660,
    Baramnesia = 4690,
    Baramnesra = 4691,
    PoisongaII = 4834,
    AspirII = 4856,
    Crusade = 5103,
    RegenIV = 5085,
    Fira = 4916,
    FiraII = 4917,
    Blizzara = 4918,
    BlizzaraII = 4919,
    Aera = 4920,
    AeraII = 4921,
    Stonera = 4922,
    StoneraII = 4923,
    Thundara = 4924,
    ThundaraII = 4925,
    Watera = 4926,
    WateraII = 4927,
    // The level 76-99 tiers' scrolls.
    CureVI = 4614,
    CuragaV = 4619,
    HolyII = 4630,
    ProtectV = 4655,
    FireV = 4756,
    BlizzardV = 4761,
    AeroV = 4766,
    StoneV = 4771,
    ThunderV = 4776,
    WaterV = 4781,
    RefreshII = 4850,
    CuraII = 5082,
    CuraIII = 5083,
    Firaja = 4890,
    Blizzaja = 4891,
    Aeroja = 4892,
    Stoneja = 4893,
    Thundaja = 4894,
    Waterja = 4895,
    RegenV = 5086,
    Sandstorm = 6053,
    Rainstorm = 6050,
    Windstorm = 6054,
    Firestorm = 6049,
    Hailstorm = 6052,
    Thunderstorm = 6051,
    Voidstorm = 6056,
    Aurorastorm = 6055,
    Klimaform = 6058,
    Distract = 4912,
    Frazzle = 4914,
    Flurry = 5104,
    Addle = 4849,
    GravityII = 4825,
    HasteII = 4692,
    Temper = 4705,
    Enlight = 4706,
    Endark = 4707,
    DistractII = 4913,
    FrazzleII = 4915,
    FlurryII = 5105,
    Break = 4863,
    AbsorbAttri = 4887,
    Arise = 5101,
    BoostStr = 5094,
    BoostDex = 5095,
    BoostVit = 5096,
    BoostAgi = 5097,
    BoostInt = 5098,
    BoostMnd = 5099,
    BoostChr = 5100,
    GainStr = 5087,
    GainDex = 5088,
    GainVit = 5089,
    GainAgi = 5090,
    GainInt = 5091,
    GainMnd = 5092,
    GainChr = 5093,
}
impl Scroll {
    pub fn item(self) -> crate::inventory::Item {
        crate::inventory::Item::decode(self as u32).expect("verified scroll item")
    }
    pub fn decode(id: u32) -> Result<Self, String> {
        match id {
            4668 => Ok(Self::Barfire),
            4669 => Ok(Self::Barblizzard),
            4670 => Ok(Self::Baraero),
            4671 => Ok(Self::Barstone),
            4672 => Ok(Self::Barthunder),
            4673 => Ok(Self::Barwater),
            4674 => Ok(Self::Barfira),
            4675 => Ok(Self::Barblizzara),
            4676 => Ok(Self::Baraera),
            4677 => Ok(Self::Barstonra),
            4678 => Ok(Self::Barthundra),
            4679 => Ok(Self::Barwatera),
            4680 => Ok(Self::Barsleep),
            4681 => Ok(Self::Barpoison),
            4682 => Ok(Self::Barparalyze),
            4683 => Ok(Self::Barblind),
            4684 => Ok(Self::Barsilence),
            4685 => Ok(Self::Barpetrify),
            4686 => Ok(Self::Barvirus),
            4687 => Ok(Self::RecallJugner),
            4688 => Ok(Self::RecallPashh),
            4689 => Ok(Self::RecallMeriph),
            4694 => Ok(Self::Barsleepra),
            4695 => Ok(Self::Barpoisonra),
            4696 => Ok(Self::Barparalyzra),
            4697 => Ok(Self::Barblindra),
            4698 => Ok(Self::Barsilencera),
            4699 => Ok(Self::Barpetra),
            4700 => Ok(Self::Barvira),
            4704 => Ok(Self::Auspice),
            4714 => Ok(Self::Phalanx),
            6571 => Ok(Self::PhalanxII),
            4728 => Ok(Self::TeleportYhoat),
            4729 => Ok(Self::TeleportAltep),
            4730 => Ok(Self::TeleportHolla),
            4731 => Ok(Self::TeleportDem),
            4732 => Ok(Self::TeleportMea),
            4733 => Ok(Self::Protectra),
            4734 => Ok(Self::ProtectraII),
            4735 => Ok(Self::ProtectraIII),
            4736 => Ok(Self::ProtectraIV),
            4737 => Ok(Self::ProtectraV),
            4738 => Ok(Self::Shellra),
            4739 => Ok(Self::ShellraII),
            4740 => Ok(Self::ShellraIII),
            4741 => Ok(Self::ShellraIV),
            4742 => Ok(Self::ShellraV),
            4743 => Ok(Self::Reraise),
            4744 => Ok(Self::Invisible),
            4745 => Ok(Self::Sneak),
            4746 => Ok(Self::Deodorize),
            4747 => Ok(Self::TeleportVahzl),
            4748 => Ok(Self::RaiseIII),
            4749 => Ok(Self::ReraiseII),
            4750 => Ok(Self::ReraiseIII),
            4812 => Ok(Self::Flare),
            4813 => Ok(Self::FlareII),
            4814 => Ok(Self::Freeze),
            4815 => Ok(Self::FreezeII),
            4816 => Ok(Self::Tornado),
            4817 => Ok(Self::TornadoII),
            4818 => Ok(Self::Quake),
            4819 => Ok(Self::QuakeII),
            4820 => Ok(Self::Burst),
            4821 => Ok(Self::BurstII),
            4822 => Ok(Self::Flood),
            4823 => Ok(Self::FloodII),
            4840 => Ok(Self::BioIII),
            4843 => Ok(Self::Burn),
            4844 => Ok(Self::Frost),
            4845 => Ok(Self::Choke),
            4846 => Ok(Self::Rasp),
            4847 => Ok(Self::Shock),
            4848 => Ok(Self::Drown),
            4873 => Ok(Self::Retrace),
            4857 => Ok(Self::BlazeSpikes),
            4858 => Ok(Self::IceSpikes),
            4859 => Ok(Self::ShockSpikes),
            4869 => Ok(Self::Warp),
            4870 => Ok(Self::WarpII),
            4871 => Ok(Self::Escape),
            4872 => Ok(Self::Tractor),
            4884 => Ok(Self::BlindII),

            4782 => Ok(Self::Firaga),
            4783 => Ok(Self::FiragaII),
            4784 => Ok(Self::FiragaIII),
            4787 => Ok(Self::Blizzaga),
            4788 => Ok(Self::BlizzagaII),
            4789 => Ok(Self::BlizzagaIII),
            4792 => Ok(Self::Aeroga),
            4793 => Ok(Self::AerogaII),
            4794 => Ok(Self::AerogaIII),
            4797 => Ok(Self::Stonega),
            4798 => Ok(Self::StonegaII),
            4799 => Ok(Self::StonegaIII),
            4802 => Ok(Self::Thundaga),
            4803 => Ok(Self::ThundagaII),
            4804 => Ok(Self::ThundagaIII),
            4807 => Ok(Self::Waterga),
            4808 => Ok(Self::WatergaII),
            4809 => Ok(Self::WatergaIII),
            4660 => Ok(Self::ShellV),
            4690 => Ok(Self::Baramnesia),
            4691 => Ok(Self::Baramnesra),
            4834 => Ok(Self::PoisongaII),
            4856 => Ok(Self::AspirII),
            5103 => Ok(Self::Crusade),
            5085 => Ok(Self::RegenIV),
            4916 => Ok(Self::Fira),
            4917 => Ok(Self::FiraII),
            4918 => Ok(Self::Blizzara),
            4919 => Ok(Self::BlizzaraII),
            4920 => Ok(Self::Aera),
            4921 => Ok(Self::AeraII),
            4922 => Ok(Self::Stonera),
            4923 => Ok(Self::StoneraII),
            4924 => Ok(Self::Thundara),
            4925 => Ok(Self::ThundaraII),
            4926 => Ok(Self::Watera),
            4927 => Ok(Self::WateraII),
            4614 => Ok(Self::CureVI),
            4619 => Ok(Self::CuragaV),
            4630 => Ok(Self::HolyII),
            4655 => Ok(Self::ProtectV),
            4756 => Ok(Self::FireV),
            4761 => Ok(Self::BlizzardV),
            4766 => Ok(Self::AeroV),
            4771 => Ok(Self::StoneV),
            4776 => Ok(Self::ThunderV),
            4781 => Ok(Self::WaterV),
            4850 => Ok(Self::RefreshII),
            5082 => Ok(Self::CuraII),
            5083 => Ok(Self::CuraIII),
            4890 => Ok(Self::Firaja),
            4891 => Ok(Self::Blizzaja),
            4892 => Ok(Self::Aeroja),
            4893 => Ok(Self::Stoneja),
            4894 => Ok(Self::Thundaja),
            4895 => Ok(Self::Waterja),
            5086 => Ok(Self::RegenV),
            6053 => Ok(Self::Sandstorm),
            6050 => Ok(Self::Rainstorm),
            6054 => Ok(Self::Windstorm),
            6049 => Ok(Self::Firestorm),
            6052 => Ok(Self::Hailstorm),
            6051 => Ok(Self::Thunderstorm),
            6056 => Ok(Self::Voidstorm),
            6055 => Ok(Self::Aurorastorm),
            6058 => Ok(Self::Klimaform),
            4912 => Ok(Self::Distract),
            4914 => Ok(Self::Frazzle),
            5104 => Ok(Self::Flurry),
            4849 => Ok(Self::Addle),
            4825 => Ok(Self::GravityII),
            4692 => Ok(Self::HasteII),
            4705 => Ok(Self::Temper),
            4706 => Ok(Self::Enlight),
            4707 => Ok(Self::Endark),
            4913 => Ok(Self::DistractII),
            4915 => Ok(Self::FrazzleII),
            5105 => Ok(Self::FlurryII),
            4863 => Ok(Self::Break),
            4887 => Ok(Self::AbsorbAttri),
            5101 => Ok(Self::Arise),
            5094 => Ok(Self::BoostStr),
            5095 => Ok(Self::BoostDex),
            5096 => Ok(Self::BoostVit),
            5097 => Ok(Self::BoostAgi),
            5098 => Ok(Self::BoostInt),
            5099 => Ok(Self::BoostMnd),
            5100 => Ok(Self::BoostChr),
            5087 => Ok(Self::GainStr),
            5088 => Ok(Self::GainDex),
            5089 => Ok(Self::GainVit),
            5090 => Ok(Self::GainAgi),
            5091 => Ok(Self::GainInt),
            5092 => Ok(Self::GainMnd),
            5093 => Ok(Self::GainChr),
            4646 => Ok(Self::Banishga),
            4647 => Ok(Self::BanishgaII),
            4703 => Ok(Self::Esuna),
            4702 => Ok(Self::Sacrifice),
            4751 => Ok(Self::Erase),
            4721 => Ok(Self::Repose),
            4701 => Ok(Self::Cura),
            4621 => Ok(Self::RaiseII),
            4629 => Ok(Self::Holy),
            4636 => Ok(Self::Banish),
            4637 => Ok(Self::BanishII),
            4638 => Ok(Self::BanishIII),
            4662 => Ok(Self::Stoneskin),
            4622 => Ok(Self::Poisona),
            4624 => Ok(Self::Blindna),
            4623 => Ok(Self::Paralyna),
            4625 => Ok(Self::Silena),
            4626 => Ok(Self::Stona),
            4627 => Ok(Self::Viruna),
            4628 => Ok(Self::Cursna),
            4631 => Ok(Self::Dia),
            4632 => Ok(Self::DiaII),
            4633 => Ok(Self::DiaIII),
            6569 => Ok(Self::SlowII),
            6570 => Ok(Self::ParalyzeII),
            4641 => Ok(Self::Diaga),
            4664 => Ok(Self::Slow),
            4666 => Ok(Self::Paralyze),
            4667 => Ok(Self::Silence),
            4824 => Ok(Self::Gravity),
            4828 => Ok(Self::Poison),
            4829 => Ok(Self::PoisonII),
            4838 => Ok(Self::Bio),
            4839 => Ok(Self::BioII),
            4853 => Ok(Self::Drain),
            4855 => Ok(Self::Aspir),
            4861 => Ok(Self::Sleep),
            4862 => Ok(Self::Blind),
            4866 => Ok(Self::Bind),
            4867 => Ok(Self::SleepII),
            4868 => Ok(Self::Dispel),
            4881 => Ok(Self::Sleepga),
            4882 => Ok(Self::SleepgaII),
            4833 => Ok(Self::Poisonga),

            4651 => Ok(Self::Protect),
            4652 => Ok(Self::ProtectII),
            4653 => Ok(Self::ProtectIII),
            4654 => Ok(Self::ProtectIV),
            4656 => Ok(Self::Shell),
            4657 => Ok(Self::ShellII),
            4658 => Ok(Self::ShellIII),
            4659 => Ok(Self::ShellIV),
            4716 => Ok(Self::Regen),
            4718 => Ok(Self::RegenII),
            4719 => Ok(Self::RegenIII),
            4717 => Ok(Self::Refresh),
            4665 => Ok(Self::Haste),
            4661 => Ok(Self::Blink),
            4663 => Ok(Self::Aquaveil),
            4860 => Ok(Self::Stun),
            4720 => Ok(Self::Flash),
            4708 => Ok(Self::Enfire),
            4709 => Ok(Self::Enblizzard),
            4710 => Ok(Self::Enaero),
            4711 => Ok(Self::Enstone),
            4712 => Ok(Self::Enthunder),
            4713 => Ok(Self::Enwater),
            4722 => Ok(Self::EnfireII),
            4723 => Ok(Self::EnblizzardII),
            4724 => Ok(Self::EnaeroII),
            4725 => Ok(Self::EnstoneII),
            4726 => Ok(Self::EnthunderII),
            4727 => Ok(Self::EnwaterII),
            4615 => Ok(Self::Curaga),
            4616 => Ok(Self::CuragaII),
            4617 => Ok(Self::CuragaIII),
            4618 => Ok(Self::CuragaIV),
            4620 => Ok(Self::Raise),
            4609 => Ok(Self::Cure),
            4767 => Ok(Self::Stone),
            4610 => Ok(Self::CureII),
            4611 => Ok(Self::CureIII),
            4612 => Ok(Self::CureIV),
            4613 => Ok(Self::CureV),
            4752 => Ok(Self::Fire),
            4753 => Ok(Self::FireII),
            4754 => Ok(Self::FireIII),
            4755 => Ok(Self::FireIV),
            4757 => Ok(Self::Blizzard),
            4758 => Ok(Self::BlizzardII),
            4759 => Ok(Self::BlizzardIII),
            4760 => Ok(Self::BlizzardIV),
            4762 => Ok(Self::Aero),
            4763 => Ok(Self::AeroII),
            4764 => Ok(Self::AeroIII),
            4765 => Ok(Self::AeroIV),
            4768 => Ok(Self::StoneII),
            4769 => Ok(Self::StoneIII),
            4770 => Ok(Self::StoneIV),
            4772 => Ok(Self::Thunder),
            4773 => Ok(Self::ThunderII),
            4774 => Ok(Self::ThunderIII),
            4775 => Ok(Self::ThunderIV),
            4777 => Ok(Self::Water),
            4778 => Ok(Self::WaterII),
            4779 => Ok(Self::WaterIII),
            4780 => Ok(Self::WaterIV),
            _ => Err("Unknown supported scroll.".into()),
        }
    }
    pub fn spell(self) -> Spell {
        match self {
            Self::Barfire => Spell::Barfire,
            Self::Barblizzard => Spell::Barblizzard,
            Self::Baraero => Spell::Baraero,
            Self::Barstone => Spell::Barstone,
            Self::Barthunder => Spell::Barthunder,
            Self::Barwater => Spell::Barwater,
            Self::Barfira => Spell::Barfira,
            Self::Barblizzara => Spell::Barblizzara,
            Self::Baraera => Spell::Baraera,
            Self::Barstonra => Spell::Barstonra,
            Self::Barthundra => Spell::Barthundra,
            Self::Barwatera => Spell::Barwatera,
            Self::Barsleep => Spell::Barsleep,
            Self::Barpoison => Spell::Barpoison,
            Self::Barparalyze => Spell::Barparalyze,
            Self::Barblind => Spell::Barblind,
            Self::Barsilence => Spell::Barsilence,
            Self::Barpetrify => Spell::Barpetrify,
            Self::Barvirus => Spell::Barvirus,
            Self::RecallJugner => Spell::RecallJugner,
            Self::RecallPashh => Spell::RecallPashh,
            Self::RecallMeriph => Spell::RecallMeriph,
            Self::Barsleepra => Spell::Barsleepra,
            Self::Barpoisonra => Spell::Barpoisonra,
            Self::Barparalyzra => Spell::Barparalyzra,
            Self::Barblindra => Spell::Barblindra,
            Self::Barsilencera => Spell::Barsilencera,
            Self::Barpetra => Spell::Barpetra,
            Self::Barvira => Spell::Barvira,
            Self::Auspice => Spell::Auspice,
            Self::Phalanx => Spell::Phalanx,
            Self::PhalanxII => Spell::PhalanxII,
            Self::TeleportYhoat => Spell::TeleportYhoat,
            Self::TeleportAltep => Spell::TeleportAltep,
            Self::TeleportHolla => Spell::TeleportHolla,
            Self::TeleportDem => Spell::TeleportDem,
            Self::TeleportMea => Spell::TeleportMea,
            Self::Protectra => Spell::Protectra,
            Self::ProtectraII => Spell::ProtectraII,
            Self::ProtectraIII => Spell::ProtectraIII,
            Self::ProtectraIV => Spell::ProtectraIV,
            Self::ProtectraV => Spell::ProtectraV,
            Self::Shellra => Spell::Shellra,
            Self::ShellraII => Spell::ShellraII,
            Self::ShellraIII => Spell::ShellraIII,
            Self::ShellraIV => Spell::ShellraIV,
            Self::ShellraV => Spell::ShellraV,
            Self::Reraise => Spell::Reraise,
            Self::Invisible => Spell::Invisible,
            Self::Sneak => Spell::Sneak,
            Self::Deodorize => Spell::Deodorize,
            Self::TeleportVahzl => Spell::TeleportVahzl,
            Self::RaiseIII => Spell::RaiseIII,
            Self::ReraiseII => Spell::ReraiseII,
            Self::ReraiseIII => Spell::ReraiseIII,
            Self::Flare => Spell::Flare,
            Self::FlareII => Spell::FlareII,
            Self::Freeze => Spell::Freeze,
            Self::FreezeII => Spell::FreezeII,
            Self::Tornado => Spell::Tornado,
            Self::TornadoII => Spell::TornadoII,
            Self::Quake => Spell::Quake,
            Self::QuakeII => Spell::QuakeII,
            Self::Burst => Spell::Burst,
            Self::BurstII => Spell::BurstII,
            Self::Flood => Spell::Flood,
            Self::FloodII => Spell::FloodII,
            Self::BioIII => Spell::BioIII,
            Self::Burn => Spell::Burn,
            Self::Frost => Spell::Frost,
            Self::Choke => Spell::Choke,
            Self::Rasp => Spell::Rasp,
            Self::Shock => Spell::Shock,
            Self::Drown => Spell::Drown,
            Self::Retrace => Spell::Retrace,
            Self::BlazeSpikes => Spell::BlazeSpikes,
            Self::IceSpikes => Spell::IceSpikes,
            Self::ShockSpikes => Spell::ShockSpikes,
            Self::Warp => Spell::Warp,
            Self::WarpII => Spell::WarpII,
            Self::Escape => Spell::Escape,
            Self::Tractor => Spell::Tractor,
            Self::BlindII => Spell::BlindII,

            Self::Firaga => Spell::Firaga,
            Self::FiragaII => Spell::FiragaII,
            Self::FiragaIII => Spell::FiragaIII,
            Self::Blizzaga => Spell::Blizzaga,
            Self::BlizzagaII => Spell::BlizzagaII,
            Self::BlizzagaIII => Spell::BlizzagaIII,
            Self::Aeroga => Spell::Aeroga,
            Self::AerogaII => Spell::AerogaII,
            Self::AerogaIII => Spell::AerogaIII,
            Self::Stonega => Spell::Stonega,
            Self::StonegaII => Spell::StonegaII,
            Self::StonegaIII => Spell::StonegaIII,
            Self::Thundaga => Spell::Thundaga,
            Self::ThundagaII => Spell::ThundagaII,
            Self::ThundagaIII => Spell::ThundagaIII,
            Self::Waterga => Spell::Waterga,
            Self::WatergaII => Spell::WatergaII,
            Self::WatergaIII => Spell::WatergaIII,
            Self::ShellV => Spell::ShellV,
            Self::Baramnesia => Spell::Baramnesia,
            Self::Baramnesra => Spell::Baramnesra,
            Self::PoisongaII => Spell::PoisongaII,
            Self::AspirII => Spell::AspirII,
            Self::Crusade => Spell::Crusade,
            Self::RegenIV => Spell::RegenIV,
            Self::Fira => Spell::Fira,
            Self::FiraII => Spell::FiraII,
            Self::Blizzara => Spell::Blizzara,
            Self::BlizzaraII => Spell::BlizzaraII,
            Self::Aera => Spell::Aera,
            Self::AeraII => Spell::AeraII,
            Self::Stonera => Spell::Stonera,
            Self::StoneraII => Spell::StoneraII,
            Self::Thundara => Spell::Thundara,
            Self::ThundaraII => Spell::ThundaraII,
            Self::Watera => Spell::Watera,
            Self::WateraII => Spell::WateraII,
            Self::CureVI => Spell::CureVI,
            Self::CuragaV => Spell::CuragaV,
            Self::HolyII => Spell::HolyII,
            Self::ProtectV => Spell::ProtectV,
            Self::FireV => Spell::FireV,
            Self::BlizzardV => Spell::BlizzardV,
            Self::AeroV => Spell::AeroV,
            Self::StoneV => Spell::StoneV,
            Self::ThunderV => Spell::ThunderV,
            Self::WaterV => Spell::WaterV,
            Self::RefreshII => Spell::RefreshII,
            Self::CuraII => Spell::CuraII,
            Self::CuraIII => Spell::CuraIII,
            Self::Firaja => Spell::Firaja,
            Self::Blizzaja => Spell::Blizzaja,
            Self::Aeroja => Spell::Aeroja,
            Self::Stoneja => Spell::Stoneja,
            Self::Thundaja => Spell::Thundaja,
            Self::Waterja => Spell::Waterja,
            Self::RegenV => Spell::RegenV,
            Self::Sandstorm => Spell::Sandstorm,
            Self::Rainstorm => Spell::Rainstorm,
            Self::Windstorm => Spell::Windstorm,
            Self::Firestorm => Spell::Firestorm,
            Self::Hailstorm => Spell::Hailstorm,
            Self::Thunderstorm => Spell::Thunderstorm,
            Self::Voidstorm => Spell::Voidstorm,
            Self::Aurorastorm => Spell::Aurorastorm,
            Self::Klimaform => Spell::Klimaform,
            Self::Distract => Spell::Distract,
            Self::Frazzle => Spell::Frazzle,
            Self::Flurry => Spell::Flurry,
            Self::Addle => Spell::Addle,
            Self::GravityII => Spell::GravityII,
            Self::HasteII => Spell::HasteII,
            Self::Temper => Spell::Temper,
            Self::Enlight => Spell::Enlight,
            Self::Endark => Spell::Endark,
            Self::DistractII => Spell::DistractII,
            Self::FrazzleII => Spell::FrazzleII,
            Self::FlurryII => Spell::FlurryII,
            Self::Break => Spell::Break,
            Self::AbsorbAttri => Spell::AbsorbAttri,
            Self::Arise => Spell::Arise,
            Self::BoostStr => Spell::BoostStr,
            Self::BoostDex => Spell::BoostDex,
            Self::BoostVit => Spell::BoostVit,
            Self::BoostAgi => Spell::BoostAgi,
            Self::BoostInt => Spell::BoostInt,
            Self::BoostMnd => Spell::BoostMnd,
            Self::BoostChr => Spell::BoostChr,
            Self::GainStr => Spell::GainStr,
            Self::GainDex => Spell::GainDex,
            Self::GainVit => Spell::GainVit,
            Self::GainAgi => Spell::GainAgi,
            Self::GainInt => Spell::GainInt,
            Self::GainMnd => Spell::GainMnd,
            Self::GainChr => Spell::GainChr,
            Self::Banishga => Spell::Banishga,
            Self::BanishgaII => Spell::BanishgaII,
            Self::Esuna => Spell::Esuna,
            Self::Sacrifice => Spell::Sacrifice,
            Self::Erase => Spell::Erase,
            Self::Repose => Spell::Repose,
            Self::Cura => Spell::Cura,
            Self::RaiseII => Spell::RaiseII,
            Self::Haste => Spell::Haste,
            Self::Blink => Spell::Blink,
            Self::Aquaveil => Spell::Aquaveil,
            Self::Stun => Spell::Stun,
            Self::Flash => Spell::Flash,
            Self::EnfireII => Spell::EnfireII,
            Self::EnblizzardII => Spell::EnblizzardII,
            Self::EnaeroII => Spell::EnaeroII,
            Self::EnstoneII => Spell::EnstoneII,
            Self::EnthunderII => Spell::EnthunderII,
            Self::EnwaterII => Spell::EnwaterII,
            Self::SlowII => Spell::SlowII,
            Self::ParalyzeII => Spell::ParalyzeII,
            _ => Spell::decode((self as u32 - 4608) as u16).expect("verified spell"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Absorption,
    RemoveParalyze,
    RemoveSilence,
    Enfeeble,
    AbsorbHp,
    AbsorbMp,
    Defense,
    MagicDefense,
    Regeneration,
    Refresh,
    AttackSpeed,
    RestoreHp,
    RestorePartyHp,
    Raise,
    EarthDamage,
    FireDamage,
    IceDamage,
    WindDamage,
    LightningDamage,
    WaterDamage,
    LightDamage,
    RemovePoison,
    RemoveBlind,
    RemovePetrify,
    RemoveVirus,
    RemoveCurse,
    Esuna,
    Sacrifice,
    Erase,
    Blink,
    Aquaveil,
    Enspell,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingSource {
    OwnedClient,
    July2013Revision,
    WindowerResource,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub spell: Spell,
    pub scroll: Scroll,
    pub label: &'static str,
    pub mp: u16,
    pub casting_ticks: u16,
    pub recast_ticks: u16,
    pub initial_job_levels: [u8; 6],
    /// Required levels for the roster-only jobs, in [`crate::jobs::Job::ROSTER`]
    /// order after the encoded six; zero means unavailable. Excluded from every
    /// stored identity that binds the encoded columns, so authoring a new job's
    /// eligibility never invalidates a save.
    pub roster_job_levels: [u8; crate::jobs::ROSTER_EXTRA],
    pub effect: Effect,
    pub timing_source: TimingSource,
}
impl Definition {
    /// The longest recast a save may hold: this one, or the spell's older one
    /// (`spell_power::older_cost`).
    pub fn recast_bound(&self) -> u16 {
        crate::spell_power::older_cost(self.spell as u16)
            .map_or(self.recast_ticks, |c| c.recast.max(self.recast_ticks))
    }
    /// The longest cast a save may hold, as [`Self::recast_bound`].
    pub fn cast_bound(&self) -> u16 {
        crate::spell_power::older_cost(self.spell as u16)
            .map_or(self.casting_ticks, |c| c.cast.max(self.casting_ticks))
    }
    /// The full cast time of a cast that has run `elapsed` ticks with
    /// `remaining` of its recast left: today's, or the older one a save was
    /// made under. `None` when they fit neither.
    pub fn paid_cast(&self, elapsed: u16, remaining: u16) -> Option<u16> {
        [
            Some((self.casting_ticks, self.recast_ticks)),
            crate::spell_power::older_cost(self.spell as u16).map(|c| (c.cast, c.recast)),
            // 0.142.0-rc14 and before: the table's own recast.
            crate::spell_power::table_recast(self.spell as u16)
                .map(|recast| (self.casting_ticks, recast)),
        ]
        .into_iter()
        .flatten()
        .find(|(cast, recast)| elapsed <= *cast && remaining == recast.saturating_sub(elapsed))
        .map(|(cast, _)| cast)
    }
    pub fn required_level(self, job: Job) -> Option<u8> {
        // Roster-only jobs read their own columns; indexing the encoded six by a
        // larger job value would panic.
        if self.spell.expansion() {
            return crate::expansion_magic::level(self.spell, job);
        }
        let level = match job.frozen() {
            Some(slot) => self.initial_job_levels[slot],
            None => crate::roster_magic::roster_level(self.spell, job).unwrap_or(0),
        };
        // re791: a spell the job learns only above 75 in retail.
        let level = if level == 0 {
            crate::post75::spell_level(self.spell as u16, job).unwrap_or(0)
        } else {
            level
        };
        (level != 0).then_some(level)
    }
    pub fn eligible(self, job: Job, level: u8) -> bool {
        (1..=99).contains(&level)
            && self
                .required_level(job)
                .is_some_and(|required| level >= required)
    }
}
// Conversion uses the host's60Hz clock. Cure's client quarter-second fields
// infer2s/5s; Stone explicitly uses the documented2013 post-adjustment revision.
const DEFINITIONS: [Definition; 2] = [
    Definition {
        spell: Spell::Cure,
        scroll: Scroll::Cure,
        label: "Cure",
        mp: 8,
        casting_ticks: 120,
        recast_ticks: 300,
        initial_job_levels: [0, 0, 1, 0, 3, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::RestoreHp,
        timing_source: TimingSource::OwnedClient,
    },
    Definition {
        spell: Spell::Stone,
        scroll: Scroll::Stone,
        label: "Stone",
        mp: 4,
        casting_ticks: 30,
        recast_ticks: 120,
        initial_job_levels: [0, 0, 0, 1, 4, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::EarthDamage,
        timing_source: TimingSource::July2013Revision,
    },
];
/// Build career learning rules from the real spell definitions and caller-supplied
/// EXP thresholds. No retail EXP table or implicit legacy-knowledge migration.
pub fn career_rules(thresholds: Vec<u32>) -> Result<crate::jobs::Rules, String> {
    crate::jobs::Rules::new(
        thresholds,
        DEFINITIONS
            .into_iter()
            .map(|definition| {
                Ok(crate::jobs::SpellRule {
                    id: crate::jobs::SpellId::new(definition.spell as u16)?,
                    levels: definition.initial_job_levels,
                    // Roster-only eligibility is authored in the appended roster
                    // table, so the frozen spell rows stay byte-identical and their
                    // stored identity never moves.
                    roster_levels: crate::roster_magic::levels(definition.spell),
                })
            })
            .collect::<Result<Vec<_>, String>>()?,
    )
}

/// Binds the explicit definitions and60Hz conversion, separate from old careers.
pub fn identity() -> u64 {
    let mut bytes = b"own-real-starter-spells-v1".to_vec();
    bytes.extend(60u16.to_le_bytes());
    for definition in DEFINITIONS {
        bytes.extend((definition.spell as u16).to_le_bytes());
        bytes.extend((definition.scroll as u32).to_le_bytes());
        bytes.extend(definition.mp.to_le_bytes());
        bytes.extend(definition.casting_ticks.to_le_bytes());
        bytes.extend(definition.recast_ticks.to_le_bytes());
        bytes.extend(definition.initial_job_levels);
        bytes.push(match definition.effect {
            Effect::RestoreHp => 1,
            Effect::EarthDamage => 2,
            _ => unreachable!("frozen two spell identity"),
        });
        bytes.push(match definition.timing_source {
            TimingSource::OwnedClient => 1,
            TimingSource::July2013Revision => 2,
            TimingSource::WindowerResource => 3,
        });
    }
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}
/// Own playable starter balance; retail stat/effect formulas remain unimplemented.
/// Schema9 binds this policy separately from schema8's learning/cast-record foundation.
pub const CURE_STARTER_HP: u16 = 30;
pub const STONE_STARTER_DAMAGE: u16 = 15;
pub const STARTER_RANGE_METRES: f32 = 10.;
pub fn cast_mechanics_identity() -> u64 {
    use std::sync::OnceLock;
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-real-starter-cast-runtime-v1".to_vec();
        bytes.extend(mechanics_identity().to_le_bytes());
        bytes.extend(CURE_STARTER_HP.to_le_bytes());
        bytes.extend(STONE_STARTER_DAMAGE.to_le_bytes());
        bytes.extend(STARTER_RANGE_METRES.to_bits().to_le_bytes());
        bytes.extend(
            b"paid-start;incoming-before-impact;movement-interrupt;manafont-living-protection",
        );
        bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}

/// Schema8 retains schema7 abilities/resources/interruption and selects real
/// spell learning semantics. Legacy knowledge is archived without conversion.
pub fn mechanics_identity() -> u64 {
    use std::sync::OnceLock;
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-real-spell-career-v1".to_vec();
        bytes.extend(crate::job_content::interruption_identity().to_le_bytes());
        bytes.extend(identity().to_le_bytes());
        // Archived prototype keys occupy bits0/1 at career byte182, never the real bitset.
        for scroll in crate::job_content::StarterScroll::ALL {
            bytes.extend(scroll.spell().value().to_le_bytes());
        }
        bytes.extend([182, 2]);
        bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cooldowns {
    pub(crate) remaining: [u16; SPELL_SLOT_COUNT],
}
impl Default for Cooldowns {
    fn default() -> Self {
        Self {
            remaining: [0; SPELL_SLOT_COUNT],
        }
    }
}
impl Cooldowns {
    pub fn remaining(self, spell: Spell) -> u16 {
        self.remaining.get(spell.index()).copied().unwrap_or(0)
    }
    /// Starts only this spell's recast, without extending an already running timer.
    /// The future cast authority chooses the recast-start event explicitly.
    pub fn start(&mut self, spell: Spell) -> bool {
        let Some(timer) = self.remaining.get_mut(spell.index()) else {
            return false;
        };
        if *timer != 0 {
            return false;
        }
        *timer = spell.definition().recast_ticks;
        true
    }
    /// Called once per accepted simulation tick; never reads wall/offline time.
    pub fn advance_tick(&mut self) {
        for timer in &mut self.remaining {
            *timer = timer.saturating_sub(1);
        }
    }
    pub fn encode(self) -> [u8; COOLDOWN_RECORD_SIZE] {
        let mut bytes = [0; COOLDOWN_RECORD_SIZE];
        bytes[..4].copy_from_slice(b"SCD1");
        bytes[4..12].copy_from_slice(&identity().to_le_bytes());
        assert!(
            self.remaining[2..].iter().all(|v| *v == 0),
            "Expanded recasts require magic extension"
        );
        for (i, timer) in self.remaining[..2].iter().enumerate() {
            bytes[12 + 2 * i..14 + 2 * i].copy_from_slice(&timer.to_le_bytes());
        }
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != COOLDOWN_RECORD_SIZE
            || &bytes[..4] != b"SCD1"
            || u64::from_le_bytes(bytes[4..12].try_into().unwrap()) != identity()
        {
            return Err("Invalid spell recast record or rule identity.".into());
        }
        let mut remaining = [0; SPELL_SLOT_COUNT];
        for i in 0..2 {
            remaining[i] = u16::from_le_bytes(bytes[12 + 2 * i..14 + 2 * i].try_into().unwrap());
        }
        if Spell::ALL
            .into_iter()
            .any(|spell| remaining[spell.index()] > spell.definition().recast_ticks)
        {
            return Err("Spell recast exceeds its bound.".into());
        }
        Ok(Self { remaining })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The ranges BG-Wiki gives (tester report, 0.142.0-rc14).
    #[test]
    fn elemental_damage_banish_and_aspir_reach_21_and_the_rest_20() {
        for spell in [
            Spell::Stone,
            Spell::StoneIV,
            Spell::Firaga,
            Spell::Banish,
            Spell::Banishga,
            Spell::Aspir,
        ] {
            assert_eq!(spell.range(), 21., "{spell:?}");
        }
        for spell in [
            Spell::Cure,
            Spell::Dia,
            Spell::Sleep,
            Spell::Bind,
            Spell::Drain,
            Spell::Stun,
            Spell::Raise,
        ] {
            assert_eq!(spell.range(), 20., "{spell:?}");
        }
    }
    #[test]
    fn real_ids_learning_boundaries_and_timing_sources_are_explicit() {
        assert_eq!(Spell::decode(1).unwrap(), Spell::Cure);
        assert_eq!(Scroll::decode(4767).unwrap().spell(), Spell::Stone);
        // re801: 226 (Poisonga II) joined the expansion catalog; 148 (Fire V)
        // joined it with the level 76-99 tiers.
        for id in [0, 227, 505, u16::MAX] {
            assert!(Spell::decode(id).is_err());
        }
        assert!(Scroll::decode(4).is_err());
        assert!(Scroll::decode(5).is_err());
        assert!(!Spell::Cure.definition().eligible(Job::WhiteMage, 0));
        assert!(Spell::Cure.definition().eligible(Job::WhiteMage, 1));
        assert!(!Spell::Cure.definition().eligible(Job::RedMage, 2));
        assert!(Spell::Cure.definition().eligible(Job::RedMage, 3));
        for job in [Job::Warrior, Job::Monk, Job::BlackMage, Job::Thief] {
            assert!(!Spell::Cure.definition().eligible(job, 99));
        }
        assert!(!Spell::Cure.definition().eligible(Job::WhiteMage, 100));
        assert!(!Spell::Stone.definition().eligible(Job::RedMage, 3));
        assert!(Spell::Stone.definition().eligible(Job::RedMage, 4));
        assert_eq!(
            Spell::Cure.definition().timing_source,
            TimingSource::OwnedClient
        );
        assert_eq!(
            Spell::Stone.definition().timing_source,
            TimingSource::July2013Revision
        );
    }
    #[test]
    fn independent_recasts_resume_exactly_without_restart_extension() {
        let mut timers = Cooldowns::default();
        assert!(timers.start(Spell::Cure));
        for _ in 0..50 {
            timers.advance_tick();
        }
        assert!(timers.start(Spell::Stone));
        let mut restored = Cooldowns::decode(&timers.encode()).unwrap();
        assert_eq!(restored, timers);
        assert!(!restored.start(Spell::Cure));
        assert!(!restored.start(Spell::Stone));
        for _ in 0..120 {
            timers.advance_tick();
            restored.advance_tick();
            assert_eq!(timers, restored);
        }
        assert_eq!(restored.remaining(Spell::Stone), 0);
        assert_eq!(restored.remaining(Spell::Cure), 130);
        assert!(restored.start(Spell::Stone));
        for _ in 0..130 {
            restored.advance_tick();
        }
        assert_eq!(restored, Cooldowns::default());
        restored.advance_tick();
        assert_eq!(restored, Cooldowns::default());
    }
    #[test]
    fn real_learning_rules_resume_knowledge_and_reject_legacy_rules() {
        use crate::jobs::{Career, SpellId};
        let rules = career_rules(vec![0, 100, 250, 500]).unwrap();
        let cure = SpellId::new(Spell::Cure as u16).unwrap();
        let stone = SpellId::new(Spell::Stone as u16).unwrap();
        let mut career = Career::start(Job::RedMage, &rules);
        assert!(!career.learn(cure, &rules).unwrap());
        career.award(250, &rules).unwrap();
        assert!(career.learn(cure, &rules).unwrap());
        assert!(!career.learn(stone, &rules).unwrap());
        career.award(250, &rules).unwrap();
        assert!(career.learn(stone, &rules).unwrap());
        let bytes = career.encode(&rules).unwrap();
        let resumed = Career::decode(&bytes, &rules).unwrap();
        assert_eq!(resumed, career);
        assert!(resumed.can_cast(cure, &rules).unwrap());
        assert!(resumed.can_cast(stone, &rules).unwrap());
        assert!(Career::decode(&bytes, crate::job_content::prototype().unwrap()).is_err());
        assert!(career_rules(vec![0, 100]).is_err());
    }

    #[test]
    fn owned_resources_confirm_core_definitions_when_available() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let load = |slot| {
            std::fs::read(formats::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let items = load(5);
        let catalog =
            formats::spell_catalog::decode(&load(11), &load(55702), &load(55734)).unwrap();
        for spell in Spell::ALL {
            let definition = spell.definition();
            let resource = &catalog[spell as usize];
            assert_eq!(resource.name_bytes, definition.label.as_bytes());
            let item = definition.scroll as u32;
            let at = (item - 4096) as usize * formats::scroll::RECORD_SIZE;
            let scroll = formats::scroll::ScrollRecord::decode(
                &items[at..at + formats::scroll::RECORD_SIZE],
                item,
            )
            .unwrap();
            let levels = formats::scroll::starter_initial_levels(resource, &scroll)
                .unwrap()
                .map(|v| v.unwrap_or(0));
            assert_eq!(definition.initial_job_levels, levels);
            let timing = match spell {
                Spell::Cure => formats::spell_timing::Timing {
                    mp: u16::from_le_bytes(resource.numeric.prefix[10..12].try_into().unwrap()),
                    casting_ms: u32::from(resource.numeric.prefix[12]) * 250,
                    recast_ms: u32::from(resource.numeric.prefix[13]) * 250,
                },
                Spell::Stone => formats::spell_timing::july_2013_tier_one(spell as u16).unwrap(),
                _ => unreachable!("legacy list"),
            };
            assert_eq!(definition.mp, timing.mp);
            assert_eq!(
                u32::from(definition.casting_ticks) * 1000,
                timing.casting_ms * 60
            );
            assert_eq!(
                u32::from(definition.recast_ticks) * 1000,
                timing.recast_ms * 60
            );
        }
    }

    #[test]
    fn recast_codec_rejects_truncation_future_rules_and_out_of_bounds() {
        let bytes = Cooldowns::default().encode();
        for n in 0..bytes.len() {
            assert!(Cooldowns::decode(&bytes[..n]).is_err());
        }
        for at in [0, 3, 4, 11] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Cooldowns::decode(&bad).is_err());
        }
        for (at, value) in [(12, 301u16), (14, 121)] {
            let mut bad = bytes;
            bad[at..at + 2].copy_from_slice(&value.to_le_bytes());
            assert!(Cooldowns::decode(&bad).is_err());
        }
        let mut oversized = bytes.to_vec();
        oversized.push(0);
        assert!(Cooldowns::decode(&oversized).is_err());
    }
}
