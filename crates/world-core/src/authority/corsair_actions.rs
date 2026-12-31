//! Phantom Roll consumers. Corsair stays gated: ordinary jobs never reach
//! these paths. One active roll (authored) feeds the shared player Fighter.
use super::*;

impl Authority {
    /// Policy for the Phantom Roll consumers; set before creation/restore.
    pub fn with_corsair_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Phantom Roll before creation or restore".into());
        }
        if available {
            crate::corsair_rolls::validate_definition()?;
        }
        self.state.corsair_available = available;
        Ok(self)
    }
    fn corsair_ready(&self) -> bool {
        let s = &self.state;
        s.corsair_available
            && crate::melee_skills::job_level(s.career, crate::jobs::Job::Corsair) > 0
            && s.health.hp > 0
            && !s.player_action_blocked()
    }
    /// Phantom Roll: a Corsair at the roll's level rolls one die from
    /// the shared saved stream.
    pub(super) fn phantom_roll(&mut self, index: u8) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::PhantomRoll(index), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let Some(row) = crate::corsair_rolls::ROLLS.get(usize::from(index)) else {
            return false;
        };
        if !self.corsair_ready()
            || crate::melee_skills::job_level(self.state.career, crate::jobs::Job::Corsair)
                < row.level
            || self.state.corsair_roll.recast() > 0
        {
            return false;
        }
        let die = self.state.tactical.skills.sample_below(6) as u8 + 1;
        if !self.state.corsair_roll.roll(usize::from(index), die) {
            return false;
        }
        self.state.battle.push(
            self.state.clock.ticks(),
            crate::battle::Kind::PhantomRoll {
                roll: index,
                total: die,
            },
        );
        true
    }
    fn corsair_level(&self, level: u8) -> bool {
        self.corsair_ready()
            && crate::melee_skills::job_level(self.state.career, crate::jobs::Job::Corsair) >= level
    }
    /// Random Deal: clears a running Phantom Roll recast (authored).
    pub(super) fn random_deal(&mut self) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::RandomDeal, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let dealt = self.corsair_level(crate::corsair_rolls::RANDOM_DEAL_LEVEL)
            && self.state.corsair_roll.random_deal();
        let chance = self
            .state
            .gear_chance(crate::gear_mods::Mod::RandomDeal)
            .min(50);
        if dealt && chance > 0 && self.state.tactical.skills.roll(chance) {
            // The gear's second ability.
            self.state.corsair_roll.random_deal_again();
        }
        dealt
    }
    /// Snake Eye: the next Double-Up adds exactly 1, with no draw.
    pub(super) fn snake_eye(&mut self) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::SnakeEye, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        self.corsair_level(crate::corsair_rolls::SNAKE_EYE_LEVEL)
            && self.state.corsair_roll.snake_eye()
    }
    /// Fold: ends the active roll (authored; no refund).
    pub(super) fn fold(&mut self) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::Fold, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let folded =
            self.corsair_level(crate::corsair_rolls::FOLD_LEVEL) && self.state.corsair_roll.fold();
        let chance = self.state.merit("fold") as u8;
        if folded && chance > 0 && self.state.tactical.skills.roll(chance) {
            self.state.corsair_roll.roll_again();
        }
        folded
    }
    /// Wild Card: the shared two-hour special; resets every Corsair recast.
    pub(super) fn wild_card(&mut self) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::WildCard, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        if !self.corsair_ready() || self.state.shared_special_recast() > 0 {
            return false;
        }
        self.state.corsair_roll.wild_card();
        true
    }
    /// Double-Up within the window; a total above 11 busts.
    pub(super) fn double_up(&mut self) -> bool {
        if self
            .state
            .corsair_menu_blocker(Command::DoubleUp, self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        if !self.corsair_ready() {
            return false;
        }
        let Some((row, _)) = self.state.corsair_roll.active() else {
            return false;
        };
        let index = crate::corsair_rolls::ROLLS
            .iter()
            .position(|r| r == row)
            .expect("catalog roll") as u8;
        // Snake Eye fixes the die at 1 without consuming the shared stream.
        let snake = self.state.corsair_roll.snake_ready();
        let die = if snake {
            1
        } else {
            self.state.tactical.skills.sample_below(6) as u8 + 1
        };
        // ENGINE: a bust the job points avoid stops at eleven.
        let total = self.state.corsair_roll.active().map_or(0, |(_, t)| t);
        let luck = self.state.job_rank("bust_evasion") as u8;
        let die = if total + die > 11 && luck > 0 && self.state.tactical.skills.roll(luck) {
            11 - total
        } else {
            die
        };
        let Some(total) = self.state.corsair_roll.double_up(die) else {
            return false;
        };
        // Each Snake Eye merit past the first: ten in 100 to keep it.
        let keep = self.state.merit("snake_eye").saturating_sub(10) as u8;
        if snake && keep > 0 && self.state.tactical.skills.roll(keep) {
            self.state.corsair_roll.keep_snake();
        }
        self.state.battle.push(
            self.state.clock.ticks(),
            crate::battle::Kind::PhantomRoll { roll: index, total },
        );
        true
    }
}

impl State {
    /// Preview of `BuyCorsairCard`: the policy, the authored supplier in
    /// reach, gil and bag space (cards are sold in authored sets).
    pub fn corsair_card_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        if !crate::corsair_cards::is_card(item) {
            return Some("Not Corsair stock");
        }
        if !self.corsair_available {
            return Some("This catalog lacks the Corsair policy");
        }
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self.area.as_ref().is_none_or(|a| {
            a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
                || a.binding().area_ordinal != crate::bard_items::SUPPLIER_AREA
        }) || !self.npcs.iter().any(|n| {
            n.id == crate::bard_items::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Valeriano in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < crate::corsair_cards::CARD_SET_PRICE {
            return Some("Not enough gil");
        }
        let mut bag = self.inventory;
        (!bag.add(item, crate::corsair_cards::CARD_SET)).then_some("Make space in your bag")
    }
}

impl Authority {
    pub(super) fn buy_corsair_card(&mut self, item: crate::inventory::Item) -> bool {
        if self.movement != Vec2::ZERO || self.state.corsair_card_blocker(item).is_some() {
            return false;
        }
        let mut staged = self.state.clone();
        if !staged.wallet.debit(crate::corsair_cards::CARD_SET_PRICE)
            || !staged.inventory.add(item, crate::corsair_cards::CARD_SET)
        {
            return false;
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased Corsair cards from Valeriano."),
        );
        self.state = staged;
        true
    }
    /// Quick Draw: a Corsair at level 40 spends one held card of the
    /// element on the engaged target within 20 m. One shared resist draw
    /// (with affinity) divides the authored potency; the card and recast are
    /// spent even when resisted.
    pub(super) fn quick_draw(&mut self, index: u8) -> Result<bool, String> {
        if self
            .state
            .corsair_menu_blocker(Command::QuickDraw(index), self.movement != Vec2::ZERO)
            .is_some()
        {
            return Ok(false);
        }

        let Some((card, element)) = crate::corsair_cards::card(index) else {
            return Ok(false);
        };
        if !self.corsair_ready()
            || crate::melee_skills::job_level(self.state.career, crate::jobs::Job::Corsair)
                < crate::corsair_cards::QUICK_DRAW_LEVEL
            || self.state.corsair_roll.draw_recast() > 0
            || self.state.inventory.count(card) == 0
        {
            return Ok(false);
        }
        let s = &mut self.state;
        let Some(mut round) = s.practice.filter(|r| r.active()) else {
            return Ok(false);
        };
        if s.combat_target() != Some(round.opponent.npc_id()) || !ranged_reachable(s, 20.) {
            return Ok(false);
        }
        let mut staged = s.inventory;
        if !staged.remove(card, 1) || !s.corsair_roll.quick_draw() {
            return Ok(false);
        }
        s.inventory = staged;
        let id = round.opponent.npc_id();
        let level = crate::melee_skills::career_level(s.career);
        let threshold = (i16::from(crate::control_magic::resist_threshold(
            level,
            crate::melee_skills::foe_level(round),
        )) + super::blue_actions::affinity(id, element)
            + s.corsair_roll.draw_accuracy())
        .clamp(0, 95) as u8;
        let divisor =
            crate::control_magic::resist_divisor(s.tactical.skills.percentile(), threshold);
        enmity_action(s, id, 0);
        let mut amount = 0;
        if divisor > 0 {
            let before = round.enemy_hp;
            let power = crate::corsair_cards::potency(level) + 2 * s.job_rank("quick_draw_effect");
            round.elemental_spell(power / u16::from(divisor));
            amount = before - round.enemy_hp;
            store_control_round(s, round)?;
            if amount > 0 {
                hurt_control_target(s, id, true);
                enmity_damage(s, id, 0, amount);
            }
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::QuickDraw {
                card: index,
                amount,
            },
        );
        if round.outcome == crate::practice::Outcome::Won {
            award_victory(s)?;
        }
        Ok(true)
    }
}

impl Authority {
    /// Spend one shared merit point on a Corsair row: main Corsair 75, the
    /// policy and the row/group caps; staged and atomic.
    pub(super) fn spend_corsair_merit(
        &mut self,
        m: crate::corsair_rolls::Merit,
    ) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.corsair_available
            || s.career.main() != Some(crate::jobs::Job::Corsair)
            || crate::melee_skills::career_level(s.career) < crate::corsair_rolls::MERIT_LEVEL
            || !s.corsair_roll.merit_admits(m)
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut rt = s.corsair_roll;
        if pool.spend_point().is_err() || !rt.add_merit(m) {
            return Ok(false);
        }
        rt.validate()?;
        self.state.merits = pool;
        self.state.corsair_roll = rt;
        Ok(true)
    }
    pub(super) fn respec_corsair_merits(&mut self) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.corsair_available
            || s.career.main() != Some(crate::jobs::Job::Corsair)
            || s.corsair_roll.merits_spent() == 0
            || s.corsair_roll.active().is_some()
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut rt = s.corsair_roll;
        let count = rt.clear_merits();
        pool.refund_points(u32::from(count))?;
        rt.validate()?;
        self.state.merits = pool;
        self.state.corsair_roll = rt;
        Ok(true)
    }
}

/// Authored Evoker's Roll refresh: every 3 s, 1 MP per 3 strength (at least
/// 1 while active), capped at the career's MP.
pub const REFRESH_PERIOD: u64 = 180;

/// Accepted frames: the roll counts down; a KO ends it (recast kept); an
/// active Evoker's Roll refreshes MP; re788: an active Dancer's Roll
/// regenerates HP on the same 3 s pulse (its strength in HP, authored).
pub(super) fn tick(s: &mut State) {
    if s.health.hp == 0 {
        s.corsair_roll.knocked_out();
    }
    let refresh = s
        .corsair_roll
        .strength(crate::corsair_rolls::Effect::Refresh);
    if refresh > 0 && s.clock.ticks().is_multiple_of(REFRESH_PERIOD) {
        let cap = s.resource_caps().mp;
        s.magic.mana = s
            .magic
            .mana
            .saturating_add(u16::from((refresh / 3).max(1)))
            .min(cap);
    }
    let regen = s.corsair_roll.strength(crate::corsair_rolls::Effect::Regen);
    if regen > 0 && s.health.hp > 0 && s.clock.ticks().is_multiple_of(REFRESH_PERIOD) {
        let cap = s.resource_caps().hp;
        s.health.hp = s.health.hp.saturating_add(u16::from(regen)).min(cap);
    }
    // Tactician's Roll: its strength in TP on the same pulse.
    let regain = s
        .corsair_roll
        .strength(crate::corsair_rolls::Effect::Regain);
    if regain > 0 && s.health.hp > 0 && s.clock.ticks().is_multiple_of(REFRESH_PERIOD) {
        s.tactical.weapon_skill_return(u16::from(regain));
    }
    s.corsair_roll.tick();
}

/// A used roll requires the policy.
pub(super) fn validate_checkpoint(cp: &Checkpoint, available: bool) -> Result<(), String> {
    cp.corsair_roll.validate()?;
    if cp.corsair_roll.used() && !available {
        return Err("Saved Phantom Roll requires the Corsair policy; preserve save".into());
    }
    Ok(())
}

/// Authored Corsair Maat Quick Draw damage (fixed; no cards are consumed).
pub const MAAT_QUICK_DRAW: u16 = 100;

/// Corsair Maat's requests: Quick Draw on the player through the shared
/// player damage path; Wild Card only records its used bit (already set by
/// the controller). The shared loop logged the event.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    use crate::maat::Event;
    match event {
        Event::CorsairDraw => {}
        Event::WildCard => {
            if s.maat.job() != Some(crate::jobs::Job::Corsair) {
                return Err("Wild Card lacks its Corsair Maat trial".into());
            }
            return Ok(true);
        }
        _ => return Ok(false),
    }
    if s.maat.job() != Some(crate::jobs::Job::Corsair) {
        return Err("Quick Draw lacks its Corsair Maat trial".into());
    }
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == actor)
    else {
        return Ok(true);
    };
    hurt_player(s, MAAT_QUICK_DRAW);
    round.player_hp = s.health.hp;
    s.practice = Some(round);
    Ok(true)
}

impl State {
    /// Preview of `ClaimCorsairArtifact` for the current round evidence.
    pub fn corsair_artifact_blocker(
        &self,
        piece: crate::artifact_chains::Piece,
    ) -> Option<&'static str> {
        let round = self.practice;
        if !self.corsair_available {
            return Some("This catalog lacks the Corsair policy");
        }
        // An owned gun is saved ranged content (catalog and RSK1 rules).
        if piece == crate::artifact_chains::Piece::Weapon
            && (!self.ranged_available || !self.tactical.skills.ranged_enabled())
        {
            return Some("Starts by itself once you are out of combat");
        }
        crate::corsair_artifacts::blocker(self.career, self.inventory, self.corsair_roll, piece)
            .or_else(|| {
                (self.moving || self.real_magic.cast().is_some())
                    .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                (self
                    .storage
                    .count(crate::corsair_artifacts::step(piece).item)
                    > 0)
                .then_some("This Corsair artifact is already stored")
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
                    crate::corsair_artifacts::placement(piece),
                    round,
                ) {
                    Ok(live) => crate::corsair_artifacts::live_blocker(piece, live),
                    Err(reason) => Some(reason),
                }
            })
            .or_else(|| {
                self.area
                    .is_none()
                    .then_some("Visit the Corsair artifact location")
            })
    }
}
impl Authority {
    /// Claim an earned Corsair artifact; staged and atomic.
    pub(super) fn claim_corsair_artifact(
        &mut self,
        piece: crate::artifact_chains::Piece,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.corsair_artifact_blocker(piece).is_some() {
            return Ok(false);
        }
        let Some(area) = self.state.area.clone() else {
            return Ok(false);
        };
        let round = self.state.practice;
        let Ok(live) = self.state.bard_artifact_evidence_for_round(
            &area,
            crate::corsair_artifacts::placement(piece),
            round,
        ) else {
            return Ok(false);
        };
        let mut next = self.state.clone();
        let Some(item) = crate::corsair_artifacts::claim(
            next.career,
            &mut next.inventory,
            &mut next.corsair_roll,
            piece,
            live,
        )?
        else {
            return Ok(false);
        };
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: crate::corsair_artifacts::placement(piece).actor,
                item,
            },
        );
        self.state = next;
        Ok(true)
    }
}

impl State {
    /// Read-only Phantom Roll/Quick Draw and acquisition preview; never draws dice.
    pub fn corsair_menu_blocker(&self, command: Command, moving: bool) -> Option<&'static str> {
        // A job ability is used on the run.
        let moving = moving && crate::ability_effects::used_ability(&command).is_none();
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        use crate::{corsair_rolls as c, jobs::Job};
        match command {
            Command::ClaimCorsairArtifact(piece) => return self.corsair_artifact_blocker(piece),
            Command::BuyCorsairCard(item) => {
                return moving
                    .then_some("Stop moving first")
                    .or_else(|| self.corsair_card_blocker(item))
            }
            _ => {}
        }
        if !self.corsair_available {
            return Some("This catalog lacks the Corsair policy");
        }
        let level = crate::melee_skills::job_level(self.career, crate::jobs::Job::Corsair);
        // The SP abilities and the merits stay with the main job.
        let main_only = matches!(
            command,
            Command::WildCard | Command::SpendCorsairMerit(_) | Command::RespecCorsairMerits
        );
        if level == 0 || main_only && self.career.main() != Some(Job::Corsair) {
            return Some(if main_only {
                "Corsair main job required"
            } else {
                "Corsair main or support job required"
            });
        }
        let mut clocks = self.corsair_roll;
        let ready = match command {
            Command::SpendCorsairMerit(m) => {
                !moving
                    && level >= c::MERIT_LEVEL
                    && self.merits.points() > 0
                    && clocks.add_merit(m)
            }
            Command::RespecCorsairMerits => {
                !moving && clocks.merits_spent() > 0 && clocks.active().is_none()
            }
            _ if self.health.hp == 0 || self.player_action_blocked() => {
                return Some("Cannot act in the current state")
            }
            Command::PhantomRoll(i) => {
                c::ROLLS
                    .get(usize::from(i))
                    .is_some_and(|r| level >= r.level)
                    && clocks.roll(usize::from(i), 1)
            }
            Command::DoubleUp => clocks.double_up(1).is_some(),
            Command::RandomDeal => level >= c::RANDOM_DEAL_LEVEL && clocks.random_deal(),
            Command::SnakeEye => level >= c::SNAKE_EYE_LEVEL && clocks.snake_eye(),
            Command::Fold => level >= c::FOLD_LEVEL && clocks.fold(),
            Command::WildCard => self.shared_special_recast() == 0,
            Command::QuickDraw(i) => {
                level >= crate::corsair_cards::QUICK_DRAW_LEVEL
                    && crate::corsair_cards::card(i)
                        .is_some_and(|(card, _)| self.inventory.count(card) > 0)
                    && self.practice.is_some_and(|r| {
                        r.active() && self.combat_target() == Some(r.opponent.npc_id())
                    })
                    && ranged_reachable(self, 20.)
                    && clocks.quick_draw()
            }
            _ => return Some("Not a Corsair menu action"),
        };
        (!ready).then_some("Level, target, cards, recast or merit requirements are not met")
    }
}
