//! Authored finite local gestures, advanced by the authority's fixed ticks.
//!
//! Stage S3p: besides Wave and Bow, every standing emote whose original
//! routine resolves on all eight bodies (SPEC-pc-bodies §4.3: command id →
//! code from the owned standing table, file = EMOTE + (code >> 3), routine
//! `em0` + (code & 7), one op 0x05 clip step). Their wire value is 0x100 +
//! the command id. Their world window is the owned routine's D plus its
//! blend-out (equal on all eight bodies); Wave and Bow keep their authored
//! windows. Not offered: /smile, /slap, /stare, /muted, /doze and /grin (−2,
//! not allowed standing) and /dance (its routine is empty: text only).
//!
//! Stage S3r (SPEC-emotes-2): routine emotes. /salute (param = the nation,
//! 0 San d'Oria, 1 Bastok, 2 Windurst), /dance1–4 (ids 65–68), the chair
//! sit / hold / stand (ids 45–47), /jobemote (id 74, param = main job − 1)
//! and /aim (id 96, variant by ranged weapon). Their windows are the longest
//! routine (last step end plus its blend-out) over the eight bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    Wave = 0,
    Bow = 1,
    Point = 0x100,
    Kneel = 0x103,
    Laugh = 0x104,
    Cry = 0x105,
    No = 0x106,
    Yes = 0x107,
    Goodbye = 0x109,
    Welcome = 0x10a,
    Joy = 0x10b,
    Cheer = 0x10c,
    Clap = 0x10d,
    Praise = 0x10e,
    Poke = 0x110,
    Stagger = 0x112,
    Sigh = 0x113,
    Comfort = 0x114,
    Surprised = 0x115,
    Amazed = 0x116,
    Blush = 0x118,
    Angry = 0x119,
    Upset = 0x11a,
    Panic = 0x11d,
    Think = 0x120,
    Fume = 0x121,
    Doubt = 0x122,
    Sulk = 0x123,
    Psych = 0x124,
    Huh = 0x125,
    Shocked = 0x126,
    Hurray = 0x12b,
    Toss = 0x12c,
    // Stage S3r: routine emotes (SPEC-emotes-2). Plain ids keep 0x100 + id;
    // a parameterised id is 0x10000 + (id << 8) + param.
    SaluteSanDoria = 0x10200,
    SaluteBastok = 0x10201,
    SaluteWindurst = 0x10202,
    ChairSit = 0x12d,
    ChairHold = 0x12e,
    ChairStand = 0x12f,
    Dance1 = 0x141,
    Dance2 = 0x142,
    Dance3 = 0x143,
    Dance4 = 0x144,
    JobWarrior = 0x14a00,
    JobMonk = 0x14a01,
    JobWhiteMage = 0x14a02,
    JobBlackMage = 0x14a03,
    JobRedMage = 0x14a04,
    JobThief = 0x14a05,
    JobDarkKnight = 0x14a07,
    JobRanger = 0x14a0a,
    JobNinja = 0x14a0c,
    JobCorsair = 0x14a10,
    AimBow = 0x16000,
    AimGun = 0x16001,
    AimThrow = 0x16002,
    // Stage S3s (SPEC-emotes-3): the remaining engine jobs' emotes, the
    // gathering routines (ids 40-42), id 39 and /bell (id 73, param =
    // note value - 6).
    JobPaladin = 0x14a06,
    JobBeastmaster = 0x14a08,
    JobBard = 0x14a09,
    JobSamurai = 0x14a0b,
    JobDragoon = 0x14a0d,
    JobSummoner = 0x14a0e,
    JobBlueMage = 0x14a0f,
    JobPuppetmaster = 0x14a11,
    JobDancer = 0x14a12,
    JobScholar = 0x14a13,
    // The Geomancer's and Rune Fencer's /jobemote: the client's routines
    // `em00` and `em01` of emote file 27 (codes 0xD8 and 0xD9 by the job
    // rule), on all eight bodies.
    JobGeomancer = 0x14a14,
    JobRuneFencer = 0x14a15,
    GatherAxe = 0x128,
    GatherPickaxe = 0x129,
    GatherSickle = 0x12a,
    Crouch = 0x127,
    Bell0 = 0x14900,
    Bell1 = 0x14901,
    Bell2 = 0x14902,
    Bell3 = 0x14903,
    Bell4 = 0x14904,
    Bell5 = 0x14905,
    Bell6 = 0x14906,
    Bell7 = 0x14907,
    Bell8 = 0x14908,
    Bell9 = 0x14909,
    Bell10 = 0x1490a,
    Bell11 = 0x1490b,
    Bell12 = 0x1490c,
    Bell13 = 0x1490d,
    Bell14 = 0x1490e,
    Bell15 = 0x1490f,
    Bell16 = 0x14910,
    Bell17 = 0x14911,
    Bell18 = 0x14912,
    Bell19 = 0x14913,
    Bell20 = 0x14914,
    Bell21 = 0x14915,
    Bell22 = 0x14916,
    Bell23 = 0x14917,
    Bell24 = 0x14918,
    /// Sitting on the ground (`/sit`): sit down, the seated loop, stand up.
    /// Not emotes of the original's emote table: the original moves a
    /// character through these by its animation state, and plays the
    /// body's own `sit0` and `sit2` routines. ENGINE: the wire values.
    SitDown = 0x1f000,
    SitHold = 0x1f001,
    SitUp = 0x1f002,
}
impl Kind {
    pub const ALL: [Self; 100] = [
        Self::Wave,
        Self::Bow,
        Self::Point,
        Self::Kneel,
        Self::Laugh,
        Self::Cry,
        Self::No,
        Self::Yes,
        Self::Goodbye,
        Self::Welcome,
        Self::Joy,
        Self::Cheer,
        Self::Clap,
        Self::Praise,
        Self::Poke,
        Self::Stagger,
        Self::Sigh,
        Self::Comfort,
        Self::Surprised,
        Self::Amazed,
        Self::Blush,
        Self::Angry,
        Self::Upset,
        Self::Panic,
        Self::Think,
        Self::Fume,
        Self::Doubt,
        Self::Sulk,
        Self::Psych,
        Self::Huh,
        Self::Shocked,
        Self::Hurray,
        Self::Toss,
        Self::SaluteSanDoria,
        Self::SaluteBastok,
        Self::SaluteWindurst,
        Self::ChairSit,
        Self::ChairHold,
        Self::ChairStand,
        Self::Dance1,
        Self::Dance2,
        Self::Dance3,
        Self::Dance4,
        Self::JobWarrior,
        Self::JobMonk,
        Self::JobWhiteMage,
        Self::JobBlackMage,
        Self::JobRedMage,
        Self::JobThief,
        Self::JobDarkKnight,
        Self::JobRanger,
        Self::JobNinja,
        Self::JobCorsair,
        Self::AimBow,
        Self::AimGun,
        Self::AimThrow,
        Self::JobPaladin,
        Self::JobBeastmaster,
        Self::JobBard,
        Self::JobSamurai,
        Self::JobDragoon,
        Self::JobSummoner,
        Self::JobBlueMage,
        Self::JobPuppetmaster,
        Self::JobDancer,
        Self::JobScholar,
        Self::JobGeomancer,
        Self::JobRuneFencer,
        Self::GatherAxe,
        Self::GatherPickaxe,
        Self::GatherSickle,
        Self::Crouch,
        Self::Bell0,
        Self::Bell1,
        Self::Bell2,
        Self::Bell3,
        Self::Bell4,
        Self::Bell5,
        Self::Bell6,
        Self::Bell7,
        Self::Bell8,
        Self::Bell9,
        Self::Bell10,
        Self::Bell11,
        Self::Bell12,
        Self::Bell13,
        Self::Bell14,
        Self::Bell15,
        Self::Bell16,
        Self::Bell17,
        Self::Bell18,
        Self::Bell19,
        Self::Bell20,
        Self::Bell21,
        Self::Bell22,
        Self::Bell23,
        Self::Bell24,
        Self::SitDown,
        Self::SitHold,
        Self::SitUp,
    ];
    pub fn decode(value: u32) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|k| *k as u32 == value)
            .ok_or_else(|| "Unknown emote.".into())
    }
    /// The original emote command id (SPEC-pc-bodies §4.3): /bow 1, /wave 8.
    pub fn command_id(self) -> u8 {
        match self {
            Self::Wave => 8,
            Self::Bow => 1,
            other if other as u32 >= 0x10000 => (other as u32 >> 8) as u8,
            other => (other as u32 - 0x100) as u8,
        }
    }
    /// Stage S3r: the packet parameter of a parameterised emote (nation,
    /// job − 1, aim variant); 0 otherwise.
    pub fn param(self) -> u8 {
        if self as u32 >= 0x10000 {
            self as u32 as u8
        } else {
            0
        }
    }
    /// Stage S3r: what a parameterised emote's parameter means.
    pub fn param_rule(self) -> Option<ParamRule> {
        match self as u32 >> 8 {
            0x102 => Some(ParamRule::Nation),
            0x14a => Some(ParamRule::Job),
            0x160 => Some(ParamRule::Aim),
            0x149 => Some(ParamRule::Bell),
            _ => None,
        }
    }
    /// Stage S3r: an emote whose original routine has more than the single
    /// clip step of the S3p set or a parameter (salute, chair, dances, job
    /// emotes, aim); its clips are cached as a routine.
    pub fn routine(self) -> bool {
        self.param_rule().is_some()
            || matches!(
                self,
                Self::ChairSit
                    | Self::ChairHold
                    | Self::ChairStand
                    | Self::Dance1
                    | Self::Dance2
                    | Self::Dance3
                    | Self::Dance4
                    | Self::GatherAxe
                    | Self::GatherPickaxe
                    | Self::GatherSickle
                    | Self::Crouch
            )
    }
    /// Stage S3s: a job emote whose routines play no clip on any body
    /// (SPEC-emotes-3 §2): its sounds play over the idle body for the
    /// routine's length.
    pub fn effect_only(self) -> bool {
        matches!(
            self,
            Self::JobPaladin
                | Self::JobBeastmaster
                | Self::JobSamurai
                | Self::JobDragoon
                | Self::JobPuppetmaster
                | Self::JobDancer
                | Self::JobScholar
        )
    }
    /// Stage S3s: an emote added after the eighth armory format (caches
    /// baked before S3s hold no routine for it).
    pub fn stage_s3s(self) -> bool {
        self.param_rule() == Some(ParamRule::Bell)
            || matches!(
                self,
                Self::JobPaladin
                    | Self::JobBeastmaster
                    | Self::JobBard
                    | Self::JobSamurai
                    | Self::JobDragoon
                    | Self::JobSummoner
                    | Self::JobBlueMage
                    | Self::JobPuppetmaster
                    | Self::JobDancer
                    | Self::JobScholar
                    | Self::GatherAxe
                    | Self::GatherPickaxe
                    | Self::GatherSickle
                    | Self::Crouch
            )
    }
    /// An emote added after the existing armory caches were baked (the
    /// Geomancer's and Rune Fencer's job emotes): a cache baked before
    /// holds no routine for it, and the emote then shows no motion.
    pub fn later(self) -> bool {
        matches!(self, Self::JobGeomancer | Self::JobRuneFencer)
    }
    /// Stage S3s: the /bell routine of a parameter (note value − 6, 0..24;
    /// SPEC-emotes-3 §4.1).
    pub fn bell(param: u8) -> Option<Self> {
        (param < BELL_NOTES)
            .then(|| Self::decode(0x14900 + u32::from(param)).ok())
            .flatten()
    }
    /// Stage S3r: the chair hold loops until the player stands; the world
    /// wraps its time over [`Self::ticks`].
    pub fn held(self) -> bool {
        matches!(self, Self::ChairHold | Self::SitHold)
    }
    /// The ground sit (`/sit`): the body's own animation-state routines,
    /// not routines of the emote table (`asset_cache::body_shows`).
    pub fn body_show(self) -> bool {
        matches!(self, Self::SitDown | Self::SitHold | Self::SitUp)
    }
    /// Stage S3r: a routine that starts from the previous one's pose (the
    /// chair hold after sitting down, standing up from it): no blend-in
    /// from the standing pose.
    pub fn continues(self) -> bool {
        matches!(
            self,
            Self::ChairHold | Self::ChairStand | Self::SitHold | Self::SitUp
        )
    }
    /// Stage S3r: the salute of a nation (0 San d'Oria, 1 Bastok, 2
    /// Windurst; SPEC-emotes-2 §1).
    pub fn salute(nation: u8) -> Option<Self> {
        [
            Self::SaluteSanDoria,
            Self::SaluteBastok,
            Self::SaluteWindurst,
        ]
        .get(usize::from(nation))
        .copied()
    }
    /// Stage S3r: the job emote of a main job (param = job − 1), when its
    /// routine is offered.
    pub fn job_emote(job: crate::jobs::Job) -> Option<Self> {
        let wire = 0x14a00 + (job as u32).checked_sub(1)?;
        Self::decode(wire).ok()
    }
    /// Stage S3r: the aim variant of an equipped ranged weapon kind
    /// (SPEC-emotes-2 §4: `em00` bow, `em01` gun, `em02` throwing). The
    /// item's own variant byte is not modelled; a crossbow takes the gun's
    /// routine (a design choice).
    pub fn aim(kind: crate::ranged_gear::Kind) -> Option<Self> {
        use crate::ranged_gear::Kind as R;
        match kind {
            R::Bow => Some(Self::AimBow),
            R::Gun | R::Crossbow | R::Cannon => Some(Self::AimGun),
            R::Returning | R::Thrown => Some(Self::AimThrow),
            R::Arrow | R::Bolt | R::Bullet | R::Shell => None,
        }
    }
    fn routine_ticks(self) -> u16 {
        match self {
            Self::SaluteSanDoria => 178,
            Self::SaluteBastok => 166,
            Self::SaluteWindurst => 194,
            Self::ChairSit => 142,
            Self::ChairHold => 1232,
            Self::ChairStand => 111,
            Self::Dance1 => 255,
            Self::Dance2 => 229,
            Self::Dance3 => 195,
            Self::Dance4 => 286,
            Self::AimBow => 816,
            Self::AimGun => 926,
            Self::AimThrow => 926,
            Self::JobWarrior => 254,
            Self::JobMonk => 118,
            Self::JobWhiteMage => 170,
            Self::JobBlackMage => 322,
            Self::JobRedMage => 150,
            Self::JobThief => 224,
            Self::JobDarkKnight => 234,
            Self::JobRanger => 280,
            Self::JobNinja => 600,
            Self::JobCorsair => 248,
            // Stage S3s: a routine's window also covers its last played
            // sound or hook; an effect-only job's is its routine length
            // (the longest body: Puppetmaster 882 on six bodies, 785 Hume
            // male). Stage S3t: the Blue Mage's ATRAC3 sound at 210 plays
            // (decoded at bake), so its window is 211 (was 151).
            Self::JobPaladin => 500,
            Self::JobBeastmaster => 624,
            Self::JobBard => 272,
            Self::JobSamurai => 610,
            Self::JobDragoon => 600,
            Self::JobSummoner => 190,
            Self::JobBlueMage => 211,
            Self::JobPuppetmaster => 882,
            Self::JobDancer => 582,
            Self::JobScholar => 178,
            // The Geomancer's last step ends at 256 with a 20-tick
            // blend-out. ENGINE: the Rune Fencer's one step ends at 122
            // but its effects launch at 137 and 140, so its window is the
            // routine's length, 680, as an effect-only job's is.
            Self::JobGeomancer => 276,
            Self::JobRuneFencer => 680,
            Self::GatherAxe | Self::GatherPickaxe | Self::GatherSickle => 196,
            Self::Crouch => 200,
            k if k.param_rule() == Some(ParamRule::Bell) => 207,
            _ => 0,
        }
    }
    pub fn ticks(self) -> u16 {
        match self {
            Self::Wave => 180,
            Self::Bow => 120,
            Self::Point => 130,
            Self::Kneel => 270,
            Self::Laugh => 190,
            Self::Cry => 202,
            Self::No => 98,
            Self::Yes => 78,
            Self::Goodbye => 158,
            Self::Welcome => 162,
            Self::Joy => 162,
            Self::Cheer => 190,
            Self::Clap => 190,
            Self::Praise => 190,
            Self::Poke => 162,
            Self::Stagger => 162,
            Self::Sigh => 190,
            Self::Comfort => 162,
            Self::Surprised => 150,
            Self::Amazed => 162,
            Self::Blush => 162,
            Self::Angry => 178,
            Self::Upset => 162,
            Self::Panic => 170,
            Self::Think => 202,
            Self::Fume => 170,
            Self::Doubt => 120,
            Self::Sulk => 190,
            Self::Psych => 162,
            Self::Huh => 162,
            Self::Shocked => 150,
            Self::Hurray => 298,
            Self::Toss => 185,
            // The ground sit: `sit0`'s first step, its seated loop's cycle
            // and `sit2`'s length, the same on all eight bodies.
            Self::SitDown => 120,
            Self::SitHold => 150,
            Self::SitUp => 120,
            _ => self.routine_ticks(),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Wave => "Wave",
            Self::Bow => "Bow",
            Self::Point => "Point",
            Self::Kneel => "Kneel",
            Self::Laugh => "Laugh",
            Self::Cry => "Cry",
            Self::No => "No",
            Self::Yes => "Yes",
            Self::Goodbye => "Goodbye",
            Self::Welcome => "Welcome",
            Self::Joy => "Joy",
            Self::Cheer => "Cheer",
            Self::Clap => "Clap",
            Self::Praise => "Praise",
            Self::Poke => "Poke",
            Self::Stagger => "Stagger",
            Self::Sigh => "Sigh",
            Self::Comfort => "Comfort",
            Self::Surprised => "Surprised",
            Self::Amazed => "Amazed",
            Self::Blush => "Blush",
            Self::Angry => "Angry",
            Self::Upset => "Upset",
            Self::Panic => "Panic",
            Self::Think => "Think",
            Self::Fume => "Fume",
            Self::Doubt => "Doubt",
            Self::Sulk => "Sulk",
            Self::Psych => "Psych",
            Self::Huh => "Huh",
            Self::Shocked => "Shocked",
            Self::Hurray => "Hurray",
            Self::Toss => "Toss",
            Self::SaluteSanDoria | Self::SaluteBastok | Self::SaluteWindurst => "Salute",
            Self::ChairSit => "Sit (chair)",
            Self::ChairHold => "Seated",
            Self::ChairStand => "Stand (chair)",
            Self::Dance1 => "Dance 1",
            Self::Dance2 => "Dance 2",
            Self::Dance3 => "Dance 3",
            Self::Dance4 => "Dance 4",
            Self::AimBow | Self::AimGun | Self::AimThrow => "Aim",
            Self::GatherAxe => "Gather (axe)",
            Self::GatherPickaxe => "Gather (pickaxe)",
            Self::GatherSickle => "Gather (sickle)",
            Self::Crouch => "Crouch",
            Self::SitDown => "Sit",
            Self::SitHold => "Seated (ground)",
            Self::SitUp => "Stand up",
            k if k.param_rule() == Some(ParamRule::Bell) => "Bell",
            _ => "Job emote",
        }
    }
    /// Chat command names (without the slash).
    pub fn chat_names(self) -> &'static [&'static str] {
        match self {
            Self::Wave => &["wave"],
            Self::Bow => &["bow"],
            Self::Point => &["point"],
            Self::Kneel => &["kneel"],
            Self::Laugh => &["laugh"],
            Self::Cry => &["cry"],
            Self::No => &["no"],
            Self::Yes => &["yes", "nod"],
            Self::Goodbye => &["goodbye"],
            Self::Welcome => &["welcome"],
            Self::Joy => &["joy"],
            Self::Cheer => &["cheer"],
            Self::Clap => &["clap"],
            Self::Praise => &["praise"],
            Self::Poke => &["poke"],
            Self::Stagger => &["stagger"],
            Self::Sigh => &["sigh"],
            Self::Comfort => &["comfort"],
            Self::Surprised => &["surprised"],
            Self::Amazed => &["amazed"],
            Self::Blush => &["blush"],
            Self::Angry => &["angry"],
            Self::Upset => &["upset", "disgusted"],
            Self::Panic => &["panic"],
            Self::Think => &["think"],
            Self::Fume => &["fume"],
            Self::Doubt => &["doubt"],
            Self::Sulk => &["sulk"],
            Self::Psych => &["psych"],
            Self::Huh => &["huh"],
            Self::Shocked => &["shocked"],
            Self::Hurray => &["hurray"],
            Self::Toss => &["toss"],
            Self::Dance1 => &["dance1"],
            Self::Dance2 => &["dance2"],
            Self::Dance3 => &["dance3"],
            Self::Dance4 => &["dance4"],
            // Stage S3s: the client has no chat command for ids 39-42
            // (SPEC-emotes-2 §3, SPEC-emotes-3 §4.2/§4.3); these names are
            // engine-authored.
            Self::GatherAxe => &["engine-gather-axe"],
            Self::GatherPickaxe => &["engine-gather-pickaxe"],
            Self::GatherSickle => &["engine-gather-sickle"],
            Self::Crouch => &["engine-crouch"],
            // Stage S3r: resolved from the player through [`Request`].
            _ => &[],
        }
    }
    /// The emote a chat line names: `/name`, case-insensitive, optionally
    /// followed by arguments (ignored; emotes here are untargeted).
    pub fn from_chat(text: &str) -> Option<Self> {
        let command = text.trim().strip_prefix('/')?;
        let name = command.split_whitespace().next()?.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|k| k.chat_names().contains(&name.as_str()))
    }
}
/// Stage S3r: what a parameterised emote's parameter means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamRule {
    Nation,
    Job,
    Aim,
    /// Stage S3s: /bell's note value − 6.
    Bell,
}

/// Stage S3s: the /bell parameters (note values 6..30).
pub const BELL_NOTES: u8 = 25;

/// Stage S3s: the note value of a /bell argument (SPEC-emotes-2 §4): no
/// argument is c4 (6); "1".."8" are 6..13; a note name is a letter, the
/// octave 3 or 4 (c5 also) and an optional `+` (sharp) or `-` (flat), its
/// enharmonic spellings mapping to the same value (d4- = c4+, e3+ = f3).
pub fn bell_note(argument: Option<&str>) -> Option<u8> {
    let Some(text) = argument else {
        return Some(6);
    };
    let text = text.to_ascii_lowercase();
    if let Ok(n @ 1..=8) = text.parse::<u8>() {
        return Some(5 + n);
    }
    let mut chars = text.chars();
    let letter = [0i8, 2, 4, 5, 7, 9, 11]["cdefgab".find(chars.next()?)?];
    let rest: String = chars.collect();
    let (octave, shift) = match rest.as_bytes() {
        [o, b'+'] => (*o, 1),
        [o, b'-'] => (*o, -1),
        [o] => (*o, 0),
        _ => return None,
    };
    let octave = match octave {
        b'3' => 3i8,
        b'4' => 4,
        b'5' => 5,
        _ => return None,
    };
    // Semitones from C3.
    let pitch = (octave - 3) * 12 + letter + shift;
    // Values by semitone: C3..B3 naturals 19..25 and sharps 26..30, C4..B4
    // naturals 6..12 and sharps 14..18, C5 13.
    const OCTAVE3: [u8; 12] = [19, 26, 20, 27, 21, 22, 28, 23, 29, 24, 30, 25];
    const OCTAVE4: [u8; 12] = [6, 14, 7, 15, 8, 9, 16, 10, 17, 11, 18, 12];
    match pitch {
        0..=11 => Some(OCTAVE3[pitch as usize]),
        12..=23 => Some(OCTAVE4[pitch as usize - 12]),
        24 => Some(13),
        _ => None,
    }
}

/// Stage S3r: a chat emote command before the player's own state picks its
/// routine (the server fills the parameter, SPEC-emotes-2 §1/§4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// A fixed emote (`/cheer`, `/dance1`, …).
    Plain(Kind),
    /// `/salute`: the player's nation.
    Salute,
    /// `/jobemote`: the player's main job.
    JobEmote,
    /// `/aim`: the equipped ranged weapon.
    Aim,
    /// `/sitchair`: sit down on a chair, or stand up when seated.
    SitChair,
    /// `/sit`: sit down on the ground, or stand up when seated.
    Sit,
    /// Stage S3s: `/bell <note>`: the parameter (note value − 6), `None`
    /// for an argument that names no note.
    Bell(Option<u8>),
    /// `/dance`: its routine is empty on every body; text only.
    TextOnly,
}
impl Request {
    /// The request a chat line names: `/name`, case-insensitive, optionally
    /// followed by arguments (ignored; emotes here are untargeted).
    pub fn from_chat(text: &str) -> Option<Self> {
        let command = text.trim().strip_prefix('/')?;
        let name = command.split_whitespace().next()?.to_ascii_lowercase();
        Some(match name.as_str() {
            "salute" => Self::Salute,
            "jobemote" => Self::JobEmote,
            "aim" => Self::Aim,
            "sitchair" => Self::SitChair,
            "sit" => Self::Sit,
            "dance" => Self::TextOnly,
            "bell" => {
                Self::Bell(bell_note(command.split_whitespace().nth(1)).map(|value| value - 6))
            }
            _ => Self::Plain(Kind::from_chat(text)?),
        })
    }
    /// The request that plays `kind` (the chair hold is never requested:
    /// it follows sitting down).
    pub fn of(kind: Kind) -> Self {
        match kind.param_rule() {
            Some(ParamRule::Nation) => Self::Salute,
            Some(ParamRule::Job) => Self::JobEmote,
            Some(ParamRule::Aim) => Self::Aim,
            Some(ParamRule::Bell) => Self::Bell(Some(kind.param())),
            None => match kind {
                Kind::ChairSit | Kind::ChairStand | Kind::ChairHold => Self::SitChair,
                Kind::SitDown | Kind::SitHold | Kind::SitUp => Self::Sit,
                kind => Self::Plain(kind),
            },
        }
    }
    /// The chat command name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain(kind) => kind.chat_names().first().copied().unwrap_or("emote"),
            Self::Salute => "salute",
            Self::JobEmote => "jobemote",
            Self::Aim => "aim",
            Self::SitChair => "sitchair",
            Self::Sit => "sit",
            Self::TextOnly => "dance",
            Self::Bell(_) => "bell",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub kind: Kind,
    pub elapsed: u16,
}
impl Active {
    pub fn phase(self) -> f32 {
        f32::from(self.elapsed) / f32::from(self.kind.ticks())
    }
    /// Stage S3r: the emote that follows a finished one (sitting down
    /// becomes the chair hold).
    pub(crate) fn next(self) -> Option<Self> {
        let kind = match self.kind {
            Kind::ChairSit => Kind::ChairHold,
            Kind::SitDown => Kind::SitHold,
            _ => return None,
        };
        Some(Self { kind, elapsed: 0 })
    }
    pub(crate) fn tick(&mut self) -> bool {
        self.elapsed += 1;
        if self.kind.held() {
            // Stage S3r: the chair hold wraps until the player stands.
            self.elapsed %= self.kind.ticks();
            return false;
        }
        self.elapsed >= self.kind.ticks()
    }
}

/// Read-only menu eligibility using the same state exclusions as `Command::Emote`.
/// Emotes keep their existing untargeted semantics and player-specific variants.
pub fn menu_blocker(state: &crate::authority::State, kind: Kind) -> Option<&'static str> {
    if let Some(reason) = state.menu_action_context_blocker() {
        return Some(reason);
    }
    if kind == Kind::ChairStand {
        return (!(matches!(
            state.emote.map(|e| e.kind),
            Some(Kind::ChairSit | Kind::ChairHold)
        ) && !state.paused))
            .then_some("Sit on a chair before standing up");
    }
    if kind == Kind::SitUp {
        return (!(matches!(
            state.emote.map(|e| e.kind),
            Some(Kind::SitDown | Kind::SitHold)
        ) && !state.paused))
            .then_some("Sit down before standing up");
    }
    if state.health.hp == 0 {
        return Some("You are defeated");
    }
    if state.paused {
        return Some("Resume time first");
    }
    if state.magic.casting.is_some() || state.real_magic.cast().is_some() {
        return Some("Finish casting first");
    }
    if state.conversation.is_open() {
        return Some("Close dialogue first");
    }
    if state.emote.is_some() {
        return Some("An emote is already playing");
    }
    if state.auto_attack.is_some() || state.practice.is_some_and(|r| r.active()) {
        return Some("Disengage from combat first");
    }
    if (kind.routine() || kind.body_show()) && state.emote_for(Request::of(kind)) != Ok(kind) {
        return Some("This emote variant is unavailable for this character");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn s3p_emotes_round_trip_and_name_their_commands() {
        let mut ids = std::collections::BTreeSet::new();
        for kind in Kind::ALL {
            assert_eq!(Kind::decode(kind as u32), Ok(kind));
            assert!(ids.insert((kind.command_id(), kind.param())));
            assert!(kind.ticks() > 0);
            for name in kind.chat_names() {
                assert_eq!(Kind::from_chat(&format!("/{name}")), Some(kind));
            }
        }
        assert_eq!((Kind::Wave as u32, Kind::Bow as u32), (0, 1));
        assert_eq!((Kind::Wave.command_id(), Kind::Bow.command_id()), (8, 1));
        assert_eq!(Kind::from_chat(" /CHEER motion"), Some(Kind::Cheer));
        assert_eq!(Kind::from_chat("/nod"), Some(Kind::Yes));
        assert_eq!(Kind::from_chat("cheer"), None);
        assert_eq!(Kind::from_chat("/smile"), None);
        assert_eq!(Kind::from_chat("/salute"), None);
        assert!(Kind::decode(2).is_err() && Kind::decode(0x102).is_err());
    }
    #[test]
    fn s3r_routine_emotes_carry_their_parameter_and_chat_requests() {
        use crate::jobs::Job;
        // Salute: param = nation in the client's order.
        for (n, kind) in [
            Kind::SaluteSanDoria,
            Kind::SaluteBastok,
            Kind::SaluteWindurst,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(Kind::salute(n as u8), Some(kind));
            assert_eq!((kind.command_id(), kind.param()), (2, n as u8));
            assert_eq!(kind.param_rule(), Some(ParamRule::Nation));
            assert!(kind.routine() && kind.chat_names().is_empty());
        }
        assert_eq!(Kind::salute(3), None);
        // Dances 65-68 are plain ids; plain /dance (31) is text only.
        for (i, kind) in [Kind::Dance1, Kind::Dance2, Kind::Dance3, Kind::Dance4]
            .into_iter()
            .enumerate()
        {
            assert_eq!(kind.command_id(), 65 + i as u8);
            assert_eq!(
                Request::from_chat(&format!("/dance{}", i + 1)),
                Some(Request::Plain(kind))
            );
        }
        assert_eq!(Request::from_chat("/Dance"), Some(Request::TextOnly));
        // Job emote: id 74, param = job − 1 (WAR 0 … SCH 19); Stage S3s
        // offers every engine job.
        assert_eq!(Kind::job_emote(Job::Warrior), Some(Kind::JobWarrior));
        assert_eq!(Kind::JobWarrior.command_id(), 74);
        assert_eq!(Kind::JobCorsair.param(), Job::Corsair as u8 - 1);
        assert_eq!(Kind::job_emote(Job::Ninja), Some(Kind::JobNinja));
        assert_eq!(Kind::job_emote(Job::Paladin), Some(Kind::JobPaladin));
        assert_eq!(Kind::job_emote(Job::Scholar), Some(Kind::JobScholar));
        // Aim: id 96 by ranged kind.
        use crate::ranged_gear::Kind as R;
        assert_eq!(Kind::aim(R::Bow), Some(Kind::AimBow));
        assert_eq!(Kind::aim(R::Gun), Some(Kind::AimGun));
        assert_eq!(Kind::aim(R::Thrown), Some(Kind::AimThrow));
        assert_eq!(Kind::aim(R::Arrow), None);
        assert_eq!(Kind::AimThrow.command_id(), 96);
        // Chair: ids 45-47; the hold wraps instead of ending.
        assert_eq!(
            [Kind::ChairSit, Kind::ChairHold, Kind::ChairStand].map(Kind::command_id),
            [45, 46, 47]
        );
        let mut hold = Active {
            kind: Kind::ChairHold,
            elapsed: Kind::ChairHold.ticks() - 1,
        };
        assert!(!hold.tick());
        assert_eq!(hold.elapsed, 0);
        assert_eq!(Request::from_chat("/sitchair"), Some(Request::SitChair));
        assert_eq!(Request::from_chat("/SALUTE x"), Some(Request::Salute));
        assert_eq!(Request::from_chat("/jobemote"), Some(Request::JobEmote));
        assert_eq!(Request::from_chat("/aim"), Some(Request::Aim));
        assert_eq!(
            Request::from_chat("/cheer"),
            Some(Request::Plain(Kind::Cheer))
        );
        assert_eq!(Request::from_chat("/smile"), None);
        assert_eq!(Request::from_chat("hello"), None);
    }
    #[test]
    fn s3s_every_job_bell_notes_gathering_and_crouch() {
        use crate::jobs::Job;
        // Every engine job has its emote; seven are effect-only.
        assert_eq!(Kind::job_emote(Job::Geomancer), Some(Kind::JobGeomancer));
        assert_eq!(Kind::job_emote(Job::RuneFencer), Some(Kind::JobRuneFencer));
        assert!(Kind::JobGeomancer.later() && !Kind::JobScholar.later());
        for job in Job::ROSTER {
            let kind = Kind::job_emote(job).unwrap();
            assert_eq!(kind.param(), job as u8 - 1);
            assert!(kind.routine() && kind.ticks() > 0);
        }
        let effect: Vec<_> = Kind::ALL.into_iter().filter(|k| k.effect_only()).collect();
        assert_eq!(
            effect,
            [
                Kind::JobPaladin,
                Kind::JobBeastmaster,
                Kind::JobSamurai,
                Kind::JobDragoon,
                Kind::JobPuppetmaster,
                Kind::JobDancer,
                Kind::JobScholar
            ]
        );
        // /bell: id 73, param = value − 6 (0..24), 207-tick window.
        for p in 0..BELL_NOTES {
            let bell = Kind::bell(p).unwrap();
            assert_eq!((bell.command_id(), bell.param()), (73, p));
            assert_eq!(bell.param_rule(), Some(ParamRule::Bell));
            assert_eq!(Request::of(bell), Request::Bell(Some(p)));
            assert_eq!(bell.ticks(), 207);
            assert!(bell.stage_s3s());
        }
        assert_eq!(Kind::bell(BELL_NOTES), None);
        for (arg, value) in [
            (None, Some(6)),
            (Some("c4"), Some(6)),
            (Some("C5"), Some(13)),
            (Some("c4+"), Some(14)),
            (Some("d4-"), Some(14)),
            (Some("a4+"), Some(18)),
            (Some("c3"), Some(19)),
            (Some("b3"), Some(25)),
            (Some("c3+"), Some(26)),
            (Some("e3+"), Some(22)),
            (Some("f3"), Some(22)),
            (Some("a3+"), Some(30)),
            (Some("b3+"), Some(6)),
            (Some("1"), Some(6)),
            (Some("8"), Some(13)),
            (Some("9"), None),
            (Some("c3-"), None),
            (Some("c5+"), None),
            (Some("h4"), None),
            (Some("c6"), None),
            (Some("c4++"), None),
        ] {
            assert_eq!(bell_note(arg), value, "{arg:?}");
        }
        assert_eq!(Request::from_chat("/bell"), Some(Request::Bell(Some(0))));
        assert_eq!(
            Request::from_chat("/BELL a3+"),
            Some(Request::Bell(Some(24)))
        );
        assert_eq!(Request::from_chat("/bell x"), Some(Request::Bell(None)));
        // Gathering (ids 40-42) and id 39 under engine-authored names.
        for (kind, id, name) in [
            (Kind::GatherAxe, 40, "engine-gather-axe"),
            (Kind::GatherPickaxe, 41, "engine-gather-pickaxe"),
            (Kind::GatherSickle, 42, "engine-gather-sickle"),
            (Kind::Crouch, 39, "engine-crouch"),
        ] {
            assert_eq!(kind.command_id(), id);
            assert!(kind.routine() && kind.param_rule().is_none());
            assert_eq!(Kind::from_chat(&format!("/{name}")), Some(kind));
            assert_eq!(Request::of(kind), Request::Plain(kind));
        }
        assert_eq!(Kind::Crouch.ticks(), 200);
        assert_eq!(Kind::GatherAxe.ticks(), 196);
    }
}
