//! re824: the alter egos' own actions, the job abilities and enfeebles their
//! gambits name beyond the engine companions' kit: Sentinel, Hasso, Third
//! Eye, Meditate, Retaliation and Despoil, and the enemy enfeebles Flash,
//! Paralyze and Slow. Values are LandSandBoat's (`content/lsb/trust-actions.tsv`,
//! GPL data; recasts also match `content/lsb/abilities.tsv`); the effects are
//! engine code written from LandSandBoat's behaviour (reference only):
//!
//! - **Sentinel** (30 s, recast 300 s): physical damage taken -90 %, the
//!   reduction decaying 8 points every 3 s to 50 %; enmity +100 for a
//!   Paladin main (+50 otherwise): the seat's enmity gains are doubled
//!   (x1.5).
//! - **Hasso** (300 s, recast 60 s): ability haste 10 % on the seat's melee
//!   cycle. A Samurai alter ego wields its great katana two-handed.
//! - **Third Eye** (30 s, recast 60 s): the next physical attack on the seat
//!   is anticipated (no damage), then the effect wears (no Seigan).
//! - **Meditate** (15 s, recast 180 s): 200 TP every 3 s for a Samurai main
//!   (120 otherwise).
//! - **Retaliation** (180 s, recast 180 s): after a physical hit the seat
//!   answers with a counter at half its hit rate.
//! - **Despoil** (recast 300 s): steals the enemy's item (the engine's Steal
//!   table, shared claims) into the master's bag at 50 + level - target
//!   level percent, and lays the item's debuff (or a random one) for 90 s.
//! - **Flash / Paralyze / Slow**: the enemy statuses of the engine's
//!   control magic (`control_magic`, the same field the player's spells
//!   use), at LandSandBoat's MP, casting time, recast and duration; the
//!   status strength is the control field's.
//!
//! - **Songs** (re830): the alter-ego Bards' Mage's Ballad (MP per 3 s
//!   tick), Valor Minuet (attack), Sword/Blade Madrigal (accuracy) and
//!   Advancing/Victory March (haste), LandSandBoat's values (8 s casting,
//!   24 s recast, 120 s, no MP; power from twice the singer's singing
//!   skill), on every party member within the song's radius; two songs per
//!   singer on each recipient.
//! - **Readying** (re830): an alter ego's TP move with a LandSandBoat
//!   readying time (`mob_prepare_time`, Trion's and Lion's moves) readies
//!   first ("readies", its TP spent) and lands when the window has passed;
//!   a sleep or stun interrupts it.
//!
//! The state is session-only (never saved): a reload clears the effects and
//! the recasts of these actions (re830: the Trust call recasts are kept by
//! TRU1).
use crate::jobs::Job;
use crate::spellbook::Spell;

pub const SOURCE: &str = include_str!("../content/lsb/trust-actions.tsv");
/// Ticks between two effect pulses (LandSandBoat's 3 s effect tick).
pub const PULSE: u16 = 180;
const TICKS: u32 = 60;
/// The engine threat a LandSandBoat enmity point is worth: Provoke's 1,801
/// (CE 1 + VE 1,800) is the engine's 300.
pub const ENMITY_DIVISOR: u32 = 6;

/// An alter-ego job ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Sentinel = 0,
    Hasso = 1,
    ThirdEye = 2,
    Meditate = 3,
    Retaliation = 4,
    Despoil = 5,
}
impl Action {
    pub const ALL: [Self; 6] = [
        Self::Sentinel,
        Self::Hasso,
        Self::ThirdEye,
        Self::Meditate,
        Self::Retaliation,
        Self::Despoil,
    ];
    /// LandSandBoat's ability id (the client's).
    pub fn lsb_id(self) -> u16 {
        match self {
            Self::Sentinel => 48,
            Self::Hasso => 173,
            Self::ThirdEye => 62,
            Self::Meditate => 63,
            Self::Retaliation => 226,
            Self::Despoil => 228,
        }
    }
    pub fn from_lsb(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.lsb_id() == id)
    }
    pub fn job(self) -> Job {
        match self {
            Self::Sentinel => Job::Paladin,
            Self::Hasso | Self::ThirdEye | Self::Meditate => Job::Samurai,
            Self::Retaliation => Job::Warrior,
            Self::Despoil => Job::Thief,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Sentinel => "Sentinel",
            Self::Hasso => "Hasso",
            Self::ThirdEye => "Third Eye",
            Self::Meditate => "Meditate",
            Self::Retaliation => "Retaliation",
            Self::Despoil => "Despoil",
        }
    }
    pub fn row(self) -> &'static AbilityRow {
        &table().abilities[self as usize]
    }
    /// Whether the ability lays a timed effect on its user.
    pub fn timed(self) -> bool {
        self != Self::Despoil
    }
}

/// An alter-ego enfeeble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Enfeeble {
    Flash = 0,
    Paralyze = 1,
    Slow = 2,
}
impl Enfeeble {
    pub const ALL: [Self; 3] = [Self::Flash, Self::Paralyze, Self::Slow];
    pub fn spell(self) -> Spell {
        match self {
            Self::Flash => Spell::Flash,
            Self::Paralyze => Spell::Paralyze,
            Self::Slow => Spell::Slow,
        }
    }
    pub fn from_spell(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.spell() as u16 == id)
    }
    pub fn row(self) -> &'static SpellRow {
        &table().spells[self as usize]
    }
    pub fn cast_ticks(self) -> u16 {
        (self.row().cast_ms * TICKS / 1000).max(1) as u16
    }
    pub fn recast_ticks(self) -> u32 {
        self.row().recast_ms * TICKS / 1000
    }
    pub fn duration_ticks(self) -> u16 {
        (u32::from(self.row().duration) * TICKS).min(u32::from(u16::MAX)) as u16
    }
}

/// re830: a song family the alter-ego Bards sing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SongFamily {
    Ballad = 0,
    Minuet = 1,
    Madrigal = 2,
    March = 3,
    /// HP every 3 s.
    Paeon = 4,
    /// Defense.
    Minne = 5,
}
impl SongFamily {
    fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "ballad" => Self::Ballad,
            "minuet" => Self::Minuet,
            "madrigal" => Self::Madrigal,
            "march" => Self::March,
            "paeon" => Self::Paeon,
            "minne" => Self::Minne,
            _ => return Err(format!("unknown song family {s}")),
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ballad => "Ballad",
            Self::Minuet => "Minuet",
            Self::Madrigal => "Madrigal",
            Self::March => "March",
            Self::Paeon => "Paeon",
            Self::Minne => "Minne",
        }
    }
}
/// re830: one song's LandSandBoat values (`song` rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongRow {
    pub id: u16,
    pub name: &'static str,
    pub family: SongFamily,
    pub tier: u8,
    pub cast_ms: u32,
    pub recast_ms: u32,
    pub duration: u16,
    pub power: u16,
    pub requirement: u16,
    pub cap: u16,
    /// The divisor in tenths (0: the base power).
    pub divisor: u16,
    pub ce: u16,
    pub ve: u16,
    /// The area radius in tenths of a yalm.
    pub radius: u16,
}
impl SongRow {
    pub fn cast_ticks(&self) -> u16 {
        (self.cast_ms * TICKS / 1000).max(1) as u16
    }
    pub fn recast_ticks(&self) -> u32 {
        self.recast_ms * TICKS / 1000
    }
    pub fn duration_ticks(&self) -> u16 {
        (u32::from(self.duration) * TICKS).min(u32::from(u16::MAX)) as u16
    }
    pub fn threat(&self) -> u16 {
        ((u32::from(self.ce) + u32::from(self.ve)) / ENMITY_DIVISOR) as u16
    }
    pub fn radius(&self) -> f32 {
        f32::from(self.radius) / 10.
    }
    /// The display name ("valor_minuet_ii" -> "Valor Minuet II").
    pub fn label(&self) -> String {
        self.name
            .split('_')
            .map(|w| match w {
                "ii" | "iii" | "iv" | "v" | "vi" => w.to_ascii_uppercase(),
                "mages" => "Mage's".into(),
                "armys" => "Army's".into(),
                "knights" => "Knight's".into(),
                _ => {
                    let mut c = w.chars();
                    c.next()
                        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    /// LandSandBoat's song power for a non-player singer of `level` (its
    /// singing skill, the Bard's grade C cap, counts twice).
    pub fn power_at(&self, level: u8) -> u16 {
        let skill = 2 * crate::melee_skills::grade_cap("C", level);
        let mut power = self.power;
        if self.divisor > 0 && skill > self.requirement {
            power += (u32::from(skill - self.requirement) * 10 / u32::from(self.divisor)) as u16;
        }
        power.min(self.cap)
    }
}
/// re830: a song the alter-ego Bards sing, by LandSandBoat spell id.
pub fn song(id: u16) -> Option<&'static SongRow> {
    table().songs.iter().find(|s| s.id == id)
}
/// re830: one song on a recipient.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SongFx {
    /// The singer's seat index + 1 (0: none).
    pub singer: u8,
    pub id: u16,
    pub power: u16,
    pub remaining: u16,
}
/// Songs one singer keeps on one recipient (LandSandBoat's limit without
/// an instrument's extra song).
pub const SONGS_PER_SINGER: usize = 2;
/// A Despoil debuff (LandSandBoat's list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Debuff {
    EvasionDown,
    DefenseDown,
    AccuracyDown,
    AttackDown,
    MagicAtkDown,
    MagicDefDown,
    Slow,
}
impl Debuff {
    fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "evasion_down" => Self::EvasionDown,
            "defense_down" => Self::DefenseDown,
            "accuracy_down" => Self::AccuracyDown,
            "attack_down" => Self::AttackDown,
            "magic_atk_down" => Self::MagicAtkDown,
            "magic_def_down" => Self::MagicDefDown,
            "slow" => Self::Slow,
            _ => return Err(format!("unknown despoil debuff {s}")),
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::EvasionDown => "Evasion Down",
            Self::DefenseDown => "Defense Down",
            Self::AccuracyDown => "Accuracy Down",
            Self::AttackDown => "Attack Down",
            Self::MagicAtkDown => "Magic Atk. Down",
            Self::MagicDefDown => "Magic Def. Down",
            Self::Slow => "Slow",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityRow {
    pub id: u16,
    pub name: &'static str,
    pub duration: u16,
    pub recast: u16,
    pub power: u16,
    pub sub_power: u16,
    pub ce: u16,
    pub ve: u16,
}
impl AbilityRow {
    pub fn duration_ticks(&self) -> u16 {
        (u32::from(self.duration) * TICKS).min(u32::from(u16::MAX)) as u16
    }
    pub fn recast_ticks(&self) -> u32 {
        u32::from(self.recast) * TICKS
    }
    /// The engine threat of one use.
    pub fn threat(&self) -> u16 {
        ((u32::from(self.ce) + u32::from(self.ve)) / ENMITY_DIVISOR) as u16
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellRow {
    pub id: u16,
    pub name: &'static str,
    pub mp: u16,
    pub cast_ms: u32,
    pub recast_ms: u32,
    pub duration: u16,
    pub ce: u16,
    pub ve: u16,
}
impl SpellRow {
    pub fn threat(&self) -> u16 {
        ((u32::from(self.ce) + u32::from(self.ve)) / ENMITY_DIVISOR) as u16
    }
}

pub struct Table {
    pub abilities: Vec<AbilityRow>,
    pub spells: Vec<SpellRow>,
    pub despoil: Vec<(u16, Debuff, u16)>,
    pub debuffs: Vec<(Debuff, u16)>,
    /// TP moves that stun: (mob skill, seconds).
    pub stuns: Vec<(u16, u16)>,
    /// re830: the alter-ego Bards' songs.
    pub songs: Vec<SongRow>,
    /// TP moves with values of their own.
    pub signatures: Vec<Signature>,
}

/// An alter ego's own TP move with values of its own (`signature` rows);
/// every other move deals the companions' plain weapon-skill damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    pub skill: u16,
    /// Its damage at 1,000, 2,000 and 3,000 TP, in tenths of a hit.
    pub power: [u16; 3],
    /// Seconds of Flash it lays on whom it hits (0: none).
    pub flash: u16,
    /// Its gambit uses it without TP; below 1,000 it lands as with 1,000
    /// more than its user has.
    pub free: bool,
}
impl Signature {
    /// Its damage from a hit of `hit` at `tp`.
    pub fn damage(&self, hit: u16, tp: u16) -> u16 {
        let tp = u32::from(tp.clamp(1000, 3000)) - 1000;
        let (i, part) = ((tp / 1000).min(1) as usize, tp);
        let part = part - i as u32 * 1000;
        let (a, b) = (u32::from(self.power[i]), u32::from(self.power[i + 1]));
        let tenths = a * 1000 + b.saturating_sub(a) * part;
        (u32::from(hit) * tenths / 10_000).min(u32::from(u16::MAX)) as u16
    }
}
/// The `signature` row of mob skill `skill`.
pub fn signature(skill: u16) -> Option<&'static Signature> {
    table().signatures.iter().find(|s| s.skill == skill)
}
/// The TP a move lands with, from the `tp` its user has: a free one needs
/// none (`None`: not enough).
pub fn move_tp(skill: u16, tp: u16) -> Option<u16> {
    match signature(skill) {
        Some(s) if s.free && tp < 1000 => Some(tp + 1000),
        _ => (tp >= 1000).then_some(tp),
    }
}

fn parse() -> Result<Table, String> {
    let mut t = Table {
        abilities: Vec::new(),
        spells: Vec::new(),
        despoil: Vec::new(),
        debuffs: Vec::new(),
        stuns: Vec::new(),
        songs: Vec::new(),
        signatures: Vec::new(),
    };
    let n = |v: &str| {
        v.parse::<u32>()
            .map_err(|_| format!("trust action value {v}"))
    };
    for line in SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let c: Vec<&'static str> = line.split('\t').collect();
        match c.as_slice() {
            ["ability", id, name, duration, recast, power, sub, ce, ve] => {
                t.abilities.push(AbilityRow {
                    id: n(id)? as u16,
                    name,
                    duration: n(duration)? as u16,
                    recast: n(recast)? as u16,
                    power: n(power)? as u16,
                    sub_power: n(sub)? as u16,
                    ce: n(ce)? as u16,
                    ve: n(ve)? as u16,
                })
            }
            ["spell", id, name, mp, cast, recast, duration, ce, ve] => t.spells.push(SpellRow {
                id: n(id)? as u16,
                name,
                mp: n(mp)? as u16,
                cast_ms: n(cast)?,
                recast_ms: n(recast)?,
                duration: n(duration)? as u16,
                ce: n(ce)? as u16,
                ve: n(ve)? as u16,
            }),
            ["despoil", item, effect, power] => {
                t.despoil
                    .push((n(item)? as u16, Debuff::parse(effect)?, n(power)? as u16))
            }
            ["debuff", effect, power] => t.debuffs.push((Debuff::parse(effect)?, n(power)? as u16)),
            ["tpmove", id, _name, stun] => t.stuns.push((n(id)? as u16, n(stun)? as u16)),
            ["signature", id, _name, one, two, three, flash, free] => {
                t.signatures.push(Signature {
                    skill: n(id)? as u16,
                    power: [n(one)? as u16, n(two)? as u16, n(three)? as u16],
                    flash: n(flash)? as u16,
                    free: match *free {
                        "1" => true,
                        "0" => false,
                        _ => return Err(format!("trust action row {line}")),
                    },
                })
            }
            ["song", id, name, family, tier, cast, recast, duration, power, req, cap, div, ce, ve, radius] => {
                t.songs.push(SongRow {
                    id: n(id)? as u16,
                    name,
                    family: SongFamily::parse(family)?,
                    tier: n(tier)? as u8,
                    cast_ms: n(cast)?,
                    recast_ms: n(recast)?,
                    duration: n(duration)? as u16,
                    power: n(power)? as u16,
                    requirement: n(req)? as u16,
                    cap: n(cap)? as u16,
                    divisor: n(div)? as u16,
                    ce: n(ce)? as u16,
                    ve: n(ve)? as u16,
                    radius: n(radius)? as u16,
                })
            }
            _ => return Err(format!("trust action row {line}")),
        }
    }
    for a in Action::ALL {
        if t.abilities.get(a as usize).map(|r| r.id) != Some(a.lsb_id()) {
            return Err(format!("trust action table lacks {}", a.label()));
        }
    }
    for e in Enfeeble::ALL {
        if t.spells.get(e as usize).map(|r| r.id) != Some(e.spell() as u16) {
            return Err("trust action table lacks an enfeeble".into());
        }
    }
    if t.debuffs.is_empty() {
        return Err("trust action table lacks the despoil debuffs".into());
    }
    if t.songs.len() > MAX_SONGS {
        return Err("trust action table holds too many songs".into());
    }
    Ok(t)
}

pub fn table() -> &'static Table {
    static T: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    T.get_or_init(|| parse().expect("bundled trust action table"))
}

/// The debuff Despoil lays after stealing `item` (`roll` 0-99 picks the
/// random one when the item names none).
pub fn despoil_debuff(item: u16, roll: u8) -> (Debuff, u16) {
    let t = table();
    t.despoil
        .iter()
        .find(|(i, _, _)| *i == item)
        .map(|(_, d, p)| (*d, *p))
        .unwrap_or_else(|| t.debuffs[usize::from(roll) * t.debuffs.len() / 100])
}

/// The stun (seconds) a TP move lays on its target.
pub fn tp_move_stun(skill: u16) -> Option<u16> {
    table()
        .stuns
        .iter()
        .find(|(s, _)| *s == skill)
        .map(|(_, secs)| *secs)
}

/// An alter ego's elemental spell of base damage `base` at `level`: the
/// damage and its magic attack bonus percent. Shantotto II casts only first
/// tier spells, and LandSandBoat raises them with her level: magic damage of
/// level x ((level + 1) / 10), magic attack of level / 5.
pub fn nuke(trust: Option<u16>, level: u8, base: u16) -> (u16, u16) {
    if trust != Some(crate::trust::SHANTOTTO_II) {
        return (base, 0);
    }
    let level = u16::from(level);
    (base + level * ((level + 1) / 10), level / 5)
}

/// re830: the song rows a seat keeps recasts for.
pub const MAX_SONGS: usize = 24;
/// re830: the readying of an alter ego's TP move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readying {
    pub skill: u16,
    pub left: u16,
    pub total: u16,
    /// The TP spent when it readied (the move's damage scales with it).
    pub tp: u16,
}
/// re830: the readying window of LandSandBoat mob skill `skill` in ticks
/// (its `mob_prepare_time`; 0: it lands at once, as a weapon skill).
pub fn ready_ticks(skill: u16) -> u16 {
    crate::lsb_battle::tables()
        .mob_skills
        .get(&skill)
        .map_or(0, |s| (u32::from(s.prepare_ms) * TICKS / 1000) as u16)
}
/// re830: a song being sung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongCast {
    pub id: u16,
    pub elapsed: u16,
}
/// An enfeeble being cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub spell: Enfeeble,
    pub elapsed: u16,
}

/// One seat's effects, recasts and pending actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    effect: [u16; 6],
    recast: [u32; 6],
    spell_recast: [u32; 3],
    /// Sentinel's current reduction (per 10,000).
    sentinel: u16,
    /// Ticks to the next effect pulse.
    pulse: u16,
    /// Meditate's TP per pulse.
    meditate: u16,
    /// Sentinel's enmity bonus percent.
    enmity_bonus: u16,
    cast: Option<Cast>,
    /// A Retaliation answer is owed.
    counter: bool,
    /// re830: a song being sung, and each song row's recast.
    song: Option<SongCast>,
    song_recast: [u32; MAX_SONGS],
    /// re830: a TP move being readied.
    ready: Option<Readying>,
}

/// A physical hit on a seat after its effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub damage: u16,
    pub anticipated: bool,
}

/// A Despoil debuff on the enemy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Despoiled {
    pub enemy: u32,
    pub debuff: Option<Debuff>,
    pub power: u16,
    pub remaining: u16,
}

/// Every seat's alter-ego actions (index: seat - 1) and the Despoil
/// debuff on the enemy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    seats: [Seat; 6],
    pub despoiled: Despoiled,
    /// re830: the songs on each recipient (0 the player, 1-6 the seats).
    songs: [[SongFx; 4]; 7],
    /// re830: ticks to the next song pulse (Ballad's MP).
    song_pulse: u16,
}
impl Field {
    /// One tick: timers, Sentinel's decay and Meditate's regain. Returns the
    /// TP each seat regains this tick.
    pub fn tick(&mut self) -> [u16; 6] {
        let mut tp = [0; 6];
        for (i, s) in self.seats.iter_mut().enumerate() {
            for t in &mut s.recast {
                *t = t.saturating_sub(1);
            }
            for t in &mut s.spell_recast {
                *t = t.saturating_sub(1);
            }
            for t in &mut s.song_recast {
                *t = t.saturating_sub(1);
            }
            if !s.effect.iter().any(|t| *t > 0) {
                s.pulse = 0;
                continue;
            }
            // The pulse reads the effects as they stand this tick (an
            // effect's last tick still pulses: Meditate's fifth).
            s.pulse = s.pulse.saturating_sub(1);
            if s.pulse == 0 {
                s.pulse = PULSE;
                if s.effect[Action::Sentinel as usize] > 0 && s.sentinel > 5000 {
                    s.sentinel -= if s.sentinel == 5500 { 500 } else { 800 };
                    s.sentinel = s.sentinel.max(5000);
                }
                if s.effect[Action::Meditate as usize] > 0 {
                    tp[i] = s.meditate;
                }
            }
            for t in &mut s.effect {
                *t = t.saturating_sub(1);
            }
            if s.effect[Action::Sentinel as usize] == 0 {
                s.sentinel = 0;
                s.enmity_bonus = 0;
            }
            if s.effect[Action::Retaliation as usize] == 0 {
                s.counter = false;
            }
        }
        let d = &mut self.despoiled;
        d.remaining = d.remaining.saturating_sub(1);
        if d.remaining == 0 {
            *d = Despoiled::default();
        }
        tp
    }
    pub fn active(&self, i: usize, a: Action) -> bool {
        self.seats[i].effect[a as usize] > 0
    }
    pub fn remaining(&self, i: usize, a: Action) -> u16 {
        self.seats[i].effect[a as usize]
    }
    pub fn recast(&self, i: usize, a: Action) -> u32 {
        self.seats[i].recast[a as usize]
    }
    pub fn spell_recast(&self, i: usize, e: Enfeeble) -> u32 {
        self.seats[i].spell_recast[e as usize]
    }
    /// Use `a` for seat `i` (its main job `main`): the effect and recast.
    pub fn begin(&mut self, i: usize, a: Action, main: Job) -> bool {
        let s = &mut self.seats[i];
        if s.recast[a as usize] > 0 {
            return false;
        }
        let row = a.row();
        s.recast[a as usize] = row.recast_ticks();
        if a.timed() {
            s.effect[a as usize] = row.duration_ticks();
            if s.pulse == 0 {
                s.pulse = PULSE;
            }
        }
        match a {
            Action::Sentinel => {
                s.sentinel = row.power;
                s.enmity_bonus = if main == Job::Paladin {
                    row.sub_power
                } else {
                    row.sub_power / 2
                };
            }
            Action::Meditate => {
                s.meditate = if main == Job::Samurai {
                    row.power
                } else {
                    row.sub_power
                };
            }
            Action::Retaliation => s.counter = false,
            _ => {}
        }
        true
    }
    /// Start casting `e` (its recast over, not already casting).
    pub fn begin_cast(&mut self, i: usize, e: Enfeeble) -> bool {
        let s = &mut self.seats[i];
        if s.cast.is_some() || s.spell_recast[e as usize] > 0 {
            return false;
        }
        s.cast = Some(Cast {
            spell: e,
            elapsed: 0,
        });
        true
    }
    pub fn casting(&self, i: usize) -> Option<Cast> {
        self.seats[i].cast
    }
    /// Advance a cast; the enfeeble whose casting time completed (its recast
    /// starts).
    pub fn advance_cast(&mut self, i: usize) -> Option<Enfeeble> {
        let s = &mut self.seats[i];
        let mut c = s.cast?;
        c.elapsed += 1;
        if c.elapsed >= c.spell.cast_ticks() {
            s.cast = None;
            s.spell_recast[c.spell as usize] = c.spell.recast_ticks();
            Some(c.spell)
        } else {
            s.cast = Some(c);
            None
        }
    }
    /// Silence or a fall interrupts a cast (no recast, no MP); damage only
    /// a character companion's.
    pub fn interrupt(&mut self, i: usize) -> bool {
        self.seats[i].cast.take().is_some()
    }
    /// What seat `i` casts here: the spell, how far, and its casting time.
    pub fn cast_progress(&self, i: usize) -> Option<(u16, u16, u16)> {
        let s = &self.seats[i];
        s.cast
            .map(|c| (c.spell.spell() as u16, c.elapsed, c.spell.cast_ticks()))
            .or_else(|| {
                s.song
                    .and_then(|c| song(c.id).map(|r| (c.id, c.elapsed, r.cast_ticks())))
            })
    }
    /// The casting pose phase 0-30 of seat `i`'s enfeeble (re830: or song).
    pub fn casting_pose(&self, i: usize) -> Option<u16> {
        let s = &self.seats[i];
        s.cast
            .map(|c| c.elapsed.saturating_mul(30) / c.spell.cast_ticks())
            .or_else(|| {
                s.song
                    .and_then(|c| song(c.id).map(|r| c.elapsed.saturating_mul(30) / r.cast_ticks()))
            })
    }
    /// A physical hit of `n` on seat `i`: Third Eye anticipates it, Sentinel
    /// reduces it, Retaliation owes an answer to a landed hit.
    pub fn physical(&mut self, i: usize, n: u16) -> Taken {
        let s = &mut self.seats[i];
        if n > 0 && s.effect[Action::ThirdEye as usize] > 0 {
            s.effect[Action::ThirdEye as usize] = 0;
            return Taken {
                damage: 0,
                anticipated: true,
            };
        }
        let damage = if s.effect[Action::Sentinel as usize] > 0 {
            (u32::from(n) * u32::from(10_000 - s.sentinel.min(10_000)) / 10_000) as u16
        } else {
            n
        };
        if damage > 0 && s.effect[Action::Retaliation as usize] > 0 {
            s.counter = true;
        }
        Taken {
            damage,
            anticipated: false,
        }
    }
    /// A Retaliation answer owed by seat `i` (taken once).
    pub fn take_counter(&mut self, i: usize) -> bool {
        std::mem::take(&mut self.seats[i].counter)
    }
    /// The counter rate of seat `i` given its hit rate (percent).
    pub fn counter_rate(hit_rate: u16) -> u16 {
        hit_rate * Action::Retaliation.row().power / 100
    }
    /// Hasso's ability haste on seat `i` (per 10,000).
    pub fn haste(&self, i: usize) -> u16 {
        if self.active(i, Action::Hasso) {
            Action::Hasso.row().power
        } else {
            0
        }
    }
    /// The extra enmity percent of seat `i` (Sentinel).
    pub fn enmity_bonus(&self, i: usize) -> u16 {
        if self.active(i, Action::Sentinel) {
            self.seats[i].enmity_bonus
        } else {
            0
        }
    }
    /// A seat's occupant left: its effects, casts and recasts go with it
    /// (re830: and the songs on it; songs it sang on others stay).
    pub fn clear(&mut self, i: usize) {
        self.seats[i] = Seat::default();
        self.songs[i + 1] = Default::default();
    }

    /// re830: start singing `id` (not casting anything, its recast over).
    pub fn begin_song(&mut self, i: usize, id: u16) -> bool {
        let Some(at) = table().songs.iter().position(|s| s.id == id) else {
            return false;
        };
        let s = &mut self.seats[i];
        if s.cast.is_some() || s.song.is_some() || s.song_recast[at] > 0 {
            return false;
        }
        s.song = Some(SongCast { id, elapsed: 0 });
        true
    }
    pub fn song_casting(&self, i: usize) -> Option<SongCast> {
        self.seats[i].song
    }
    pub fn song_recast(&self, i: usize, id: u16) -> u32 {
        table()
            .songs
            .iter()
            .position(|s| s.id == id)
            .map_or(0, |at| self.seats[i].song_recast[at])
    }
    /// Advance a song; the song whose casting time completed (its recast
    /// starts).
    pub fn advance_song(&mut self, i: usize) -> Option<u16> {
        let s = &mut self.seats[i];
        let mut c = s.song?;
        let row = song(c.id)?;
        c.elapsed += 1;
        if c.elapsed >= row.cast_ticks() {
            s.song = None;
            if let Some(at) = table().songs.iter().position(|r| r.id == c.id) {
                s.song_recast[at] = row.recast_ticks();
            }
            Some(c.id)
        } else {
            s.song = Some(c);
            None
        }
    }
    /// A song is interrupted (silence, sleep, a fall).
    pub fn interrupt_song(&mut self, i: usize) -> bool {
        self.seats[i].song.take().is_some()
    }
    /// re830: seat `i`'s song `id` (power `power`) takes effect on every
    /// recipient marked in `on` (0 the player, 1-6 the seats): it refreshes
    /// the same family from the same singer, a stronger song of that family
    /// from another singer refuses it, and a singer keeps two songs on each
    /// recipient (the one ending soonest gives way). The recipients it took
    /// effect on.
    pub fn sing(&mut self, i: usize, id: u16, power: u16, on: [bool; 7]) -> [bool; 7] {
        let mut took = [false; 7];
        let Some(row) = song(id) else {
            return took;
        };
        let singer = i as u8 + 1;
        let fx = SongFx {
            singer,
            id,
            power,
            remaining: row.duration_ticks(),
        };
        let family = |e: &SongFx| song(e.id).map(|r| r.family);
        for (r, slots) in self.songs.iter_mut().enumerate() {
            if !on[r] {
                continue;
            }
            if let Some(e) = slots
                .iter_mut()
                .find(|e| e.singer == singer && family(e) == Some(row.family))
            {
                *e = fx;
                took[r] = true;
                continue;
            }
            if slots
                .iter()
                .any(|e| e.singer != 0 && family(e) == Some(row.family) && e.power > power)
            {
                continue;
            }
            let mine: Vec<usize> = (0..slots.len())
                .filter(|k| slots[*k].singer == singer)
                .collect();
            let at = if mine.len() >= SONGS_PER_SINGER {
                mine.into_iter().min_by_key(|k| slots[*k].remaining)
            } else {
                (0..slots.len())
                    .find(|k| slots[*k].singer == 0)
                    .or_else(|| (0..slots.len()).min_by_key(|k| slots[*k].remaining))
            };
            if let Some(k) = at {
                slots[k] = fx;
                took[r] = true;
            }
        }
        took
    }
    /// re830: the song effects' clocks; every 3 s pulse, the HP Paeon and
    /// the MP Ballad restore to each recipient (0 the player, 1-6 the seats).
    pub fn tick_songs(&mut self) -> [(u16, u16); 7] {
        let mut restored = [(0, 0); 7];
        let any = self.songs.iter().flatten().any(|e| e.singer != 0);
        if !any {
            self.song_pulse = 0;
            return restored;
        }
        self.song_pulse = self.song_pulse.saturating_sub(1);
        let pulse = self.song_pulse == 0;
        if pulse {
            self.song_pulse = PULSE;
        }
        for (r, slots) in self.songs.iter_mut().enumerate() {
            for e in slots.iter_mut().filter(|e| e.singer != 0) {
                if pulse {
                    match song(e.id).map(|s| s.family) {
                        Some(SongFamily::Paeon) => restored[r].0 += e.power,
                        Some(SongFamily::Ballad) => restored[r].1 += e.power,
                        _ => {}
                    }
                }
                e.remaining = e.remaining.saturating_sub(1);
                if e.remaining == 0 {
                    *e = SongFx::default();
                }
            }
        }
        restored
    }
    /// re830: the total power of `family` on recipient `r` (0 the player).
    pub fn song_power(&self, r: usize, family: SongFamily) -> u16 {
        self.songs.get(r).map_or(0, |slots| {
            slots
                .iter()
                .filter(|e| e.singer != 0 && song(e.id).is_some_and(|s| s.family == family))
                .map(|e| e.power)
                .sum()
        })
    }
    /// re830: March's haste on recipient `r` (per 10,000; LandSandBoat's
    /// power / 1024), at most the 43.75 % magic haste cap.
    pub fn march_haste(&self, r: usize) -> u16 {
        ((u32::from(self.song_power(r, SongFamily::March)) * 10_000 / 1024).min(4375)) as u16
    }
    /// re830: the songs on recipient `r`.
    pub fn songs_on(&self, r: usize) -> impl Iterator<Item = SongFx> + '_ {
        self.songs
            .get(r)
            .into_iter()
            .flatten()
            .copied()
            .filter(|e| e.singer != 0)
    }
    /// re830: a fallen recipient loses its songs.
    pub fn clear_songs(&mut self, r: usize) {
        if let Some(slots) = self.songs.get_mut(r) {
            *slots = Default::default();
        }
    }

    /// re830: ready TP move `skill` for `ticks` (the TP spent is `tp`).
    pub fn begin_ready(&mut self, i: usize, skill: u16, ticks: u16, tp: u16) -> bool {
        let s = &mut self.seats[i];
        if s.ready.is_some() || ticks == 0 {
            return false;
        }
        s.ready = Some(Readying {
            skill,
            left: ticks,
            total: ticks,
            tp,
        });
        true
    }
    pub fn readying(&self, i: usize) -> Option<Readying> {
        self.seats[i].ready
    }
    /// Advance a readied move; the move (and the TP it spent) once its
    /// window has passed.
    pub fn advance_ready(&mut self, i: usize) -> Option<Readying> {
        let s = &mut self.seats[i];
        let mut r = s.ready?;
        r.left = r.left.saturating_sub(1);
        if r.left == 0 {
            s.ready = None;
            Some(r)
        } else {
            s.ready = Some(r);
            None
        }
    }
    /// A sleep, stun or fall interrupts a readied move (its TP stays spent).
    pub fn interrupt_ready(&mut self, i: usize) -> Option<Readying> {
        self.seats[i].ready.take()
    }
    /// Lay a Despoil debuff on `enemy` (one at a time, LandSandBoat's 90 s).
    pub fn despoil(&mut self, enemy: u32, debuff: Debuff, power: u16) {
        self.despoiled = Despoiled {
            enemy,
            debuff: Some(debuff),
            power,
            remaining: Action::Despoil.row().duration_ticks(),
        };
    }
    /// The Despoil debuff on `enemy`.
    pub fn debuff_on(&self, enemy: u32) -> Option<(Debuff, u16)> {
        let d = self.despoiled;
        (d.enemy == enemy && d.remaining > 0)
            .then_some(d.debuff)
            .flatten()
            .map(|b| (b, d.power))
    }
    /// The enemy's physical damage after Despoil's Attack Down.
    pub fn enemy_attack(&self, enemy: u32, n: u16) -> u16 {
        match self.debuff_on(enemy) {
            Some((Debuff::AttackDown, p)) => {
                (u32::from(n) * u32::from(100 - p.min(100)) / 100) as u16
            }
            _ => n,
        }
    }
    /// An alter ego's physical damage on the enemy after Despoil's Defense
    /// Down (LandSandBoat's -30 % defense, as +30 % damage).
    pub fn enemy_defense(&self, enemy: u32, n: u16) -> u16 {
        match self.debuff_on(enemy) {
            Some((Debuff::DefenseDown, p)) => {
                (u32::from(n) * (100 + u32::from(p)) / 100).min(u32::from(u16::MAX)) as u16
            }
            _ => n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_holds_lsb_values() {
        let s = Action::Sentinel.row();
        assert_eq!((s.duration, s.recast, s.power), (30, 300, 9000));
        assert_eq!(Action::Hasso.row().recast, 60);
        assert_eq!(Action::Meditate.row().duration, 15);
        assert_eq!(Action::Retaliation.row().duration, 180);
        assert_eq!(Action::Despoil.row().recast, 300);
        // The recasts agree with the abilities table already in content/lsb.
        for a in Action::ALL {
            let row = crate::lsb_battle::tables()
                .abilities
                .iter()
                .find(|r| r.id == a.lsb_id())
                .expect("ability row");
            assert_eq!(row.recast, a.row().recast, "{}", a.label());
            assert_eq!(row.job, a.job() as u8);
        }
        assert_eq!(Enfeeble::Flash.cast_ticks(), 30);
        assert_eq!(Enfeeble::Flash.recast_ticks(), 2700);
        assert_eq!(Enfeeble::Paralyze.duration_ticks(), 7200);
        assert_eq!(Enfeeble::Slow.row().mp, 12);
        assert_eq!(Enfeeble::Flash.row().threat(), 243);
        assert_eq!(despoil_debuff(4400, 0), (Debuff::Slow, 1500));
        assert_eq!(despoil_debuff(1, 99).0, Debuff::Slow);
        assert_eq!(despoil_debuff(1, 0).0, Debuff::EvasionDown);
        assert_eq!(tp_move_stun(3198), Some(10));
        assert_eq!(tp_move_stun(33), None);
    }

    #[test]
    fn sentinel_decays_and_third_eye_anticipates_once() {
        let mut f = Field::default();
        assert!(f.begin(0, Action::Sentinel, Job::Paladin));
        assert!(!f.begin(0, Action::Sentinel, Job::Paladin));
        assert_eq!(f.physical(0, 1000).damage, 100);
        assert_eq!(f.enmity_bonus(0), 100);
        for _ in 0..PULSE {
            f.tick();
        }
        assert_eq!(f.physical(0, 1000).damage, 180);
        for _ in 0..PULSE * 5 {
            f.tick();
        }
        assert_eq!(f.physical(0, 1000).damage, 500);
        for _ in 0..30 * 60 {
            f.tick();
        }
        assert!(!f.active(0, Action::Sentinel));
        assert_eq!(f.physical(0, 1000).damage, 1000);
        assert!(f.begin(1, Action::ThirdEye, Job::Samurai));
        assert!(f.physical(1, 50).anticipated);
        assert!(!f.physical(1, 50).anticipated);
    }

    #[test]
    fn meditate_regains_and_retaliation_answers_a_hit() {
        let mut f = Field::default();
        assert!(f.begin(2, Action::Meditate, Job::Samurai));
        let tp: u32 = (0..15 * 60).map(|_| u32::from(f.tick()[2])).sum();
        assert_eq!(tp, 1000);
        assert!(f.begin(3, Action::Retaliation, Job::Warrior));
        assert!(!f.take_counter(3));
        f.physical(3, 20);
        assert!(f.take_counter(3) && !f.take_counter(3));
        assert_eq!(Field::counter_rate(80), 40);
    }

    /// re830: the songs' LandSandBoat values, their power by level, the
    /// two-songs-per-singer rule, Ballad's MP pulse and March's haste.
    #[test]
    fn songs_follow_lsb_values_and_stack_two_per_singer() {
        let march = song(419).unwrap();
        assert_eq!(
            (march.cast_ms, march.recast_ms, march.duration),
            (8000, 24_000, 120)
        );
        assert_eq!(march.label(), "Advancing March");
        assert_eq!(song(386).unwrap().label(), "Mage's Ballad");
        assert_eq!(song(395).unwrap().label(), "Valor Minuet II");
        // Level 75: singing C 225, counted twice = 450.
        assert_eq!(crate::melee_skills::grade_cap("C", 75), 225);
        assert_eq!(march.power_at(75), 70, "35 + (450 - 200) / 7");
        assert_eq!(song(394).unwrap().power_at(75), 32);
        // Ballad: the base, whatever the skill.
        assert_eq!(song(387).unwrap().power_at(75), 2);
        // Level 10: Minuet I below its cap.
        let low = song(394).unwrap().power_at(10);
        assert!(low > 5 && low < 32, "{low}");
        let mut f = Field::default();
        assert!(f.begin_song(0, 419));
        assert!(!f.begin_song(0, 386), "one song at a time");
        for _ in 1..march.cast_ticks() {
            assert_eq!(f.advance_song(0), None);
        }
        assert_eq!(f.advance_song(0), Some(419));
        assert_eq!(f.song_recast(0, 419), 24 * 60);
        assert_eq!(f.casting_pose(0), None);
        let all = [true; 7];
        assert_eq!(f.sing(0, 419, 70, all), all);
        assert_eq!(f.march_haste(0), 683);
        assert!(f.sing(0, 386, 1, all)[3]);
        // A third song from the same singer replaces the one ending soonest
        // (the March, sung first).
        for _ in 0..60 {
            f.tick_songs();
        }
        assert!(f.sing(0, 394, 32, all)[0]);
        assert_eq!(f.march_haste(0), 0);
        assert_eq!(f.song_power(0, SongFamily::Ballad), 1);
        assert_eq!(f.song_power(0, SongFamily::Minuet), 32);
        // Another singer's weaker Minuet is refused; its March is kept.
        assert!(!f.sing(1, 394, 10, all)[0]);
        assert!(f.sing(1, 419, 70, all)[0]);
        assert_eq!(f.songs_on(0).count(), 3);
        // Ballad's MP every 3 s; songs wear after 120 s.
        let mp: u32 = (0..PULSE * 2).map(|_| u32::from(f.tick_songs()[2].1)).sum();
        assert_eq!(mp, 2);
        for _ in 0..120 * 60 {
            f.tick_songs();
        }
        assert_eq!(f.songs_on(0).count(), 0);
    }

    #[test]
    fn paeon_restores_hp_and_minne_is_a_song_of_its_own() {
        let mut f = Field::default();
        let all = [true; 7];
        assert_eq!(song(379).unwrap().label(), "Army's Paeon II");
        assert_eq!(song(389).unwrap().label(), "Knight's Minne");
        assert_eq!(f.sing(1, 380, song(380).unwrap().power_at(50), all), all);
        let hp: u32 = (0..PULSE * 2).map(|_| u32::from(f.tick_songs()[0].0)).sum();
        assert_eq!(hp, 6, "3 HP every 3 s");
        let power = song(390).unwrap().power_at(50);
        assert!(f.sing(1, 390, power, all)[0]);
        assert_eq!(f.song_power(0, SongFamily::Minne), power);
    }

    #[test]
    fn uriel_blade_has_its_own_damage_and_needs_no_tp() {
        let s = signature(238).unwrap();
        assert_eq!((s.damage(100, 1000), s.damage(100, 1500)), (450, 525));
        assert_eq!((s.damage(100, 2000), s.damage(100, 3000)), (600, 750));
        assert_eq!(move_tp(238, 0), Some(1000));
        assert_eq!(move_tp(238, 2300), Some(2300));
        assert_eq!(move_tp(42, 999), None);
        assert_eq!(move_tp(42, 1000), Some(1000));
        // Shantotto II's first-tier spells grow with her level.
        assert_eq!(nuke(Some(crate::trust::SHANTOTTO_II), 50, 40), (290, 10));
        assert_eq!(nuke(Some(896), 50, 40), (40, 0));
    }

    /// re830: a readied TP move lands after its window; Trion's and Lion's
    /// moves ready (LandSandBoat's prepare time), weapon skills do not.
    #[test]
    fn readied_moves_land_after_their_window() {
        assert_eq!(ready_ticks(3198), 90, "Lion's Grapeshot: 1.5 s");
        assert_eq!(ready_ticks(968), 90, "Trion's Red Lotus Blade");
        assert_eq!(ready_ticks(112), 0, "Excenmille's Double Thrust");
        let mut f = Field::default();
        assert!(f.begin_ready(2, 3198, 3, 1500));
        assert!(!f.begin_ready(2, 3198, 3, 1500));
        assert_eq!(f.advance_ready(2), None);
        assert_eq!(f.advance_ready(2), None);
        let r = f.advance_ready(2).unwrap();
        assert_eq!((r.skill, r.tp), (3198, 1500));
        assert!(f.readying(2).is_none());
        assert!(f.begin_ready(2, 3199, 90, 1000));
        assert!(f.interrupt_ready(2).is_some());
        assert!(f.readying(2).is_none());
    }

    #[test]
    fn enfeeble_casts_complete_or_break() {
        let mut f = Field::default();
        assert!(f.begin_cast(0, Enfeeble::Paralyze));
        assert!(!f.begin_cast(0, Enfeeble::Slow));
        for _ in 1..Enfeeble::Paralyze.cast_ticks() {
            assert_eq!(f.advance_cast(0), None);
        }
        assert_eq!(f.advance_cast(0), Some(Enfeeble::Paralyze));
        assert_eq!(f.spell_recast(0, Enfeeble::Paralyze), 600);
        assert!(!f.begin_cast(0, Enfeeble::Paralyze));
        assert!(f.begin_cast(0, Enfeeble::Slow));
        assert!(f.interrupt(0));
        assert_eq!(f.spell_recast(0, Enfeeble::Slow), 0);
    }
}
