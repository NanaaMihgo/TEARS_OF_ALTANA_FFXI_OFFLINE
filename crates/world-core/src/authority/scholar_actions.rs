//! Scholar grimoire consumers. Scholar stays gated: ordinary jobs never reach
//! these paths. The active Arts scales the shared spell MP cost.
use super::*;

impl Authority {
    /// Policy for the Scholar consumers; set before creation/restore.
    pub fn with_scholar_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Scholar before creation or restore".into());
        }
        self.state.scholar_available = available;
        Ok(self)
    }
    /// Light or Dark Arts: the policy, a Scholar at the authored level,
    /// alive and able to act, and a clear recast.
    pub(super) fn use_arts(&mut self, arts: crate::scholar::Arts) -> bool {
        if self
            .state
            .scholar_menu_blocker(Command::UseArts(arts), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.scholar_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar)
                < crate::scholar::Arts::LEVEL
            || s.health.hp == 0
            || s.player_action_blocked()
        {
            return false;
        }
        let entered = s.scholar_state.enter(arts);
        if entered {
            scholar_kit_actions::arts_changed(s);
        }
        entered
    }
}

impl Authority {
    /// Arm Penury or Parsimony in its own Arts with a free charge.
    pub(super) fn use_stratagem(&mut self, st: crate::scholar::Stratagem) -> bool {
        if self
            .state
            .scholar_menu_blocker(Command::UseStratagem(st), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.scholar_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) == 0
            || s.health.hp == 0
            || s.player_action_blocked()
        {
            return false;
        }
        let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar);
        s.scholar_state.arm(st, level)
    }
}

/// The percent the worn gear cuts from the cast of a spell of the Arts the
/// player is in.
pub(super) fn gear_grimoire(s: &State, spell: crate::spellbook::Spell) -> i32 {
    use crate::scholar::{Arts, BLACK, WHITE};
    let native = spell as u16;
    let own = match s.scholar_state.arts() {
        Some(Arts::Light) => WHITE.contains(&native),
        Some(Arts::Dark) => BLACK.contains(&native),
        None => false,
    };
    if own {
        -s.gear(crate::gear_mods::Mod::GrimoireCast)
    } else {
        0
    }
}

/// An accepted cast consumes a matching armed Stratagem.
pub(super) fn consume(s: &mut State, native: u16) {
    if s.scholar_available
        && crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) > 0
    {
        s.scholar_state.consume(native);
    }
}
/// re788: a resolved cast spends a matching armed Rapture or Ebullience.
pub(super) fn consume_resolved(s: &mut State, native: u16) {
    if s.scholar_available
        && crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) > 0
    {
        s.scholar_state.consume_resolved(native);
    }
}
/// re788: the armed Rapture's or Ebullience's potency percent for a player
/// cast (Scholar with the policy; 100 otherwise).
pub(super) fn potency_percent(s: &State, native: u16, healing: bool) -> u16 {
    if !s.scholar_available
        || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) == 0
    {
        return 100;
    }
    s.scholar_state.potency_percent(native, healing)
}

impl Authority {
    /// re788: Modus Veritas on the engaged target's Helix: the policy, a
    /// Scholar at 65, alive and able to act, a clear recast and a Helix
    /// on that target it has not yet taken.
    pub(super) fn use_scholar_ability(&mut self, a: crate::scholar::Ability) -> bool {
        if self
            .state
            .scholar_menu_blocker(Command::UseScholarAbility(a), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }
        let s = &mut self.state;
        let Some(target) = s.combat_target() else {
            return false;
        };
        if !s.scholar_state.modus_veritas(target) {
            return false;
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("You use Modus Veritas."),
        );
        true
    }
}

/// The shared spell cost percent after the gated Arts (Scholar only);
/// `base` is the Conserve MP percent.
pub(super) fn cost_percent(s: &State, native: u16, base: u16) -> u16 {
    if !s.scholar_available
        || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) == 0
    {
        return base;
    }
    if let Some(spread) = scholar_kit_actions::cost_percent(s, native) {
        return (u32::from(base) * u32::from(spread) / 100) as u16;
    }
    (u32::from(base) * u32::from(s.scholar_state.cost_percent(native)) / 100) as u16
}

fn helix_blocked(s: &State) -> bool {
    s.health.hp == 0
        || s.moving
        || s.player.motion.airborne()
        || s.afflictions.silenced(0)
        || s.player_action_blocked()
}

impl Authority {
    /// A Helix on the engaged target: the policy, a Scholar at its
    /// level, an able caster, MP and a clear Helix recast; MP and recast are
    /// paid at begin.
    pub(super) fn cast_helix(&mut self, index: u8) -> Result<bool, String> {
        if self
            .state
            .scholar_menu_blocker(Command::CastHelix(index), self.movement != Vec2::ZERO)
            .is_some()
        {
            return Ok(false);
        }

        let s = &mut self.state;
        let Some(&(_, level, _)) = crate::scholar::HELIX.get(usize::from(index)) else {
            return Ok(false);
        };
        let career_level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar);
        let mp = crate::scholar::helix_mp_of(usize::from(index), career_level);
        if !s.scholar_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar) == 0
            || career_level < level
            || self.movement != Vec2::ZERO
            || helix_blocked(s)
            || s.magic.mana < mp
        {
            return Ok(false);
        }
        if !s.scholar_state.begin_helix(usize::from(index)) {
            return Ok(false);
        }
        s.magic.mana -= mp;
        self.meet_cast_target()?;
        Ok(true)
    }
}

impl Authority {
    /// Tabula Rasa: a main Scholar opens the authored window on the shared
    /// two-hour special recast.
    pub(super) fn use_tabula_rasa(&mut self) -> bool {
        if self
            .state
            .scholar_menu_blocker(Command::UseTabulaRasa, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.scholar_available
            || s.career.main() != Some(crate::jobs::Job::Scholar)
            || helix_blocked(s)
            || s.shared_special_recast() > 0
        {
            return false;
        }
        s.scholar_state.open_tabula();
        s.job_point_mana("tabula_rasa_effect", 2);
        true
    }
    /// Embrava (authored): under Tabula Rasa, Regen, Refresh and Haste on
    /// the caster through the shared support store, which keeps its own
    /// policy; refused without it (nothing is paid).
    pub(super) fn cast_embrava(&mut self) -> bool {
        if self
            .state
            .scholar_menu_blocker(Command::CastEmbrava, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        use crate::spellbook::Spell;
        let s = &mut self.state;
        if !s.scholar_available
            || s.career.main() != Some(crate::jobs::Job::Scholar)
            || crate::melee_skills::career_level(s.career) < crate::scholar::EMBRAVA_LEVEL
            || !s.scholar_state.tabula_active()
            || !s.real_magic.support_enabled()
            || self.movement != Vec2::ZERO
            || helix_blocked(s)
            || s.magic.mana < crate::scholar::EMBRAVA_MP
        {
            return false;
        }
        s.magic.mana -= crate::scholar::EMBRAVA_MP;
        for spell in [Spell::Regen, Spell::Refresh, Spell::Haste] {
            s.real_magic.effects.apply(0, spell);
        }
        true
    }
}

impl Authority {
    /// Spend one shared merit point on a Scholar row: main Scholar 75, the
    /// policy and the row cap; staged and atomic.
    pub(super) fn spend_scholar_merit(&mut self, m: crate::scholar::Merit) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.scholar_available
            || s.career.main() != Some(crate::jobs::Job::Scholar)
            || crate::melee_skills::career_level(s.career) < crate::scholar::MERIT_LEVEL
            || !s.scholar_state.merit_admits(m)
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut st = s.scholar_state;
        if pool.spend_point().is_err() || !st.add_merit(m) {
            return Ok(false);
        }
        st.validate()?;
        self.state.merits = pool;
        self.state.scholar_state = st;
        Ok(true)
    }
    pub(super) fn respec_scholar_merits(&mut self) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.scholar_available
            || s.career.main() != Some(crate::jobs::Job::Scholar)
            || s.scholar_state.merits_spent() == 0
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut st = s.scholar_state;
        let count = st.clear_merits();
        pool.refund_points(u32::from(count))?;
        st.validate()?;
        self.state.merits = pool;
        self.state.scholar_state = st;
        Ok(true)
    }
}

pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if s.health.hp == 0 {
        s.scholar_state.knocked_out();
    }
    if s.scholar_state.helix_pending().is_some() && helix_blocked(s) {
        let index = s.scholar_state.helix_pending().map(|(i, _)| usize::from(i));
        if s.scholar_state.interrupt_helix() {
            let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar);
            let mp = index.map_or(0, |i| crate::scholar::helix_mp_of(i, level));
            s.magic.owe(mp);
        }
    }
    if s.scholar_state
        .dot()
        .is_some_and(|d| s.combat_target() != Some(d.target))
    {
        s.scholar_state.clear_dot();
    }
    s.scholar_state.tick();
    if let Some(index) = s.scholar_state.take_ready_helix() {
        release_helix(s, index)?;
    }
    if let Some((target, per)) = s.scholar_state.dot_tick() {
        if let Some(mut round) = s
            .practice
            .filter(|r| r.active() && r.opponent.npc_id() == target)
        {
            let before = round.enemy_hp;
            round.enemy_hp = round.enemy_hp.saturating_sub(per);
            if round.enemy_hp == 0 {
                round.finish(crate::practice::Outcome::Won);
            }
            let amount = before - round.enemy_hp;
            store_control_round(s, round)?;
            if amount > 0 {
                enmity_damage(s, target, 0, amount);
            }
            s.battle.push(
                s.clock.ticks(),
                crate::battle::Kind::HelixHit {
                    native: 0,
                    amount,
                    dot: true,
                },
            );
            if round.outcome == crate::practice::Outcome::Won {
                s.scholar_state.clear_dot();
                award_victory(s)?;
            }
        }
    }
    Ok(())
}

/// The initial Helix hit on the engaged target within 20 m: one shared draw
/// against the threshold plus affinity, authored potency through
/// `elemental_spell`, then a 30 s DoT (per-tick damage divided the same way).
fn release_helix(s: &mut State, index: usize) -> Result<(), String> {
    let (native, _, element) = crate::scholar::HELIX[index];
    let Some(mut round) = s.practice.filter(|r| r.active()) else {
        return Ok(());
    };
    if !ranged_reachable(s, 20.) {
        return Ok(());
    }
    let id = round.opponent.npc_id();
    super::train_magic(s, native, Some(round));
    let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar);
    let bonus =
        super::blue_actions::affinity_accuracy(id, element) + s.scholar_state.helix_bonus().0;
    let landing = super::magic_landing(s, native, round, bonus, false);
    let divisor = super::magic_divisor(s, landing);
    s.spend_elemental_seal(native);
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let mut amount = 0;
    // Helix merit (authored +2% potency per rank).
    let potency = (u32::from(crate::scholar::helix_potency_of(index, level))
        * u32::from(100 + s.scholar_state.helix_bonus().1)
        / 100) as u16;
    // Kaustra: authored double Helix potency and per-tick damage.
    let factor = if index == crate::scholar::KAUSTRA {
        2
    } else {
        1
    };
    if divisor > 0 {
        let before = round.enemy_hp;
        let dealt = s.magic_damage_on(native, id, factor * potency, false);
        round.elemental_spell(dealt / u16::from(divisor));
        amount = before - round.enemy_hp;
        store_control_round(s, round)?;
        if amount > 0 {
            hurt_control_target(s, id, true);
            enmity_damage(s, id, 0, amount);
        }
        if round.active() {
            s.scholar_state.set_dot(crate::scholar::HelixDot {
                index: index as u8,
                target: id,
                per: (s.magic_damage_on(
                    native,
                    id,
                    factor * crate::scholar::helix_dot_of(index, level),
                    false,
                ) / u16::from(divisor))
                .max(1),
                remaining: crate::scholar::HELIX_DOT_DURATION,
            });
        }
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::HelixHit {
            native,
            amount,
            dot: false,
        },
    );
    if round.outcome == crate::practice::Outcome::Won {
        s.scholar_state.clear_dot();
        award_victory(s)?;
    }
    Ok(())
}

/// A used Scholar state requires the policy.
pub(super) fn validate_checkpoint(cp: &Checkpoint, available: bool) -> Result<(), String> {
    cp.scholar_state.validate()?;
    if cp.scholar_state.used() && !available {
        return Err("Saved Scholar state requires the Scholar policy; preserve save".into());
    }
    Ok(())
}

/// Authored Scholar Maat Helix damage (fixed; no Arts or Stratagems are
/// tracked).
pub const MAAT_HELIX: u16 = 110;

/// Scholar Maat's requests: a Helix on the player through the shared player
/// damage path (the controller already refused it under silence); Tabula
/// Rasa only records its used bit (already set by the controller). The
/// shared loop logged the event.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    use crate::maat::Event;
    match event {
        Event::ScholarHelix => {}
        Event::TabulaRasa => {
            if s.maat.job() != Some(crate::jobs::Job::Scholar) {
                return Err("Tabula Rasa lacks its Scholar Maat trial".into());
            }
            return Ok(true);
        }
        _ => return Ok(false),
    }
    if s.maat.job() != Some(crate::jobs::Job::Scholar) {
        return Err("Helix lacks its Scholar Maat trial".into());
    }
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == actor)
    else {
        return Ok(true);
    };
    hurt_player(s, MAAT_HELIX);
    round.player_hp = s.health.hp;
    s.practice = Some(round);
    Ok(true)
}

impl State {
    /// Preview of `ClaimScholarArtifact` for the current round evidence.
    pub fn scholar_artifact_blocker(
        &self,
        piece: crate::artifact_chains::Piece,
    ) -> Option<&'static str> {
        let round = self.practice;
        if !self.scholar_available {
            return Some("This catalog lacks the Scholar policy");
        }
        crate::scholar_artifacts::blocker(self.career, self.inventory, self.scholar_state, piece)
            .or_else(|| {
                (self.moving || self.real_magic.cast().is_some())
                    .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                crate::scholar_artifacts::step(piece)
                    .is_some_and(|row| self.storage.count(row.item) > 0)
                    .then_some("This Scholar artifact is already stored")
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
                    crate::scholar_artifacts::placement(piece),
                    round,
                ) {
                    Ok(live) => crate::scholar_artifacts::live_blocker(piece, live),
                    Err(reason) => Some(reason),
                }
            })
            .or_else(|| {
                self.area
                    .is_none()
                    .then_some("Visit the Scholar artifact location")
            })
    }
}
impl Authority {
    /// Claim an earned Scholar artifact; staged and atomic.
    pub(super) fn claim_scholar_artifact(
        &mut self,
        piece: crate::artifact_chains::Piece,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.scholar_artifact_blocker(piece).is_some() {
            return Ok(false);
        }
        let Some(area) = self.state.area.clone() else {
            return Ok(false);
        };
        let round = self.state.practice;
        let Ok(live) = self.state.bard_artifact_evidence_for_round(
            &area,
            crate::scholar_artifacts::placement(piece),
            round,
        ) else {
            return Ok(false);
        };
        let mut next = self.state.clone();
        let Some(item) = crate::scholar_artifacts::claim(
            next.career,
            &mut next.inventory,
            &mut next.scholar_state,
            piece,
            live,
        )?
        else {
            return Ok(false);
        };
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: crate::scholar_artifacts::placement(piece).actor,
                item,
            },
        );
        self.state = next;
        Ok(true)
    }
}

impl State {
    /// Read-only Arts, Stratagem and spell preview shared with command acceptance.
    pub fn scholar_menu_blocker(&self, command: Command, moving: bool) -> Option<&'static str> {
        // A job ability is used on the run.
        let moving = moving && crate::ability_effects::used_ability(&command).is_none();
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        use crate::{jobs::Job, scholar as s};
        if let Command::ClaimScholarArtifact(piece) = command {
            return self.scholar_artifact_blocker(piece);
        }
        if !self.scholar_available {
            return Some("This catalog lacks the Scholar policy");
        }
        let level = crate::melee_skills::job_level(self.career, crate::jobs::Job::Scholar);
        // The SP abilities and the merits stay with the main job.
        let main_only = matches!(
            command,
            Command::UseTabulaRasa
                | Command::CastEmbrava
                | Command::SpendScholarMerit(_)
                | Command::RespecScholarMerits
        );
        if level == 0 || main_only && self.career.main() != Some(Job::Scholar) {
            return Some(if main_only {
                "Scholar main job required"
            } else {
                "Scholar main or support job required"
            });
        }
        let mut clocks = self.scholar_state;
        let ready = match command {
            Command::SpendScholarMerit(m) => {
                !moving
                    && level >= s::MERIT_LEVEL
                    && self.merits.points() > 0
                    && clocks.add_merit(m)
            }
            Command::RespecScholarMerits => !moving && clocks.merits_spent() > 0,
            Command::UseArts(a) => {
                level >= s::Arts::LEVEL
                    && self.health.hp > 0
                    && !self.player_action_blocked()
                    && clocks.enter(a)
            }
            Command::UseStratagem(a) => {
                self.health.hp > 0 && !self.player_action_blocked() && clocks.arm(a, level)
            }
            Command::CastHelix(i) => {
                if let Some(reason) = self.hostile_cast_blocker(20.) {
                    return Some(reason);
                }
                s::HELIX
                    .get(usize::from(i))
                    .is_some_and(|(_, required, _)| level >= *required)
                    && !moving
                    && !helix_blocked(self)
                    && self.magic.mana >= s::helix_mp_of(usize::from(i), level)
                    && clocks.begin_helix(usize::from(i))
            }
            Command::UseTabulaRasa => !helix_blocked(self) && self.shared_special_recast() == 0,
            Command::UseScholarAbility(a) => {
                level >= a.level()
                    && self.health.hp > 0
                    && !self.player_action_blocked()
                    && self
                        .combat_target()
                        .is_some_and(|t| clocks.modus_veritas(t))
            }
            Command::CastEmbrava => {
                level >= s::EMBRAVA_LEVEL
                    && clocks.tabula_active()
                    && self.real_magic.support_enabled()
                    && !moving
                    && !helix_blocked(self)
                    && self.magic.mana >= s::EMBRAVA_MP
            }
            _ => return Some("Not a Scholar menu action"),
        };
        (!ready)
            .then_some("Level, Arts, target, MP, charge, recast or merit requirements are not met")
    }
}
