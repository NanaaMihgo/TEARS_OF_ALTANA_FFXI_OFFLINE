//! Dancer Waltz consumers. Dancer stays gated: ordinary jobs never reach
//! these paths. Waltzes spend TP, share one recast and heal the caster
//! through the shared player heal (party targets are not yet consumed).
use super::*;

impl Authority {
    /// Policy for the Dancer consumers; set before creation/restore.
    pub fn with_dancer_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Dancer before creation or restore".into());
        }
        self.state.dancer_available = available;
        Ok(self)
    }
    /// A Waltz: the policy, a Dancer at its level, alive and able to
    /// act, enough TP and a clear Waltz recast. TP and recast are paid
    /// together; refusals pay nothing.
    pub(super) fn use_waltz(&mut self, waltz: crate::dancer::Waltz) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseWaltz(waltz), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.dancer_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) < waltz.level()
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.dancer_state.waltz_recast() > 0
            || s.tactical.amount() < s.dancer_state.tp_cost(waltz.tp())
        {
            return false;
        }
        let tp = s.dancer_state.tp_cost(waltz.tp());
        if !s.tactical.spend(tp) && tp > 0 || !s.dancer_state.pay_waltz() {
            return false;
        }
        let before = s.health.hp;
        let more = s.gear(crate::gear_mods::Mod::WaltzPotency).clamp(0, 50) as u16;
        let potency = crate::job_traits_extra::scale_up(waltz.potency(), more);
        let double = s
            .job_kit
            .end(0, crate::job_kit::Effect::Contradance)
            .is_some();
        let potency = potency * (1 + u16::from(double));
        if s.player_heal(potency) {
            if let Some(r) = s.practice.as_mut() {
                r.player_hp = s.health.hp;
            }
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::WaltzHealed {
                waltz: waltz.code(),
                amount: s.health.hp - before,
            },
        );
        true
    }
}

pub(super) fn tick(s: &mut State) {
    if s.health.hp == 0 {
        s.dancer_state.knocked_out();
    }
    if s.dancer_state
        .step()
        .is_some_and(|m| s.combat_target() != Some(m.target))
    {
        s.dancer_state.clear_step();
    }
    s.dancer_state.tick();
}

impl Authority {
    /// A Step on the engaged target in melee reach: the policy, a main
    /// Dancer at its level, alive and able to act, 100 TP and a clear Step
    /// recast. One shared hit-rate draw decides whether it lands; TP and the
    /// recast are paid either way (authored).
    pub(super) fn use_step(&mut self, step: crate::dancer::Step) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseStep(step), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        let Some(round) = s.practice.filter(|r| r.active()) else {
            return false;
        };
        if !s.dancer_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) < step.level()
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.dancer_state.step_recast() > 0
            || s.tactical.amount() < s.dancer_state.tp_cost(crate::dancer::STEP_TP)
            || !ranged_reachable(s, 6.)
        {
            return false;
        }
        let id = round.opponent.npc_id();
        // Step Accuracy merit (authored +3 hit rate per rank, capped 95).
        // Two points of the worn gear's accuracy are a percent, as in a swing.
        let more = s.gear(crate::gear_mods::Mod::StepAccuracy).clamp(0, 100) as u8 / 2;
        let rate = crate::physical::player_hit_rate(s, round)
            .saturating_add(more)
            .saturating_add(s.dancer_state.step_accuracy())
            .min(95);
        let landed = s.tactical.skills.roll(rate);
        let tp = s.dancer_state.tp_cost(crate::dancer::STEP_TP);
        if tp > 0 && !s.tactical.spend(tp) {
            return false;
        }
        let mut next = s.dancer_state;
        if landed {
            next.land_step(step, id);
            if s.job_kit.end(0, crate::job_kit::Effect::Presto).is_some() {
                next.presto();
            }
        } else if !next.miss_step() {
            return false;
        }
        s.dancer_state = next;
        enmity_action(s, id, 0);
        true
    }
}

impl Authority {
    /// A Flourish on the engaged target within 6 m: the policy, a Dancer
    /// at its level, alive and able to act, and a Finishing Move (spent
    /// either way). One shared draw against the shared resist threshold
    /// decides whether its status (Gravity or Stun) enters the shared
    /// control store.
    pub(super) fn use_flourish(&mut self, flourish: crate::dancer::Flourish) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseFlourish(flourish), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        let Some(round) = s.practice.filter(|r| r.active()) else {
            return false;
        };
        if !s.dancer_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) < flourish.level()
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.dancer_state.finishing_moves() < flourish.moves()
            || !ranged_reachable(s, 6.)
        {
            return false;
        }
        for _ in 0..flourish.moves() {
            if !s.dancer_state.spend_finishing_move() {
                return false;
            }
        }
        let id = round.opponent.npc_id();
        let status = match flourish {
            crate::dancer::Flourish::DesperateFlourish => crate::spellbook::Spell::Gravity,
            crate::dancer::Flourish::ViolentFlourish => crate::spellbook::Spell::Stun,
            // re788: Wild Flourish readies the target for a skillchain
            // (LandSandBoat's Chainbound: no status roll, nothing resisted).
            crate::dancer::Flourish::WildFlourish => {
                s.dancer_chainbound = Some((id, s.clock.ticks()));
                enmity_action(s, id, 0);
                s.battle.push(
                    s.clock.ticks(),
                    crate::battle::Kind::FlourishResolved {
                        flourish: flourish.code(),
                        opponent: round.opponent,
                        applied: true,
                    },
                );
                return true;
            }
        };
        let mut threshold = crate::control_magic::resist_threshold(
            crate::melee_skills::career_level(s.career),
            crate::melee_skills::foe_level(round),
        );
        if flourish == crate::dancer::Flourish::ViolentFlourish {
            threshold = (i32::from(threshold) + s.gear(crate::gear_mods::Mod::FlourishAccuracy))
                .clamp(5, 95) as _;
        }
        let divisor =
            crate::control_magic::resist_divisor(s.tactical.skills.percentile(), threshold);
        let applied = divisor > 0 && control_ops!(s).apply(id, status, u16::from(divisor));
        enmity_action(s, id, 0);
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::FlourishResolved {
                flourish: flourish.code(),
                opponent: round.opponent,
                applied,
            },
        );
        true
    }
}

impl Authority {
    /// Chocobo Jig: the policy, a Dancer at level 55, alive and able to
    /// act, and a clear Jig recast.
    pub(super) fn use_jig(&mut self) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseChocoboJig, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.dancer_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer)
                < crate::dancer::JIG_LEVEL
            || s.health.hp == 0
            || s.player_action_blocked()
        {
            return false;
        }
        let more = s.gear(crate::gear_mods::Mod::JigDuration).clamp(0, 50) as u16;
        s.dancer_state.use_jig_for(more)
    }
    /// Trance: the policy, a main Dancer, alive and able to act, and a clear
    /// shared two-hour special.
    pub(super) fn use_trance(&mut self) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseTrance, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.dancer_available
            || s.career.main() != Some(crate::jobs::Job::Dancer)
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.shared_special_recast() > 0
        {
            return false;
        }
        if !s.dancer_state.use_trance() {
            return false;
        }
        s.tactical
            .weapon_skill_return(100 * s.job_rank("trance_effect"));
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("You use Trance."),
        );
        true
    }
}

/// The active Drain Samba's percent of landed player melee returned as HP.
pub(super) fn drain_percent(s: &crate::dancer::State) -> u16 {
    s.samba().map_or(0, |samba| samba.drain_percent())
}
/// re788: the active Aspir Samba's percent of landed player melee returned
/// as MP.
pub(super) fn aspir_percent(s: &crate::dancer::State) -> u16 {
    s.samba().map_or(0, |samba| samba.aspir_percent())
}
/// re788: whether a Wild Flourish's Chainbound on `target` is ready for the
/// weapon skill landing now (2 s after it, within 10 s); a ready or expired
/// Chainbound is spent.
pub(super) fn take_chainbound(s: &mut State, target: u32) -> bool {
    let now = s.clock.ticks();
    match s.dancer_chainbound {
        Some((t, at)) if t == target && now >= at + crate::dancer::CHAINBOUND_DELAY => {
            s.dancer_chainbound = None;
            now < at + crate::dancer::CHAINBOUND_DURATION
        }
        Some((_, at)) if now >= at + crate::dancer::CHAINBOUND_DURATION => {
            s.dancer_chainbound = None;
            false
        }
        _ => false,
    }
}

impl Authority {
    /// A Samba: the policy, a Dancer at its level, alive and able to
    /// act, enough TP and a clear Samba recast; TP and recast paid together.
    pub(super) fn use_samba(&mut self, samba: crate::dancer::Samba) -> bool {
        if self
            .state
            .dancer_menu_blocker(Command::UseSamba(samba), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.dancer_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Dancer) < samba.level()
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.tactical.amount() < samba.tp()
        {
            return false;
        }
        let mut next = s.dancer_state;
        if !next.start_samba(samba) || !s.tactical.spend(samba.tp()) {
            return false;
        }
        s.dancer_state = next;
        // One samba at a time.
        s.job_kit.end(0, crate::job_kit::Effect::HasteSamba);
        true
    }
}

/// A used Dancer state requires the policy.
pub(super) fn validate_checkpoint(cp: &Checkpoint, available: bool) -> Result<(), String> {
    cp.dancer_state.validate()?;
    if cp.dancer_state.used() && !available {
        return Err("Saved Dancer state requires the Dancer policy; preserve save".into());
    }
    Ok(())
}

impl Authority {
    /// Spend one shared merit point on a Dancer row: main Dancer 75, the
    /// policy and the row/group caps; staged and atomic.
    pub(super) fn spend_dancer_merit(&mut self, m: crate::dancer::Merit) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.dancer_available
            || s.career.main() != Some(crate::jobs::Job::Dancer)
            || crate::melee_skills::career_level(s.career) < crate::dancer::MERIT_LEVEL
            || !s.dancer_state.merit_admits(m)
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut st = s.dancer_state;
        if pool.spend_point().is_err() || !st.add_merit(m) {
            return Ok(false);
        }
        st.validate()?;
        self.state.merits = pool;
        self.state.dancer_state = st;
        Ok(true)
    }
    pub(super) fn respec_dancer_merits(&mut self) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.dancer_available
            || s.career.main() != Some(crate::jobs::Job::Dancer)
            || s.dancer_state.merits_spent() == 0
            || s.dancer_state.samba().is_some()
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut st = s.dancer_state;
        let count = st.clear_merits();
        pool.refund_points(u32::from(count))?;
        st.validate()?;
        self.state.merits = pool;
        self.state.dancer_state = st;
        Ok(true)
    }
}

/// Authored Dancer Maat Violent Flourish damage (fixed; no Steps or
/// Finishing Moves are tracked).
pub const MAAT_VIOLENT_FLOURISH: u16 = 90;

/// Dancer Maat's requests: Violent Flourish on the player through the shared
/// player damage path; Trance only records its used bit (already set by the
/// controller). The shared loop logged the event.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    use crate::maat::Event;
    match event {
        Event::DancerFlourish => {}
        Event::Trance => {
            if s.maat.job() != Some(crate::jobs::Job::Dancer) {
                return Err("Trance lacks its Dancer Maat trial".into());
            }
            return Ok(true);
        }
        _ => return Ok(false),
    }
    if s.maat.job() != Some(crate::jobs::Job::Dancer) {
        return Err("Violent Flourish lacks its Dancer Maat trial".into());
    }
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == actor)
    else {
        return Ok(true);
    };
    hurt_player(s, MAAT_VIOLENT_FLOURISH);
    round.player_hp = s.health.hp;
    s.practice = Some(round);
    Ok(true)
}

impl State {
    /// Preview of `ClaimDancerArtifact` for the current round evidence.
    pub fn dancer_artifact_blocker(
        &self,
        piece: crate::artifact_chains::Piece,
    ) -> Option<&'static str> {
        let round = self.practice;
        if !self.dancer_available {
            return Some("This catalog lacks the Dancer policy");
        }
        // An owned hoop is saved ranged content (catalog and RSK1 rules).
        if piece == crate::artifact_chains::Piece::Weapon
            && (!self.ranged_available || !self.tactical.skills.ranged_enabled())
        {
            return Some("Starts by itself once you are out of combat");
        }
        crate::dancer_artifacts::blocker(self.career, self.inventory, self.dancer_state, piece)
            .or_else(|| {
                (self.moving || self.real_magic.cast().is_some())
                    .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                (self
                    .storage
                    .count(crate::dancer_artifacts::step(piece).item)
                    > 0)
                .then_some("This Dancer artifact is already stored")
            })
            .or_else(|| self.lifecycle_with_round(true, false, round))
            .or_else(|| {
                round
                    .is_some_and(|round| round.active())
                    .then_some("Finish the encounter first")
            })
            .or_else(|| {
                let area = self.area.as_deref()?;
                match self.bard_artifact_evidence_for_round(
                    area,
                    crate::dancer_artifacts::placement(piece),
                    round,
                ) {
                    Ok(live) => crate::dancer_artifacts::live_blocker(piece, live),
                    Err(reason) => Some(reason),
                }
            })
            .or_else(|| {
                self.area
                    .is_none()
                    .then_some("Visit the Dancer artifact location")
            })
    }
}
impl Authority {
    /// Claim an earned Dancer artifact; staged and atomic.
    pub(super) fn claim_dancer_artifact(
        &mut self,
        piece: crate::artifact_chains::Piece,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dancer_artifact_blocker(piece).is_some() {
            return Ok(false);
        }
        let Some(area) = self.state.area.clone() else {
            return Ok(false);
        };
        let round = self.state.practice;
        let Ok(live) = self.state.bard_artifact_evidence_for_round(
            &area,
            crate::dancer_artifacts::placement(piece),
            round,
        ) else {
            return Ok(false);
        };
        let mut next = self.state.clone();
        let Some(item) = crate::dancer_artifacts::claim(
            next.career,
            &mut next.inventory,
            &mut next.dancer_state,
            piece,
            live,
        )?
        else {
            return Ok(false);
        };
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: crate::dancer_artifacts::placement(piece).actor,
                item,
            },
        );
        self.state = next;
        Ok(true)
    }
}

impl State {
    /// Read-only menu preview shared with the paid Dancer command path.
    /// Only the small Dancer clock record is copied; no RNG or authority state is advanced.
    pub fn dancer_menu_blocker(&self, command: Command, moving: bool) -> Option<&'static str> {
        // A job ability is used on the run.
        let moving = moving && crate::ability_effects::used_ability(&command).is_none();
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        use crate::{dancer as d, jobs::Job};
        if let Command::ClaimDancerArtifact(piece) = command {
            return self.dancer_artifact_blocker(piece);
        }
        if !self.dancer_available {
            return Some("This catalog lacks the Dancer policy");
        }
        let level = crate::melee_skills::job_level(self.career, crate::jobs::Job::Dancer);
        // The SP abilities and the merits stay with the main job.
        let main_only = matches!(
            command,
            Command::UseTrance | Command::SpendDancerMerit(_) | Command::RespecDancerMerits
        );
        if level == 0 || main_only && self.career.main() != Some(Job::Dancer) {
            return Some(if main_only {
                "Dancer main job required"
            } else {
                "Dancer main or support job required"
            });
        }
        let mut clocks = self.dancer_state;
        let ready = match command {
            Command::SpendDancerMerit(m) => {
                !moving
                    && level >= d::MERIT_LEVEL
                    && self.merits.points() > 0
                    && clocks.add_merit(m)
            }
            Command::RespecDancerMerits => {
                !moving && clocks.merits_spent() > 0 && clocks.samba().is_none()
            }
            _ if self.health.hp == 0 || self.player_action_blocked() => {
                return Some("Cannot act in the current state")
            }
            Command::UseWaltz(_) if self.job_kit.active(crate::job_kit::Effect::SaberDance) => {
                return Some("Saber Dance allows no waltzes")
            }
            Command::UseSamba(_) if self.job_kit.active(crate::job_kit::Effect::FanDance) => {
                return Some("Fan Dance allows no sambas")
            }
            Command::UseWaltz(w) => {
                level >= w.level()
                    && self.tactical.amount() >= clocks.tp_cost(w.tp())
                    && clocks.pay_waltz()
            }
            Command::UseSamba(s) => {
                level >= s.level() && self.tactical.amount() >= s.tp() && clocks.start_samba(s)
            }
            Command::UseStep(s) => {
                level >= s.level()
                    && self.practice.is_some_and(|r| r.active())
                    && self.tactical.amount() >= clocks.tp_cost(d::STEP_TP)
                    && clocks.step_recast() == 0
                    && ranged_reachable(self, 6.)
            }
            Command::UseFlourish(f) => {
                level >= f.level()
                    && self.practice.is_some_and(|r| r.active())
                    && clocks.finishing_moves() > 0
                    && ranged_reachable(self, 6.)
            }
            Command::UseChocoboJig => level >= d::JIG_LEVEL && clocks.use_jig(),
            Command::UseTrance => self.shared_special_recast() == 0 && clocks.use_trance(),
            _ => return Some("Not a Dancer menu action"),
        };
        (!ready).then_some("Level, target, TP, recast or merit requirements are not met")
    }
}
