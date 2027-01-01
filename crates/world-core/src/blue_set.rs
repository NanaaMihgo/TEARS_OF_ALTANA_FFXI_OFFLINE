//! Blue Magic learned set and equipped spell set (census systems 1-2),
//! persisted in save147 and driven by the gated Blue Mage authority paths.
//! Blue Mage stays gated.
//!
//! Authored offline policy (not certified pre-2010 values): at BLU level L the
//! set holds `min(20, 4 + L / 5)` spells and `min(55, 10 + L * 3 / 5)` set
//! points. A spell can be set only once, only if learned and only if its
//! native level is at most L. Lowering the level drops spells from the end
//! until the caps hold.
use crate::blue_catalog::BLUE_MAGIC;

pub const RECORD_SIZE: usize = 136;
const MAGIC: &[u8; 8] = b"FFXIBLU1";
pub const MAX_SLOTS: usize = 20;

pub fn slots(level: u8) -> usize {
    (4 + usize::from(level) / 5).min(MAX_SLOTS)
}
pub fn points(level: u8) -> u16 {
    (10 + u16::from(level) * 3 / 5).min(55)
}
/// Casting time in 60 Hz ticks from the catalog's quarter seconds.
pub fn casting_ticks(native: u16) -> u16 {
    index(native).map_or(0, |i| u16::from(BLUE_MAGIC[i].casting_quarters) * 15)
}
/// Recast in 60 Hz ticks.
pub fn recast_ticks(native: u16) -> u16 {
    index(native).map_or(0, |i| BLUE_MAGIC[i].recast.saturating_mul(60))
}
fn index(native: u16) -> Option<usize> {
    BLUE_MAGIC.iter().position(|s| s.native == native)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    learned: u128,
    /// Catalog indexes in set order (encoded with `u8::MAX` as empty).
    set: [Option<u8>; MAX_SLOTS],
    /// One pending player cast: (set slot, remaining ticks).
    pending: Option<(u8, u16)>,
    /// Paid recasts aligned to the set slots.
    recasts: [u16; MAX_SLOTS],
    /// Job abilities: armed Chain/Burst Affinity, their recasts, the Azure
    /// Lore window and its shared two-hour recast.
    chain: bool,
    burst: bool,
    chain_recast: u16,
    burst_recast: u16,
    azure: u16,
    azure_recast: u32,
    /// Claimed Blue Mage artifact pieces (bit = `Piece as u8`).
    artifacts: u8,
    /// Active self-buffs (one slot per kind).
    buffs: [u16; 8],
    /// One stat-down mark: (kind, target, remaining).
    down: Option<(Down, u32, u16)>,
    /// Allocated merit ranks, one byte per `Merit`.
    merits: [u8; 5],
}

/// Blue Magic self-buffs with a live consumer (authored effects on the shared
/// player Fighter; 3-minute duration).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buff {
    Cocoon,
    FeatherBarrier,
    WarmUp,
    TriumphantRoar,
    ReactorCool,
    MementoMori,
    Amplification,
    SalineCoat,
}
impl Buff {
    pub const ALL: [Self; 8] = [
        Self::Cocoon,
        Self::FeatherBarrier,
        Self::WarmUp,
        Self::TriumphantRoar,
        Self::ReactorCool,
        Self::MementoMori,
        Self::Amplification,
        Self::SalineCoat,
    ];
    pub fn for_spell(name: &str) -> Option<Self> {
        Some(match name {
            "Cocoon" => Self::Cocoon,
            "Feather Barrier" => Self::FeatherBarrier,
            "Warm-Up" => Self::WarmUp,
            "Triumphant Roar" => Self::TriumphantRoar,
            "Reactor Cool" => Self::ReactorCool,
            "Memento Mori" => Self::MementoMori,
            "Amplification" => Self::Amplification,
            "Saline Coat" => Self::SalineCoat,
            _ => return None,
        })
    }
    fn code(self) -> u8 {
        self as u8 + 1
    }
}
pub const BUFF_DURATION: u16 = 3 * 60 * 60;

/// Blue Mage job merits (gated). Categories follow BG-Wiki's Merit Points
/// page (Group 1 July 2006, Group 2 June 2007); magnitudes are authored:
/// Group 1 (row cap 5, total 10): Chain/Burst Affinity recast −4 s per rank,
/// Physical Potency +2% physical Blue Magic damage, Magical Accuracy +2
/// resist threshold. Group 2 (row cap 5, total 5): Assimilation +1 set point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    ChainAffinityRecast,
    BurstAffinityRecast,
    PhysicalPotency,
    MagicalAccuracy,
    Assimilation,
}
impl Merit {
    pub const ALL: [Self; 5] = [
        Self::ChainAffinityRecast,
        Self::BurstAffinityRecast,
        Self::PhysicalPotency,
        Self::MagicalAccuracy,
        Self::Assimilation,
    ];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b)).copied()
    }
    pub fn group(self) -> u8 {
        if self == Self::Assimilation {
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
/// BLU1 byte offset of buff slot `k`: slots 0..=5 at 104.., 6..=7 at 124..
/// (bytes 116..124 hold the stat-down mark).
fn buff_offset(k: usize) -> usize {
    if k < 6 {
        104 + k * 2
    } else {
        124 + (k - 6) * 2
    }
}

/// Blue Magic stat-down debuffs on one enemy (authored effects on the shared
/// enemy Fighter; 90 s, one mark at a time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    Defense,
    Evasion,
    Attack,
    /// Sound Blast's INT down, authored as +10% Blue Magic damage taken.
    MagicDefense,
    /// Lowing's Plague, authored as a periodic drain of tracked enemy TP.
    Plague,
}
impl Down {
    pub fn for_spell(name: &str) -> Option<Self> {
        Some(match name {
            "Frightful Roar" | "Stinking Gas" | "Enervation" => Self::Defense,
            "Infrasonics" | "Cold Wave" => Self::Evasion,
            "Sound Blast" => Self::MagicDefense,
            "Lowing" => Self::Plague,
            "Awful Eye" => Self::Attack,
            _ => return None,
        })
    }
    fn code(self) -> u8 {
        match self {
            Self::Defense => 1,
            Self::Evasion => 2,
            Self::Attack => 3,
            Self::MagicDefense => 4,
            Self::Plague => 5,
        }
    }
    fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Defense),
            2 => Some(Self::Evasion),
            3 => Some(Self::Attack),
            4 => Some(Self::MagicDefense),
            5 => Some(Self::Plague),
            _ => None,
        }
    }
}
pub const DOWN_DURATION: u16 = 90 * 60;

/// Authored ability timings (ticks): Chain/Burst Affinity 2-minute recasts,
/// Azure Lore a 30-second window on the shared two-hour special.
pub const AFFINITY_RECAST: u16 = 120 * 60;
pub const AZURE_WINDOW: u16 = 30 * 60;
pub const AZURE_RECAST: u32 = 2 * 60 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    ChainAffinity,
    BurstAffinity,
    AzureLore,
}
impl Ability {
    pub fn code(self) -> u8 {
        match self {
            Self::ChainAffinity => 1,
            Self::BurstAffinity => 2,
            Self::AzureLore => 3,
        }
    }
    pub fn decode(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::ChainAffinity),
            2 => Some(Self::BurstAffinity),
            3 => Some(Self::AzureLore),
            _ => None,
        }
    }
    /// Authored learn levels (native leads: Burst 25, Chain 40, Azure 1).
    pub fn level(self) -> u8 {
        match self {
            Self::ChainAffinity => 40,
            Self::BurstAffinity => 25,
            Self::AzureLore => 1,
        }
    }
}
impl Book {
    pub fn used(&self) -> bool {
        *self != Self::default()
    }
    pub fn knows(&self, native: u16) -> bool {
        index(native).is_some_and(|i| self.learned & (1 << i) != 0)
    }
    pub fn learn(&mut self, native: u16) -> Result<bool, String> {
        let i = index(native).ok_or("Unknown Blue Magic")?;
        if self.learned & (1 << i) != 0 {
            return Ok(false);
        }
        self.learned |= 1 << i;
        Ok(true)
    }
    pub fn set_spells(&self) -> impl Iterator<Item = u16> + '_ {
        self.set
            .iter()
            .flatten()
            .map(|i| BLUE_MAGIC[usize::from(*i)].native)
    }
    pub fn is_set(&self, native: u16) -> bool {
        self.set_spells().any(|n| n == native)
    }
    fn used_points(&self) -> u16 {
        self.set
            .iter()
            .flatten()
            .map(|i| u16::from(BLUE_MAGIC[usize::from(*i)].points))
            .sum()
    }
    /// A pending cast or any running recast freezes the set.
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.recasts.iter().any(|r| *r > 0)
    }
    fn slot(&self, native: u16) -> Option<usize> {
        self.set
            .iter()
            .position(|s| s.is_some_and(|i| BLUE_MAGIC[usize::from(i)].native == native))
    }
    pub fn recast(&self, native: u16) -> u16 {
        self.slot(native).map_or(0, |k| self.recasts[k])
    }
    pub fn pending(&self) -> Option<(u16, u16)> {
        self.pending.map(|(k, r)| {
            (
                BLUE_MAGIC[usize::from(self.set[usize::from(k)].unwrap())].native,
                r,
            )
        })
    }
    /// Pay the recast and start casting a set spell; `false` while busy
    /// casting, recasting or unset.
    pub fn begin(&mut self, native: u16) -> bool {
        let Some(k) = self.slot(native) else {
            return false;
        };
        if self.pending.is_some() || self.recasts[k] > 0 {
            return false;
        }
        self.recasts[k] = recast_ticks(native);
        self.pending = Some((k as u8, casting_ticks(native)));
        true
    }
    /// Fast Cast: the spell just begun starts as many ticks on as the percent
    /// takes off.
    pub fn hurry(&mut self, percent: u32) {
        if let Some((_, remaining)) = &mut self.pending {
            *remaining -= crate::real_magic::ahead(*remaining, percent);
        }
    }
    /// The spell being cast.
    pub fn pending_native(&self) -> Option<u16> {
        let (k, _) = self.pending?;
        self.set[usize::from(k)].map(|i| BLUE_MAGIC[usize::from(i)].native)
    }
    /// Interruption cancels the cast and gives its recast back.
    pub fn interrupt(&mut self) -> bool {
        let Some((k, _)) = self.pending.take() else {
            return false;
        };
        self.recasts[usize::from(k)] = 0;
        true
    }
    /// Take a completed cast.
    pub fn take_ready(&mut self) -> Option<u16> {
        let (k, remaining) = self.pending?;
        if remaining > 0 {
            return None;
        }
        self.pending = None;
        Some(BLUE_MAGIC[usize::from(self.set[usize::from(k)].unwrap())].native)
    }
    /// Use an ability; `false` while recasting or already armed. The caller
    /// checks the shared special recast for Azure Lore.
    pub fn use_ability(&mut self, a: Ability) -> bool {
        match a {
            Ability::ChainAffinity if self.chain_recast == 0 && !self.chain => {
                self.chain = true;
                self.chain_recast =
                    AFFINITY_RECAST - 4 * 60 * u16::from(self.merit(Merit::ChainAffinityRecast));
            }
            Ability::BurstAffinity if self.burst_recast == 0 && !self.burst => {
                self.burst = true;
                self.burst_recast =
                    AFFINITY_RECAST - 4 * 60 * u16::from(self.merit(Merit::BurstAffinityRecast));
            }
            Ability::AzureLore if self.azure_recast == 0 => {
                self.azure = AZURE_WINDOW;
                self.azure_recast = AZURE_RECAST;
            }
            _ => return false,
        }
        true
    }
    /// Apply (or replace) the stat-down mark on `target`.
    pub fn apply_down(&mut self, d: Down, target: u32) {
        if target != 0 {
            self.down = Some((d, target, DOWN_DURATION));
        }
    }
    pub fn down_on(&self, target: u32) -> Option<Down> {
        self.down
            .filter(|(_, t, _)| *t == target)
            .map(|(d, _, _)| d)
    }
    pub fn clear_down(&mut self) {
        self.down = None;
    }
    pub fn down_target(&self) -> Option<u32> {
        self.down.map(|(_, t, _)| t)
    }
    /// Authored magic attack bonus percent: Memento Mori +20,
    /// Amplification +10.
    pub fn magic_attack_percent(&self) -> u16 {
        20 * u16::from(self.buff_active(Buff::MementoMori))
            + 10 * u16::from(self.buff_active(Buff::Amplification))
    }
    /// Authored magic defense bonus percent: Saline Coat +20,
    /// Amplification +10.
    pub fn magic_defense_percent(&self) -> u16 {
        20 * u16::from(self.buff_active(Buff::SalineCoat))
            + 10 * u16::from(self.buff_active(Buff::Amplification))
    }
    /// Spell-set job traits from the currently set spells.
    pub fn traits(&self) -> crate::blue_traits::Tiers {
        crate::blue_traits::Tiers::from_set(self.set_spells())
    }
    pub fn burst_recast(&self) -> u16 {
        self.burst_recast
    }
    pub fn chain_recast(&self) -> u16 {
        self.chain_recast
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
    /// One more rank; the caller pays the shared pool.
    pub fn add_merit(&mut self, m: Merit) -> bool {
        if !self.merit_admits(m) {
            return false;
        }
        self.merits[m.index()] += 1;
        true
    }
    /// Clear every rank (dropping set spells that no longer fit `level`);
    /// returns how many were held.
    pub fn clear_merits(&mut self, level: u8) -> u8 {
        let n = self.merits_spent();
        self.merits = [0; 5];
        self.fit(level);
        n
    }
    /// The set-point cap including Assimilation.
    pub fn points_cap(&self, level: u8) -> u16 {
        points(level) + u16::from(self.merit(Merit::Assimilation))
    }
    /// Physical Potency damage percent bonus.
    pub fn physical_percent(&self) -> u32 {
        2 * u32::from(self.merit(Merit::PhysicalPotency))
    }
    /// Magical Accuracy resist-threshold bonus.
    pub fn magic_accuracy(&self) -> i16 {
        2 * i16::from(self.merit(Merit::MagicalAccuracy))
    }
    /// Ticks left of a self-buff.
    pub fn buff_remaining(&self, b: Buff) -> u16 {
        self.buffs[usize::from(b.code() - 1)]
    }
    pub fn buff_active(&self, b: Buff) -> bool {
        self.buffs[usize::from(b.code() - 1)] > 0
    }
    /// Apply (or refresh) a self-buff.
    pub fn apply_buff(&mut self, b: Buff) {
        self.buffs[usize::from(b.code() - 1)] = BUFF_DURATION;
    }
    pub fn artifact_claimed(&self, piece: crate::artifact_chains::Piece) -> bool {
        self.artifacts & (1 << piece as u8) != 0
    }
    /// Record an earned piece; `false` if already claimed.
    pub fn claim_artifact(&mut self, piece: crate::artifact_chains::Piece) -> bool {
        if self.artifact_claimed(piece) {
            return false;
        }
        self.artifacts |= 1 << piece as u8;
        true
    }
    /// Whether Azure Lore runs.
    pub fn azure(&self) -> bool {
        self.azure > 0
    }
    pub fn azure_recast(&self) -> u32 {
        self.azure_recast
    }
    /// Authored release multiplier (percent) for a spell, consuming an armed
    /// affinity: Chain (physical) or Burst (magical) ×1.5, Azure Lore ×2.
    pub fn empower(&mut self, physical: bool, magical: bool) -> u32 {
        let mut percent = 100;
        if physical && std::mem::take(&mut self.chain) {
            percent = percent * 3 / 2;
        }
        if magical && std::mem::take(&mut self.burst) {
            percent = percent * 3 / 2;
        }
        if self.azure > 0 {
            percent *= 2;
        }
        percent
    }
    /// KO ends armed affinities and the Azure window; recasts stay.
    pub fn knocked_out(&mut self) {
        self.chain = false;
        self.burst = false;
        self.azure = 0;
        self.buffs = [0; 8];
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        let casting = self.pending.map(|(k, _)| usize::from(k));
        for (k, r) in self.recasts.iter_mut().enumerate() {
            if casting != Some(k) {
                crate::ability_wait::cut(r, extra);
            }
        }
    }
    pub fn tick(&mut self) {
        for r in &mut self.recasts {
            *r = r.saturating_sub(1);
        }
        self.chain_recast = self.chain_recast.saturating_sub(1);
        self.burst_recast = self.burst_recast.saturating_sub(1);
        self.azure = self.azure.saturating_sub(1);
        for b in &mut self.buffs {
            *b = b.saturating_sub(1);
        }
        if let Some((_, _, r)) = &mut self.down {
            *r -= 1;
            if *r == 0 {
                self.down = None;
            }
        }
        self.azure_recast = self.azure_recast.saturating_sub(1);
        if let Some((_, remaining)) = &mut self.pending {
            *remaining = remaining.saturating_sub(1);
        }
    }
    /// Set a learned spell within the level's caps; `Ok(false)` if refused.
    pub fn set_spell(&mut self, native: u16, level: u8) -> Result<bool, String> {
        let i = index(native).ok_or("Unknown Blue Magic")?;
        if self.busy() {
            return Ok(false);
        }
        let spell = BLUE_MAGIC[i];
        let count = self.set.iter().flatten().count();
        if !self.knows(native)
            || self.is_set(native)
            || spell.level > level
            || count >= slots(level)
            || self.used_points() + u16::from(spell.points) > self.points_cap(level)
        {
            return Ok(false);
        }
        self.set[count] = Some(i as u8);
        Ok(true)
    }
    /// Remove a set spell, keeping the remaining order.
    pub fn unset_spell(&mut self, native: u16) -> bool {
        if self.busy() {
            return false;
        }
        let Some(at) = self
            .set
            .iter()
            .position(|s| s.is_some_and(|i| BLUE_MAGIC[usize::from(i)].native == native))
        else {
            return false;
        };
        for k in at..MAX_SLOTS - 1 {
            self.set[k] = self.set[k + 1];
        }
        self.set[MAX_SLOTS - 1] = None;
        true
    }
    /// After a level change, drop spells from the end until the caps hold.
    pub fn fit(&mut self, level: u8) {
        while let Some(last) = self.set.iter().rposition(Option::is_some) {
            let i = self.set[last].unwrap();
            let over = last + 1 > slots(level)
                || self.used_points() > self.points_cap(level)
                || BLUE_MAGIC[usize::from(i)].level > level;
            if !over {
                // A mid-list spell above the level also has to go.
                if let Some(bad) = self
                    .set
                    .iter()
                    .position(|s| s.is_some_and(|i| BLUE_MAGIC[usize::from(i)].level > level))
                {
                    let native = BLUE_MAGIC[usize::from(self.set[bad].unwrap())].native;
                    self.unset_spell(native);
                    continue;
                }
                break;
            }
            self.set[last] = None;
            self.recasts[last] = 0;
            if self.pending.is_some_and(|(k, _)| usize::from(k) == last) {
                self.pending = None;
            }
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.azure_recast, AZURE_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        if !self.chain {
            crate::ability_wait::cut(&mut self.chain_recast, extra);
        }
        if !self.burst {
            crate::ability_wait::cut(&mut self.burst_recast, extra);
        }
    }
    pub fn validate(&self, level: u8) -> Result<(), String> {
        let n = BLUE_MAGIC.len();
        if n < 128 && self.learned >> n != 0 {
            return Err("Invalid learned Blue Magic".into());
        }
        let count = self.set.iter().flatten().count();
        let mut seen = 0u128;
        for (k, s) in self.set.iter().enumerate() {
            match s {
                Some(i) => {
                    let i = usize::from(*i);
                    if k >= count
                        || i >= n
                        || seen & (1 << i) != 0
                        || self.learned & (1 << i) == 0
                        || BLUE_MAGIC[i].level > level
                    {
                        return Err("Invalid Blue Magic set".into());
                    }
                    seen |= 1 << i;
                }
                None if k < count => return Err("Invalid Blue Magic set".into()),
                None => {}
            }
        }
        if self.merits.iter().any(|r| *r > MERIT_ROW_CAP)
            || self.merit_group(1) > merit_group_cap(1)
            || self.merit_group(2) > merit_group_cap(2)
        {
            return Err("Invalid Blue Mage merit ranks".into());
        }
        if count > slots(level) || self.used_points() > self.points_cap(level) {
            return Err("Blue Magic set exceeds its caps".into());
        }
        for (k, r) in self.recasts.iter().enumerate() {
            let limit = self.set[k].map_or(0, |i| recast_ticks(BLUE_MAGIC[usize::from(i)].native));
            if *r > limit {
                return Err("Invalid Blue Magic recast".into());
            }
        }
        if self.chain_recast > AFFINITY_RECAST
            || self.burst_recast > AFFINITY_RECAST
            || self.chain && self.chain_recast == 0
            || self.burst && self.burst_recast == 0
            || self.azure > AZURE_WINDOW
            || self.azure_recast > AZURE_RECAST
            || self.azure > 0 && self.azure_recast == 0
            || self.artifacts & !0b0111_1110 != 0
            || self.buffs.iter().any(|b| *b > BUFF_DURATION)
            || self
                .down
                .is_some_and(|(_, t, r)| t == 0 || r == 0 || r > DOWN_DURATION)
        {
            return Err("Invalid Blue Mage ability state".into());
        }
        if let Some((k, remaining)) = self.pending {
            let Some(i) = self.set.get(usize::from(k)).copied().flatten() else {
                return Err("Invalid pending Blue Magic".into());
            };
            let native = BLUE_MAGIC[usize::from(i)].native;
            if remaining > casting_ticks(native) || self.recasts[usize::from(k)] == 0 {
                return Err("Invalid pending Blue Magic".into());
            }
        }
        Ok(())
    }
    /// All zero while unused.
    /// Structural codec (the level-75 caps); the authority checks the career's
    /// own caps with `validate`.
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate(crate::post75::MAX_LEVEL)?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        b[8..24].copy_from_slice(&self.learned.to_le_bytes());
        for (k, s) in self.set.iter().enumerate() {
            b[24 + k] = s.unwrap_or(u8::MAX);
        }
        if let Some((k, remaining)) = self.pending {
            b[44] = 1;
            b[45] = k;
            b[46..48].copy_from_slice(&remaining.to_le_bytes());
        }
        for (k, r) in self.recasts.iter().enumerate() {
            b[48 + k * 2..50 + k * 2].copy_from_slice(&r.to_le_bytes());
        }
        b[88] = u8::from(self.chain) | u8::from(self.burst) << 1;
        b[90..92].copy_from_slice(&self.chain_recast.to_le_bytes());
        b[92..94].copy_from_slice(&self.burst_recast.to_le_bytes());
        b[94..96].copy_from_slice(&self.azure.to_le_bytes());
        b[96..100].copy_from_slice(&self.azure_recast.to_le_bytes());
        b[100] = self.artifacts;
        for (k, r) in self.buffs.iter().enumerate() {
            b[buff_offset(k)..buff_offset(k) + 2].copy_from_slice(&r.to_le_bytes());
        }
        if let Some((d, t, r)) = self.down {
            b[116] = d.code();
            b[118..122].copy_from_slice(&t.to_le_bytes());
            b[122..124].copy_from_slice(&r.to_le_bytes());
        }
        b[128..133].copy_from_slice(&self.merits);
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Blue Magic record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid Blue Magic record header".into());
        }
        let out = Self {
            learned: u128::from_le_bytes(b[8..24].try_into().unwrap()),
            set: std::array::from_fn(|k| (b[24 + k] != u8::MAX).then_some(b[24 + k])),
            pending: (b[44] == 1)
                .then(|| (b[45], u16::from_le_bytes(b[46..48].try_into().unwrap()))),
            recasts: std::array::from_fn(|k| {
                u16::from_le_bytes(b[48 + k * 2..50 + k * 2].try_into().unwrap())
            }),
            chain: b[88] & 1 != 0,
            burst: b[88] & 2 != 0,
            chain_recast: u16::from_le_bytes(b[90..92].try_into().unwrap()),
            burst_recast: u16::from_le_bytes(b[92..94].try_into().unwrap()),
            azure: u16::from_le_bytes(b[94..96].try_into().unwrap()),
            azure_recast: u32::from_le_bytes(b[96..100].try_into().unwrap()),
            artifacts: b[100],
            buffs: std::array::from_fn(|k| {
                u16::from_le_bytes(b[buff_offset(k)..buff_offset(k) + 2].try_into().unwrap())
            }),
            down: match b[116] {
                0 => None,
                c => Some((
                    Down::decode(c).ok_or("Unknown Blue Magic debuff")?,
                    u32::from_le_bytes(b[118..122].try_into().unwrap()),
                    u16::from_le_bytes(b[122..124].try_into().unwrap()),
                )),
            },
            merits: b[128..133].try_into().unwrap(),
        };
        if out.encode()? != b {
            return Err("Noncanonical Blue Magic record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blue_set_caps_learning_order_and_codec() {
        assert_eq!((slots(1), points(1)), (4, 10));
        assert_eq!((slots(75), points(75)), (19, 55));
        let mut book = Book::default();
        assert_eq!(book.encode().unwrap(), [0; RECORD_SIZE]);
        let level1: Vec<u16> = BLUE_MAGIC
            .iter()
            .filter(|s| s.level == 1)
            .map(|s| s.native)
            .collect();
        assert!(!book.set_spell(level1[0], 75).unwrap(), "unlearned");
        for n in &level1 {
            assert!(book.learn(*n).unwrap());
        }
        assert!(!book.learn(level1[0]).unwrap());
        assert!(book.set_spell(level1[0], 1).unwrap());
        assert!(!book.set_spell(level1[0], 1).unwrap(), "already set");
        assert!(book.set_spell(level1[1], 1).unwrap());
        let bytes = book.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        // Venom Shell (42) is above level 1.
        book.learn(513).unwrap();
        assert!(!book.set_spell(513, 1).unwrap());
        assert!(book.unset_spell(level1[0]));
        assert_eq!(book.set_spells().collect::<Vec<_>>(), vec![level1[1]]);
        // Forged: a set spell that is not learned is refused.
        let mut bad = book.encode().unwrap();
        bad[8..24].fill(0);
        bad[8] = 0; // learned cleared entirely
        assert!(Book::decode(&bad).is_err());
    }
    #[test]
    fn blue_casting_pays_the_slot_recast_freezes_the_set_and_round_trips() {
        let mut book = Book::default();
        let foot = BLUE_MAGIC[0].native;
        book.learn(foot).unwrap();
        assert!(!book.begin(foot), "unset");
        assert!(book.set_spell(foot, 1).unwrap());
        assert!(book.begin(foot));
        assert!(!book.begin(foot), "busy");
        assert!(book.busy() && !book.unset_spell(foot), "frozen set");
        assert_eq!(book.recast(foot), recast_ticks(foot));
        let bytes = book.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        for _ in 0..casting_ticks(foot) {
            assert!(book.take_ready().is_none());
            book.tick();
        }
        assert_eq!(book.take_ready(), Some(foot));
        assert!(book.pending().is_none());
        // Forged recast above the spell's own recast is refused.
        let mut bad = book.encode().unwrap();
        bad[48..50].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        while book.busy() {
            book.tick();
        }
        assert!(book.unset_spell(foot));
    }
    #[test]
    fn blue_abilities_arm_once_empower_once_and_round_trip() {
        let mut book = Book::default();
        assert!(book.use_ability(Ability::ChainAffinity));
        assert!(!book.use_ability(Ability::ChainAffinity), "armed/recasting");
        assert!(book.use_ability(Ability::BurstAffinity));
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        assert_eq!(book.empower(true, false), 150);
        assert_eq!(book.empower(true, false), 100, "consumed");
        assert!(book.use_ability(Ability::AzureLore));
        assert_eq!(book.empower(false, true), 300);
        assert_eq!(book.empower(false, true), 200);
        book.knocked_out();
        assert_eq!(book.empower(true, true), 100);
        assert!(book.azure_recast() > 0);
        let mut bad = book.encode().unwrap();
        bad[88] = 1; // armed Chain without its recast is still valid here...
        bad[90..92].fill(0); // ...but not without a paid recast.
        assert!(Book::decode(&bad).is_err());
    }
    #[test]
    fn blue_set_fits_down_after_a_level_drop() {
        let mut book = Book::default();
        for s in BLUE_MAGIC.iter().filter(|s| s.level <= 42) {
            book.learn(s.native).unwrap();
        }
        assert!(book.set_spell(513, 42).unwrap());
        for s in BLUE_MAGIC.iter().filter(|s| s.level <= 10) {
            let _ = book.set_spell(s.native, 42).unwrap();
        }
        book.validate(42).unwrap();
        book.fit(10);
        book.validate(10).unwrap();
        assert!(!book.is_set(513), "Venom Shell exceeds level 10");
    }
}
