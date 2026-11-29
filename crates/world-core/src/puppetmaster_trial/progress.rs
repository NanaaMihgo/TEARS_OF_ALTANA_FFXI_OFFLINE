//! Independent trial progress. World admission, costs and cap publication remain
//! authoritative transactions outside this pure foundation.
pub const RECORD_SIZE: usize = 128;
pub const DEADLINE: u32 = 600 * 60;
pub const CONCESSION_PERCENT: u16 = 25;
pub fn identity() -> u64 {
    let mut b=b"PUP-progress128-v1:flags0:phase1:reason2:attempts4:elapsed8:engaged12:attempt-marker16:number20:scene24:population32:owner40:reserved-zero".to_vec();
    b.extend((RECORD_SIZE as u64).to_le_bytes());
    b.extend(DEADLINE.to_le_bytes());
    b.extend(CONCESSION_PERCENT.to_le_bytes());
    b.extend([
        Phase::Idle as u8,
        Phase::Invited as u8,
        Phase::Preparing as u8,
        Phase::Engaged as u8,
        Phase::Won as u8,
        Phase::Lost as u8,
        Reason::None as u8,
        Reason::Victory as u8,
        Reason::Defeat as u8,
        Reason::Timeout as u8,
        Reason::Withdraw as u8,
    ]);
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    let row=format!("progress deadline{}ticks concession-remainingHP{}percent explicitly-authored-within-qualified20-30percent no-numerical-owner-or-pet-HP-guess",DEADLINE,CONCESSION_PERCENT);
    if !super::acquisition::SOURCE.lines().any(|s| s == row) {
        return Err("PUP progress policy differs from source".into());
    }
    Progress::default().validate()
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle = 0,
    Invited,
    Preparing,
    Engaged,
    Won,
    Lost,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Reason {
    #[default]
    None = 0,
    Victory,
    Defeat,
    Timeout,
    Withdraw,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub number: u32,
    pub scene: u64,
    pub population: u64,
    pub owner: u32,
}
impl Attempt {
    pub fn validate(self) -> Result<(), String> {
        if self.number == 0
            || self.scene != super::ARENA_SCENE
            || self.population == 0
            || self.owner != super::MENTOR_ACTOR
        {
            return Err("Independent PUP trial attempt binding differs".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub player_alive: bool,
    pub owner_hp: u16,
    pub owner_max_hp: u16,
    pub valkeng_alive: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    accepted: bool,
    completed: bool,
    inside: bool,
    phase: Phase,
    reason: Reason,
    attempts: u32,
    elapsed: u32,
    engaged: u32,
    attempt: Option<Attempt>,
}
impl Progress {
    pub fn accepted(self) -> bool {
        self.accepted
    }
    pub fn completed(self) -> bool {
        self.completed
    }
    pub fn inside(self) -> bool {
        self.inside
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn reason(self) -> Reason {
        self.reason
    }
    pub fn attempts(self) -> u32 {
        self.attempts
    }
    pub fn elapsed(self) -> u32 {
        self.elapsed
    }
    pub fn engaged_ticks(self) -> u32 {
        self.engaged
    }
    pub fn attempt(self) -> Option<Attempt> {
        self.attempt
    }
    pub fn running(self) -> bool {
        self.inside && matches!(self.phase, Phase::Preparing | Phase::Engaged)
    }
    /// Eligibility is a domain primitive. It never stands in for the future
    /// authority's actual quest, main-job, inventory or geometry checks.
    pub fn accept(&mut self, eligible: bool) -> bool {
        if !eligible || self.accepted || *self != Self::default() {
            return false;
        }
        self.accepted = true;
        true
    }
    pub fn invite(&mut self, eligible: bool) -> bool {
        if !eligible
            || !self.accepted
            || self.inside
            || matches!(self.phase, Phase::Invited | Phase::Won)
        {
            return false;
        }
        self.phase = Phase::Invited;
        self.reason = Reason::None;
        self.elapsed = 0;
        self.engaged = 0;
        self.attempt = None;
        true
    }
    pub fn admit(&mut self, stamp: Attempt) -> Result<bool, String> {
        self.validate()?;
        stamp.validate()?;
        if self.phase != Phase::Invited || self.inside {
            return Ok(false);
        }
        let next = self
            .attempts
            .checked_add(1)
            .ok_or("PUP trial attempt count exhausted")?;
        if stamp.number != next {
            return Err("PUP trial attempt is not monotonic".into());
        }
        self.attempts = next;
        self.phase = Phase::Preparing;
        self.reason = Reason::None;
        self.inside = true;
        self.elapsed = 0;
        self.engaged = 0;
        self.attempt = Some(stamp);
        Ok(true)
    }
    pub fn engage(&mut self) -> bool {
        if !self.inside || self.phase != Phase::Preparing {
            return false;
        }
        self.phase = Phase::Engaged;
        true
    }
    fn lose(&mut self, reason: Reason) -> bool {
        if !self.running() {
            return false;
        }
        self.phase = Phase::Lost;
        self.reason = reason;
        true
    }
    /// Player death wins a simultaneous concession. Valkeng defeat alone never
    /// wins. The selected25% owner concession is explicitly authored.
    pub fn observe(&mut self, outcome: Outcome) -> bool {
        if !self.running() {
            return false;
        }
        if !outcome.player_alive {
            return self.lose(Reason::Defeat);
        }
        if outcome.owner_max_hp == 0 || outcome.owner_hp > outcome.owner_max_hp {
            return false;
        }
        if self.phase == Phase::Engaged
            && u32::from(outcome.owner_hp) * 100
                <= u32::from(outcome.owner_max_hp) * u32::from(CONCESSION_PERCENT)
        {
            self.phase = Phase::Won;
            self.reason = Reason::Victory;
            return true;
        }
        false
    }
    /// Exactly one accepted simulation tick, never wall-clock catch-up. Host
    /// calls this before that tick's action outcomes; timeout then stays final.
    pub fn tick(&mut self, player_alive: bool) -> bool {
        if !self.running() {
            return false;
        }
        if !player_alive {
            return self.lose(Reason::Defeat);
        }
        self.elapsed += 1;
        if self.phase == Phase::Engaged {
            self.engaged += 1;
        }
        if self.elapsed == DEADLINE {
            return self.lose(Reason::Timeout);
        }
        false
    }
    pub fn withdraw(&mut self) -> bool {
        self.lose(Reason::Withdraw)
    }
    /// Only the future checked return transaction may publish this transition.
    pub fn leave(&mut self) -> bool {
        if !self.inside || !matches!(self.phase, Phase::Won | Phase::Lost) {
            return false;
        }
        self.inside = false;
        true
    }
    /// True means an actual report was accepted, including a no-reward replay.
    /// Parent reads completed() first, then atomically publishes any first cap.
    pub fn report(&mut self) -> bool {
        if self.phase != Phase::Won || self.inside {
            return false;
        }
        self.completed = true;
        self.phase = Phase::Idle;
        self.reason = Reason::None;
        self.elapsed = 0;
        self.engaged = 0;
        self.attempt = None;
        true
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.accepted {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unaccepted PUP trial progress".into())
            };
        }
        if self.elapsed > DEADLINE || self.engaged > self.elapsed {
            return Err("PUP trial clocks exceed bounds".into());
        }
        if matches!(self.phase, Phase::Idle | Phase::Invited) {
            if self.inside
                || self.reason != Reason::None
                || self.attempt.is_some()
                || self.elapsed != 0
                || self.engaged != 0
            {
                return Err("Dormant PUP trial retains an active attempt".into());
            }
        } else {
            let stamp = self.attempt.ok_or("Active PUP trial lacks its attempt")?;
            stamp.validate()?;
            if stamp.number != self.attempts || self.attempts == 0 {
                return Err("PUP trial attempt receipt differs".into());
            }
            match self.phase {
                Phase::Preparing
                    if self.inside
                        && self.reason == Reason::None
                        && self.engaged == 0
                        && self.elapsed < DEADLINE => {}
                Phase::Engaged
                    if self.inside && self.reason == Reason::None && self.elapsed < DEADLINE => {}
                Phase::Won if self.reason == Reason::Victory && self.elapsed < DEADLINE => {}
                Phase::Lost
                    if matches!(self.reason, Reason::Defeat | Reason::Withdraw)
                        && self.elapsed < DEADLINE
                        || self.reason == Reason::Timeout && self.elapsed == DEADLINE => {}
                _ => return Err("PUP trial phase/outcome differs".into()),
            }
        }
        if self.phase == Phase::Idle && !self.completed && self.attempts > 0
            || self.completed
                && self.attempts == 1
                && matches!(
                    self.phase,
                    Phase::Preparing | Phase::Engaged | Phase::Won | Phase::Lost
                )
        {
            return Err("Unreachable PUP completion/attempt phase".into());
        }
        if self.completed && self.attempts == 0 {
            return Err("PUP trial completion lacks an attempt".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        b[0] = u8::from(self.accepted)
            | (u8::from(self.completed) << 1)
            | (u8::from(self.inside) << 2);
        b[1] = self.phase as u8;
        b[2] = self.reason as u8;
        b[4..8].copy_from_slice(&self.attempts.to_le_bytes());
        b[8..12].copy_from_slice(&self.elapsed.to_le_bytes());
        b[12..16].copy_from_slice(&self.engaged.to_le_bytes());
        if let Some(a) = self.attempt {
            b[16] = 1;
            b[20..24].copy_from_slice(&a.number.to_le_bytes());
            b[24..32].copy_from_slice(&a.scene.to_le_bytes());
            b[32..40].copy_from_slice(&a.population.to_le_bytes());
            b[40..44].copy_from_slice(&a.owner.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE || b[0] & !7 != 0 {
            return Err("PUP trial progress extent/flags".into());
        }
        let u32at = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let u64at = |i| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let phase = match b[1] {
            0 => Phase::Idle,
            1 => Phase::Invited,
            2 => Phase::Preparing,
            3 => Phase::Engaged,
            4 => Phase::Won,
            5 => Phase::Lost,
            _ => return Err("PUP trial progress phase".into()),
        };
        let reason = match b[2] {
            0 => Reason::None,
            1 => Reason::Victory,
            2 => Reason::Defeat,
            3 => Reason::Timeout,
            4 => Reason::Withdraw,
            _ => return Err("PUP trial progress reason".into()),
        };
        let attempt = match b[16] {
            0 => None,
            1 => Some(Attempt {
                number: u32at(20),
                scene: u64at(24),
                population: u64at(32),
                owner: u32at(40),
            }),
            _ => return Err("PUP trial progress attempt marker".into()),
        };
        let f = Self {
            accepted: b[0] & 1 != 0,
            completed: b[0] & 2 != 0,
            inside: b[0] & 4 != 0,
            phase,
            reason,
            attempts: u32at(4),
            elapsed: u32at(8),
            engaged: u32at(12),
            attempt,
        };
        f.validate()?;
        if f.encode()?.as_slice() != b {
            return Err("Noncanonical PUP trial progress reserved bytes".into());
        }
        Ok(f)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stamp(number: u32) -> Attempt {
        Attempt {
            number,
            scene: super::super::ARENA_SCENE,
            population: 5,
            owner: super::super::MENTOR_ACTOR,
        }
    }
    fn admitted() -> Progress {
        let mut p = Progress::default();
        assert!(p.accept(true));
        assert!(p.invite(true));
        assert!(p.admit(stamp(1)).unwrap());
        p
    }
    #[test]
    fn independent_pup_trial_no_pet_only_win_or_dead_player_concession() {
        let mut p = admitted();
        p.engage();
        assert!(!p.observe(Outcome {
            player_alive: true,
            owner_hp: 1000,
            owner_max_hp: 1000,
            valkeng_alive: false
        }));
        assert!(p.observe(Outcome {
            player_alive: false,
            owner_hp: 0,
            owner_max_hp: 1000,
            valkeng_alive: false
        }));
        assert_eq!(p.phase(), Phase::Lost);
        assert_eq!(p.reason(), Reason::Defeat);
        assert!(!p.report());
        assert!(!p.completed());
    }
    #[test]
    fn independent_pup_trial_report_requires_checked_exit_and_retries_are_new_attempts() {
        let mut p = admitted();
        p.engage();
        assert!(p.observe(Outcome {
            player_alive: true,
            owner_hp: 250,
            owner_max_hp: 1000,
            valkeng_alive: true
        }));
        assert!(!p.report());
        assert!(p.inside());
        assert!(p.leave());
        assert!(p.report());
        assert!(p.completed());
        assert!(!p.report());
        assert!(p.invite(true));
        assert!(p.admit(stamp(2)).unwrap());
        assert_eq!(p.attempts(), 2);
        assert!(p.withdraw());
        assert!(p.leave());
        assert!(p.completed());
        assert_eq!(Progress::decode(&p.encode().unwrap()).unwrap(), p);
    }
    #[test]
    fn independent_pup_trial_saved_clock_timeout_and_binding_are_exact() {
        let mut p = admitted();
        p.engage();
        for _ in 0..100 {
            p.tick(true);
        }
        let mut q = Progress::decode(&p.encode().unwrap()).unwrap();
        for _ in 100..DEADLINE {
            assert_eq!(p.tick(true), q.tick(true));
        }
        assert_eq!(p, q);
        assert_eq!(p.reason(), Reason::Timeout);
        assert!(!p.observe(Outcome {
            player_alive: true,
            owner_hp: 0,
            owner_max_hp: 1000,
            valkeng_alive: false
        }));
        assert!(p.leave());
        assert!(p.invite(true));
        let before = p;
        let mut bad = stamp(2);
        bad.owner = crate::limit_break::stars::BEASTMASTER_MAAT;
        assert!(p.admit(bad).is_err());
        assert_eq!(p, before);
    }
    #[test]
    fn independent_pup_progress_zero_and_reserved_bytes_are_strict() {
        assert_eq!(Progress::default().encode().unwrap(), [0; 128]);
        let p = admitted();
        for i in [3, 17, 19, 44, 127] {
            let mut b = p.encode().unwrap();
            b[i] = 1;
            assert!(Progress::decode(&b).is_err());
        }
        let mut p = Progress::default();
        assert!(!p.accept(false));
        assert!(!p.invite(true));
        assert!(!p.admit(stamp(1)).unwrap());
    }
    #[test]
    fn independent_pup_progress_rejects_unreachable_first_attempt_completion() {
        let p = admitted();
        let mut cases = vec![p];
        let mut engaged = p;
        engaged.engage();
        cases.push(engaged);
        let mut won = engaged;
        won.observe(Outcome {
            player_alive: true,
            owner_hp: 250,
            owner_max_hp: 1000,
            valkeng_alive: true,
        });
        cases.push(won);
        let mut lost = engaged;
        lost.withdraw();
        cases.push(lost);
        for state in cases {
            let mut b = state.encode().unwrap();
            b[0] |= 2;
            assert!(Progress::decode(&b).is_err());
        }
        let impossible = Progress {
            accepted: true,
            attempts: 1,
            ..Progress::default()
        };
        assert!(impossible.validate().is_err());
        validate_definition().unwrap();
        assert_ne!(identity(), 0);
    }
}
