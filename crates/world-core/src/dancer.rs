//! Dancer Waltzes (`docs/DANCER_CENSUS.md`). Levels follow BG-Wiki's Dancer
//! ability list; TP costs, potencies and the shared Waltz recast are authored
//! offline policy, not certified values. Dancer stays gated.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waltz {
    CuringWaltz,
    DivineWaltz,
    CuringWaltzII,
    CuringWaltzIII,
    /// re788: Curing Waltz IV (LandSandBoat's `abilities` 193, DNC 70).
    CuringWaltzIV,
    /// Level 76-99: Divine Waltz II (LandSandBoat's `abilities` 262, DNC 78).
    DivineWaltzII,
    /// Level 76-99: Curing Waltz V (LandSandBoat's `abilities` 311, DNC 87).
    CuringWaltzV,
}
impl Waltz {
    pub const ALL: [Self; 7] = [
        Self::CuringWaltz,
        Self::DivineWaltz,
        Self::CuringWaltzII,
        Self::CuringWaltzIII,
        Self::CuringWaltzIV,
        Self::DivineWaltzII,
        Self::CuringWaltzV,
    ];
    pub fn code(self) -> u8 {
        self as u8 + 1
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b).checked_sub(1)?).copied()
    }
    pub fn level(self) -> u8 {
        match self {
            Self::CuringWaltz => 15,
            Self::DivineWaltz => 25,
            Self::CuringWaltzII => 30,
            Self::CuringWaltzIII => 45,
            Self::CuringWaltzIV => 70,
            Self::DivineWaltzII => 78,
            Self::CuringWaltzV => 87,
        }
    }
    /// The client's ability id (LandSandBoat's `abilities`).
    pub fn ability_id(self) -> u16 {
        match self {
            Self::CuringWaltz => 190,
            Self::DivineWaltz => 195,
            Self::CuringWaltzII => 191,
            Self::CuringWaltzIII => 192,
            Self::CuringWaltzIV => 193,
            Self::DivineWaltzII => 262,
            Self::CuringWaltzV => 311,
        }
    }
    /// Authored TP cost on the 0..3000 scale.
    pub fn tp(self) -> u16 {
        match self {
            Self::CuringWaltz => 200,
            Self::DivineWaltz => 400,
            Self::CuringWaltzII => 350,
            Self::CuringWaltzIII => 500,
            // re788: retail's 65% (650 on this scale).
            Self::CuringWaltzIV => 650,
            // LandSandBoat's 80% for both.
            Self::DivineWaltzII | Self::CuringWaltzV => 800,
        }
    }
    /// Authored self-heal potency. The tiers past 75 scale the engine's lower
    /// tier by LandSandBoat's rise in base (ENGINE-AUTHORED): Divine Waltz II
    /// 120 x 270/60, Curing Waltz V 450 x 600/450.
    pub fn potency(self) -> u16 {
        match self {
            Self::CuringWaltz => 80,
            Self::DivineWaltz => 120,
            Self::CuringWaltzII => 180,
            Self::CuringWaltzIII => 320,
            Self::CuringWaltzIV => 450,
            Self::DivineWaltzII => 540,
            Self::CuringWaltzV => 600,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::CuringWaltz => "Curing Waltz",
            Self::DivineWaltz => "Divine Waltz",
            Self::CuringWaltzII => "Curing Waltz II",
            Self::CuringWaltzIII => "Curing Waltz III",
            Self::CuringWaltzIV => "Curing Waltz IV",
            Self::DivineWaltzII => "Divine Waltz II",
            Self::CuringWaltzV => "Curing Waltz V",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Samba {
    DrainSamba,
    DrainSambaII,
    DrainSambaIII,
    /// re788: Aspir Samba II (LandSandBoat's `abilities` 188, DNC 60): the
    /// player's landed melee returns MP instead of HP.
    AspirSambaII,
}
impl Samba {
    pub const ALL: [Self; 4] = [
        Self::DrainSamba,
        Self::DrainSambaII,
        Self::DrainSambaIII,
        Self::AspirSambaII,
    ];
    pub fn code(self) -> u8 {
        self as u8 + 1
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b).checked_sub(1)?).copied()
    }
    /// Native leads: Drain Samba 5, II 35, III 65; Aspir Samba II 60.
    pub fn level(self) -> u8 {
        match self {
            Self::DrainSamba => 5,
            Self::DrainSambaII => 35,
            Self::DrainSambaIII => 65,
            Self::AspirSambaII => 60,
        }
    }
    /// The client's ability id (LandSandBoat's `abilities`).
    pub fn ability_id(self) -> u16 {
        match self {
            Self::DrainSamba => 184,
            Self::DrainSambaII => 185,
            Self::DrainSambaIII => 186,
            Self::AspirSambaII => 188,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DrainSamba => "Drain Samba",
            Self::DrainSambaII => "Drain Samba II",
            Self::DrainSambaIII => "Drain Samba III",
            Self::AspirSambaII => "Aspir Samba II",
        }
    }
    /// Authored TP cost and drain percent of landed melee damage.
    pub fn tp(self) -> u16 {
        match self {
            Self::DrainSamba => 100,
            Self::DrainSambaII => 250,
            Self::DrainSambaIII => 400,
            // re788: retail's 25% (250 on this scale).
            Self::AspirSambaII => 250,
        }
    }
    /// Percent of landed melee damage returned as HP (Drain Sambas).
    pub fn drain_percent(self) -> u16 {
        match self {
            Self::DrainSamba => 10,
            Self::DrainSambaII => 15,
            Self::DrainSambaIII => 20,
            Self::AspirSambaII => 0,
        }
    }
    /// re788: percent of landed melee damage returned as MP (authored).
    pub fn aspir_percent(self) -> u16 {
        match self {
            Self::AspirSambaII => 10,
            _ => 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Quickstep,
    BoxStep,
}
impl Step {
    pub const ALL: [Self; 2] = [Self::Quickstep, Self::BoxStep];
    pub fn code(self) -> u8 {
        self as u8 + 1
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b).checked_sub(1)?).copied()
    }
    /// Native leads: Quickstep 20, Box Step 30.
    pub fn level(self) -> u8 {
        match self {
            Self::Quickstep => 20,
            Self::BoxStep => 30,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flourish {
    DesperateFlourish,
    ViolentFlourish,
    /// re788: Wild Flourish (LandSandBoat's `abilities` 209, DNC 60): two
    /// Finishing Moves ready the target for a skillchain.
    WildFlourish,
}
impl Flourish {
    pub const ALL: [Self; 3] = [
        Self::DesperateFlourish,
        Self::ViolentFlourish,
        Self::WildFlourish,
    ];
    pub fn code(self) -> u8 {
        self as u8 + 1
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b).checked_sub(1)?).copied()
    }
    /// Native leads: Desperate 30, Violent 45; Wild 60.
    pub fn level(self) -> u8 {
        match self {
            Self::DesperateFlourish => 30,
            Self::ViolentFlourish => 45,
            Self::WildFlourish => 60,
        }
    }
    /// Finishing Moves a use spends (LandSandBoat: Wild Flourish two).
    pub fn moves(self) -> u8 {
        match self {
            Self::WildFlourish => 2,
            _ => 1,
        }
    }
    /// The client's ability id (LandSandBoat's `abilities`).
    pub fn ability_id(self) -> u16 {
        match self {
            Self::DesperateFlourish => 205,
            Self::ViolentFlourish => 207,
            Self::WildFlourish => 209,
        }
    }
}

/// Authored Step rules: 100 TP, 5 s shared recast, 60 s on the target, a
/// stack of up to 5 levels (each -5 evasion or -5% defense), and one
/// Finishing Move per landed Step (up to 5).
pub const STEP_TP: u16 = 100;
pub const STEP_RECAST: u16 = 5 * 60;
pub const STEP_DURATION: u16 = 60 * 60;
pub const STEP_MAX_LEVEL: u8 = 5;
pub const MAX_FINISHING_MOVES: u8 = 5;

/// re788: Wild Flourish's Chainbound (LandSandBoat: 10 s, and the next
/// weapon skill closes it only after 2 s), in ticks.
pub const CHAINBOUND_DURATION: u64 = 10 * 60;
pub const CHAINBOUND_DELAY: u64 = 2 * 60;

/// Authored Samba duration and shared recast (ticks).
pub const SAMBA_DURATION: u16 = 120 * 60;
pub const SAMBA_RECAST: u16 = 60 * 60;

/// Authored shared Waltz recast (ticks).
pub const WALTZ_RECAST: u16 = 10 * 60;
pub const RECORD_SIZE: usize = 40;
/// Dancer job merits (gated). Categories follow BG-Wiki's Merit Points page;
/// magnitudes are authored: Group 1 (row cap 5): Step Accuracy +3 hit rate
/// per rank. Group 2 (row cap 5, total 5): Saber Dance +5% Samba duration,
/// Fan Dance −5% Waltz recast per rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merit {
    StepAccuracy,
    SaberDance,
    FanDance,
}
impl Merit {
    pub const ALL: [Self; 3] = [Self::StepAccuracy, Self::SaberDance, Self::FanDance];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap()
    }
    pub fn decode(b: u8) -> Option<Self> {
        Self::ALL.get(usize::from(b)).copied()
    }
    pub fn group(self) -> u8 {
        if self == Self::StepAccuracy {
            1
        } else {
            2
        }
    }
}
pub const MERIT_ROW_CAP: u8 = 5;
pub const MERIT_GROUP2_CAP: u8 = 5;
pub const MERIT_LEVEL: u8 = 75;
/// The longest Samba (Saber Dance at five ranks).
pub const MAX_SAMBA_DURATION: u16 = SAMBA_DURATION + SAMBA_DURATION / 4;
/// Authored Chocobo Jig: level 55, +25% movement for 120 s, 60 s recast.
pub const JIG_LEVEL: u8 = 55;
pub const JIG_DURATION: u16 = 120 * 60;
pub const JIG_RECAST: u16 = 60 * 60;
pub const JIG_STRIDE: f32 = 1.25;
/// Authored Trance: a 60 s window on the shared two-hour special recast.
pub const TRANCE_WINDOW: u16 = 60 * 60;
pub const TRANCE_RECAST: u32 = 2 * 60 * 60 * 60;
const MAGIC: &[u8; 8] = b"FFXIDNC1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepMark {
    pub step: Step,
    pub target: u32,
    pub level: u8,
    pub remaining: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    waltz_recast: u16,
    samba: Option<(Samba, u16)>,
    samba_recast: u16,
    step: Option<StepMark>,
    step_recast: u16,
    finishing_moves: u8,
    trance: u16,
    trance_recast: u32,
    jig: u16,
    jig_recast: u16,
    /// Allocated merit ranks, one byte per `Merit`.
    merits: [u8; 3],
    /// Claimed Dancer artifact pieces (bit = `Piece as u8`).
    artifacts: u8,
}
impl State {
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
            && (m.group() == 1
                || self.merit(Merit::SaberDance) + self.merit(Merit::FanDance) < MERIT_GROUP2_CAP)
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
        self.merits = [0; 3];
        n
    }
    /// Step Accuracy hit-rate bonus (percentage points).
    pub fn step_accuracy(&self) -> u8 {
        3 * self.merit(Merit::StepAccuracy)
    }
    pub fn waltz_recast(&self) -> u16 {
        self.waltz_recast
    }
    pub fn pay_waltz(&mut self) -> bool {
        if self.waltz_recast > 0 {
            return false;
        }
        self.waltz_recast =
            WALTZ_RECAST - WALTZ_RECAST / 20 * u16::from(self.merit(Merit::FanDance));
        true
    }
    pub fn step(&self) -> Option<StepMark> {
        self.step
    }
    pub fn finishing_moves(&self) -> u8 {
        self.finishing_moves
    }
    pub fn samba_recast(&self) -> u16 {
        self.samba_recast
    }
    pub fn jig_recast(&self) -> u16 {
        self.jig_recast
    }
    pub fn step_recast(&self) -> u16 {
        self.step_recast
    }
    /// A landed Step on `target`: the same Step on the same target stacks a
    /// level; any other replaces it. Grants one Finishing Move.
    pub fn land_step(&mut self, step: Step, target: u32) -> bool {
        if self.step_recast > 0 || target == 0 {
            return false;
        }
        let level = match self.step {
            Some(m) if m.step == step && m.target == target => (m.level + 1).min(STEP_MAX_LEVEL),
            _ => 1,
        };
        self.step = Some(StepMark {
            step,
            target,
            level,
            remaining: STEP_DURATION,
        });
        self.step_recast = STEP_RECAST;
        self.finishing_moves = (self.finishing_moves + 1).min(MAX_FINISHING_MOVES);
        true
    }
    /// Presto on the step just landed: four more levels of its daze and five
    /// Finishing Moves in all.
    pub(crate) fn presto(&mut self) {
        if let Some(m) = &mut self.step {
            m.level = (m.level + 4).min(STEP_MAX_LEVEL);
        }
        self.finishing_moves = (self.finishing_moves + 4).min(MAX_FINISHING_MOVES);
    }
    /// Evasion reduction and defense-down percent this Dancer's Step puts on
    /// `target`.
    pub fn step_penalty(&self, target: u32) -> (u16, u16) {
        match self.step {
            Some(m) if m.target == target => {
                let n = 5 * u16::from(m.level);
                match m.step {
                    Step::Quickstep => (n, 0),
                    Step::BoxStep => (0, n),
                }
            }
            _ => (0, 0),
        }
    }
    /// Ticks left of the running jig, samba and Trance.
    pub fn jig_remaining(&self) -> u16 {
        self.jig
    }
    pub fn samba_remaining(&self) -> u16 {
        self.samba.map_or(0, |(_, t)| t)
    }
    pub fn trance_remaining(&self) -> u16 {
        self.trance
    }
    pub fn jig_active(&self) -> bool {
        self.jig > 0
    }
    pub fn use_jig(&mut self) -> bool {
        self.use_jig_for(0)
    }
    /// A jig `more` percent longer (worn gear, 50 at most).
    pub fn use_jig_for(&mut self, more: u16) -> bool {
        if self.jig_recast > 0 {
            return false;
        }
        self.jig = JIG_DURATION / 100 * (100 + more.min(50));
        self.jig_recast = JIG_RECAST;
        true
    }
    /// Job point types' longer sambas and jigs (`ability_wait::hold`).
    pub(crate) fn hold(&mut self, samba: u32, jig: u32, now: u64) {
        if let Some((_, left)) = &mut self.samba {
            crate::ability_wait::hold(left, SAMBA_DURATION.into(), samba, now);
        }
        crate::ability_wait::hold(&mut self.jig, JIG_DURATION.into(), jig, now);
    }
    pub fn trance_active(&self) -> bool {
        self.trance > 0
    }
    pub fn trance_recast(&self) -> u32 {
        self.trance_recast
    }
    /// Open Trance; the caller checks the shared special recast.
    pub fn use_trance(&mut self) -> bool {
        if self.trance_recast > 0 {
            return false;
        }
        self.trance = TRANCE_WINDOW;
        self.trance_recast = TRANCE_RECAST;
        true
    }
    /// TP actually charged for an ability cost under Trance (none).
    pub fn tp_cost(&self, tp: u16) -> u16 {
        if self.trance > 0 {
            0
        } else {
            tp
        }
    }
    /// The later dances (`crate::job_kit`) share the recasts kept here.
    pub(crate) fn dance_haste_samba(&mut self) {
        self.samba = None;
        self.samba_recast = SAMBA_RECAST;
    }
    pub(crate) fn end_samba(&mut self) {
        self.samba = None;
    }
    pub(crate) fn dance_waltz(&mut self, ticks: u16) {
        self.waltz_recast = ticks.min(WALTZ_RECAST);
    }
    pub(crate) fn dance_jig(&mut self, ticks: u16) {
        self.jig = 0;
        self.jig_recast = ticks.min(JIG_RECAST);
    }
    pub(crate) fn dance_step(&mut self, landed: bool) {
        self.step_recast = STEP_RECAST;
        self.add_finishing_moves(u8::from(landed));
    }
    pub(crate) fn add_finishing_moves(&mut self, n: u8) {
        self.finishing_moves = (self.finishing_moves + n).min(MAX_FINISHING_MOVES);
    }
    pub(crate) fn take_finishing_moves(&mut self, n: u8) -> u8 {
        let n = n.min(self.finishing_moves);
        self.finishing_moves -= n;
        n
    }
    /// Spend one Finishing Move; `false` when none remain.
    pub fn spend_finishing_move(&mut self) -> bool {
        if self.finishing_moves == 0 {
            return false;
        }
        self.finishing_moves -= 1;
        true
    }
    /// A missed Step pays its recast without a mark or Finishing Move.
    pub fn miss_step(&mut self) -> bool {
        if self.step_recast > 0 {
            return false;
        }
        self.step_recast = STEP_RECAST;
        true
    }
    /// The Step's target left the fight: its mark ends.
    pub fn clear_step(&mut self) {
        self.step = None;
    }
    pub fn samba(&self) -> Option<Samba> {
        self.samba.map(|(s, _)| s)
    }
    /// Start a Samba (replacing any active one); `false` while recasting.
    pub fn start_samba(&mut self, samba: Samba) -> bool {
        if self.samba_recast > 0 {
            return false;
        }
        self.samba = Some((
            samba,
            SAMBA_DURATION + SAMBA_DURATION / 20 * u16::from(self.merit(Merit::SaberDance)),
        ));
        self.samba_recast = SAMBA_RECAST;
        true
    }
    /// KO ends the Samba; its recast stays.
    pub fn knocked_out(&mut self) {
        self.samba = None;
        self.finishing_moves = 0;
        self.trance = 0;
        self.jig = 0;
    }
    pub fn tick(&mut self) {
        self.waltz_recast = self.waltz_recast.saturating_sub(1);
        self.samba_recast = self.samba_recast.saturating_sub(1);
        self.step_recast = self.step_recast.saturating_sub(1);
        self.trance = self.trance.saturating_sub(1);
        self.jig = self.jig.saturating_sub(1);
        self.jig_recast = self.jig_recast.saturating_sub(1);
        self.trance_recast = self.trance_recast.saturating_sub(1);
        if let Some(m) = &mut self.step {
            m.remaining -= 1;
            if m.remaining == 0 {
                self.step = None;
            }
        }
        if let Some((_, r)) = &mut self.samba {
            *r -= 1;
            if *r == 0 {
                self.samba = None;
            }
        }
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(&mut self.trance_recast, TRANCE_RECAST, less);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for n in [
            &mut self.waltz_recast,
            &mut self.samba_recast,
            &mut self.step_recast,
        ] {
            crate::ability_wait::cut(n, extra);
        }
        if self.jig == 0 {
            crate::ability_wait::cut(&mut self.jig_recast, extra);
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.waltz_recast > WALTZ_RECAST
            || self.samba_recast > SAMBA_RECAST
            || self
                .samba
                .is_some_and(|(_, r)| r == 0 || r > MAX_SAMBA_DURATION)
            || self.step_recast > STEP_RECAST
            || self.merits.iter().any(|r| *r > MERIT_ROW_CAP)
            || self.merit(Merit::SaberDance) + self.merit(Merit::FanDance) > MERIT_GROUP2_CAP
            || self.artifacts & !0b0111_1110 != 0
            || self.finishing_moves > MAX_FINISHING_MOVES
            || self.trance > TRANCE_WINDOW
            || self.trance_recast > TRANCE_RECAST
            || self.trance > 0 && self.trance_recast == 0
            || self.jig > JIG_DURATION / 2 * 3
            || self.jig_recast > JIG_RECAST
            || self.jig > 0 && self.jig_recast == 0
            || self.step.is_some_and(|m| {
                m.target == 0
                    || !(1..=STEP_MAX_LEVEL).contains(&m.level)
                    || m.remaining == 0
                    || m.remaining > STEP_DURATION
            })
        {
            return Err("Invalid Dancer state".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..8].copy_from_slice(MAGIC);
        b[8..10].copy_from_slice(&self.waltz_recast.to_le_bytes());
        if let Some((s, r)) = self.samba {
            b[10] = s.code();
            b[12..14].copy_from_slice(&r.to_le_bytes());
        }
        b[14..16].copy_from_slice(&self.samba_recast.to_le_bytes());
        if let Some(m) = self.step {
            b[16] = m.step.code();
            b[17] = m.level;
            b[18..22].copy_from_slice(&m.target.to_le_bytes());
            b[22..24].copy_from_slice(&m.remaining.to_le_bytes());
        }
        b[24..26].copy_from_slice(&self.step_recast.to_le_bytes());
        b[26] = self.finishing_moves;
        b[28..30].copy_from_slice(&self.trance.to_le_bytes());
        b[32..36].copy_from_slice(&self.trance_recast.to_le_bytes());
        b[30..32].copy_from_slice(&self.jig.to_le_bytes());
        b[36..38].copy_from_slice(&self.jig_recast.to_le_bytes());
        b[27] = self.merits[0];
        b[38] = self.merits[1];
        b[39] = self.merits[2];
        b[11] = self.artifacts;
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Dancer record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid Dancer record header".into());
        }
        let n = |at: usize| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let out = Self {
            waltz_recast: n(8),
            samba: match b[10] {
                0 => None,
                code => Some((Samba::decode(code).ok_or("Unknown Samba")?, n(12))),
            },
            samba_recast: n(14),
            step: match b[16] {
                0 => None,
                code => Some(StepMark {
                    step: Step::decode(code).ok_or("Unknown Step")?,
                    level: b[17],
                    target: u32::from_le_bytes(b[18..22].try_into().unwrap()),
                    remaining: n(22),
                }),
            },
            step_recast: n(24),
            finishing_moves: b[26],
            trance: n(28),
            trance_recast: u32::from_le_bytes(b[32..36].try_into().unwrap()),
            jig: n(30),
            jig_recast: n(36),
            merits: [b[27], b[38], b[39]],
            artifacts: b[11],
        };
        if out.encode()? != b {
            return Err("Noncanonical Dancer record".into());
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
/// Dancer Subtle Blow trait, main Dancer only; consumed by the shared player
/// subtle blow. re788: the retail tiers (LandSandBoat's `traits`: 25/45/65,
/// +5/+10/+15; the engine had 5/25/45/65 at 5/10/15/20).
/// Above 75 the retail tier's own value (+20 at 86).
pub fn subtle_blow(c: crate::jobs::Career) -> u8 {
    let to_75 = main_tier(c, crate::jobs::Job::Dancer, &SUBTLE_BLOW_TIERS);
    if to_75 == 0 {
        return 0;
    }
    crate::post75_traits::retail_or(
        crate::post75_traits::id::SUBTLE_BLOW,
        crate::jobs::Job::Dancer,
        crate::melee_skills::career_level(c),
        to_75.into(),
    )
    .min(100) as u8
}
pub const SUBTLE_BLOW_TIERS: [(u8, u8); 3] = [(25, 5), (45, 10), (65, 15)];

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: Subtle Blow 15 -> the table's 20 at 86 (75 holds).
    #[test]
    fn subtle_blow_continues_above_seventy_five() {
        let dnc = |l| subtle_blow(crate::post75_traits::career_at(crate::jobs::Job::Dancer, l));
        assert_eq!([dnc(75), dnc(85), dnc(86), dnc(99)], [15, 15, 20, 20]);
    }
    #[test]
    fn waltz_table_and_recast_codec() {
        for w in Waltz::ALL {
            assert_eq!(Waltz::decode(w.code()), Some(w));
        }
        assert_eq!(Waltz::decode(0), None);
        let mut st = State::default();
        assert_eq!(st.encode().unwrap(), [0; RECORD_SIZE]);
        assert!(st.pay_waltz());
        assert!(!st.pay_waltz());
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        let mut bad = st.encode().unwrap();
        bad[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        assert!(st.start_samba(Samba::DrainSambaII));
        assert!(!st.start_samba(Samba::DrainSamba), "recast");
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        let mut bad = st.encode().unwrap();
        bad[10] = 9;
        assert!(State::decode(&bad).is_err());
        for _ in 0..SAMBA_DURATION {
            st.tick();
        }
        assert_eq!(st.samba(), None);
        // Steps stack on one target, grant Finishing Moves and round-trip.
        assert!(st.land_step(Step::Quickstep, 7));
        assert!(!st.land_step(Step::Quickstep, 7), "recast");
        for _ in 0..STEP_RECAST {
            st.tick();
        }
        assert!(st.land_step(Step::Quickstep, 7));
        assert_eq!(st.step_penalty(7), (10, 0));
        assert_eq!(st.step_penalty(8), (0, 0));
        assert_eq!(st.finishing_moves(), 2);
        assert_eq!(State::decode(&st.encode().unwrap()).unwrap(), st);
        let mut bad = st.encode().unwrap();
        bad[17] = 9;
        assert!(State::decode(&bad).is_err());
    }
}
