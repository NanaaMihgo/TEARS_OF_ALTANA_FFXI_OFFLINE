//! Scholar grimoire stance (`docs/SCHOLAR_CENSUS.md`): Light Arts and Dark
//! Arts. The white/black classification of Scholar's 65 shared spells comes
//! from the retained spell resource's types; the MP cost effect (matching
//! school -10%, opposing school +20%), the 60 s recast and the levels (both
//! Arts at 10) are authored offline policy. Scholar stays gated.

/// SCH white-magic natives modeled by this engine: the retained sixty-five's,
/// and the shared table's (`expansion_magic`).
pub const WHITE: [u16; 45] = [
    47, 52, 99, 113, 114, 115, 116, 117, 118, 119, 477, 504, 1, 2, 3, 4, 12, 13, 14, 15, 16, 17,
    18, 19, 20, 43, 44, 45, 46, 48, 49, 50, 51, 53, 54, 55, 108, 110, 111, 135, 136, 137, 138, 141,
    143,
];
/// Retained SCH black-magic natives modeled by this engine.
pub const BLACK: [u16; 40] = [
    148, 153, 158, 163, 168, 173, 248, 287, 144, 145, 146, 147, 149, 150, 151, 152, 154, 155, 156,
    157, 159, 160, 161, 162, 164, 165, 166, 167, 169, 170, 171, 172, 245, 247, 249, 250, 251, 253,
    259, 260,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arts {
    Light,
    Dark,
}
impl Arts {
    pub fn code(self) -> u8 {
        match self {
            Self::Light => 1,
            Self::Dark => 2,
        }
    }
    pub fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Light),
            2 => Some(Self::Dark),
            _ => None,
        }
    }
    pub const LEVEL: u8 = 10;
}

pub const RECAST: u16 = 60 * 60;

/// Penury (next white spell) and Parsimony (next black spell) halve MP.
/// re788: Rapture (next white spell's healing x1.5) and Ebullience (next
/// black spell's damage x1.2), LandSandBoat's `abilities` 217 and 221 at
/// SCH 55 and its `magic.lua` / `damage_spell.lua` multipliers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stratagem {
    Penury,
    Parsimony,
    Rapture,
    Ebullience,
}
impl Stratagem {
    pub const ALL: [Self; 4] = [
        Self::Penury,
        Self::Parsimony,
        Self::Rapture,
        Self::Ebullience,
    ];
    pub fn code(self) -> u8 {
        match self {
            Self::Penury => 1,
            Self::Parsimony => 2,
            Self::Rapture => 3,
            Self::Ebullience => 4,
        }
    }
    pub fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Penury),
            2 => Some(Self::Parsimony),
            3 => Some(Self::Rapture),
            4 => Some(Self::Ebullience),
            _ => None,
        }
    }
    /// The Arts each Stratagem belongs to (authored: Penury in Light,
    /// Parsimony in Dark; retail: Rapture in Light, Ebullience in Dark).
    pub fn arts(self) -> Arts {
        match self {
            Self::Penury | Self::Rapture => Arts::Light,
            Self::Parsimony | Self::Ebullience => Arts::Dark,
        }
    }
    /// The SCH level a Stratagem opens at (Penury and Parsimony with the
    /// Arts; Rapture and Ebullience at LandSandBoat's 55).
    pub fn level(self) -> u8 {
        match self {
            Self::Penury | Self::Parsimony => Arts::LEVEL,
            Self::Rapture | Self::Ebullience => 55,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Penury => "Penury",
            Self::Parsimony => "Parsimony",
            Self::Rapture => "Rapture",
            Self::Ebullience => "Ebullience",
        }
    }
    /// The client's ability id (LandSandBoat's `abilities`).
    pub fn ability_id(self) -> u16 {
        match self {
            Self::Penury => 215,
            Self::Parsimony => 219,
            Self::Rapture => 217,
            Self::Ebullience => 221,
        }
    }
    /// Whether the Stratagem is spent when a cast of its school begins
    /// (the MP halvers); Rapture and Ebullience are spent when it resolves.
    fn spent_on_begin(self) -> bool {
        matches!(self, Self::Penury | Self::Parsimony)
    }
    fn school(self, native: u16) -> bool {
        match self.arts() {
            Arts::Light => WHITE.contains(&native),
            Arts::Dark => BLACK.contains(&native),
        }
    }
}

/// re788: Scholar job abilities outside the Stratagems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    /// LandSandBoat's `abilities` 214, SCH 65, recast 3:00: the target's
    /// Helix deals double damage for half its remaining time; once per
    /// Helix.
    ModusVeritas,
}
impl Ability {
    pub const ALL: [Self; 1] = [Self::ModusVeritas];
    pub fn code(self) -> u8 {
        match self {
            Self::ModusVeritas => 1,
        }
    }
    pub fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::ModusVeritas),
            _ => None,
        }
    }
    pub fn level(self) -> u8 {
        match self {
            Self::ModusVeritas => 65,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ModusVeritas => "Modus Veritas",
        }
    }
    pub fn ability_id(self) -> u16 {
        match self {
            Self::ModusVeritas => 214,
        }
    }
}
/// re788: Modus Veritas's recast (LandSandBoat 180 s), ticks.
pub const MODUS_VERITAS_RECAST: u16 = 180 * 60;
/// re788: Rapture's healing and Ebullience's damage multipliers (percent).
pub const RAPTURE_PERCENT: u16 = 150;
pub const EBULLIENCE_PERCENT: u16 = 120;
/// Authored Stratagem charges: one per level band (10/30/50/70, max 4),
/// regaining one charge every 4 minutes.
pub const CHARGE_PERIOD: u16 = 4 * 60 * 60;
pub fn max_charges(level: u8) -> u8 {
    [10, 30, 50, 70].iter().filter(|l| level >= **l).count() as u8
}
pub const RECORD_SIZE: usize = 40;
/// Scholar job merits (gated). Categories follow BG-Wiki's Merit Points
/// page; magnitudes are authored. Group 1 (row cap 5, total 10): Grimoire
/// Recast −2 s per rank on the Arts recast, and Helix Magic Accuracy/Attack
/// (+3 threshold and +2% potency per rank on Helix and Kaustra).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    GrimoireRecast,
    HelixAccuracy,
}
impl Merit {
    pub const ALL: [Self; 2] = [Self::GrimoireRecast, Self::HelixAccuracy];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b)).copied()
    }
}
pub const MERIT_ROW_CAP: u8 = 5;
pub const MERIT_LEVEL: u8 = 75;

/// Helix spells: (native, SCH level, resource element id), from the retained
/// resource. Casting/recast/potency/DoT values are authored offline policy.
/// Kaustra (native 502, level 5, resource element 7 = dark) shares the Helix runtime: castable
/// only under Tabula Rasa, at authored double potency and per-tick damage.
pub const KAUSTRA: usize = 8;
/// Embrava (native 478): castable only under Tabula Rasa.
pub const EMBRAVA: u16 = 478;
pub const EMBRAVA_LEVEL: u8 = 5;
/// Authored Embrava MP cost.
pub const EMBRAVA_MP: u16 = 50;
/// Authored Tabula Rasa: a 60 s window on the shared two-hour special.
pub const TABULA_WINDOW: u16 = 60 * 60;
pub const TABULA_RECAST: u32 = 2 * 60 * 60 * 60;
/// Rows 9-16 are Helix II (natives 885-892 at SCH 99, as in
/// `content/lsb/spells-99.tsv`), appended so the indices a saved Scholar
/// record or intent holds keep their meaning.
pub const HELIX: [(u16, u8, u8); 17] = [
    (278, 18, 3),
    (279, 20, 5),
    (280, 22, 2),
    (281, 24, 0),
    (282, 26, 1),
    (283, 28, 4),
    (284, 30, 7),
    (285, 32, 6),
    (502, 5, 7),
    (885, 99, 3),
    (886, 99, 5),
    (887, 99, 2),
    (888, 99, 0),
    (889, 99, 1),
    (890, 99, 4),
    (891, 99, 7),
    (892, 99, 6),
];
/// The first Helix II row of `HELIX`.
pub const HELIX_II: usize = 9;
const HELIX_NAMES: [&str; 17] = [
    "Geohelix",
    "Hydrohelix",
    "Anemohelix",
    "Pyrohelix",
    "Cryohelix",
    "Ionohelix",
    "Noctohelix",
    "Luminohelix",
    "Kaustra",
    "Geohelix II",
    "Hydrohelix II",
    "Anemohelix II",
    "Pyrohelix II",
    "Cryohelix II",
    "Ionohelix II",
    "Noctohelix II",
    "Luminohelix II",
];
/// The display name of a `HELIX` row.
pub fn helix_name(index: usize) -> &'static str {
    HELIX_NAMES.get(index).copied().unwrap_or("Helix")
}
/// ENGINE-AUTHORED tier scale. The engine's Helix numbers are authored by SCH
/// level with no tier term, so Helix II takes them times LandSandBoat's own
/// tier II / tier I ratios: MP 78/26 (spell_list) and player base power
/// 75/31 (damage_spell; LandSandBoat's Helix DoT power follows the hit, so the
/// per-tick damage takes the same ratio). Casting time and the shared Helix
/// recast stay the engine's.
pub const HELIX_II_MP: (u16, u16) = (78, 26);
pub const HELIX_II_POWER: (u16, u16) = (75, 31);
fn tier_scaled(index: usize, value: u16, (num, den): (u16, u16)) -> u16 {
    if (HELIX_II..HELIX.len()).contains(&index) {
        (u32::from(value) * u32::from(num) / u32::from(den)) as u16
    } else {
        value
    }
}
/// MP, initial potency and per-tick damage of `HELIX[index]` at a SCH level.
pub fn helix_mp_of(index: usize, level: u8) -> u16 {
    tier_scaled(index, helix_mp(level), HELIX_II_MP)
}
pub fn helix_potency_of(index: usize, level: u8) -> u16 {
    tier_scaled(index, helix_potency(level), HELIX_II_POWER)
}
pub fn helix_dot_of(index: usize, level: u8) -> u16 {
    tier_scaled(index, helix_dot(level), HELIX_II_POWER)
}
pub const HELIX_CASTING: u16 = 2 * 60;
pub const HELIX_RECAST: u16 = 10 * 60;
pub const HELIX_DOT_DURATION: u16 = 30 * 60;
pub const HELIX_DOT_PERIOD: u16 = 3 * 60;
/// Authored MP cost, initial potency and per-tick damage by SCH level.
pub fn helix_mp(level: u8) -> u16 {
    20 + u16::from(level) / 2
}
pub fn helix_potency(level: u8) -> u16 {
    20 + 2 * u16::from(level)
}
pub fn helix_dot(level: u8) -> u16 {
    5 + u16::from(level) / 4
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelixDot {
    pub index: u8,
    pub target: u32,
    pub per: u16,
    pub remaining: u16,
}
const MAGIC: &[u8; 8] = b"FFXISCH1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    arts: Option<Arts>,
    recast: u16,
    /// Spent Stratagem charges (regained over time) and the armed one.
    spent: u8,
    charge: u16,
    armed: Option<Stratagem>,
    /// One pending Helix cast (HELIX index, remaining ticks), its shared
    /// recast and the active damage-over-time.
    helix_pending: Option<(u8, u16)>,
    helix_recast: u16,
    dot: Option<HelixDot>,
    /// Tabula Rasa window and its two-hour recast.
    tabula: u16,
    tabula_recast: u32,
    /// re788: Modus Veritas's recast (saved in bytes 9 and 39, both free
    /// before re788) and whether the active Helix already took it (bit 7 of
    /// the Helix byte 17).
    modus_recast: u16,
    modus_dot: bool,
    /// Allocated merit ranks, one byte per `Merit`.
    merits: [u8; 2],
    /// Claimed Scholar artifact pieces (bit = `Piece as u8`); the era set
    /// has no weapon, so the Weapon bit is never set.
    artifacts: u8,
}
impl State {
    pub fn artifact_claimed(&self, piece: crate::artifact_chains::Piece) -> bool {
        self.artifacts & (1 << piece as u8) != 0
    }
    /// Record a claimed armor piece; `false` when already claimed or Weapon.
    pub fn claim_artifact(&mut self, piece: crate::artifact_chains::Piece) -> bool {
        if !piece.is_armor() || self.artifact_claimed(piece) {
            return false;
        }
        self.artifacts |= 1 << piece as u8;
        true
    }
    pub fn recast(&self) -> u16 {
        self.recast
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
    pub fn merit_admits(&self, m: Merit) -> bool {
        self.merit(m) < MERIT_ROW_CAP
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
        self.merits = [0; 2];
        n
    }
    /// Helix accuracy (threshold) and potency percent bonuses.
    pub fn helix_bonus(&self) -> (i16, u16) {
        let r = self.merit(Merit::HelixAccuracy);
        (3 * i16::from(r), 2 * u16::from(r))
    }
    /// Ticks left of Tabula Rasa.
    pub fn tabula_remaining(&self) -> u16 {
        self.tabula
    }
    pub fn tabula_active(&self) -> bool {
        self.tabula > 0
    }
    pub fn tabula_recast(&self) -> u32 {
        self.tabula_recast
    }
    /// Open Tabula Rasa; the caller checks the shared special recast.
    pub fn open_tabula(&mut self) {
        self.tabula = TABULA_WINDOW;
        self.tabula_recast = TABULA_RECAST;
    }
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn arts(&self) -> Option<Arts> {
        self.arts
    }
    /// Enter (or switch) Arts; `false` while recasting or already in it.
    pub fn enter(&mut self, arts: Arts) -> bool {
        if self.recast > 0 || self.arts == Some(arts) {
            return false;
        }
        self.arts = Some(arts);
        self.recast = RECAST - 2 * 60 * u16::from(self.merit(Merit::GrimoireRecast));
        true
    }
    pub fn helix_pending(&self) -> Option<(u8, u16)> {
        self.helix_pending
    }
    pub fn helix_recast(&self) -> u16 {
        self.helix_recast
    }
    pub fn dot(&self) -> Option<HelixDot> {
        self.dot
    }
    /// Begin a Helix (paying its recast); `false` while busy or recasting.
    pub fn begin_helix(&mut self, index: usize) -> bool {
        if index >= HELIX.len()
            || self.helix_pending.is_some()
            || self.helix_recast > 0
            || index == KAUSTRA && self.tabula == 0
        {
            return false;
        }
        self.helix_pending = Some((index as u8, HELIX_CASTING));
        self.helix_recast = HELIX_RECAST;
        true
    }
    pub fn interrupt_helix(&mut self) -> bool {
        let interrupted = self.helix_pending.take().is_some();
        if interrupted {
            self.helix_recast = 0;
        }
        interrupted
    }
    pub fn take_ready_helix(&mut self) -> Option<usize> {
        let (i, r) = self.helix_pending?;
        if r > 0 {
            return None;
        }
        self.helix_pending = None;
        Some(usize::from(i))
    }
    pub fn set_dot(&mut self, dot: HelixDot) {
        self.dot = Some(dot);
        self.modus_dot = false;
    }
    pub fn clear_dot(&mut self) {
        self.dot = None;
        self.modus_dot = false;
    }
    /// The DoT counts down; returns its per-tick damage on each period tick.
    pub fn dot_tick(&mut self) -> Option<(u32, u16)> {
        let d = self.dot.as_mut()?;
        d.remaining -= 1;
        let fire = d.remaining % HELIX_DOT_PERIOD == 0;
        let out = fire.then_some((d.target, d.per));
        if d.remaining == 0 {
            self.dot = None;
            self.modus_dot = false;
        }
        out
    }
    pub fn armed(&self) -> Option<Stratagem> {
        self.armed
    }
    pub fn charges(&self, level: u8) -> u8 {
        max_charges(level).saturating_sub(self.spent)
    }
    /// Arm a Stratagem in its own Arts with a free charge.
    pub fn arm(&mut self, s: Stratagem, level: u8) -> bool {
        if self.arts != Some(s.arts())
            || self.armed.is_some()
            || self.charges(level) == 0
            || level < s.level()
        {
            return false;
        }
        if self.spent == 0 {
            self.charge = CHARGE_PERIOD;
        }
        self.spent += 1;
        self.armed = Some(s);
        true
    }
    /// Take one charge for a stratagem kept elsewhere (`crate::job_kit`);
    /// `false` in the other Arts or with none left.
    pub fn spend_charge(&mut self, arts: Arts, level: u8) -> bool {
        if self.arts != Some(arts) || self.charges(level) == 0 {
            return false;
        }
        if self.spent == 0 {
            self.charge = CHARGE_PERIOD;
        }
        self.spent += 1;
        true
    }
    /// The next accepted cast of the matching school consumes the armed
    /// Stratagem; returns whether it did.
    pub fn consume(&mut self, native: u16) -> bool {
        let matches = self
            .armed
            .is_some_and(|s| s.spent_on_begin() && s.school(native));
        if matches {
            self.armed = None;
        }
        matches
    }
    /// re788: the potency percent the armed Rapture (healing) or Ebullience
    /// (damage) gives a resolving cast of its school (100: none).
    pub fn potency_percent(&self, native: u16, healing: bool) -> u16 {
        match self.armed {
            Some(Stratagem::Rapture) if healing && WHITE.contains(&native) => RAPTURE_PERCENT,
            Some(Stratagem::Ebullience) if !healing && BLACK.contains(&native) => {
                EBULLIENCE_PERCENT
            }
            _ => 100,
        }
    }
    /// re788: a resolved cast of its school spends an armed Rapture or
    /// Ebullience; returns whether it did.
    pub fn consume_resolved(&mut self, native: u16) -> bool {
        let matches = self
            .armed
            .is_some_and(|s| !s.spent_on_begin() && s.school(native));
        if matches {
            self.armed = None;
        }
        matches
    }
    pub fn modus_recast(&self) -> u16 {
        self.modus_recast
    }
    /// re788: Modus Veritas on the active Helix's target: double its
    /// per-tick damage and halve its remaining time (at least one tick),
    /// once per Helix; pays the recast. `false` (nothing paid) without a
    /// Helix on `target`, while recasting or when it already took one.
    pub fn modus_veritas(&mut self, target: u32) -> bool {
        let Some(d) = self.dot.as_mut().filter(|d| d.target == target) else {
            return false;
        };
        if self.modus_recast > 0 || self.modus_dot {
            return false;
        }
        d.per = d.per.saturating_mul(2);
        d.remaining = (d.remaining / 2).max(1);
        self.modus_dot = true;
        self.modus_recast = MODUS_VERITAS_RECAST;
        true
    }
    pub fn modus_taken(&self) -> bool {
        self.modus_dot
    }
    /// KO clears the stance and any armed Stratagem; recast and spent
    /// charges stay.
    pub fn knocked_out(&mut self) {
        self.arts = None;
        self.armed = None;
        self.helix_pending = None;
        self.tabula = 0;
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        if self.helix_pending.is_none() {
            crate::ability_wait::cut(&mut self.helix_recast, extra);
        }
    }
    pub fn tick(&mut self) {
        self.recast = self.recast.saturating_sub(1);
        self.helix_recast = self.helix_recast.saturating_sub(1);
        self.modus_recast = self.modus_recast.saturating_sub(1);
        self.tabula = self.tabula.saturating_sub(1);
        self.tabula_recast = self.tabula_recast.saturating_sub(1);
        if let Some((_, r)) = &mut self.helix_pending {
            *r = r.saturating_sub(1);
        }
        if self.spent > 0 {
            self.charge = self.charge.saturating_sub(1);
            if self.charge == 0 {
                self.spent -= 1;
                if self.spent > 0 {
                    self.charge = CHARGE_PERIOD;
                }
            }
        }
    }
    /// MP cost percent for a spell native under the current stance.
    pub fn cost_percent(&self, native: u16) -> u16 {
        let white = WHITE.contains(&native);
        let black = BLACK.contains(&native);
        let stance = match self.arts {
            Some(Arts::Light) if white => 90,
            Some(Arts::Light) if black => 120,
            Some(Arts::Dark) if black => 90,
            Some(Arts::Dark) if white => 120,
            _ => 100,
        };
        let halved = match self.armed {
            Some(Stratagem::Penury) => white,
            Some(Stratagem::Parsimony) => black,
            Some(Stratagem::Rapture | Stratagem::Ebullience) | None => false,
        };
        if halved {
            stance / 2
        } else {
            stance
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.tabula_recast, TABULA_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        // The stratagem charges come back sooner too; the helices are spells.
        for n in [&mut self.recast, &mut self.modus_recast, &mut self.charge] {
            crate::ability_wait::cut(n, extra);
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.recast > RECAST
            || self.spent > 4
            || self.charge > CHARGE_PERIOD
            || (self.spent == 0) != (self.charge == 0)
            || self.armed.is_some_and(|s| self.arts != Some(s.arts()))
            || self.helix_recast > HELIX_RECAST
            || self.modus_recast > MODUS_VERITAS_RECAST
            || self.modus_dot && self.dot.is_none()
            || self.tabula > TABULA_WINDOW
            || self.tabula_recast > TABULA_RECAST
            || self.tabula > 0 && self.tabula_recast == 0
            || self.merits.iter().any(|r| *r > MERIT_ROW_CAP)
            || self.artifacts & !0b0111_1100 != 0
            || self.helix_pending.is_some_and(|(i, r)| {
                usize::from(i) >= HELIX.len() || r > HELIX_CASTING || self.helix_recast == 0
            })
            || self.dot.is_some_and(|d| {
                usize::from(d.index) >= HELIX.len()
                    || d.target == 0
                    || d.per == 0
                    || d.remaining == 0
                    || d.remaining > HELIX_DOT_DURATION
            })
        {
            return Err("Invalid Scholar state".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if self.used() {
            b[..8].copy_from_slice(MAGIC);
            b[8] = self.arts.map_or(0, Arts::code);
            b[10..12].copy_from_slice(&self.recast.to_le_bytes());
            b[12] = self.spent;
            b[13] = self.armed.map_or(0, Stratagem::code);
            b[14..16].copy_from_slice(&self.charge.to_le_bytes());
            if let Some((i, r)) = self.helix_pending {
                b[16] = i + 1;
                b[18..20].copy_from_slice(&r.to_le_bytes());
            }
            b[20..22].copy_from_slice(&self.helix_recast.to_le_bytes());
            if let Some(d) = self.dot {
                b[17] = (d.index + 1) | if self.modus_dot { 0x80 } else { 0 };
                b[22..26].copy_from_slice(&d.target.to_le_bytes());
                b[26..28].copy_from_slice(&d.per.to_le_bytes());
                b[28..30].copy_from_slice(&d.remaining.to_le_bytes());
            }
            b[30..32].copy_from_slice(&self.tabula.to_le_bytes());
            b[32..36].copy_from_slice(&self.tabula_recast.to_le_bytes());
            b[36] = self.merits[0];
            b[37] = self.merits[1];
            b[38] = self.artifacts;
            let [lo, hi] = self.modus_recast.to_le_bytes();
            b[9] = lo;
            b[39] = hi;
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Scholar record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid Scholar record header".into());
        }
        let out = Self {
            arts: match b[8] {
                0 => None,
                c => Some(Arts::decode(c).ok_or("Unknown Arts")?),
            },
            recast: u16::from_le_bytes(b[10..12].try_into().unwrap()),
            spent: b[12],
            armed: match b[13] {
                0 => None,
                c => Some(Stratagem::decode(c).ok_or("Unknown Stratagem")?),
            },
            charge: u16::from_le_bytes(b[14..16].try_into().unwrap()),
            helix_pending: (b[16] != 0)
                .then(|| (b[16] - 1, u16::from_le_bytes(b[18..20].try_into().unwrap()))),
            helix_recast: u16::from_le_bytes(b[20..22].try_into().unwrap()),
            dot: (b[17] & 0x7f != 0).then(|| HelixDot {
                index: (b[17] & 0x7f) - 1,
                target: u32::from_le_bytes(b[22..26].try_into().unwrap()),
                per: u16::from_le_bytes(b[26..28].try_into().unwrap()),
                remaining: u16::from_le_bytes(b[28..30].try_into().unwrap()),
            }),
            tabula: u16::from_le_bytes(b[30..32].try_into().unwrap()),
            tabula_recast: u32::from_le_bytes(b[32..36].try_into().unwrap()),
            merits: [b[36], b[37]],
            artifacts: b[38],
            modus_recast: u16::from_le_bytes([b[9], b[39]]),
            modus_dot: b[17] & 0x80 != 0,
        };
        if out.encode()? != b {
            return Err("Noncanonical Scholar record".into());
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
/// Scholar Clear Mind trait (authored tiers 20/35/50/65: +1..+4 MP per
/// resting pulse), main Scholar only; consumed by the shared rest MP bonus.
/// Above 75 continued by the retail rise (`post75_traits::scaled`).
pub fn clear_mind(c: crate::jobs::Career) -> u8 {
    crate::post75_traits::scaled_percent(
        crate::post75_traits::id::CLEAR_MIND,
        crate::jobs::Job::Scholar,
        crate::melee_skills::career_level(c),
        main_tier(c, crate::jobs::Job::Scholar, &CLEAR_MIND_TIERS),
    )
}
pub const CLEAR_MIND_TIERS: [(u8, u8); 4] = [(20, 1), (35, 2), (50, 3), (65, 4)];

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: Clear Mind +4 x15/12 at 76 and x18/12 at 96 (75 holds).
    #[test]
    fn clear_mind_continues_above_seventy_five() {
        let sch = |l| {
            clear_mind(crate::post75_traits::career_at(
                crate::jobs::Job::Scholar,
                l,
            ))
        };
        assert_eq!([sch(75), sch(76), sch(95), sch(96)], [4, 5, 5, 6]);
    }
    #[test]
    fn arts_discount_their_school_tax_the_other_and_round_trip() {
        assert_eq!(WHITE.len() + BLACK.len(), 65 + 12 + 8);
        let cure = 1;
        let stone = 159;
        assert!(WHITE.contains(&cure) && BLACK.contains(&stone));
        let mut st = State::default();
        assert_eq!(st.cost_percent(cure), 100);
        assert!(st.enter(Arts::Light));
        assert!(!st.enter(Arts::Dark), "recast");
        assert_eq!((st.cost_percent(cure), st.cost_percent(stone)), (90, 120));
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        let mut bad = st.encode().unwrap();
        bad[8] = 3;
        assert!(State::decode(&bad).is_err());
        // Penury halves the next white spell once; Parsimony needs Dark Arts.
        assert!(!st.arm(Stratagem::Parsimony, 40));
        assert!(st.arm(Stratagem::Penury, 40));
        assert_eq!(st.cost_percent(cure), 45);
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        assert!(!st.consume(stone), "a black spell keeps it armed");
        assert!(st.consume(cure));
        assert_eq!(st.cost_percent(cure), 90);
        assert_eq!(st.charges(40), 1);
        for _ in 0..CHARGE_PERIOD {
            st.tick();
        }
        assert_eq!(st.charges(40), 2, "a charge returns");
        // Helix: pay, cast, release, DoT period ticks, round-trip.
        assert!(st.begin_helix(3));
        assert!(!st.begin_helix(0), "busy");
        for _ in 0..HELIX_CASTING {
            assert!(st.take_ready_helix().is_none());
            st.tick();
        }
        assert_eq!(st.take_ready_helix(), Some(3));
        st.set_dot(HelixDot {
            index: 3,
            target: 9,
            per: 11,
            remaining: HELIX_DOT_DURATION,
        });
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        let mut fired = 0;
        for _ in 0..HELIX_DOT_DURATION {
            if st.dot_tick().is_some() {
                fired += 1;
            }
        }
        assert_eq!(fired, u32::from(HELIX_DOT_DURATION / HELIX_DOT_PERIOD));
        assert!(st.dot().is_none());
    }

    #[test]
    fn helix_ii_rows_follow_the_level_99_table_and_scale_the_tier_one_numbers() {
        use crate::jobs::Job;
        // Each Helix II row is its tier-I row's element at the table's level.
        for i in 0..8 {
            let (one, two) = (HELIX[i], HELIX[HELIX_II + i]);
            assert_eq!(two.0, 885 + i as u16);
            assert_eq!(two.2, one.2, "{}", helix_name(HELIX_II + i));
            assert_eq!(
                Some(two.1),
                crate::post75::spell_level(two.0, Job::Scholar),
                "{}",
                helix_name(HELIX_II + i)
            );
            assert_eq!(helix_name(HELIX_II + i), format!("{} II", helix_name(i)));
        }
        // Tier I and Kaustra keep the authored numbers at every level.
        for level in 1..=99 {
            for i in 0..HELIX_II {
                assert_eq!(helix_mp_of(i, level), helix_mp(level));
                assert_eq!(helix_potency_of(i, level), helix_potency(level));
                assert_eq!(helix_dot_of(i, level), helix_dot(level));
            }
        }
        // Helix II at 99: authored 69 MP / 218 hit / 29 per tick, times the
        // LandSandBoat tier ratios (78/26 and 75/31).
        let ii = HELIX_II + 3;
        assert_eq!(helix_mp_of(ii, 99), 69 * 3);
        assert_eq!(helix_potency_of(ii, 99), 218 * 75 / 31);
        assert_eq!(helix_dot_of(ii, 99), 29 * 75 / 31);
        assert!(helix_potency_of(ii, 99) > helix_potency_of(3, 99));
        // A Helix II pending and on a target round-trips in the same record.
        let mut st = State::default();
        assert!(st.begin_helix(HELIX.len() - 1));
        assert!(!st.begin_helix(HELIX.len()));
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        st.set_dot(HelixDot {
            index: (HELIX.len() - 1) as u8,
            target: 9,
            per: helix_dot_of(HELIX.len() - 1, 99),
            remaining: HELIX_DOT_DURATION,
        });
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
    }
}
