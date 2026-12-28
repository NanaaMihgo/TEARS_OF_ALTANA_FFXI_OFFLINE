//! Corsair Phantom Roll dictionary and runtime primitive (`docs/CORSAIR_CENSUS.md`).
//! Lucky/unlucky numbers are community data from an era-faithful level-75
//! reference. re788: the roll levels are retail's (LandSandBoat's
//! `abilities` table, `content/lsb/abilities.tsv`: Corsair's Roll 5, Ninja
//! Roll 8 ... Puppet Roll 52, Gallant's Roll 55, Wizard's Roll 58) and
//! Dancer's Roll (61) and Scholar's Roll (64) are added; the rows keep their
//! saved index order (a saved roll is its `ROLLS` index), so the new rows
//! sit at 18 and 19 and the table is not in level order. The per-number
//! effect values, duration, recast and bust rules are authored offline
//! policy. Corsair stays gated.
//!
//! Levels 76-99: Bolter's, Caster's, Tactician's, Allies' and Avenger's Rolls
//! join at indices 20-24 with LandSandBoat's levels, lucky and unlucky
//! numbers and per-number powers (`job_utils/corsair.lua`), applied where the
//! engine already models the stat (movement stride, Fast Cast, the 3 s TP
//! pulse, skillchain damage, Counter). Like the older rows they have no bust
//! penalty. Courser's (LandSandBoat leaves Snapshot unquantified),
//! Blitzer's (a new delay stage the saved melee cycles do not know),
//! Miser's (no Save TP) and Companion's (no pet regain or regen modifier)
//! stay data only.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Evasion,
    Accuracy,
    Attack,
    MagicDefense,
    HealingMp,
    PetMagic,
    Interruption,
    SubtleBlow,
    PetAttack,
    StoreTp,
    Defense,
    Refresh,
    Critical,
    MagicAccuracy,
    DoubleAttack,
    PetAccuracy,
    MagicAttack,
    Experience,
    /// re788: Dancer's Roll: HP every 3 s (Regen).
    Regen,
    /// re788: Scholar's Roll: percentage points of Conserve MP chance.
    ConserveMp,
    /// Bolter's Roll: percent movement speed.
    MovementSpeed,
    /// Caster's Roll: percentage points of Fast Cast.
    FastCast,
    /// Tactician's Roll: TP every 3 s (0..3000 scale).
    Regain,
    /// Allies' Roll: percent skillchain damage.
    SkillchainBonus,
    /// Avenger's Roll: percentage points of Counter chance.
    Counter,
    /// Naturalist's Roll: percent longer enhancing magic.
    EnhancingDuration,
    /// Runeist's Roll: magic evasion.
    MagicEvasion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub name: &'static str,
    pub level: u8,
    pub lucky: u8,
    pub unlucky: u8,
    pub effect: Effect,
    /// LandSandBoat's power for each total 1..=11 (the rows past 75);
    /// `None` keeps the authored [`strength`] rule.
    pub powers: Option<[u8; 11]>,
}
const fn roll(name: &'static str, level: u8, lucky: u8, unlucky: u8, effect: Effect) -> Roll {
    Roll {
        name,
        level,
        lucky,
        unlucky,
        effect,
        powers: None,
    }
}
const fn retail(
    name: &'static str,
    level: u8,
    (lucky, unlucky): (u8, u8),
    effect: Effect,
    powers: [u8; 11],
) -> Roll {
    Roll {
        name,
        level,
        lucky,
        unlucky,
        effect,
        powers: Some(powers),
    }
}
/// The rolls in saved-index order (not level order: see the module note).
/// Names are the owned client's ability names; `ability` is the client's
/// ability id (LandSandBoat's `abilities` id).
pub const ROLLS: [Roll; 27] = [
    roll("Ninja Roll", 8, 4, 8, Effect::Evasion),
    roll("Hunter's Roll", 11, 4, 8, Effect::Accuracy),
    roll("Chaos Roll", 14, 4, 8, Effect::Attack),
    roll("Magus's Roll", 17, 2, 6, Effect::MagicDefense),
    roll("Healer's Roll", 20, 3, 7, Effect::HealingMp),
    roll("Puppet Roll", 52, 3, 7, Effect::PetMagic),
    roll("Choral Roll", 26, 2, 6, Effect::Interruption),
    roll("Monk's Roll", 31, 3, 7, Effect::SubtleBlow),
    roll("Beast Roll", 34, 4, 8, Effect::PetAttack),
    roll("Samurai Roll", 37, 2, 6, Effect::StoreTp),
    roll("Gallant's Roll", 55, 3, 7, Effect::Defense),
    roll("Evoker's Roll", 40, 5, 9, Effect::Refresh),
    roll("Rogue's Roll", 43, 5, 9, Effect::Critical),
    roll("Warlock's Roll", 46, 4, 8, Effect::MagicAccuracy),
    roll("Fighter's Roll", 49, 5, 9, Effect::DoubleAttack),
    roll("Drachen Roll", 23, 4, 8, Effect::PetAccuracy),
    roll("Wizard's Roll", 58, 5, 9, Effect::MagicAttack),
    roll("Corsair's Roll", 5, 5, 9, Effect::Experience),
    roll("Dancer's Roll", 61, 3, 7, Effect::Regen),
    roll("Scholar's Roll", 64, 2, 6, Effect::ConserveMp),
    retail(
        "Bolter's Roll",
        76,
        (3, 9),
        Effect::MovementSpeed,
        [6, 6, 16, 8, 8, 10, 10, 12, 4, 14, 20],
    ),
    retail(
        "Caster's Roll",
        79,
        (2, 7),
        Effect::FastCast,
        [6, 15, 7, 8, 9, 10, 5, 11, 12, 13, 20],
    ),
    retail(
        "Tactician's Roll",
        86,
        (5, 8),
        Effect::Regain,
        [10, 10, 10, 10, 30, 10, 10, 0, 20, 20, 40],
    ),
    retail(
        "Allies' Roll",
        89,
        (3, 10),
        Effect::SkillchainBonus,
        [2, 3, 20, 5, 7, 9, 11, 13, 15, 1, 25],
    ),
    retail(
        "Avenger's Roll",
        97,
        (4, 8),
        Effect::Counter,
        [2, 2, 3, 12, 4, 5, 6, 1, 7, 9, 18],
    ),
    retail(
        "Naturalist's Roll",
        67,
        (3, 7),
        Effect::EnhancingDuration,
        [6, 7, 15, 8, 9, 10, 5, 11, 12, 13, 20],
    ),
    retail(
        "Runeist's Roll",
        70,
        (4, 8),
        Effect::MagicEvasion,
        [4, 6, 8, 25, 10, 12, 14, 2, 17, 20, 30],
    ),
];
/// The client ability id of each `ROLLS` row (LandSandBoat's `abilities`).
pub const ABILITY_IDS: [u16; 27] = [
    110, 108, 105, 113, 100, 115, 107, 99, 106, 109, 104, 112, 103, 102, 98, 111, 101, 114, 116,
    117, 118, 119, 122, 302, 305, 390, 391,
];
/// re788: the `ROLLS` indices in level order (the menus list them so).
pub fn by_level() -> [usize; 27] {
    let mut out: [usize; 27] = std::array::from_fn(|i| i);
    out.sort_by_key(|i| ROLLS[*i].level);
    out
}

pub fn validate_definition() -> Result<(), String> {
    for (i, r) in ROLLS.iter().enumerate() {
        if r.level == 0
            || r.level > crate::post75::MAX_LEVEL
            || r.level > 75 && r.powers.is_none()
            || !(1..=11).contains(&r.lucky)
            || !(1..=11).contains(&r.unlucky)
            || r.lucky == r.unlucky
            || ROLLS[..i]
                .iter()
                .any(|o| o.level == r.level || o.name == r.name)
            || ABILITY_IDS[..i].contains(&ABILITY_IDS[i])
        {
            return Err(format!("Invalid Phantom Roll row {}", r.name));
        }
    }
    Ok(())
}

/// Authored effect strength for a total: the total itself, doubled on the
/// lucky number, one on the unlucky number, zero on a bust (above 11).
/// A row past 75 takes LandSandBoat's power for the total instead.
pub fn strength(r: &Roll, total: u8) -> u8 {
    if let Some(powers) = r.powers {
        return match total {
            1..=11 => powers[usize::from(total - 1)],
            _ => 0,
        };
    }
    match total {
        0 | 12.. => 0,
        t if t == r.lucky => t * 2,
        t if t == r.unlucky => 1,
        t => t,
    }
}

/// Authored timings (ticks): a roll lasts 5 minutes, Double-Up is open for
/// 45 s after a roll or double, and Phantom Roll recasts in 60 s.
pub const DURATION: u16 = 5 * 60 * 60;
pub const DOUBLE_UP_WINDOW: u16 = 45 * 60;
pub const RECAST: u16 = 60 * 60;
/// Authored Corsair ability recasts (community levels; offline values):
/// Random Deal (50) 15 min, Snake Eye and Fold (75) 5 min each, Wild Card
/// (1) on the shared two-hour special.
pub const RANDOM_DEAL_LEVEL: u8 = 50;
pub const SNAKE_EYE_LEVEL: u8 = 75;
pub const FOLD_LEVEL: u8 = 75;
pub const RANDOM_DEAL_RECAST: u16 = 15 * 60 * 60;
pub const SNAKE_EYE_RECAST: u16 = 5 * 60 * 60;
pub const FOLD_RECAST: u16 = 5 * 60 * 60;
pub const WILD_CARD_RECAST: u32 = 2 * 60 * 60 * 60;
/// Corsair job merits (gated). Categories follow BG-Wiki's Merit Points
/// page (Group 1 July 2006, Group 2 June 2007); magnitudes are authored:
/// Group 1 (row cap 5, total 10): Phantom Roll and Quick Draw recast −2 s,
/// Quick Draw accuracy +2 threshold, Random Deal recast −40 s per rank.
/// Group 2 (row cap 5, total 5): Winning Streak +20 s roll duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    PhantomRollRecast,
    QuickDrawRecast,
    QuickDrawAccuracy,
    RandomDealRecast,
    WinningStreak,
}
impl Merit {
    pub const ALL: [Self; 5] = [
        Self::PhantomRollRecast,
        Self::QuickDrawRecast,
        Self::QuickDrawAccuracy,
        Self::RandomDealRecast,
        Self::WinningStreak,
    ];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b)).copied()
    }
    pub fn group(self) -> u8 {
        if self == Self::WinningStreak {
            2
        } else {
            1
        }
    }
}
pub const MERIT_ROW_CAP: u8 = 5;
pub fn merit_group_cap(group: u8) -> u8 {
    if group == 1 {
        10
    } else {
        5
    }
}
pub const MERIT_LEVEL: u8 = 75;
/// The longest roll duration (Winning Streak at five ranks).
pub const MAX_DURATION: u16 = DURATION + 5 * 20 * 60;
pub const RECORD_SIZE: usize = 40;
const MAGIC: &[u8; 8] = b"FFXICOR1";

/// The caster's single active roll (authored: one at a time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Runtime {
    /// (ROLLS index, total, remaining ticks).
    active: Option<(u8, u8, u16)>,
    window: u16,
    recast: u16,
    /// Snake Eye: the next Double-Up adds exactly 1.
    snake: bool,
    deal_recast: u16,
    snake_recast: u16,
    fold_recast: u16,
    wild_recast: u32,
    /// Quick Draw's own recast (`corsair_cards::QUICK_DRAW_RECAST`).
    draw_recast: u16,
    /// Allocated merit ranks, one byte per `Merit`.
    merits: [u8; 5],
    /// Claimed Corsair artifact pieces (bit = `Piece as u8`).
    artifacts: u8,
}
impl Runtime {
    pub fn artifact_claimed(&self, piece: crate::artifact_chains::Piece) -> bool {
        self.artifacts & (1 << piece as u8) != 0
    }
    /// Record a claimed piece; `false` when already claimed.
    pub fn claim_artifact(&mut self, piece: crate::artifact_chains::Piece) -> bool {
        if self.artifact_claimed(piece) {
            return false;
        }
        self.artifacts |= 1 << piece as u8;
        true
    }
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    /// Ticks left of the active roll.
    pub fn remaining(&self) -> u16 {
        self.active.map_or(0, |(_, _, t)| t)
    }
    pub fn active(&self) -> Option<(&'static Roll, u8)> {
        self.active.map(|(i, t, _)| (&ROLLS[usize::from(i)], t))
    }
    pub fn recast(&self) -> u16 {
        self.recast
    }
    pub fn deal_recast(&self) -> u16 {
        self.deal_recast
    }
    pub fn snake_recast(&self) -> u16 {
        self.snake_recast
    }
    pub fn fold_recast(&self) -> u16 {
        self.fold_recast
    }
    pub fn wild_recast(&self) -> u32 {
        self.wild_recast
    }
    pub fn merit(&self, m: Merit) -> u8 {
        self.merits[m.index()]
    }
    /// re794: the retail merit ranks drive this row once retail merits are
    /// active (`authority::retail_merit_actions::project`).
    pub fn set_merit_rank(&mut self, m: Merit, rank: u8) {
        self.merits[m.index()] = rank.min(5);
    }
    pub fn merits_spent(&self) -> u8 {
        self.merits.iter().sum()
    }
    fn merit_group(&self, group: u8) -> u8 {
        Merit::ALL
            .into_iter()
            .filter(|m| m.group() == group)
            .map(|m| self.merit(m))
            .sum()
    }
    pub fn merit_admits(&self, m: Merit) -> bool {
        self.merit(m) < MERIT_ROW_CAP && self.merit_group(m.group()) < merit_group_cap(m.group())
    }
    pub fn add_merit(&mut self, m: Merit) -> bool {
        if !self.merit_admits(m) {
            return false;
        }
        self.merits[m.index()] += 1;
        true
    }
    pub fn clear_merits(&mut self) -> u8 {
        let n = self.merits_spent();
        self.merits = [0; 5];
        n
    }
    /// Roll duration with Winning Streak.
    pub fn duration(&self) -> u16 {
        DURATION + 20 * 60 * u16::from(self.merit(Merit::WinningStreak))
    }
    /// Quick Draw accuracy merit (resist threshold).
    pub fn draw_accuracy(&self) -> i16 {
        2 * i16::from(self.merit(Merit::QuickDrawAccuracy))
    }
    pub fn draw_recast(&self) -> u16 {
        self.draw_recast
    }
    /// Start the Quick Draw recast; `false` while it runs.
    pub fn quick_draw(&mut self) -> bool {
        if self.draw_recast > 0 {
            return false;
        }
        self.draw_recast = crate::corsair_cards::QUICK_DRAW_RECAST
            - 2 * 60 * u16::from(self.merit(Merit::QuickDrawRecast));
        true
    }
    pub fn snake_ready(&self) -> bool {
        self.snake
    }
    /// Random Deal (authored): clears a running Phantom Roll recast.
    pub fn random_deal(&mut self) -> bool {
        if self.deal_recast > 0 || self.recast == 0 {
            return false;
        }
        self.recast = 0;
        self.deal_recast =
            RANDOM_DEAL_RECAST - 40 * 60 * u16::from(self.merit(Merit::RandomDealRecast));
        true
    }
    /// The Snake Eye merit: the use just made is not spent, while the roll
    /// can still go up.
    pub fn keep_snake(&mut self) {
        if self.window > 0 && self.active.is_some_and(|(_, t, _)| t < 11) {
            self.snake = true;
        }
    }
    /// The Fold merit: the Phantom Roll recast is over.
    pub fn roll_again(&mut self) {
        self.recast = 0;
    }
    /// Random Deal's second ability (worn gear): the longest running of the
    /// Quick Draw, Snake Eye and Fold recasts is over too.
    pub fn random_deal_again(&mut self) {
        let most = self
            .draw_recast
            .max(self.snake_recast)
            .max(self.fold_recast);
        for n in [
            &mut self.draw_recast,
            &mut self.snake_recast,
            &mut self.fold_recast,
        ] {
            if *n == most {
                *n = 0;
                return;
            }
        }
    }
    /// Snake Eye: the next Double-Up within the window adds exactly 1.
    pub fn snake_eye(&mut self) -> bool {
        if self.snake_recast > 0 || self.snake || self.window == 0 {
            return false;
        }
        if !self.active.is_some_and(|(_, t, _)| t < 11) {
            return false;
        }
        self.snake = true;
        self.snake_recast = SNAKE_EYE_RECAST;
        true
    }
    /// Fold (authored): ends the active roll; no recast is refunded.
    pub fn fold(&mut self) -> bool {
        if self.fold_recast > 0 || self.active.is_none() {
            return false;
        }
        self.active = None;
        self.window = 0;
        self.snake = false;
        self.fold_recast = FOLD_RECAST;
        true
    }
    /// Wild Card (authored, deterministic): resets every Corsair ability
    /// recast; the caller checks the shared two-hour special recast.
    pub fn wild_card(&mut self) {
        self.recast = 0;
        self.deal_recast = 0;
        self.snake_recast = 0;
        self.fold_recast = 0;
        self.draw_recast = 0;
        self.wild_recast = WILD_CARD_RECAST;
    }
    /// Effect strength of the active roll for `effect`, else 0.
    pub fn strength(&self, effect: Effect) -> u8 {
        self.active()
            .filter(|(r, _)| r.effect == effect)
            .map_or(0, |(r, t)| strength(r, t))
    }
    /// Start a roll with a die (1..=6); replaces any active roll.
    pub fn roll(&mut self, index: usize, die: u8) -> bool {
        if index >= ROLLS.len() || !(1..=6).contains(&die) || self.recast > 0 {
            return false;
        }
        self.active = Some((index as u8, die, self.duration()));
        self.window = DOUBLE_UP_WINDOW;
        self.recast = RECAST - 2 * 60 * u16::from(self.merit(Merit::PhantomRollRecast));
        true
    }
    /// Double-Up with a die (1..=6). A total above 11 busts: the roll ends.
    /// Returns the new total, or `None` when refused.
    pub fn double_up(&mut self, die: u8) -> Option<u8> {
        let (i, t, _) = self.active?;
        if self.window == 0 || !(1..=6).contains(&die) || t >= 11 {
            return None;
        }
        let die = if std::mem::take(&mut self.snake) {
            1
        } else {
            die
        };
        let total = t + die;
        if total > 11 {
            self.active = None;
            self.window = 0;
        } else {
            self.active = Some((i, total, self.duration()));
            self.window = DOUBLE_UP_WINDOW;
        }
        Some(total)
    }
    pub fn tick(&mut self) {
        self.recast = self.recast.saturating_sub(1);
        self.deal_recast = self.deal_recast.saturating_sub(1);
        self.snake_recast = self.snake_recast.saturating_sub(1);
        self.fold_recast = self.fold_recast.saturating_sub(1);
        self.wild_recast = self.wild_recast.saturating_sub(1);
        self.draw_recast = self.draw_recast.saturating_sub(1);
        self.window = self.window.saturating_sub(1);
        if self.window == 0 {
            self.snake = false;
        }
        if let Some((_, _, remaining)) = &mut self.active {
            *remaining -= 1;
            if *remaining == 0 {
                self.active = None;
                self.window = 0;
            }
        }
    }
    /// KO ends the roll; the recast stays.
    pub fn knocked_out(&mut self) {
        self.active = None;
        self.window = 0;
        self.snake = false;
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.wild_recast, WILD_CARD_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for n in [
            &mut self.recast,
            &mut self.deal_recast,
            &mut self.snake_recast,
            &mut self.fold_recast,
            &mut self.draw_recast,
        ] {
            crate::ability_wait::cut(n, extra);
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let ok = self.recast <= RECAST
            && self.deal_recast <= RANDOM_DEAL_RECAST
            && self.snake_recast <= SNAKE_EYE_RECAST
            && self.fold_recast <= FOLD_RECAST
            && self.wild_recast <= WILD_CARD_RECAST
            && self.draw_recast <= crate::corsair_cards::QUICK_DRAW_RECAST
            && self.merits.iter().all(|r| *r <= MERIT_ROW_CAP)
            && self.artifacts & !0b0111_1110 == 0
            && self.merit_group(1) <= merit_group_cap(1)
            && self.merit_group(2) <= merit_group_cap(2)
            && (!self.snake || self.window > 0 && self.active.is_some_and(|(_, t, _)| t < 11))
            && self.window <= DOUBLE_UP_WINDOW
            && match self.active {
                None => self.window == 0,
                Some((i, t, r)) => {
                    usize::from(i) < ROLLS.len()
                        && (1..=11).contains(&t)
                        && r > 0
                        && r <= MAX_DURATION
                }
            };
        if ok {
            Ok(())
        } else {
            Err("Invalid Phantom Roll state".into())
        }
    }
    /// All zero while unused.
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        if let Some((i, t, r)) = self.active {
            b[8] = i + 1;
            b[9] = t;
            b[10..12].copy_from_slice(&r.to_le_bytes());
        }
        b[12..14].copy_from_slice(&self.window.to_le_bytes());
        b[14..16].copy_from_slice(&self.recast.to_le_bytes());
        b[16] = u8::from(self.snake);
        b[18..20].copy_from_slice(&self.deal_recast.to_le_bytes());
        b[20..22].copy_from_slice(&self.snake_recast.to_le_bytes());
        b[22..24].copy_from_slice(&self.fold_recast.to_le_bytes());
        b[24..28].copy_from_slice(&self.wild_recast.to_le_bytes());
        b[28..30].copy_from_slice(&self.draw_recast.to_le_bytes());
        b[32..37].copy_from_slice(&self.merits);
        b[37] = self.artifacts;
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Phantom Roll record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid Phantom Roll record header".into());
        }
        let n = |at: usize| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let out = Self {
            active: (b[8] != 0).then(|| (b[8] - 1, b[9], n(10))),
            window: n(12),
            recast: n(14),
            snake: match b[16] {
                0 => false,
                1 => true,
                _ => return Err("Invalid Snake Eye flag".into()),
            },
            deal_recast: n(18),
            snake_recast: n(20),
            fold_recast: n(22),
            wild_recast: u32::from_le_bytes(b[24..28].try_into().unwrap()),
            draw_recast: n(28),
            merits: b[32..37].try_into().unwrap(),
            artifacts: b[37],
        };
        if out.encode()? != b {
            return Err("Noncanonical Phantom Roll record".into());
        }
        Ok(out)
    }
}

/// Authored main-job trait tier: the highest `(level, value)` reached by the
/// career when `job` is its main job, else 0.
fn main_tier(c: crate::jobs::Career, job: crate::jobs::Job, tiers: &[(u8, u8)]) -> u8 {
    if c.main() != Some(job) {
        return 0;
    }
    let level = crate::melee_skills::career_level(c);
    tiers
        .iter()
        .filter(|(l, _)| level >= *l)
        .map(|(_, v)| *v)
        .max()
        .unwrap_or(0)
}
/// Corsair Rapid Shot trait (authored tiers 15/45/75: 10/20/30% chance),
/// main Corsair only; consumed where Ranger's Rapid Shot is.
/// Above 75 continued by the retail rise (`post75_traits::scaled`).
pub fn rapid_shot(c: crate::jobs::Career) -> u8 {
    crate::post75_traits::scaled_percent(
        crate::post75_traits::id::RAPID_SHOT,
        crate::jobs::Job::Corsair,
        crate::melee_skills::career_level(c),
        main_tier(c, crate::jobs::Job::Corsair, &RAPID_SHOT_TIERS),
    )
}
pub const RAPID_SHOT_TIERS: [(u8, u8); 3] = [(15, 10), (45, 20), (75, 30)];

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: Rapid Shot 30% x30/25 at 91 (75 holds).
    #[test]
    fn rapid_shot_continues_above_seventy_five() {
        let cor = |l| {
            rapid_shot(crate::post75_traits::career_at(
                crate::jobs::Job::Corsair,
                l,
            ))
        };
        assert_eq!([cor(75), cor(90), cor(91)], [30, 30, 36]);
    }
    #[test]
    fn phantom_roll_dictionary_validates_and_scores_lucky_unlucky_and_bust() {
        validate_definition().unwrap();
        let chaos = ROLLS[2];
        assert_eq!(strength(&chaos, 4), 8, "lucky doubles");
        assert_eq!(strength(&chaos, 8), 1, "unlucky");
        assert_eq!(strength(&chaos, 11), 11);
        assert_eq!(strength(&chaos, 12), 0, "bust");
    }
    /// re788: every roll sits at LandSandBoat's level for its ability id,
    /// and the saved indices of the eighteen older rows are unchanged.
    #[test]
    fn roll_levels_are_retail_and_saved_indices_hold() {
        let lsb = crate::lsb_battle::ABILITIES;
        for (row, id) in ROLLS.iter().zip(ABILITY_IDS) {
            let line = lsb
                .lines()
                .find(|l| l.split('\t').next() == Some(id.to_string().as_str()))
                .unwrap();
            let f: Vec<_> = line.split('\t').collect();
            assert!(f[1].ends_with("_roll"), "{}", row.name);
            assert_eq!(f[2], "17");
            assert_eq!(f[3].parse::<u8>().unwrap(), row.level, "{}", row.name);
        }
        let names: Vec<_> = ROLLS[..18].iter().map(|r| r.effect).collect();
        assert_eq!(names[0], Effect::Evasion, "index 0 stays Ninja Roll");
        assert_eq!(names[2], Effect::Attack, "index 2 stays Chaos Roll");
        assert_eq!(
            names[17],
            Effect::Experience,
            "index 17 stays Corsair's Roll"
        );
        let order: Vec<u8> = by_level().iter().map(|i| ROLLS[*i].level).collect();
        assert_eq!(
            order,
            [
                5, 8, 11, 14, 17, 20, 23, 26, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58, 61, 64, 67,
                70, 76, 79, 86, 89, 97
            ]
        );
    }
    #[test]
    fn phantom_roll_runtime_doubles_up_busts_expires_and_round_trips() {
        let mut rt = Runtime::default();
        assert!(rt.roll(2, 3));
        assert!(!rt.roll(2, 3), "recast");
        assert_eq!(rt.strength(Effect::Attack), 3);
        assert_eq!(rt.double_up(1), Some(4));
        assert_eq!(rt.strength(Effect::Attack), 8, "lucky");
        assert_eq!(Runtime::decode(&rt.encode().unwrap()).unwrap(), rt);
        assert_eq!(rt.double_up(6), Some(10));
        assert_eq!(rt.double_up(6), Some(16), "bust");
        assert!(rt.active().is_none());
        let mut rt = Runtime::default();
        rt.roll(0, 6);
        for _ in 0..DURATION {
            rt.tick();
        }
        assert!(rt.active().is_none());
        let mut bad = Runtime::default();
        bad.roll(0, 2);
        let mut b = bad.encode().unwrap();
        b[9] = 12;
        assert!(Runtime::decode(&b).is_err());
    }
}
