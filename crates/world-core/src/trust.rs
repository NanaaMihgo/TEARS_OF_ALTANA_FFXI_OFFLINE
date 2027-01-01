//! re823: Trust alter egos (retail) and character companions (offline).
//!
//! **Trust** follows LandSandBoat's data and quest scripts (behaviour
//! reference only; the values are in `content/lsb/trusts.tsv`, GPL data):
//! each nation's Trust quest (San d'Oria: Gondebaud and Excenmille; Bastok:
//! Clarion Star and Naji; Windurst: Wetata and Kupipi) hands an Institute
//! card, teaches the first Trust spell, asks for it to be cast in the
//! nation's starting field, and gives the nation's Trust permit. With a
//! permit the later teachers (Curilla, Ayame, Volker, Iron Eater, Nanaa
//! Mihgo, Ajido-Marujido) teach theirs. Calling a Trust follows
//! LandSandBoat's `xi.trust.canCast`: the spell is learned, the area admits
//! alter egos (the zone table's `trust` flag), nothing has enmity on you, a
//! party holds at most six, three alter egos at most (four with Rhapsodies
//! of Vana'diel's Rhapsody in White, five with Rhapsody in Umber:
//! [`call_limit`]), the same Trust once; it
//! costs no MP, casts for the spell's own time and recasts for its own
//! time. Alter egos leave when you change areas, when they fall, or when you
//! release them.
//!
//! **Character companions** (an engine feature, not retail): another
//! character of the same saves folder joins as an alter ego with its own
//! job, support job and appearance, under the same summon rules (and the
//! same three-alter-ego cap), once you hold a Trust permit. It fights at
//! your level (as a Trust does), with the gambits of the role preset you
//! pick (`gambit::Preset`).
//!
//! Both occupy one of the engine's six companion seats
//! (`party::Member`), chosen by the alter ego's job; the seat's combat
//! profile is the engine companion of that seat, its HP/MP and magic follow
//! the alter ego's own job and level, and its decisions come from the
//! gambit evaluator (`crate::gambit`), not the authored companion AI.
//!
//! TRU1 (save166/journal148, only when used) keeps the quest progress, the
//! learned Trust spells and the called alter egos with the area they were
//! called in (a reload inside that area keeps them, as the roster does; in
//! any other area they leave).
use crate::{
    gambit::{Gambit, Preset},
    jobs::Job,
    party::Member,
};

pub const SOURCE: &str = include_str!("../content/lsb/trusts.tsv");
/// re830: how every alter ego is obtained (LandSandBoat's sources) and the
/// engine's status (`content/lsb/trust-unlocks.tsv`).
pub const UNLOCKS: &str = include_str!("../content/lsb/trust-unlocks.tsv");
/// re830: one Trust's unlock row: (spell, how, sources, engine status).
pub fn unlock(spell: u16) -> Option<(&'static str, &'static str, &'static str)> {
    UNLOCKS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|c| c.len() == 5 && c[0].parse::<u16>().ok() == Some(spell))
        .map(|c| (c[2], c[3], c[4]))
}
/// The page of each alter ego's lines in the client's Trust message table
/// (`content/lsb/trust-messages.tsv`, LandSandBoat's page table).
pub const MESSAGE_PAGES: &str = include_str!("../content/lsb/trust-messages.tsv");
/// The offsets of an alter ego's lines on its page (LandSandBoat's
/// `xi.trust.messageOffset`): called, fell, released.
pub const MESSAGE_CALLED: u8 = 1;
pub const MESSAGE_FELL: u8 = 9;
pub const MESSAGE_RELEASED: u8 = 11;
/// The page of Trust `spell`'s lines in the client's Trust message table
/// (its line `offset` is row `page * 100 + offset`), or `None` for a spell
/// the table does not list.
pub fn message_page(spell: u16) -> Option<u16> {
    MESSAGE_PAGES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|c| c.len() == 3 && c[0].parse::<u16>().ok() == Some(spell))
        .and_then(|c| c[1].parse().ok())
}
/// The Trust whose alter ego carries `name` (an event's name), if any (a
/// character companion's name is none).
pub fn by_name(name: &str) -> Option<&'static Trust> {
    trusts().iter().find(|t| t.name == name)
}
/// What the engine adds to or changes in LandSandBoat's Trust data (not part
/// of [`identity`]: nothing saved depends on it).
const BEHAVIOUR: &str = include_str!("../content/npc/trust-behaviour.tsv");
/// The owned models of the alter egos (`asset_cache::trust_models`).
pub const MODELS: &str = include_str!("../content/npc/trust-models.tsv");
/// The first Trust spell id (Shantotto); the learned set covers 128 ids.
pub const FIRST_SPELL: u16 = 896;
pub const SPELLS: u16 = 128;
/// Three alter egos at once (four and five need the Rhapsody key items).
pub const MAX_CALLED: usize = 3;
/// The most alter egos a record may hold called: five, with Rhapsodies of
/// Vana'diel's Rhapsody in Umber ([`call_limit`]).
pub const MAX_CALLED_ROV: usize = 5;
/// How many alter egos may be out at once (LandSandBoat's `xi.trust.canCast`):
/// three; four with the key item Rhapsody in White. ENGINE: the fifth comes
/// with Rhapsody in Umber (mission 1-11), where LandSandBoat waits for
/// Rhapsody in Crimson, much later in the story.
pub fn call_limit(white: bool, umber: bool) -> usize {
    match (white, umber) {
        (_, true) => MAX_CALLED_ROV,
        (true, false) => MAX_CALLED + 1,
        (false, false) => MAX_CALLED,
    }
}
pub const RECORD_SIZE: usize = 208;
/// re830: the call recasts a checkpoint keeps (LandSandBoat keeps a spell's
/// recast with the character; retail recasts survive zoning and logging
/// out). re831: TRU1 itself stays the re823 record (byte 204 always 0) so
/// that every build reads it; the host keeps the recasts in a sidecar file
/// beside the save (`world_host::trust_recasts`). re830's saves counted
/// them in byte 204 and appended the entries (key u16, ticks left u16, keys
/// ascending) after the record; they are still read
/// ([`Record::decode_full`]) and never written again.
pub const MAX_RECASTS: usize = 32;
pub const RECAST_ENTRY: usize = 4;
/// The longest call recast in ticks (the Trust spells' 240 s).
pub const MAX_RECAST_TICKS: u16 = 240 * 60;
/// Character companions' recast keys sit above the Trust spell ids.
pub const COMPANION_KEY: u16 = 0x8000;
/// The seated alter egos' HP and MP as saved (bound seats only).
pub type Resources = [(u16, u16); 6];
const MAGIC: &[u8; 4] = b"TRU1";

/// LandSandBoat's movement type for an alter ego (re833: how it moves in a
/// fight, `crate::trust_movement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    Melee,
    NoMove,
    MidRange,
    LongRange,
    /// re833: follows the master in a fight too (LandSandBoat's NON_COMBAT).
    NonCombat,
}

/// LandSandBoat's TP settings (`setTrustTPSkillSettings`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TpTrigger {
    Asap,
    Random,
    Opener,
    /// Closes an open skillchain once at its threshold; at 3,000 TP it acts
    /// alone.
    Closer,
    /// Closes an open skillchain from 1,000 TP; at its threshold it acts
    /// alone.
    CloserUntilTp,
}
impl TpTrigger {
    /// Whether an alter ego with `tp` uses a TP move of its own list now.
    pub fn acts(self, tp: u16, threshold: u16, chain_open: bool) -> bool {
        match self {
            Self::Asap => tp >= 1000,
            Self::Random | Self::Opener => tp >= threshold,
            Self::Closer => tp >= 3000 || tp >= threshold && chain_open,
            Self::CloserUntilTp => tp >= threshold || tp >= 1000 && chain_open,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Trust {
    pub spell: u16,
    pub name: &'static str,
    pub pool: u32,
    /// The owned model id (the client's alter-ego model range, 3000+).
    pub model: u16,
    pub main: Job,
    pub sub: Option<Job>,
    pub cast_ms: u32,
    pub recast_ms: u32,
    pub movement: Movement,
    pub tp_trigger: TpTrigger,
    pub tp_threshold: u16,
    pub gambits: Vec<Gambit>,
    /// The pool's spell list: (spell, min level, max level).
    pub spells: Vec<(u16, u8, u8)>,
    /// The pool's TP moves (LandSandBoat mob skill ids).
    pub skills: Vec<u16>,
    /// The level a TP move needs (`trust-behaviour.tsv`; a move not named
    /// here has none).
    pub skill_levels: Vec<(u16, u8)>,
    /// It uses a TP move as soon as it has 1,000 TP, before any gambit
    /// (`trust-behaviour.tsv`).
    pub eager: bool,
}
impl Trust {
    /// Which of `count` TP moves it picks at tick `now`: no pattern follows
    /// from how long its TP takes to fill.
    pub fn pick(now: u64, count: usize) -> usize {
        let mixed = (now ^ now >> 7).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33;
        mixed as usize % count.max(1)
    }
    /// The TP moves of its list it may use at `level`.
    pub fn moves(&self, level: u8) -> impl Iterator<Item = u16> + '_ {
        self.skills.iter().copied().filter(move |s| {
            self.skill_levels
                .iter()
                .all(|(skill, needs)| skill != s || *needs <= level)
        })
    }
    /// Whether the pool's list holds `spell` at `level`.
    pub fn knows(&self, spell: u16, level: u8) -> bool {
        self.spells
            .iter()
            .any(|(s, lo, hi)| *s == spell && (*lo..=*hi).contains(&level))
    }
    pub fn cast_ticks(&self) -> u16 {
        (self.cast_ms * 60 / 1000).min(u32::from(u16::MAX)) as u16
    }
    pub fn recast_ticks(&self) -> u32 {
        self.recast_ms * 60 / 1000
    }
    /// The census: gambits whose condition and action this engine observes.
    pub fn observed_gambits(&self) -> usize {
        self.gambits.iter().filter(|g| g.observed()).count()
    }
}

struct Catalog {
    trusts: Vec<Trust>,
    zones: Vec<u16>,
}

fn parse() -> Result<Catalog, String> {
    let mut trusts: Vec<Trust> = Vec::new();
    let mut zones = Vec::new();
    for line in SOURCE
        .lines()
        .chain(BEHAVIOUR.lines())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&'static str> = line.split('\t').collect();
        let spell = || -> Result<u16, String> {
            cols.get(1)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("trust row {line}"))
        };
        match cols[0] {
            "trust" => {
                let [_, spell, name, pool, model, mjob, sjob, _skill, _delay, _mult, cast, recast, movement, trigger, _select, threshold] =
                    cols[..]
                else {
                    return Err(format!("trust row has {} columns", cols.len()));
                };
                let job = |v: &str| -> Result<Option<Job>, String> {
                    let n: u8 = v.parse().map_err(|_| format!("trust job {v}"))?;
                    if n == 0 {
                        Ok(None)
                    } else {
                        Job::decode(n).map(Some)
                    }
                };
                trusts.push(Trust {
                    spell: spell.parse().map_err(|_| "trust spell")?,
                    name,
                    pool: pool.parse().map_err(|_| "trust pool")?,
                    model: model.parse().map_err(|_| "trust model")?,
                    main: job(mjob)?.ok_or("trust main job")?,
                    sub: job(sjob)?,
                    cast_ms: cast.parse().map_err(|_| "trust cast")?,
                    recast_ms: recast.parse().map_err(|_| "trust recast")?,
                    movement: match movement {
                        "NO_MOVE" => Movement::NoMove,
                        "NON_COMBAT" => Movement::NonCombat,
                        "MID_RANGE" => Movement::MidRange,
                        "LONG_RANGE" => Movement::LongRange,
                        _ => Movement::Melee,
                    },
                    tp_trigger: match trigger {
                        "RANDOM" => TpTrigger::Random,
                        "OPENER" => TpTrigger::Opener,
                        "CLOSER" => TpTrigger::Closer,
                        "CLOSER_UNTIL_TP" => TpTrigger::CloserUntilTp,
                        _ => TpTrigger::Asap,
                    },
                    tp_threshold: threshold.parse::<u16>().unwrap_or(1000).clamp(1000, 3000),
                    gambits: Vec::new(),
                    spells: Vec::new(),
                    skills: Vec::new(),
                    skill_levels: Vec::new(),
                    eager: false,
                });
            }
            "gambits" | "gambit" | "spells" | "skills" | "moves" | "eager" => {
                let id = spell()?;
                let t = trusts
                    .iter_mut()
                    .rev()
                    .find(|t| t.spell == id)
                    .ok_or_else(|| format!("{} row before its trust {id}", cols[0]))?;
                match cols[0] {
                    "gambits" => t.gambits.clear(),
                    "eager" => {
                        (t.tp_trigger, t.tp_threshold) = (TpTrigger::Asap, 1000);
                        t.eager = true;
                    }
                    "gambit" => t.gambits.push(Gambit::parse(&cols[2..])?),
                    "spells" => {
                        for item in cols[2].split(',') {
                            let (s, range) = item.split_once(':').ok_or("trust spell list")?;
                            let (lo, hi) = range.split_once('-').ok_or("trust spell range")?;
                            t.spells.push((
                                s.parse().map_err(|_| "trust spell id")?,
                                lo.parse().map_err(|_| "trust spell level")?,
                                hi.parse::<u16>().map_err(|_| "trust spell level")?.min(255) as u8,
                            ));
                        }
                    }
                    "moves" => {
                        for item in cols[2].split(',') {
                            let (s, level) = item.split_once(':').ok_or("trust move level")?;
                            let skill = s.parse().map_err(|_| "trust move id")?;
                            if !t.skills.contains(&skill) {
                                return Err(format!("trust {id} has no TP move {s}"));
                            }
                            t.skill_levels
                                .push((skill, level.parse().map_err(|_| "trust move level")?));
                        }
                    }
                    _ => {
                        t.skills = cols[2]
                            .split(',')
                            .map(|v| v.parse().map_err(|_| "trust skill id".to_string()))
                            .collect::<Result<_, _>>()?
                    }
                }
            }
            "zones" => {
                zones = cols[1]
                    .split(',')
                    .map(|v| v.parse().map_err(|_| "trust zone".to_string()))
                    .collect::<Result<_, _>>()?;
            }
            other => return Err(format!("unknown trust row {other}")),
        }
    }
    if trusts
        .iter()
        .any(|t| !(FIRST_SPELL..FIRST_SPELL + SPELLS).contains(&t.spell))
    {
        return Err("trust spell outside the learned set".into());
    }
    Ok(Catalog { trusts, zones })
}

fn catalog() -> &'static Catalog {
    static DATA: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse().expect("bundled trust table"))
}

pub fn trusts() -> &'static [Trust] {
    &catalog().trusts
}
pub fn get(spell: u16) -> Option<&'static Trust> {
    trusts().iter().find(|t| t.spell == spell)
}
pub fn identity() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| {
        // The text as stored: its provenance comment named a private folder then.
        let source = crate::licence_text::with_work_dir_undone(SOURCE);
        crate::area::fingerprint(&[b"trust-v1".as_slice(), source.as_bytes()].concat())
    })
}
/// Whether alter egos may be called in `zone` (LandSandBoat's zone flag).
pub fn zone_admits(zone: u16) -> bool {
    catalog().zones.contains(&zone)
}

/// The seats an alter ego of `main` job takes, in preference order (the
/// engine companion whose combat profile fits the job best first).
pub fn seat_order(main: Job) -> [Member; 6] {
    use Job::*;
    use Member::*;
    let first: &[Member] = match main {
        Warrior | Paladin | RuneFencer => &[SanDoriaGuardian, SanDoriaVanguard, SanDoriaRanger],
        WhiteMage => &[SanDoriaHealer, SanDoriaSupport],
        BlackMage | Scholar | Geomancer | Summoner => &[SanDoriaMage, SanDoriaSupport],
        RedMage | Bard | Corsair => &[SanDoriaSupport, SanDoriaMage, SanDoriaHealer],
        Thief | Ranger => &[SanDoriaRanger, SanDoriaVanguard, SanDoriaGuardian],
        _ => &[SanDoriaVanguard, SanDoriaRanger, SanDoriaGuardian],
    };
    let mut out = [SanDoriaVanguard; 6];
    let mut n = 0;
    for m in first.iter().copied().chain(Member::ALL) {
        if !out[..n].contains(&m) {
            out[n] = m;
            n += 1;
        }
    }
    out
}

/// A nation's Trust quest (LandSandBoat's TRUST_SANDORIA / TRUST_BASTOK /
/// TRUST_WINDURST): who starts it, who teaches the first alter ego, the
/// owned events, the first spell, and the fields it must be cast in.
#[derive(Clone, Copy, Debug)]
pub struct NationQuest {
    pub nation: crate::campaign::Campaign,
    pub giver_zone: u16,
    pub giver: &'static str,
    /// The giver's events: start, start after another nation's quest, the
    /// reminder while the card is held, after completion.
    pub giver_events: [u16; 4],
    pub teacher_zone: u16,
    pub teacher: &'static str,
    /// The teacher's events: teach, reminder, complete, teach-and-complete
    /// (after another nation's quest).
    pub teacher_events: [u16; 4],
    pub first: u16,
    pub fields: [u16; 2],
    pub card: &'static str,
    pub permit: &'static str,
}
pub const QUESTS: [NationQuest; 3] = [
    NationQuest {
        nation: crate::campaign::Campaign::SanDoria,
        giver_zone: 230,
        giver: "Gondebaud",
        giver_events: [3500, 3504, 3501, 3502],
        teacher_zone: 231,
        teacher: "Excenmille",
        teacher_events: [893, 894, 895, 897],
        first: 899,
        fields: [100, 101],
        card: "Red Institute Card",
        permit: "San d'Oria Trust Permit",
    },
    NationQuest {
        nation: crate::campaign::Campaign::Bastok,
        giver_zone: 236,
        giver: "Clarion Star",
        giver_events: [434, 438, 435, 436],
        teacher_zone: 237,
        teacher: "Naji",
        teacher_events: [980, 981, 982, 984],
        first: 897,
        fields: [106, 107],
        card: "Blue Institute Card",
        permit: "Bastok Trust Permit",
    },
    NationQuest {
        nation: crate::campaign::Campaign::Windurst,
        giver_zone: 241,
        giver: "Wetata",
        giver_events: [863, 867, 864, 861],
        teacher_zone: 242,
        teacher: "Kupipi",
        teacher_events: [435, 436, 437, 439],
        first: 898,
        fields: [115, 116],
        card: "Green Institute Card",
        permit: "Windurst Trust Permit",
    },
];

/// Which permit a later teacher asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Any nation's permit.
    AnyPermit,
    /// That nation's quest completed.
    Nation(crate::campaign::Campaign),
}
/// A teacher after the permit (LandSandBoat's zone NPC scripts).
#[derive(Clone, Copy, Debug)]
pub struct Teacher {
    pub zone: u16,
    pub npc: &'static str,
    pub event: u16,
    pub spell: u16,
    pub needs: Needs,
    /// Nation rank needed (Trion's 6).
    pub rank: u8,
    /// Spells already learned (Iron Eater: Naji, Ayame and Volker).
    pub after: &'static [u16],
}
pub const TEACHERS: [Teacher; 6] = [
    Teacher {
        zone: 233,
        npc: "Curilla",
        event: 573,
        spell: 902,
        needs: Needs::AnyPermit,
        rank: 0,
        after: &[],
    },
    Teacher {
        zone: 237,
        npc: "Ayame",
        event: 985,
        spell: 900,
        needs: Needs::Nation(crate::campaign::Campaign::Bastok),
        rank: 0,
        after: &[],
    },
    Teacher {
        zone: 237,
        npc: "Lucius",
        event: 986,
        spell: 903,
        needs: Needs::Nation(crate::campaign::Campaign::Bastok),
        rank: 0,
        after: &[],
    },
    Teacher {
        zone: 237,
        npc: "Iron Eater",
        event: 988,
        spell: 917,
        needs: Needs::Nation(crate::campaign::Campaign::Bastok),
        rank: 0,
        after: &[897, 900, 903],
    },
    Teacher {
        zone: 241,
        npc: "Nanaa Mihgo",
        event: 865,
        spell: 901,
        needs: Needs::AnyPermit,
        rank: 0,
        after: &[],
    },
    Teacher {
        zone: 241,
        npc: "Apururu",
        event: 866,
        spell: 904,
        needs: Needs::AnyPermit,
        rank: 0,
        after: &[],
    },
];

/// re830: what a hidden Trust quest (LandSandBoat's `hiddenQuests/Trust_*`)
/// asks for beyond a permit, as the engine's own progress records hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requires {
    /// Maat beaten with this many jobs (LandSandBoat's `maatsCap` bits; the
    /// engine's `limit_break::stars` wins).
    MaatWins(u8),
    /// Chains of Promathia: the current mission after Chains and Bonds and
    /// before The Warrior's Path, or the line past Dawn.
    PromathiaChainsToWarrior,
    /// Chains of Promathia: Three Paths completed, and not on Flames in the
    /// Darkness, Fire in the Eyes of Men or A Fate Decided.
    PromathiaThreePaths,
    /// Treasures of Aht Urhgan: The Empress Crowned completed.
    AhtUrhganEmpress,
    /// Seekers of Adoulin: The Merciless One completed (Ingrid).
    AdoulinMercilessOne,
    /// Windurst's quest Curses, Foiled... a Golem!? completed and the nine
    /// alter egos of the three nations' quests and teachers learned
    /// (Shantotto: [`SHANTOTTO_AFTER`]).
    CursesFoiledAGolem,
    /// Treasures of Aht Urhgan: Immortal Sentries completed, and Rhapsodies
    /// of Vana'diel at Ever Forward or later (Abquhbah's cipher).
    AbquhbahCipher,
}
/// The alter egos Trust: Shantotto asks for (LandSandBoat's
/// Trust_Shantotto `requiredTrusts`): Kupipi, Nanaa Mihgo, Ajido-Marujido,
/// Excenmille, Curilla, Trion, Ayame, Naji, Volker.
pub const SHANTOTTO_AFTER: [u16; 9] = [898, 901, 904, 899, 902, 905, 900, 897, 903];
/// re830: a hidden Trust quest's teacher.
#[derive(Clone, Copy, Debug)]
pub struct Hidden {
    pub zone: u16,
    pub npc: &'static str,
    pub event: u16,
    pub spell: u16,
    pub requires: Requires,
    /// A nation's permit asked for (Shikaree Z: Windurst's), else any.
    pub permit: Option<crate::campaign::Campaign>,
    /// The event's parameters (LandSandBoat's; Abquhbah's third, the
    /// nation, is the character's).
    pub params: [i32; 8],
    /// The event file the event is in when it is not the zone's own
    /// (Whitegate's second table).
    pub table: Option<u16>,
    /// The cipher handed over in place of teaching the alter ego.
    pub cipher: Option<crate::inventory::Item>,
}
pub const HIDDEN: [Hidden; 7] = [
    Hidden {
        zone: 243,
        npc: "Maat",
        event: 10241,
        spell: 933,
        requires: Requires::MaatWins(6),
        permit: None,
        params: [0; 8],
        table: None,
        cipher: None,
    },
    Hidden {
        zone: 243,
        npc: "Taillegeas",
        event: 10235,
        spell: 916,
        requires: Requires::PromathiaChainsToWarrior,
        permit: None,
        params: [0; 8],
        table: None,
        cipher: None,
    },
    Hidden {
        zone: 241,
        npc: "Perih Vashai",
        event: 869,
        spell: 915,
        requires: Requires::PromathiaThreePaths,
        permit: Some(crate::campaign::Campaign::Windurst),
        params: [0; 8],
        table: None,
        cipher: None,
    },
    Hidden {
        zone: 50,
        npc: "Imperial Whitegate",
        event: 5092,
        spell: 923,
        requires: Requires::AhtUrhganEmpress,
        permit: None,
        params: [0; 8],
        table: None,
        cipher: None,
    },
    // Trust: Ingrid (Rigobertine, Eastern Adoulin; LandSandBoat's captured
    // parameters).
    Hidden {
        zone: 257,
        npc: "Rigobertine",
        event: 5062,
        spell: 921,
        requires: Requires::AdoulinMercilessOne,
        permit: None,
        params: [257, 0, 0, 255, 255, 4352, 1, 0],
        table: None,
        cipher: None,
    },
    // Trust: Shantotto (Windurst Walls; the Trust memories 0, the eighth
    // parameter 1).
    Hidden {
        zone: 239,
        npc: "Shantotto",
        event: 529,
        spell: 896,
        requires: Requires::CursesFoiledAGolem,
        permit: Some(crate::campaign::Campaign::Windurst),
        params: [0, 0, 0, 0, 0, 0, 0, 1],
        table: None,
        cipher: None,
    },
    // Abquhbah (Aht Urhgan Whitegate) hands over his cipher; 170 is in
    // Whitegate's second event table (LandSandBoat's `text_table = 0`).
    Hidden {
        zone: 50,
        npc: "Abquhbah",
        event: 170,
        spell: 982,
        requires: Requires::AbquhbahCipher,
        permit: None,
        params: [0, 1, 0, 0, 0, 0, 0, 0],
        table: Some(crate::aht_urhgan_events::SECOND_TABLE),
        cipher: Some(crate::inventory::Item::CipherAbquhbah),
    },
];

/// re824: a Trust cipher (LandSandBoat's `item_basic` subid: the spell in
/// the low 12 bits, the giver event's flags in the top 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cipher {
    pub item: crate::inventory::Item,
    pub spell: u16,
    pub flags: u8,
}
/// The ciphers an in-engine retail path hands over: Halver's (San d'Oria
/// 2-3, Halver's 233/505 at the mission's start), Semih Lafihna's (its
/// Windurst leg, Kupipi's 242/238), the six of Rhapsodies of Vana'diel
/// (`crate::rov::CIPHERS`), Abquhbah's ([`HIDDEN`]), the three the
/// conquest guards sell (`crate::conquest::stock`), the Assault commanders'
/// two, the five of the first Records of Eminence objectives, the five of
/// the Sparks shops, the two of the books of Valor, and Shantotto II's
/// (ENGINE: the Sparks shops too, `crate::roe`; the original gave it in a
/// login campaign). LandSandBoat's `item_basic` subids.
pub const CIPHERS: [Cipher; 27] = [
    Cipher {
        item: crate::inventory::Item::CipherHalver,
        spell: 972,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherSemih,
        spell: 940,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherLionII,
        spell: 1009,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherZeidII,
        spell: 1010,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherPrisheII,
        spell: 1011,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherNashmeiraII,
        spell: 1012,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherLilisetteII,
        spell: 1013,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherTenzenII,
        spell: 1014,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherAbquhbah,
        spell: 982,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherRahal,
        spell: 951,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherKukki,
        spell: 961,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherMakki,
        spell: 988,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherOvjang,
        spell: 925,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherMnejing,
        spell: 926,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherValaineral,
        spell: 910,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherMihli,
        spell: 909,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherTenzen,
        spell: 908,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherAdelheid,
        spell: 968,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherJoachim,
        spell: 911,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherFerreousCoffin,
        spell: 944,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherCid,
        spell: 937,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherGilgamesh,
        spell: 938,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherQultada,
        spell: 967,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherKingOfHearts,
        spell: 989,
        flags: 2,
    },
    Cipher {
        item: crate::inventory::Item::CipherSakura,
        spell: 927,
        flags: 2,
    },
    Cipher {
        item: crate::inventory::Item::CipherKoruMoru,
        spell: 952,
        flags: 0,
    },
    Cipher {
        item: crate::inventory::Item::CipherShantottoII,
        spell: SHANTOTTO_II,
        flags: 0,
    },
];
/// Shantotto and Shantotto II: never out together (LandSandBoat's rule).
pub const SHANTOTTO: u16 = 896;
pub const SHANTOTTO_II: u16 = 1019;
pub fn cipher(item: crate::inventory::Item) -> Option<Cipher> {
    CIPHERS.into_iter().find(|c| c.item == item)
}
/// The cipher-trade event of a Trust giver (LandSandBoat's onTradeCipher
/// csid: Gondebaud 3503, Clarion Star 437, Wetata 862).
pub fn cipher_event(zone: u16, giver: &str) -> Option<u16> {
    [
        (230, "Gondebaud", 3503),
        (236, "Clarion Star", 437),
        (241, "Wetata", 862),
    ]
    .into_iter()
    .find(|(z, n, _)| (*z, *n) == (zone, giver))
    .map(|(_, _, e)| e)
}

/// re824: Trust: Trion's teacher, the Chateau d'Oraguille door "Prince
/// Royal's Rm" (LandSandBoat `_6h0`, entity 17731624): with nation rank 6
/// and the San d'Oria Trust permit, event 574 (its fourth parameter the
/// Trust memories) teaches Trion.
pub const TRION_DOOR: u32 = 0x010e_9028;
pub const TRION_DOOR_ZONE: u16 = 233;
pub const TRION_DOOR_NAME: &str = "Door:Prince Royal's Rm";
/// The door's spot (LandSandBoat's `npcs.yaml`, `(x, -y, z)`).
pub const TRION_DOOR_AT: [f32; 3] = [-38.0, 4.951, 75.444];
pub const TRION_EVENT: u16 = 574;
pub const TRION: u16 = 905;
pub const TRION_RANK: u8 = 6;
/// LandSandBoat's `_6h0` condition for event 574: nation rank 6, the San
/// d'Oria Trust permit, Trion not learned.
pub fn trion_teachable(rank: u8, r: &Record) -> bool {
    rank >= TRION_RANK
        && r.status(crate::campaign::Campaign::SanDoria) == Status::Completed
        && !r.learned(TRION)
}

/// Whether `name` in `zone` is a Trust quest giver, first teacher or later
/// teacher (the authority makes such a resident talkable).
pub fn npc(zone: u16, name: &str) -> bool {
    QUESTS.iter().any(|q| {
        (q.giver_zone, q.giver) == (zone, name) || (q.teacher_zone, q.teacher) == (zone, name)
    }) || TEACHERS.iter().any(|t| (t.zone, t.npc) == (zone, name))
        || HIDDEN.iter().any(|t| (t.zone, t.npc) == (zone, name))
}

/// Quest status per nation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    #[default]
    Available = 0,
    /// Accepted: the Institute card is held.
    Accepted = 1,
    /// Completed: the nation's permit is held.
    Completed = 2,
}

/// What occupies a seat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    None,
    Trust(u16),
    /// Another character of the saves folder.
    AlterEgo,
}

/// One seat's binding (persisted in TRU1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    pub kind: Kind,
    pub preset: Preset,
    pub job: Option<Job>,
    pub sub: Option<Job>,
    /// The seat was recruited (authored roster) before the call.
    pub was_recruited: bool,
    /// The character companion's own level when called.
    pub level: u8,
    /// The character companion's name (ASCII, NUL padded).
    pub name: [u8; 16],
}
impl Seat {
    pub fn is_bound(self) -> bool {
        self.kind != Kind::None
    }
    pub fn name(&self) -> String {
        match self.kind {
            Kind::Trust(s) => get(s).map_or("Alter ego".into(), |t| t.name.into()),
            Kind::AlterEgo => {
                let end = self.name.iter().position(|b| *b == 0).unwrap_or(16);
                String::from_utf8_lossy(&self.name[..end]).into_owned()
            }
            Kind::None => String::new(),
        }
    }
}

/// A character companion as the host read it (read-only) from another
/// character's save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlterEgo {
    pub name: String,
    pub job: Job,
    pub sub: Option<Job>,
    pub level: u8,
    pub preset: Preset,
}

/// Events for the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    KeyItem(&'static str),
    KeyItemLost(&'static str),
    /// A Trust spell learned, and the area it was learned in (whose own
    /// dialogue words it, `crate::activity_lines`; 0: none).
    Learned {
        spell: u16,
        zone: u16,
    },
    CanCallMultiple,
    Called(&'static str),
    Released(&'static str),
    Fell(&'static str),
    Casting(&'static str),
    Interrupted,
    Refused(&'static str),
    /// re875: a character companion's equipment changed (its own save).
    Equipped(&'static str),
    /// A character companion's job changed (its own save).
    JobChanged(&'static str),
    /// re824: an alter ego's enfeeble on the enemy (`divisor` 0: resisted;
    /// 1, 2, 4: full, half, quarter duration).
    Enfeebled {
        spell: crate::spellbook::Spell,
        target: &'static str,
        divisor: u8,
    },
    /// re824: Despoil's result (no item: it failed).
    Despoiled {
        by: &'static str,
        target: &'static str,
        item: Option<crate::inventory::Item>,
        debuff: Option<crate::trust_combat::Debuff>,
    },
    /// re824: an alter ego's TP move stuns the enemy.
    Stunned(&'static str),
    /// re824: a cipher obtained (a mission step) or traded to a giver.
    Obtained(crate::inventory::Item),
    Traded(crate::inventory::Item),
    /// re830: an alter-ego Bard's song took effect on a party member.
    SongEffect {
        target: &'static str,
        family: crate::trust_combat::SongFamily,
    },
}
/// The name of Trust `spell`'s alter ego.
pub fn trust_name(spell: u16) -> &'static str {
    get(spell).map_or("?", |t| t.name)
}
/// re867: `article` ("The" / "the") and `name`, unless the name carries its
/// own ("The Keeper is stunned.", not "The The Keeper"; the rule of
/// `formats::battle_message::has_own_article`).
fn with_article(article: &str, name: &str) -> String {
    let own = name.len() > 4
        && name
            .get(..4)
            .is_some_and(|w| w.eq_ignore_ascii_case("the "));
    if own {
        name.to_owned()
    } else {
        format!("{article} {name}")
    }
}

impl Event {
    pub fn line(&self) -> String {
        match self {
            Self::KeyItem(k) => format!("Obtained key item: {k}."),
            Self::KeyItemLost(k) => format!("Lost key item: {k}."),
            Self::Learned { spell, .. } => format!("Learned Trust: {}!", trust_name(*spell)),
            Self::CanCallMultiple => {
                "You can now call multiple alter egos (up to three at once).".into()
            }
            Self::Called(n) => format!("{n} joins your party."),
            Self::Released(n) => format!("{n} leaves your party."),
            Self::Fell(n) => format!("{n} is defeated and leaves your party."),
            Self::Casting(n) => format!("You start casting Trust: {n}."),
            Self::Interrupted => "Your casting is interrupted.".into(),
            Self::Refused(r) => (*r).into(),
            Self::Equipped(n) => format!("{n}'s equipment changes."),
            Self::JobChanged(n) => format!("{n} changes jobs."),
            Self::Enfeebled {
                spell,
                target,
                divisor,
            } => {
                let name = spell.definition().label;
                match divisor {
                    0 => format!("{} resists {name}.", with_article("The", target)),
                    1 => format!("{name} takes effect on {}.", with_article("the", target)),
                    d => format!(
                        "{name} takes effect on {} (1/{d} duration).",
                        with_article("the", target)
                    ),
                }
            }
            Self::Despoiled {
                by,
                target,
                item: Some(item),
                debuff,
            } => format!(
                "{by} despoils {} of {}{}.",
                with_article("the", target),
                item.label(),
                debuff.map_or(String::new(), |d| format!(": {}", d.label()))
            ),
            Self::Despoiled { by, target, .. } => {
                format!("{by} fails to despoil {}.", with_article("the", target))
            }
            Self::Stunned(target) => format!("{} is stunned.", with_article("The", target)),
            Self::Obtained(item) => format!("Obtained: {}.", item.label()),
            Self::Traded(item) => format!("You trade {}.", item.label()),
            Self::SongEffect {
                target: "You",
                family,
            } => {
                format!("You gain the effect of {}.", family.label())
            }
            Self::SongEffect { target, family } => {
                format!("{target} gains the effect of {}.", family.label())
            }
        }
    }
}

/// TRU1: the character's Trust progress and called alter egos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub quests: [Status; 3],
    /// First-trust progress per nation: 0, 1 learned, 2 cast in the field.
    pub first: [u8; 3],
    learned: u128,
    pub seats: [Seat; 6],
    /// The companion battle was adopted for alter egos only (no authored
    /// roster): releasing the last alter ego returns it to unused.
    pub battle_for_alter_egos: bool,
    /// The area identity the alter egos were called in (0: none called).
    /// Alter egos leave once the character is in another area.
    pub area: u64,
    /// re830: the call recasts still running when the record was taken
    /// (key, ticks left; keys ascending, unused entries zero). Live play
    /// keeps them in the authority's session; a checkpoint carries them.
    recasts: [(u16, u16); MAX_RECASTS],
    /// re871: a guest alter ego a story battle seats (Arciela beside the
    /// character in Seekers of Adoulin 2-7-1's sluice battle), its Trust
    /// spell (0: none). Session only: never encoded (the authority releases
    /// the guest before a save, a departure or the battle's end); a guest's
    /// seat is valid without the spell learned.
    pub guest: u16,
}
impl Record {
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    /// The successor verifier's save166 seed: "Trust: San d'Oria" completed
    /// (the permit) with Trust: Excenmille and Trust: Curilla learned, no
    /// alter ego out (the state Excenmille's 895 and Curilla's 573 leave).
    pub fn verification_seed() -> Result<Self, String> {
        let mut r = Self::default();
        r.quests[0] = Status::Completed;
        r.learn(899);
        r.learn(902);
        r.validate()?;
        Ok(r)
    }
    pub fn learned(&self, spell: u16) -> bool {
        spell
            .checked_sub(FIRST_SPELL)
            .is_some_and(|i| i < SPELLS && self.learned & (1 << i) != 0)
    }
    pub fn learn(&mut self, spell: u16) -> bool {
        let Some(i) = spell.checked_sub(FIRST_SPELL).filter(|i| *i < SPELLS) else {
            return false;
        };
        let new = self.learned & (1 << i) == 0;
        self.learned |= 1 << i;
        new
    }
    pub fn learned_spells(&self) -> impl Iterator<Item = u16> + '_ {
        (0..SPELLS)
            .filter(|i| self.learned & (1 << i) != 0)
            .map(|i| FIRST_SPELL + i)
    }
    pub fn permit(&self) -> bool {
        self.quests.contains(&Status::Completed)
    }
    pub fn status(&self, nation: crate::campaign::Campaign) -> Status {
        self.quests[nation as usize - 1]
    }
    pub fn seat(&self, m: Member) -> Seat {
        self.seats[m as usize - 1]
    }
    pub fn called(&self) -> usize {
        self.seats.iter().filter(|s| s.is_bound()).count()
    }
    pub fn seat_of(&self, spell: u16) -> Option<Member> {
        Member::ALL
            .into_iter()
            .find(|m| self.seat(*m).kind == Kind::Trust(spell))
    }
    pub fn seat_of_alter_ego(&self, name: &str) -> Option<Member> {
        Member::ALL.into_iter().find(|m| {
            let s = self.seat(*m);
            s.kind == Kind::AlterEgo && s.name().eq_ignore_ascii_case(name)
        })
    }
    /// re830: the recasts carried (key, ticks left), keys ascending.
    pub fn recasts(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.recasts.iter().copied().take_while(|(_, t)| *t > 0)
    }
    pub fn recast_count(&self) -> usize {
        self.recasts().count()
    }
    /// re830: this record carrying `recasts` (key, ticks left): expired
    /// entries are dropped; past [`MAX_RECASTS`] the ones ending soonest go.
    pub fn with_recasts(mut self, recasts: impl IntoIterator<Item = (u16, u32)>) -> Self {
        let mut list: Vec<(u16, u16)> = Vec::new();
        for (key, left) in recasts {
            let left = left.min(u32::from(MAX_RECAST_TICKS)) as u16;
            if left == 0 {
                continue;
            }
            match list.iter_mut().find(|(k, _)| *k == key) {
                Some(e) => e.1 = e.1.max(left),
                None => list.push((key, left)),
            }
        }
        list.sort_by_key(|(_, left)| std::cmp::Reverse(*left));
        list.truncate(MAX_RECASTS);
        list.sort_by_key(|(key, _)| *key);
        self.recasts = [(0, 0); MAX_RECASTS];
        self.recasts[..list.len()].copy_from_slice(&list);
        self
    }
    /// Retained history: learned spells and quest progress never regress.
    pub fn retains_history(&self, older: Self) -> bool {
        self.learned & older.learned == older.learned
            && self
                .quests
                .iter()
                .zip(older.quests)
                .all(|(a, b)| *a as u8 >= b as u8)
    }
    pub fn validate(&self) -> Result<(), String> {
        for (q, f) in self.quests.iter().zip(self.first) {
            if f > 2 || (*q == Status::Available && f != 0) {
                return Err("Invalid Trust quest progress".into());
            }
        }
        if self.called() > MAX_CALLED_ROV {
            return Err("Too many alter egos called".into());
        }
        for s in self.seats {
            match s.kind {
                Kind::None => {
                    if s != Seat::default() {
                        return Err("Empty alter-ego seat holds state".into());
                    }
                }
                Kind::Trust(spell) => {
                    let t = get(spell).ok_or("Unknown Trust in a seat")?;
                    // re871: or the battle's guest.
                    let seated = self.learned(spell) || (spell != 0 && spell == self.guest);
                    if !seated || s.job != Some(t.main) || s.sub != t.sub {
                        return Err("Invalid Trust seat".into());
                    }
                }
                Kind::AlterEgo => {
                    if s.job.is_none()
                        || s.name[0] == 0
                        || !s
                            .name
                            .iter()
                            .all(|b| b.is_ascii_graphic() || *b == b' ' || *b == 0)
                        || !self.permit()
                    {
                        return Err("Invalid character companion seat".into());
                    }
                }
            }
        }
        if (self.called() == 0) != (self.area == 0) {
            return Err("Alter-ego area and seats disagree".into());
        }
        if self.battle_for_alter_egos && self.called() == 0 {
            return Err("Alter-ego battle without an alter ego".into());
        }
        // re830: the recasts: a prefix of live entries, keys ascending and
        // unique, each a learned Trust or (with a permit) a companion's key,
        // at most the longest call recast.
        let n = self.recast_count();
        if self.recasts[n..].iter().any(|e| *e != (0, 0)) {
            return Err("Noncanonical Trust recasts".into());
        }
        let live = &self.recasts[..n];
        if live.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("Unsorted Trust recasts".into());
        }
        for (key, left) in live {
            let known = if *key >= COMPANION_KEY {
                self.permit()
            } else {
                get(*key).is_some() && self.learned(*key)
            };
            if !known || *left > MAX_RECAST_TICKS {
                return Err("Invalid Trust recast".into());
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        self.encode_with([(0, 0); 6])
    }
    /// TRU1 with the seated alter egos' own HP and MP (the legacy companion
    /// records keep them within the seat's base caps, `persistable`).
    pub fn encode_with(&self, resources: Resources) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4] = 1;
        b[5] = u8::from(self.battle_for_alter_egos);
        for i in 0..3 {
            b[6 + i] = self.quests[i] as u8;
            b[9 + i] = self.first[i];
        }
        b[12..28].copy_from_slice(&self.learned.to_le_bytes());
        for (i, s) in self.seats.iter().enumerate() {
            let o = 28 + i * 24;
            let (kind, spell) = match s.kind {
                Kind::None => (0, 0),
                Kind::Trust(spell) => (1, spell),
                Kind::AlterEgo => (2, 0),
            };
            b[o] = kind;
            b[o + 1] = s.preset as u8;
            b[o + 2] = s.job.map_or(0, |j| j as u8);
            b[o + 3] = s.sub.map_or(0, |j| j as u8);
            b[o + 4..o + 6].copy_from_slice(&spell.to_le_bytes());
            b[o + 6] = u8::from(s.was_recruited);
            b[o + 7] = s.level;
            b[o + 8..o + 24].copy_from_slice(&s.name);
        }
        b[172..180].copy_from_slice(&self.area.to_le_bytes());
        for (i, (hp, mp)) in resources.iter().enumerate() {
            if self.seats[i].is_bound() {
                let o = 180 + i * 4;
                b[o..o + 2].copy_from_slice(&hp.to_le_bytes());
                b[o + 2..o + 4].copy_from_slice(&mp.to_le_bytes());
            }
        }
        // re831: byte 204 stays 0 (re830 counted the recasts there).
        b
    }
    /// re830's layout, read only: the record with byte 204 counting the
    /// recasts, and their entries (used to check that an re830 save is
    /// canonical; no build since re831 writes it).
    pub fn encode_re830_with(&self, resources: Resources) -> ([u8; RECORD_SIZE], Vec<u8>) {
        let mut b = self.encode_with(resources);
        b[204] = self.recast_count() as u8;
        (b, self.encode_recasts())
    }
    /// The recast entries (key u16, ticks left u16; keys ascending): re830's
    /// tail after the record, and re831's sidecar entries.
    pub fn encode_recasts(&self) -> Vec<u8> {
        self.recasts()
            .flat_map(|(key, left)| {
                let [a, b] = key.to_le_bytes();
                let [c, d] = left.to_le_bytes();
                [a, b, c, d]
            })
            .collect()
    }
    /// re830: the length of the recast entries that follow the TRU1 record
    /// `b` (its byte 204 counts them).
    pub fn recast_bytes(b: &[u8]) -> Result<usize, String> {
        match b.get(204) {
            Some(n) if usize::from(*n) <= MAX_RECASTS && b.len() == RECORD_SIZE => {
                Ok(usize::from(*n) * RECAST_ENTRY)
            }
            _ => Err("Invalid TRU1 recast count".into()),
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_with_resources(b).map(|(r, _)| r)
    }
    pub fn decode_with_resources(b: &[u8]) -> Result<(Self, Resources), String> {
        Self::decode_full(b, &[])
    }
    /// re830: TRU1 and the recast entries that follow it (`ext`, empty for
    /// a record without recasts: every re823 and re831 record).
    pub fn decode_full(b: &[u8], ext: &[u8]) -> Result<(Self, Resources), String> {
        if b.len() != RECORD_SIZE
            || &b[..4] != MAGIC
            || b[4] != 1
            || b[5] > 1
            || b[205..] != [0; 3]
            || Self::recast_bytes(b)? != ext.len()
        {
            return Err("Invalid TRU1 record".into());
        }
        let status = |v: u8| match v {
            0 => Ok(Status::Available),
            1 => Ok(Status::Accepted),
            2 => Ok(Status::Completed),
            _ => Err("Invalid Trust quest status".to_string()),
        };
        let job = |v: u8| {
            if v == 0 {
                Ok(None)
            } else {
                Job::decode(v).map(Some)
            }
        };
        let mut r = Self {
            battle_for_alter_egos: b[5] == 1,
            area: u64::from_le_bytes(b[172..180].try_into().unwrap()),
            learned: u128::from_le_bytes(b[12..28].try_into().unwrap()),
            ..Self::default()
        };
        for i in 0..3 {
            r.quests[i] = status(b[6 + i])?;
            r.first[i] = b[9 + i];
        }
        for (i, seat) in r.seats.iter_mut().enumerate() {
            let o = 28 + i * 24;
            let spell = u16::from_le_bytes([b[o + 4], b[o + 5]]);
            *seat = Seat {
                kind: match b[o] {
                    0 => Kind::None,
                    1 => Kind::Trust(spell),
                    2 => Kind::AlterEgo,
                    _ => return Err("Invalid alter-ego seat kind".into()),
                },
                preset: Preset::decode(b[o + 1])?,
                job: job(b[o + 2])?,
                sub: job(b[o + 3])?,
                was_recruited: match b[o + 6] {
                    0 => false,
                    1 => true,
                    _ => return Err("Invalid alter-ego seat flag".into()),
                },
                level: b[o + 7],
                name: b[o + 8..o + 24].try_into().unwrap(),
            };
            if b[o] != 1 && spell != 0 {
                return Err("Noncanonical alter-ego seat".into());
            }
        }
        let (entries, rest) = ext.as_chunks::<RECAST_ENTRY>();
        if !rest.is_empty() || entries.len() > MAX_RECASTS {
            return Err("Invalid Trust recast".into());
        }
        for (i, e) in entries.iter().enumerate() {
            r.recasts[i] = (
                u16::from_le_bytes([e[0], e[1]]),
                u16::from_le_bytes([e[2], e[3]]),
            );
        }
        if r.recast_count() * RECAST_ENTRY != ext.len() {
            return Err("Invalid Trust recast".into());
        }
        r.validate()?;
        let resources: Resources = std::array::from_fn(|i| {
            let o = 180 + i * 4;
            (
                u16::from_le_bytes([b[o], b[o + 1]]),
                u16::from_le_bytes([b[o + 2], b[o + 3]]),
            )
        });
        let canonical = if ext.is_empty() {
            r.encode_with(resources) == b
        } else {
            r.encode_re830_with(resources) == (b.try_into().unwrap(), ext.to_vec())
        };
        if !canonical {
            return Err("Noncanonical TRU1 record".into());
        }
        Ok((r, resources))
    }
}

/// The seat jobs and gambit roles `party_battle` reads.
pub fn battle_seats(r: &Record) -> [crate::party_battle::Seat; 6] {
    std::array::from_fn(|i| {
        let s = r.seats[i];
        match s.kind {
            Kind::None => crate::party_battle::Seat::default(),
            Kind::Trust(spell) => crate::party_battle::Seat {
                job: s.job,
                sub: s.sub,
                trust: Some(spell),
                role: role_of(s.job.unwrap_or(Job::Warrior), Preset::Auto),
            },
            Kind::AlterEgo => crate::party_battle::Seat {
                job: s.job,
                sub: s.sub,
                trust: None,
                role: s.preset.for_job(s.job.unwrap_or(Job::Warrior)).role(),
            },
        }
    })
}

pub fn role_of(job: Job, preset: Preset) -> crate::gambit::Role {
    preset.for_job(job).role()
}

/// The gambits a seat follows: its Trust's (data) or its role preset's.
pub fn gambits(seat: &Seat) -> std::borrow::Cow<'static, [Gambit]> {
    match seat.kind {
        Kind::Trust(spell) => get(spell).map_or(std::borrow::Cow::Owned(Vec::new()), |t| {
            std::borrow::Cow::Borrowed(t.gambits.as_slice())
        }),
        Kind::AlterEgo => std::borrow::Cow::Owned(crate::gambit::preset(
            seat.preset.for_job(seat.job.unwrap_or(Job::Warrior)),
        )),
        Kind::None => std::borrow::Cow::Owned(Vec::new()),
    }
}

/// A name for the label table: a static trust name, or a leaked copy of a
/// character companion's (bounded: at most one per distinct name).
pub fn static_name(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    if let Some(t) = trusts().iter().find(|t| t.name == name) {
        return t.name;
    }
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.iter().find(|n| **n == name) {
        return n;
    }
    if names.len() >= 64 {
        return "Companion";
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}

/// re824: an enemy's name for the battle log (bounded: past 256 distinct
/// names, "enemy").
pub fn enemy_name(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = names.iter().find(|n| **n == name) {
        return n;
    }
    if names.len() >= 256 || name.is_empty() {
        return "enemy";
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}

/// A TP move's display name from LandSandBoat's mob skill table
/// (`royal_bash` -> "Royal Bash"); id 0 is a character companion's own
/// weapon skill.
pub fn skill_name(id: u16) -> String {
    if id == 0 {
        return "a weapon skill".into();
    }
    crate::lsb_battle::tables().mob_skills.get(&id).map_or_else(
        || "a TP move".into(),
        |s| {
            s.name
                .trim_end_matches("_trust")
                .split('_')
                .filter(|w| !w.is_empty())
                .map(|w| {
                    let mut c = w.chars();
                    c.next()
                        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
                })
                .collect::<Vec<_>>()
                .join(" ")
        },
    )
}

pub fn name_bytes(name: &str) -> Result<[u8; 16], String> {
    if name.is_empty()
        || name.len() > 16
        || !name.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
    {
        return Err("A companion's name must be 1-16 printable ASCII characters".into());
    }
    let mut out = [0; 16];
    out[..name.len()].copy_from_slice(name.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re867: an enemy named with its own article takes no second one.
    #[test]
    fn enemy_lines_keep_a_name_s_own_article() {
        assert_eq!(
            Event::Stunned("The Keeper").line(),
            "The Keeper is stunned."
        );
        assert_eq!(
            Event::Stunned("Wild Rabbit").line(),
            "The Wild Rabbit is stunned."
        );
        assert_eq!(
            Event::Despoiled {
                by: "Nanaa Mihgo",
                target: "The Briars",
                item: None,
                debuff: None
            }
            .line(),
            "Nanaa Mihgo fails to despoil The Briars."
        );
        assert_eq!(
            Event::Despoiled {
                by: "Nanaa Mihgo",
                target: "Orcish Fodder",
                item: None,
                debuff: None
            }
            .line(),
            "Nanaa Mihgo fails to despoil the Orcish Fodder."
        );
    }

    /// Every alter ego has one page of lines, its own, named as the Trust
    /// table names it; the table holds nothing else.
    #[test]
    fn every_trust_has_its_own_message_page() {
        let rows: Vec<Vec<&str>> = MESSAGE_PAGES
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split('\t').collect())
            .collect();
        assert_eq!(rows.len(), trusts().len());
        let mut pages = std::collections::BTreeSet::new();
        for t in trusts() {
            let page = message_page(t.spell).unwrap();
            assert!(page <= 121 && pages.insert(page), "{}", t.name);
            let row = rows.iter().find(|r| r[0] == t.spell.to_string()).unwrap();
            assert_eq!(row[2], t.name);
            assert_eq!(by_name(t.name).map(|b| b.spell), Some(t.spell));
        }
        assert_eq!(
            (message_page(896), message_page(1019), message_page(895)),
            (Some(0), Some(112), None)
        );
        assert!(by_name("Tester").is_none());
    }

    #[test]
    fn catalog_parses_every_lsb_trust_with_its_data() {
        let all = trusts();
        assert_eq!(all.len(), 122);
        let kupipi = get(898).unwrap();
        assert_eq!(
            (kupipi.name, kupipi.model, kupipi.main),
            ("Kupipi", 3002, Job::WhiteMage)
        );
        assert!(kupipi.knows(1, 1) && !kupipi.knows(2, 10) && kupipi.knows(2, 11));
        assert_eq!(kupipi.gambits.len(), 18);
        let excenmille = get(899).unwrap();
        assert_eq!(excenmille.main, Job::Paladin);
        assert_eq!(get(905).unwrap().sub, Some(Job::Warrior));
        assert!(zone_admits(100) && zone_admits(101) && !zone_admits(230));
        for q in QUESTS {
            assert!(get(q.first).is_some());
        }
        for t in TEACHERS {
            assert_eq!(get(t.spell).unwrap().name.replace(' ', ""), {
                match t.npc {
                    "Lucius" => "Volker".to_string(),
                    "Apururu" => "Ajido-Marujido".to_string(),
                    n => n.replace(' ', ""),
                }
            });
        }
    }

    /// The census of what the engine can execute: per Trust, the gambits
    /// whose condition it observes and whose action a companion seat can
    /// take (a companion-resolved spell, Provoke or a timed companion
    /// ability, a TP move), plus the TP moves of its own list.
    #[test]
    fn census_of_executable_gambits() {
        use crate::gambit::{Reaction, Select};
        let executable = |g: &Gambit| -> bool {
            if !g.observed() {
                return false;
            }
            match g.reaction {
                Reaction::Magic => {
                    matches!(g.select, Select::Damage | Select::Burst)
                        || g.candidates.iter().any(|s| {
                            crate::spellbook::Spell::decode(*s)
                                .is_ok_and(|s| crate::party_battle::companion_slot(s).is_some())
                                || crate::trust_combat::Enfeeble::from_spell(*s).is_some()
                                || crate::trust_combat::song(*s).is_some()
                        })
                }
                Reaction::Ability => g.candidates.first().is_some_and(|a| {
                    *a == crate::party_battle::PROVOKE
                        || crate::party_battle::engine_ability(*a).is_some()
                        || crate::trust_combat::Action::from_lsb(*a).is_some()
                }),
                Reaction::TpMove => true,
                Reaction::Unsupported => false,
            }
        };
        let mut full = Vec::new();
        let mut lines = Vec::new();
        for t in trusts() {
            let n = t.gambits.len();
            let ok = t.gambits.iter().filter(|g| executable(g)).count();
            if ok == n && (n > 0 || !t.skills.is_empty()) {
                full.push(t.name);
            }
            lines.push(format!(
                "{} {}: {ok}/{n} gambits, {} TP moves",
                t.spell,
                t.name,
                t.skills.len()
            ));
        }
        eprintln!(
            "CENSUS {} fully executable: {full:?}\n{}",
            full.len(),
            lines.join("\n")
        );
        // re824: every obtainable alter ego's gambits are executable (the
        // nine of re823, Trion, and the cipher Trusts' Halver), and of the
        // re823 census's "fully executable" ones every gambit but Lion's
        // three READYING rows (no readying window in this engine) and
        // Prishe II's Psycho Anima (no engine action).
        for spell in [897, 898, 899, 900, 901, 902, 903, 904, 905, 917, 972] {
            let t = get(spell).unwrap();
            assert!(t.gambits.iter().all(executable), "{}", t.name);
        }
        for spell in [896, 913, 923, 971, 994, 995, 996, 1012, 1019] {
            let t = get(spell).unwrap();
            assert!(t.gambits.iter().all(executable), "{}", t.name);
        }
        // re830: Lion's READYING_MS row now fires (a monster's readying);
        // READYING_WS / READYING_JA never hold for this engine's enemies.
        let lion = get(907).unwrap();
        assert_eq!(lion.gambits.iter().filter(|g| executable(g)).count(), 2);
        // re830: the alter-ego Bards' songs.
        for spell in [911, 914] {
            assert!(get(spell).unwrap().gambits.iter().all(executable));
        }
        let prishe = get(1011).unwrap();
        assert_eq!(prishe.gambits.iter().filter(|g| executable(g)).count(), 3);
    }

    #[test]
    fn engine_behaviour_lies_over_the_lsb_data() {
        let joachim = get(911).unwrap();
        assert!(joachim.knows(399, 11) && joachim.knows(389, 1) && !joachim.knows(419, 28));
        assert!(joachim.gambits.iter().any(|g| g.candidates == [399, 400]));
        let shantotto = get(SHANTOTTO_II).unwrap();
        assert_eq!(shantotto.moves(4).count(), 0);
        assert_eq!(shantotto.moves(50).collect::<Vec<_>>(), [3740, 3742, 3743]);
        assert_eq!(shantotto.moves(60).count(), 4);
        // She closes a skillchain from 1,000 TP and acts alone from 2,500.
        let (t, at) = (shantotto.tp_trigger, shantotto.tp_threshold);
        assert!(t.acts(1000, at, true) && !t.acts(2499, at, false) && t.acts(2500, at, false));
        assert!(!TpTrigger::Closer.acts(2500, 2500, false));
    }

    /// No alter ego with a spell list stands idle for want of gambits, among
    /// those the game teaches (Lion II's list is her Utsusemi alone, which
    /// the engine does not have).
    #[test]
    fn every_obtainable_caster_has_something_to_cast() {
        for t in trusts() {
            let taught = unlock(t.spell).is_some_and(|u| u.2.starts_with("engine:"));
            if taught && t.spells.iter().any(|s| ![338, 339].contains(&s.0)) {
                assert!(
                    t.gambits
                        .iter()
                        .any(|g| g.observed() && g.reaction == crate::gambit::Reaction::Magic),
                    "{}",
                    t.name
                );
            }
        }
    }

    /// re830: every Trust has an unlock row; the rows marked `engine:` are
    /// exactly the alter egos an in-engine path teaches.
    #[test]
    fn unlock_table_covers_every_trust_and_matches_the_engine_paths() {
        let mut taught: Vec<u16> = QUESTS.iter().map(|q| q.first).collect();
        taught.extend(TEACHERS.iter().map(|t| t.spell));
        taught.extend(HIDDEN.iter().map(|t| t.spell));
        taught.extend(CIPHERS.iter().map(|c| c.spell));
        taught.push(TRION);
        for t in trusts() {
            let (how, _, status) = unlock(t.spell).unwrap_or_else(|| panic!("{}", t.name));
            assert!(how == "quest" || how.starts_with("cipher "), "{how}");
            assert_eq!(
                status.starts_with("engine:"),
                taught.contains(&t.spell),
                "{} {status}",
                t.name
            );
            assert!(status.starts_with("engine:") || status.starts_with("blocked:"));
        }
        assert_eq!(unlock(1012).map(|u| u.0), Some("cipher 10170"));
    }

    #[test]
    fn seats_prefer_the_fitting_engine_companion() {
        assert_eq!(seat_order(Job::Paladin)[0], Member::SanDoriaGuardian);
        assert_eq!(seat_order(Job::WhiteMage)[0], Member::SanDoriaHealer);
        assert_eq!(seat_order(Job::Samurai)[0], Member::SanDoriaVanguard);
        for j in Job::ROSTER {
            let order = seat_order(j);
            for m in Member::ALL {
                assert_eq!(order.iter().filter(|x| **x == m).count(), 1);
            }
        }
    }

    #[test]
    fn record_round_trips_and_refuses_noncanonical_bytes() {
        let mut r = Record::default();
        assert!(!r.used());
        r.quests[0] = Status::Completed;
        r.first[0] = 2;
        assert!(r.learn(899) && !r.learn(899) && r.learn(902));
        r.seats[1] = Seat {
            kind: Kind::Trust(899),
            job: Some(Job::Paladin),
            ..Seat::default()
        };
        r.seats[3] = Seat {
            kind: Kind::AlterEgo,
            preset: Preset::Healer,
            job: Some(Job::WhiteMage),
            sub: Some(Job::BlackMage),
            level: 40,
            name: name_bytes("Ayla").unwrap(),
            ..Seat::default()
        };
        r.battle_for_alter_egos = true;
        assert!(r.validate().is_err());
        r.area = 0x1234;
        let b = r.encode();
        assert_eq!(Record::decode(&b).unwrap(), r);
        let with = r.encode_with([(0, 0), (120, 40), (0, 0), (300, 90), (5, 5), (0, 0)]);
        // Unbound seats keep no resources.
        assert_eq!(
            Record::decode_with_resources(&with).unwrap().1,
            [(0, 0), (120, 40), (0, 0), (300, 90), (0, 0), (0, 0)]
        );
        assert_eq!(r.seats[3].name(), "Ayla");
        let mut bad = b;
        bad[207] = 1;
        assert!(Record::decode(&bad).is_err());
        let mut unlearned = r;
        unlearned.learned = 0;
        assert!(unlearned.validate().is_err());
        assert!(r.retains_history(Record::default()));
        assert!(!Record::default().retains_history(r));
    }

    /// re830's layout (byte 204 counting entries appended after TRU1) is
    /// still read; re831 writes the re823 record whatever recasts run, and
    /// every malformed recast list is refused.
    #[test]
    fn recasts_extend_tru1_and_old_records_stay_identical() {
        let seed = Record::verification_seed().unwrap();
        let old = seed.encode();
        assert_eq!(old[204..], [0; 4], "the re823 layout");
        assert_eq!(Record::recast_bytes(&old).unwrap(), 0);
        assert_eq!(Record::decode_full(&old, &[]).unwrap().0, seed);
        assert_eq!(Record::decode(&old).unwrap(), seed);
        let with = seed.with_recasts([(902, 900), (899, 14_400), (896, 0), (1000, 5)]);
        // Unlearned Shantotto (896) and an expired entry are not kept by
        // validation / with_recasts; 1000 is not learned either.
        assert!(with.validate().is_err());
        let with = seed.with_recasts([(902, 900), (899, 14_400), (899, 10), (902, 0)]);
        with.validate().unwrap();
        assert_eq!(
            with.recasts().collect::<Vec<_>>(),
            [(899, 14_400), (902, 900)]
        );
        // re831: the record written stays the re823 one, recasts or not.
        assert_eq!(with.encode(), old);
        assert_eq!(Record::decode(&with.encode()).unwrap(), seed);
        let (core, ext) = with.encode_re830_with([(0, 0); 6]);
        assert_eq!(core[204], 2);
        assert_eq!(ext, with.encode_recasts());
        assert_eq!(ext, [0x83, 3, 0x40, 0x38, 0x86, 3, 0x84, 3]);
        assert_eq!(Record::recast_bytes(&core).unwrap(), 8);
        assert_eq!(Record::decode_full(&core, &ext).unwrap().0, with);
        // The record alone (an older reader's view) is refused.
        assert!(Record::decode(&core).is_err());
        assert!(Record::decode_full(&core, &ext[..4]).is_err());
        let mut unsorted = ext.clone();
        unsorted.rotate_left(4);
        assert!(Record::decode_full(&core, &unsorted).is_err());
        let mut long = ext.clone();
        long[2..4].copy_from_slice(&(MAX_RECAST_TICKS + 1).to_le_bytes());
        assert!(Record::decode_full(&core, &long).is_err());
        let mut zero = ext.clone();
        zero[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert!(Record::decode_full(&core, &zero).is_err());
        let mut spare = core;
        spare[205] = 1;
        assert!(Record::decode_full(&spare, &ext).is_err());
        // Companion keys need a permit; past MAX_RECASTS the soonest go.
        let ego = seed.with_recasts([(COMPANION_KEY | 7, 100)]);
        ego.validate().unwrap();
        assert!(Record::default()
            .with_recasts([(COMPANION_KEY | 7, 100)])
            .validate()
            .is_err());
        let many = seed.with_recasts((0..40).map(|i| (COMPANION_KEY + i, 100 + u32::from(i))));
        assert_eq!(many.recast_count(), MAX_RECASTS);
        assert_eq!(many.recasts().next(), Some((COMPANION_KEY + 8, 108)));
        assert_eq!(many.with_recasts([]), seed);
    }
}
