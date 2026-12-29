//! The abilities of `crate::job_kit`: one gate the menu shows too, each
//! ability's effect, and the record's clock.
use super::*;
use crate::gear_mods::{self, Mod};
use crate::job_kit::{Ability, Effect, Mark, TICKS};
use crate::jobs::Job;
use crate::spellbook::Spell;

/// How far a Flourish and a Step reach.
const REACH: f32 = 6.;
/// Animated Flourish's reach and Konzen-ittai's kind follow LandSandBoat.
const FAR: f32 = 16.;

impl State {
    /// Why `a` cannot be used now (`None`: it can).
    pub fn job_kit_blocker(&self, a: Ability) -> Option<&'static str> {
        let d = a.definition();
        let Some(level) = kit_level(self.career, a).filter(|_| self.kit_job_open(d.job)) else {
            return Some("Not learned at this job and level");
        };
        if level < d.level {
            return Some("Your level is too low");
        }
        if d.merit.is_some_and(|m| self.merit(m) == 0) {
            return Some("A merit teaches this ability");
        }
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        if self.health.hp == 0 || self.player_action_blocked() {
            return Some("Cannot act in the current state");
        }
        if self.job_kit_recast(a) > 0 {
            return Some("Ability cooldown");
        }
        if d.tp > 0 && self.tactical.amount() < self.dancer_state.tp_cost(d.tp) {
            return Some("Not enough TP");
        }
        if self.dancer_state.finishing_moves() < a.moves() {
            return Some("No Finishing Moves");
        }
        self.kit_own_blocker(a)
    }
    /// Whether this catalog carries the job at all.
    fn kit_job_open(&self, job: Job) -> bool {
        match job {
            Job::Dancer => self.dancer_available,
            Job::Scholar => self.scholar_available,
            _ => true,
        }
    }
    /// The ticks left before `a` is ready: its own, and the wait it shares.
    pub fn job_kit_recast(&self, a: Ability) -> u32 {
        let d = &self.dancer_state;
        let shared = match a {
            Ability::HasteSamba => d.samba_recast(),
            Ability::HealingWaltz => d.waltz_recast(),
            Ability::SpectralJig | Ability::ChocoboJigII => d.jig_recast(),
            Ability::StutterStep => d.step_recast(),
            _ => 0,
        };
        // Reverse and Building Flourish are one family.
        let family = match a {
            Ability::ReverseFlourish => self.job_kit.recast(Ability::BuildingFlourish),
            Ability::BuildingFlourish => self.job_kit.recast(Ability::ReverseFlourish),
            _ => 0,
        };
        self.job_kit.recast(a).max(shared.into()).max(family)
    }
    fn kit_enemy_blocker(&self, reach: f32) -> Option<&'static str> {
        if self.practice.is_none_or(|r| !r.active()) {
            return Some("Engage an enemy first");
        }
        (!ranged_reachable(self, reach)).then_some("Target is out of range")
    }
    fn kit_own_blocker(&self, a: Ability) -> Option<&'static str> {
        match a {
            Ability::HasteSamba if self.job_kit.active(Effect::FanDance) => {
                Some("Fan Dance allows no sambas")
            }
            Ability::HealingWaltz if self.job_kit.active(Effect::SaberDance) => {
                Some("Saber Dance allows no waltzes")
            }
            Ability::StutterStep => self.kit_enemy_blocker(REACH),
            Ability::AnimatedFlourish => self.kit_enemy_blocker(FAR),
            Ability::NoFootRise
                if self.dancer_state.finishing_moves() >= crate::dancer::MAX_FINISHING_MOVES =>
            {
                Some("You have every Finishing Move")
            }
            _ if a.stratagem().is_some() => self.stratagem_blocker(a),
            Ability::ConsumeMana | Ability::ManaWall if self.magic.mana == 0 => {
                Some("You have no MP")
            }
            Ability::KonzenIttai => self.kit_enemy_blocker(REACH),
            Ability::SpiritBond
                if !self.pets.player().alive()
                    || self.pets.player().kind() != Some(crate::pets::Kind::Wyvern) =>
            {
                Some("Call your wyvern first")
            }
            Ability::BestialLoyalty => self.jug_blocker(),
            Ability::DeusExAutomata => {
                if !self.puppetmaster_rewards.starter_earned() {
                    Some("Earn the starter automaton and animator")
                } else if !puppetmaster_actions::animator(self) {
                    Some("Equip an eligible animator in Range")
                } else if self.pets.player().present() {
                    Some("Only one player pet may be active")
                } else {
                    None
                }
            }
            Ability::Maintenance => {
                let pet = self.pets.player();
                if !pet.alive() || pet.kind() != Some(crate::pets::Kind::Automaton) {
                    Some("No earned living automaton")
                } else if self.equipped_oil().is_none() {
                    Some("Equip an eligible automaton oil in Ammo")
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    fn stratagem_blocker(&self, a: Ability) -> Option<&'static str> {
        use crate::scholar::Arts;
        let arts = a.stratagem()?;
        if self.scholar_state.arts() != Some(arts) {
            return Some(match arts {
                Arts::Light => "Requires Light Arts",
                Arts::Dark => "Requires Dark Arts",
            });
        }
        if a.effect().is_some_and(|(e, _)| self.job_kit.active(e)) {
            return Some("The effect is already active");
        }
        let level = crate::melee_skills::career_level(self.career);
        (self.scholar_state.charges(level) == 0).then_some("No stratagem charge")
    }
    fn jug_blocker(&self) -> Option<&'static str> {
        if self.pets.player().present() {
            return Some("Release the current pet first");
        }
        if !self.tactical.skills.enabled() || !self.party_battle.physical.enabled() {
            return Some("Adopt shared attributes, melee and skill rules first");
        }
        let level = crate::melee_skills::career_level(self.career);
        let ctx = beastmaster_actions::use_context(self, 0);
        (ctx.scene == 0 || ctx.jug.is_none_or(|j| level < j.definition().level))
            .then_some("Equip an eligible jug")
    }
    /// The oil worn in Ammo that the level allows, and its grade from one.
    fn equipped_oil(&self) -> Option<(crate::inventory::Item, usize)> {
        let item = self.inventory.equipped(crate::loadout::Slot::Ammo)?;
        let oil = crate::puppetmaster_gear::oil(item)?;
        let level = crate::melee_skills::career_level(self.career);
        (level >= oil.level).then_some((item, item as usize - 18730))
    }
    /// What the running effects add to the modifiers worn gear has.
    pub(super) fn kit_bonus(&self, m: Mod) -> i32 {
        let kit = &self.job_kit;
        let up = |e: Effect| i32::from(kit.power(e).unwrap_or(0));
        match m {
            Mod::Haste => up(Effect::HasteSamba) + kit_spells::bonus(self, m),
            Mod::DoubleAttack => up(Effect::SaberDance) + kit_spells::bonus(self, m),
            Mod::Attack | Mod::Critical | Mod::DamageTaken => {
                kit_99::bonus(self, m) + kit_spells::bonus(self, m)
            }
            Mod::Enmity if kit.active(Effect::FanDance) => 15,
            Mod::MagicEvasion => {
                i32::from(
                    self.corsair_roll
                        .strength(crate::corsair_rolls::Effect::MagicEvasion),
                ) + kit_spells::bonus(self, m)
            }
            Mod::MagicAccuracy => {
                kit_99::bonus(self, m)
                    + scholar_kit_actions::cast_bonus(self, m)
                    + kit_spells::bonus(self, m)
            }
            _ => scholar_kit_actions::cast_bonus(self, m) + kit_spells::bonus(self, m),
        }
    }
}

/// The level a career uses `a` at: its main job's, or its support job's for
/// an ability no merit teaches. The dances, stratagems, blue magic and rolls
/// stay with the main job, whose record they need.
pub fn kit_level(c: crate::jobs::Career, a: Ability) -> Option<u8> {
    let d = a.definition();
    if c.main() == Some(d.job) {
        return Some(crate::melee_skills::career_level(c));
    }
    if d.merit.is_some()
        || matches!(
            d.job,
            Job::Dancer | Job::Scholar | Job::BlueMage | Job::Corsair
        )
    {
        return None;
    }
    let rules = crate::job_content::rules_for(c).ok()?;
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == d.job)
        .map(|(_, level)| level)
}

/// Whether a career can have a haste of these abilities.
pub(super) fn knows_haste(c: crate::jobs::Career) -> bool {
    c.main() == Some(Job::Dancer)
        && crate::melee_skills::career_level(c) >= Ability::HasteSamba.definition().level
}

impl Authority {
    pub(super) fn use_job_kit(&mut self, a: Ability) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.job_kit_blocker(a).is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let d = a.definition();
        let tp = next.dancer_state.tp_cost(d.tp);
        if tp > 0 && !next.tactical.spend(tp) {
            return Ok(false);
        }
        let (target, amount) = apply(&mut next, a)?;
        // Sublimation's wait begins when it gives its MP back.
        if a != Ability::Sublimation || !next.job_kit.active(Effect::Sublimation) {
            let less = match a {
                Ability::Maintenance => next.merit("maintenance_recast"),
                Ability::DeusExAutomata => next.job_rank("deus_ex_automata_recast"),
                _ => 0,
            };
            next.job_kit.pay(a, less.into());
        }
        next.job_kit.validate()?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::JobKit {
                ability: a,
                target,
                amount,
            },
        );
        self.state = next;
        Ok(true)
    }
}

/// The ability's own effect: whom it struck and its message's figure.
fn apply(s: &mut State, a: Ability) -> Result<(Option<crate::practice::Opponent>, u16), String> {
    let round = s.practice.filter(|r| r.active());
    let raise = |s: &mut State, power: u16| {
        if let Some((e, seconds)) = a.effect() {
            s.job_kit.raise(0, e, u32::from(seconds) * TICKS, power);
        }
    };
    let mut target = None;
    let mut amount = 0;
    match a {
        Ability::HasteSamba => {
            // ENGINE: the haste is the dancer's own; LandSandBoat gives it to
            // whoever strikes the dazed enemy. 5 percent, one more a merit.
            let power = 500 + s.merit("haste_samba_effect");
            s.dancer_state.dance_haste_samba();
            raise(s, power);
        }
        Ability::HealingWaltz => {
            s.dancer_state.dance_waltz(8 * 60);
            s.job_kit.end(0, Effect::Contradance);
            remove_ailment(s);
        }
        Ability::SpectralJig => {
            let more = s.gear(Mod::JigDuration).clamp(0, 50) as u32;
            s.dancer_state.dance_jig(30 * 60);
            for spell in [Spell::Sneak, Spell::Invisible] {
                let effects = &mut s.real_magic.additional.effects;
                if effects.apply(0, spell, crate::complete_magic::strength(spell, 75)) {
                    effects.cap(0, spell, 180 * TICKS * (100 + more) / 100);
                }
            }
        }
        Ability::ChocoboJigII => {
            let more = s.gear(Mod::JigDuration).clamp(0, 50) as u16;
            s.dancer_state.use_jig_for(more);
        }
        Ability::StutterStep => {
            let round = round.ok_or("Validated step target disappeared")?;
            let id = round.opponent.npc_id();
            let more = s.gear(Mod::StepAccuracy).clamp(0, 100) as u8 / 2;
            let rate = crate::physical::player_hit_rate(s, round)
                .saturating_add(more)
                .saturating_add(s.dancer_state.step_accuracy())
                .min(95);
            let landed = s.tactical.skills.roll(rate);
            s.dancer_state.dance_step(landed);
            enmity_action(s, id, 0);
            target = Some(round.opponent);
            if landed {
                let held = s.job_kit.mark(id, Mark::Weakened);
                let mut step = 1;
                if s.job_kit.end(0, Effect::Presto).is_some() {
                    step = 5;
                    s.dancer_state.add_finishing_moves(4);
                }
                let level = (held.map_or(0, |h| h.power) + step).min(5);
                // A minute, half a minute more for each further step, two
                // minutes at most.
                let left = held.map_or(60 * TICKS, |h| (h.left + 30 * TICKS).min(120 * TICKS));
                s.job_kit.set_mark(id, Mark::Weakened, left, level);
                amount = level;
            }
        }
        Ability::AnimatedFlourish => {
            let round = round.ok_or("Validated flourish target disappeared")?;
            let used = s.dancer_state.take_finishing_moves(2);
            let volatile = if used >= 2 { 1500 } else { 1000 };
            let volatile = volatile + 10 * s.job_rank("flourish_i_effect");
            let volatile = s.scale_enmity(volatile);
            let scene = s.area.as_ref().map_or(0, |x| x.binding().scene);
            let population = s.area.as_ref().map_or(0, |x| x.identity());
            let id = round.opponent.npc_id();
            enmity_action(s, id, 0);
            if s.party_abilities.enabled() {
                enmity_ops!(s).claim(id, 0, 0, volatile, scene, population)?;
            }
            target = Some(round.opponent);
        }
        Ability::ReverseFlourish => {
            let used = u16::from(s.dancer_state.take_finishing_moves(5));
            // The client's text for the merit is 3 TP a rank of the old
            // hundred: thirty here.
            let each = 95 + s.job_rank("flourish_ii_effect");
            let gained = each * used + 5 * used * used + 10 * s.merit("reverse_flourish_effect");
            let before = s.tactical.amount();
            s.tactical.weapon_skill_return(gained);
            amount = s.tactical.amount() - before;
        }
        Ability::BuildingFlourish => {
            let used = s.dancer_state.take_finishing_moves(3);
            raise(s, used.into());
        }
        Ability::NoFootRise => {
            let n = s.merit("no_foot_rise") as u8;
            s.dancer_state.add_finishing_moves(n);
            amount = s.dancer_state.finishing_moves().into();
        }
        Ability::Contradance => raise(s, 0),
        Ability::SaberDance => {
            s.job_kit.end(0, Effect::FanDance);
            raise(s, 50);
        }
        Ability::FanDance => {
            s.job_kit.end(0, Effect::SaberDance);
            s.job_kit.end(0, Effect::HasteSamba);
            s.dancer_state.end_samba();
            raise(s, 90);
        }
        _ if a.stratagem().is_some() => {
            let arts = a.stratagem().ok_or("A stratagem has its Arts")?;
            let level = crate::melee_skills::career_level(s.career);
            if !s.scholar_state.spend_charge(arts, level) {
                return Err("The stratagem's charge went".into());
            }
            let power = a.definition().merit.map_or(0, |m| s.merit(m));
            raise(s, power);
        }
        Ability::Sublimation => amount = scholar_kit_actions::sublimate(s),
        Ability::Enlightenment => {
            // Five ranks' points above the first give INT and MND.
            let power = s.merit("enlightenment").saturating_sub(5);
            raise(s, power);
        }
        Ability::KonzenIttai => {
            let round = round.ok_or("Validated target disappeared")?;
            let id = round.opponent.npc_id();
            // LandSandBoat's Chainbound, as Wild Flourish leaves it.
            s.dancer_chainbound = Some((id, s.clock.ticks()));
            enmity_action(s, id, 0);
            target = Some(round.opponent);
        }
        Ability::Majesty => raise(s, 25),
        Ability::ConsumeMana
        | Ability::SpiritBond
        | Ability::Apogee
        | Ability::Restraint
        | Ability::ManaWall
        | Ability::DoubleShot
        | Ability::Presto
        | Ability::Impetus
        | Ability::Saboteur
        | Ability::Hagakure
        | Ability::TripleShot
        | Ability::Convergence => raise(s, 0),
        Ability::BestialLoyalty => {
            // Call Beast with the jug kept.
            let jug = beastmaster_actions::use_context(s, 0)
                .jug
                .ok_or("The equipped jug changed")?;
            let below = 3 - s.gear(Mod::JugLevel).clamp(0, 2) as u32;
            let roll = s.tactical.skills.sample_below(below) as u8;
            if !beastmaster_actions::admit_jug(s, jug, roll)? {
                return Err("The jug pet could not come".into());
            }
        }
        Ability::Maintenance => {
            use crate::pets::Status;
            let (item, mut grade) = s.equipped_oil().ok_or("The equipped oil changed")?;
            if !s.inventory.consume_equipped_ammo(item) {
                return Err("The oil could not be used up".into());
            }
            // One ailment a grade of the oil, in LandSandBoat's order.
            for status in [
                Status::Blind,
                Status::Paralyze,
                Status::Silence,
                Status::Curse,
                Status::Virus,
                Status::Plague,
                Status::Bind,
                Status::Slow,
                Status::Petrify,
                Status::Poison,
            ] {
                if grade > 0 && s.pets.player_mut().clear_status(status) {
                    grade -= 1;
                    amount += 1;
                }
            }
        }
        Ability::DeusExAutomata => {
            if !puppetmaster_actions::admit(s)? {
                return Err("The automaton could not come".into());
            }
            // A third of the level in percent of its HP and MP.
            let percent = u32::from(crate::melee_skills::career_level(s.career) / 3);
            let caps = puppetmaster_actions::effective_caps(s, s.pets.player());
            let part = |n: u16| (u32::from(n) * percent / 100) as u16;
            let pet = s.pets.player_mut();
            pet.clamp_caps(crate::pets::Caps {
                hp: part(caps.hp).max(1),
                mp: part(caps.mp),
                ..caps
            });
            puppetmaster_actions::settle(s)?;
        }
        // Each stratagem is above.
        _ => return Err("Ability without a rule".into()),
    }
    Ok((target, amount))
}

/// Take one ailment off the player: whether there was one. ENGINE: the order;
/// LandSandBoat takes the oldest a waltz can remove.
pub(super) fn remove_ailment(s: &mut State) -> bool {
    use crate::friendly_afflictions::Effect as E;
    if [E::Paralyze, E::Silence, E::Blind, E::Poison]
        .into_iter()
        .any(|e| s.afflictions.remove(0, e))
    {
        return true;
    }
    if s.party_battle.traits.virus(0) > 0 {
        s.party_battle.traits.clear_virus(0);
        return true;
    }
    s.monster_statuses.remove_waltzable(0, s.clock.ticks())
}

/// A hit on the player: Fan Dance's power falls by ten to twenty.
pub(super) fn struck(s: &mut State) {
    if let Some(power) = s.job_kit.power(Effect::FanDance).filter(|p| *p > 20) {
        s.job_kit.set_power(0, Effect::FanDance, power - 10);
    }
}

/// Building Flourish on the weapon skill going off now: accuracy with one
/// move, attack with two, critical hits with three; the merit adds to each.
pub(super) fn building_flourish(s: &mut State, f: &mut crate::physical::Fighter) {
    let Some(moves) = s.job_kit.end(0, Effect::BuildingFlourish) else {
        return;
    };
    let merit = s.merit("building_flourish_effect");
    if moves >= 1 {
        f.accuracy = gear_mods::add(f.accuracy, i32::from(40 + 2 * merit));
    }
    if moves >= 2 {
        f.attack = crate::job_traits::scale_up(f.attack, 25 + merit);
    }
    if moves >= 3 {
        f.critical_bonus = f.critical_bonus.saturating_add(10 + merit as u8).min(100);
    }
}

/// The damage Consume Mana would add to the next hit.
pub(super) fn consumed(s: &State) -> Option<u16> {
    s.job_kit
        .active(Effect::ConsumeMana)
        .then_some(s.magic.mana / 10)
}
/// Consume Mana spent: every MP goes, for a tenth of them in damage.
pub(super) fn consume_mana(s: &mut State) -> u16 {
    let Some(more) = consumed(s) else {
        return 0;
    };
    s.job_kit.end(0, Effect::ConsumeMana);
    s.magic.mana = 0;
    more
}

/// The magic accuracy the marks on `target` give against it.
pub(super) fn weakened(s: &State, target: u32) -> i32 {
    const LESS: [i32; 5] = [3, 15, 20, 25, 30];
    s.job_kit
        .mark(target, Mark::Weakened)
        .and_then(|h| LESS.get(usize::from(h.power).checked_sub(1)?))
        .copied()
        .unwrap_or(0)
}

/// One 60 Hz tick: a knock-out ends the player's effects; the clocks run.
pub(super) fn tick(s: &mut State) {
    if s.health.hp == 0 {
        s.job_kit.clear(0);
    }
    for m in s.career.party().members() {
        if s.party_battle.actor(m).hp == 0 {
            s.job_kit.clear(m as u8);
        }
    }
    kit_spells::hold_petrified(s);
    kit_99::tick(s);
    scholar_kit_actions::tick_sublimation(s);
    // Saber Dance's rate falls by three every three seconds, to twenty.
    if let Some(h) = s.job_kit.held(0, Effect::SaberDance) {
        if h.power > 20 && h.left % (3 * TICKS) == 0 {
            s.job_kit.set_power(0, Effect::SaberDance, h.power - 3);
        }
    }
    for (actor, effect) in s.job_kit.tick() {
        if actor == 0 {
            s.battle
                .push(s.clock.ticks(), crate::battle::Kind::JobKitOff(effect));
        }
    }
}
