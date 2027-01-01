//! Blue Magic learning and set consumers. Blue Mage stays gated: ordinary jobs
//! never reach these paths. Physical and elemental damage spells are cast;
//! the learned/set/cast book is persisted in save147.
use super::*;

impl Authority {
    /// Policy for the Blue Magic consumers; set before creation/restore.
    pub fn with_blue_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Blue Magic before creation or restore".into());
        }
        if available {
            crate::blue_catalog::validate_definition()?;
            crate::blue_sources::validate_definition()?;
        }
        self.state.blue_available = available;
        Ok(self)
    }
    /// Set (`true`) or unset a learned spell: policy, Blue Mage, standing
    /// still and out of an active encounter.
    pub(super) fn set_blue_spell(&mut self, native: u16, set: bool) -> Result<bool, String> {
        let s = &mut self.state;
        if !s.blue_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage) == 0
            || self.movement != Vec2::ZERO
            || s.practice.is_some_and(|r| r.active())
            || s.health.hp == 0
        {
            return Ok(false);
        }
        let mut book = s.blue_book;
        let changed = if set {
            book.set_spell(
                native,
                crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage),
            )?
        } else {
            book.unset_spell(native)
        };
        if changed {
            s.blue_book = book;
        }
        Ok(changed)
    }
}

/// An actual defeat of a bound family teaches at most one eligible spell, at
/// the authored chance, to a Blue Mage under the policy.
pub(super) struct Learner<'a> {
    pub available: bool,
    pub career: crate::jobs::Career,
    pub book: &'a mut crate::blue_set::Book,
    pub battle: &'a mut crate::battle::Feed,
    pub tick: u64,
}
pub(super) fn learn_from_defeat(s: Learner<'_>, npc: u32, roll: u64) -> Result<(), String> {
    if !s.available || s.career.main() != Some(crate::jobs::Job::BlueMage) {
        return Ok(());
    }
    let Ok(catalog) = crate::enemies::builtin() else {
        return Ok(());
    };
    let Ok(enemy) = catalog.actor(npc) else {
        return Ok(());
    };
    let level = crate::melee_skills::career_level(s.career);
    let Some(&native) = crate::blue_sources::learnable(&enemy.key, level, s.book).first() else {
        return Ok(());
    };
    // Decorrelated from the shared drop roll's low digits.
    if (roll / 7) % 100 >= crate::blue_sources::LEARN_PERCENT {
        return Ok(());
    }
    if s.book.learn(native)? {
        s.battle
            .push(s.tick, crate::battle::Kind::BlueMagicLearned { native });
    }
    Ok(())
}

/// A used book requires the policy.
pub(super) fn validate_checkpoint(cp: &Checkpoint, available: bool) -> Result<(), String> {
    cp.blue_book.validate(crate::post75::MAX_LEVEL)?;
    if !cp.blue_book.used() {
        return Ok(());
    }
    if !available {
        return Err("Saved Blue Magic requires the Blue Mage policy; preserve save".into());
    }
    // The set stays through another job or a level restriction; it only works
    // at the level a Blue Mage has it (`tick` drops what no longer fits).
    Ok(())
}

/// Whether the Blue Mage casts it on themselves (or the party).
fn on_oneself(spell: &crate::blue_catalog::BlueSpell) -> bool {
    spell.healing
        || spell.buff().is_some()
        || shield(spell.name).is_some()
        || support(spell.name).is_some()
        || spell.name == "Plasma Charge"
}
fn cast_blocked(s: &State) -> bool {
    s.health.hp == 0
        || s.moving
        || s.player.motion.airborne()
        || s.afflictions.silenced(0)
        || s.player_action_blocked()
}

impl Authority {
    /// Begin a set physical Blue Magic spell on the engaged target. MP and
    /// the slot recast are paid at begin; refusals pay nothing.
    pub(super) fn cast_blue_magic(&mut self, native: u16) -> Result<bool, String> {
        if !self.pay_blue_magic(native) {
            return Ok(false);
        }
        if crate::blue_catalog::by_native(native).is_some_and(|b| !on_oneself(b)) {
            self.meet_cast_target()?;
        }
        Ok(true)
    }
    fn pay_blue_magic(&mut self, native: u16) -> bool {
        if self
            .state
            .blue_menu_blocker(Command::CastBlueMagic(native), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        let Some(spell) = crate::blue_catalog::by_native(native) else {
            return false;
        };
        if !s.blue_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage) == 0
            || !(spell.physical
                || spell.magical
                || drain(native).is_some()
                || spell.name == "Self-Destruct"
                || spell.name == "1000 Needles"
                || crate::blue_set::Down::for_spell(spell.name).is_some()
                || dispels(spell.name)
                || spell.name == "Voracious Trunk"
                || spell.name == "Feather Tickle"
                || shield(spell.name).is_some()
                || support(spell.name).is_some()
                || spell.name == "Plasma Charge"
                || spell.healing
                || spell.buff().is_some()
                || control(native).is_some())
            || self.movement != Vec2::ZERO
            || cast_blocked(s)
            || s.magic.mana < spell.mp
            || !s.blue_book.is_set(native)
        {
            return false;
        }
        if !s.blue_book.begin(native) {
            return false;
        }
        s.blue_book.hurry(s.fast_cast());
        s.magic.mana -= spell.mp;
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drain {
    Hp,
    Mp,
}
/// Blue Magic drains (authored by name): dark magical damage returned as HP or
/// MP.
fn drain(native: u16) -> Option<Drain> {
    match crate::blue_catalog::by_native(native)?.name {
        "Blood Drain" | "Digest" | "Blood Saber" => Some(Drain::Hp),
        "MP Drainkiss" => Some(Drain::Mp),
        _ => None,
    }
}
/// Blue Magic enfeebles that share a control kind with enfeebling magic
/// (authored mapping by spell name; one store, one status per kind).
fn control(native: u16) -> Option<crate::spellbook::Spell> {
    use crate::spellbook::Spell;
    let name = crate::blue_catalog::by_native(native)?.name;
    Some(match name {
        "Sheep Song" | "Soporific" | "Yawn" => Spell::Sleep,
        "Chaotic Eye" => Spell::Silence,
        "Venom Shell" => Spell::Poison,
        "Filamented Hold" => Spell::Slow,
        "Sandspray" | "Light of Penance" => Spell::Blind,
        "Actinic Burst" => Spell::Flash,
        "Temporal Shift" | "Jettatura" => Spell::Stun,
        _ => return None,
    })
}
/// Whom a spell that reached the engaged target strikes: the target, then
/// every other enemy its area covers (`blue_catalog::area`), the idle ones
/// brought into the fight first ([`super::area_targets`]).
pub(super) fn struck(s: &mut State, native: u16, main: u32) -> Result<Vec<u32>, String> {
    use crate::blue_catalog::Area;
    let mut out = vec![main];
    let (Some(area), Some(at)) = (
        crate::blue_catalog::area(native),
        super::control_position(s, main),
    ) else {
        return Ok(out);
    };
    match area {
        Area::Around(radius) => {
            super::area_targets::gather(s, at, radius, 0)?;
            out.extend(super::area_targets::others(s, at, radius, main));
        }
        // ENGINE: the cone points at the target, where the original's points
        // the way the caster faces.
        Area::Cone(radius) => {
            let from = s.player.position;
            let way = at - from;
            let heading = way.x.atan2(way.z);
            let inside = |p: Vec3| {
                super::area_targets::within(from, p, radius)
                    && crate::aggro::facing(from, heading, p, std::f32::consts::FRAC_PI_8)
            };
            super::area_targets::gather_where(s, from, 0, inside)?;
            out.extend(
                super::area_targets::others(s, from, radius, main)
                    .into_iter()
                    .filter(|id| super::control_position(s, *id).is_some_and(inside)),
            );
        }
    }
    Ok(out)
}
/// A Blue enfeeble on the engaged target within 20 m and whoever else its
/// area covers: for each, one shared draw against the shared threshold plus
/// affinity; a landed status enters the shared control store through the Bard
/// sleep gate where it applies.
fn release_enfeebling(
    s: &mut State,
    spell: &crate::blue_catalog::BlueSpell,
    status: crate::spellbook::Spell,
) -> Result<(), String> {
    let Some(main) = s.practice.filter(|r| r.active()) else {
        return Ok(());
    };
    if !ranged_reachable(s, 20.) {
        return Ok(());
    }
    for id in struck(s, spell.native, main.opponent.npc_id())? {
        if let Some(round) = s.round_for_actor(id).filter(|r| r.active()) {
            enfeeble(s, spell, status, round);
        }
    }
    Ok(())
}
fn enfeeble(
    s: &mut State,
    spell: &crate::blue_catalog::BlueSpell,
    status: crate::spellbook::Spell,
    round: crate::practice::Round,
) {
    let id = round.opponent.npc_id();
    let bonus = affinity_accuracy(id, spell.element) + s.blue_book.magic_accuracy();
    // A status is resisted past a half.
    let (rate, _) = super::magic_landing(s, spell.native, round, bonus, false);
    let divisor = super::magic_divisor(s, (rate, 1));
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let applied = divisor > 0 && {
        let target = crate::pets::Target::Enemy(id);
        let sleep = matches!(status, crate::spellbook::Spell::Sleep);
        if sleep && super::bard_sleep_actions::sleep_blocked(s, target, status) {
            false
        } else {
            let landed = control_ops!(s).apply(id, status, u16::from(divisor));
            if sleep {
                super::bard_sleep_actions::sleep_landed(s, target, status, landed);
            }
            landed
        }
    };
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BlueMagicEnfeeble {
            native: spell.native,
            opponent: round.opponent,
            applied,
        },
    );
}
impl Authority {
    /// Chain Affinity, Burst Affinity or Azure Lore: the policy, a main Blue
    /// Mage at the ability's level, alive and able to act; Azure Lore also
    /// needs a clear shared two-hour special.
    pub(super) fn use_blue_ability(&mut self, a: crate::blue_set::Ability) -> bool {
        if self
            .state
            .blue_menu_blocker(Command::UseBlueAbility(a), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.blue_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage) < a.level()
            || s.health.hp == 0
            || s.player_action_blocked()
            || a == crate::blue_set::Ability::AzureLore && s.shared_special_recast() > 0
        {
            return false;
        }
        if !s.blue_book.use_ability(a) {
            return false;
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(match a {
                crate::blue_set::Ability::ChainAffinity => "You use Chain Affinity.",
                crate::blue_set::Ability::BurstAffinity => "You use Burst Affinity.",
                crate::blue_set::Ability::AzureLore => "You use Azure Lore.",
            }),
        );
        true
    }
}
/// The shared Dispel consumer (same precedence as the Dispel spell): the
/// Bard-effect store when adopted, otherwise Maat's own saved effects.
pub(super) fn dispel_one(s: &mut State, id: u32, roll: u16) -> bool {
    if s.bard_enfeebling_available {
        super::bard_enfeebling_actions::dispel_target(s, crate::pets::Target::Enemy(id), roll)
    } else {
        s.maat_opponent(id) && s.maat.dispel(roll).is_some()
            || super::monster_skill_actions::dispel(s, id)
    }
}
/// Authored Lowing Plague: every 3 s, up to 10 tracked enemy TP drained.
pub const PLAGUE_PERIOD: u64 = 180;
pub const PLAGUE_TP: u16 = 10;
/// Authored Feather Tickle TP drain.
pub const FEATHER_TICKLE_TP: u16 = 100;
/// Voracious Trunk (authored): the shared dispel, and a stolen Maat
/// Protect/Shell is granted to the caster through the shared support store
/// when that store's policy is adopted. Bard-store effects are only removed.
pub(super) fn steal_one(s: &mut State, id: u32, roll: u16) -> bool {
    if s.bard_enfeebling_available || !s.maat_opponent(id) {
        return dispel_one(s, id, roll);
    }
    let Some(spell) = s.maat.dispel(roll) else {
        return false;
    };
    if s.health.hp > 0 && s.real_magic.support_enabled() {
        s.real_magic.effects.apply(0, spell);
    }
    true
}
/// Blue Magic dispels: one beneficial effect removed from the engaged target
/// through the shared Dispel consumer.
fn dispels(name: &str) -> bool {
    matches!(name, "Blank Gaze" | "Geist Wall")
}
/// A stat-down (or, with `None`, a dispel) on the engaged target within
/// 20 m: one shared draw against the threshold plus affinity; a landed mark
/// replaces any earlier one. ENGINE: the engine holds one mark at a time, so an
/// area spell marks its target alone; the others it covers are only drawn into
/// the fight (Geist Wall takes an effect from each).
fn release_down(
    s: &mut State,
    spell: &crate::blue_catalog::BlueSpell,
    down: Option<crate::blue_set::Down>,
) -> Result<(), String> {
    let Some(main) = s.practice.filter(|r| r.active()) else {
        return Ok(());
    };
    if !ranged_reachable(s, 20.) {
        return Ok(());
    }
    let main = main.opponent.npc_id();
    for id in struck(s, spell.native, main)? {
        if down.is_some() && id != main {
            continue;
        }
        if let Some(round) = s.round_for_actor(id).filter(|r| r.active()) {
            lower(s, spell, down, round)?;
        }
    }
    Ok(())
}
fn lower(
    s: &mut State,
    spell: &crate::blue_catalog::BlueSpell,
    down: Option<crate::blue_set::Down>,
    round: crate::practice::Round,
) -> Result<(), String> {
    let id = round.opponent.npc_id();
    let bonus = affinity_accuracy(id, spell.element) + s.blue_book.magic_accuracy();
    let (rate, _) = super::magic_landing(s, spell.native, round, bonus, false);
    let roll = s.tactical.skills.percentile();
    let divisor = crate::magic_hit::divisor(u32::from(roll) * 10_000 + 5_000, rate, 1);
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let mut applied = divisor > 0;
    if applied {
        match down {
            Some(down) => s.blue_book.apply_down(down, id),
            // Feather Tickle (authored): drains up to 100 TP from the shared
            // enemy TP view; landed means some TP was actually removed.
            None if spell.name == "Feather Tickle" => {
                applied =
                    super::enemy_tp::drain(s, crate::pets::Target::Enemy(id), FEATHER_TICKLE_TP)?
                        > 0;
            }
            None if spell.name == "Voracious Trunk" => {
                applied = steal_one(s, id, u16::from(roll));
            }
            None => applied = dispel_one(s, id, u16::from(roll)),
        }
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BlueMagicEnfeeble {
            native: spell.native,
            opponent: round.opponent,
            applied,
        },
    );
    Ok(())
}
/// Blue Magic self-buffs that share an ordinary support effect (authored
/// mapping): Zephyr Mantle's images are Blink's, Refueling is Haste.
fn support(name: &str) -> Option<crate::spellbook::Spell> {
    use crate::spellbook::Spell;
    Some(match name {
        "Zephyr Mantle" => Spell::Blink,
        "Refueling" => Spell::Haste,
        _ => return None,
    })
}
/// Stoneskin-style Blue Magic shields (authored absorption capacity).
fn shield(name: &str) -> Option<u16> {
    match name {
        "Metallic Body" => Some(100),
        "Diamondhide" => Some(250),
        _ => None,
    }
}
/// Self-Destruct: actual HP damage equal to the caster's current HP
/// (authored) to the engaged target within 6 m and every enemy round it, then
/// the caster is knocked out; the next frame settles the KO through the ordinary loss path.
fn release_self_destruct(s: &mut State, native: u16) -> Result<(), String> {
    let Some(main) = s.practice.filter(|r| r.active()) else {
        return Ok(());
    };
    if s.health.hp == 0 || !ranged_reachable(s, 6.) {
        return Ok(());
    }
    for id in struck(s, native, main.opponent.npc_id())? {
        if let Some(round) = s.round_for_actor(id).filter(|r| r.active()) {
            burst(s, native, round)?;
        }
    }
    s.health.hp = 0;
    if let Some(r) = s.practice.as_mut() {
        r.player_hp = 0;
    }
    Ok(())
}
fn burst(s: &mut State, native: u16, mut round: crate::practice::Round) -> Result<(), String> {
    let id = round.opponent.npc_id();
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let before = round.enemy_hp;
    round.enemy_hp = round.enemy_hp.saturating_sub(s.health.hp);
    if round.enemy_hp == 0 {
        round.finish(crate::practice::Outcome::Won);
    }
    let amount = before - round.enemy_hp;
    store_control_round(s, round)?;
    if amount > 0 {
        hurt_control_target(s, id, true);
        enmity_damage(s, id, 0, amount);
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BlueMagicHit {
            native,
            opponent: round.opponent,
            amount,
        },
    );
    beaten(s, round)
}
/// The reward for a foe a spell brought down: the engaged one or another.
fn beaten(s: &mut State, round: crate::practice::Round) -> Result<(), String> {
    if round.outcome != crate::practice::Outcome::Won {
        return Ok(());
    }
    if s.practice.is_some_and(|r| r.opponent == round.opponent) {
        award_victory(s)
    } else {
        award_control_secondary(s, round)
    }
}
/// Authored Blue Magic self-heal potency: 20 + 3 × native level.
fn healing_potency(level: u8) -> u16 {
    20 + 3 * u16::from(level)
}
/// Authored magical Blue Magic potency (before Maat's factor and the
/// resistance divisor): 40 + 4 × native level. Not a certified retail value.
fn magical_potency(level: u8) -> u16 {
    40 + 4 * u16::from(level)
}
/// The authored affinity (a resistance) as magic accuracy, where
/// LandSandBoat does not rank the monster.
pub(super) fn affinity_accuracy(id: u32, element: u8) -> i16 {
    if crate::magic_hit::ranked(id) {
        0
    } else {
        -affinity(id, element)
    }
}
/// The enemy's authored affinity for a resource element id (0..=6).
pub(super) fn affinity(id: u32, element: u8) -> i16 {
    use crate::enemies::Element as E;
    let e = match element {
        0 => E::Fire,
        1 => E::Ice,
        2 => E::Wind,
        3 => E::Earth,
        4 => E::Lightning,
        5 => E::Water,
        6 => E::Light,
        _ => return 0,
    };
    crate::enemies::builtin()
        .ok()
        .and_then(|catalog| catalog.actor(id).ok())
        .map_or(0, |enemy| i16::from(enemy.resistance_adjustment(e)))
}
/// Authored physical Blue Magic multiplier (percent of the player's weapon
/// base): 100 + 2 × native level. Not a certified retail fTP.
fn multiplier(level: u8) -> u32 {
    100 + 2 * u32::from(level)
}

/// Accepted frames: a blocked caster is interrupted (MP and recast
/// returned); a completed physical spell strikes the current engaged target.
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if s.health.hp == 0 {
        s.blue_book.knocked_out();
    }
    // A Blue Mage of a lower level (a support job, for one) holds fewer
    // spells. A level restriction drops none: they return with the level.
    let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::BlueMage);
    if level > 0 && s.career.level_cap().is_none() && s.blue_book.validate(level).is_err() {
        s.blue_book.fit(level);
    }
    if s.blue_book
        .down_target()
        .is_some_and(|t| s.combat_target() != Some(t))
    {
        s.blue_book.clear_down();
    }
    if let Some(id) = s.blue_book.down_target() {
        if s.blue_book.down_on(id) == Some(crate::blue_set::Down::Plague)
            && s.clock.ticks().is_multiple_of(PLAGUE_PERIOD)
        {
            super::enemy_tp::drain(s, crate::pets::Target::Enemy(id), PLAGUE_TP)?;
        }
    }
    if s.blue_book.pending().is_some() && cast_blocked(s) {
        let mp = s
            .blue_book
            .pending_native()
            .and_then(crate::blue_catalog::by_native)
            .map_or(0, |spell| spell.mp);
        if s.blue_book.interrupt() {
            s.magic.owe(mp);
        }
    }
    s.blue_book.tick();
    let Some(native) = s.blue_book.take_ready() else {
        return Ok(());
    };
    super::train_magic(s, native, s.practice.filter(|r| r.active()));
    let spell =
        crate::blue_catalog::by_native(native).ok_or("Released Blue Magic lacks its row")?;
    if let Some(capacity) = shield(spell.name) {
        // Stoneskin-style absorption through the trusted shared path
        // (authored capacity, 5 minutes): its own policy, family settlement
        // and refusal while a pool is active apply.
        s.apply_absorption(0, capacity, 300 * 60);
        return Ok(());
    }
    if spell.name == "Plasma Charge" {
        // Shock Spikes through the shared complete-magic effect (authored
        // mapping; strength at the caster's level). The store keeps its own
        // additional-magic policy; without it the cast has no effect.
        if s.health.hp > 0 && s.real_magic.additional_enabled() {
            let spikes = crate::spellbook::Spell::ShockSpikes;
            let power = crate::complete_magic::strength(
                spikes,
                crate::melee_skills::career_level(s.career),
            );
            super::complete_spells::cm_apply(s, 0, spikes, power)?;
        }
        return Ok(());
    }
    if let Some(effect) = support(spell.name) {
        // The shared support store keeps its own policy (support adoption)
        // and its potency rule; without it the cast is paid with no effect.
        if s.health.hp > 0 && s.real_magic.support_enabled() {
            s.real_magic.effects.apply(0, effect);
        }
        return Ok(());
    }
    if let Some(buff) = spell.buff() {
        if s.health.hp > 0 {
            s.blue_book.apply_buff(buff);
        }
        return Ok(());
    }
    if let Some(down) = crate::blue_set::Down::for_spell(spell.name) {
        return release_down(s, spell, Some(down));
    }
    if dispels(spell.name) || spell.name == "Voracious Trunk" || spell.name == "Feather Tickle" {
        return release_down(s, spell, None);
    }
    if let Some(status) = control(native) {
        return release_enfeebling(s, spell, status);
    }
    if spell.healing {
        let percent = s.blue_book.empower(false, false);
        let amount = (u32::from(healing_potency(spell.level)) * percent / 100) as u16;
        let before = s.health.hp;
        if s.health.hp > 0 && s.player_heal(amount) {
            if let Some(r) = s.practice.as_mut() {
                r.player_hp = s.health.hp;
            }
        }
        // Exuviation also removes one ailment through the shared Erase
        // consumer (authored mapping; the same selection order as Erase).
        if spell.name == "Exuviation" && s.health.hp > 0 {
            s.remove_erase_ailment(0);
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::BlueMagicHealed {
                native,
                amount: s.health.hp - before,
            },
        );
        return Ok(());
    }
    let Some(main) = s.practice.filter(|r| r.active()) else {
        return Ok(());
    };
    if spell.name == "Self-Destruct" {
        return release_self_destruct(s, native);
    }
    let magical = spell.magical || drain(native).is_some() || spell.name == "1000 Needles";
    if !ranged_reachable(s, if magical { 20. } else { 6. }) {
        return Ok(());
    }
    let main = main.opponent.npc_id();
    // Convergence holds an area spell to its target.
    let targets = if magical && s.job_kit.active(crate::job_kit::Effect::Convergence) {
        vec![main]
    } else {
        struck(s, native, main)?
    };
    // An affinity raises the whole cast and is spent once, by the first hit.
    let mut empowered = None;
    for id in targets {
        if let Some(round) = s.round_for_actor(id).filter(|r| r.active()) {
            strike(s, spell, round, magical, &mut empowered)?;
        }
    }
    Ok(())
}
fn strike(
    s: &mut State,
    spell: &crate::blue_catalog::BlueSpell,
    mut round: crate::practice::Round,
    magical: bool,
    empowered: &mut Option<u32>,
) -> Result<(), String> {
    let native = spell.native;
    let id = round.opponent.npc_id();
    let a = crate::physical::player(s);
    let d = crate::physical::enemy(s, round);
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let rate = crate::melee_skills::hit_rate(a.accuracy, d.evasion, a.level, d.level);
    let amount = if spell.name == "1000 Needles" {
        // Authored fixed damage, divided only by the shared resist draw.
        let threshold = crate::control_magic::resist_threshold(
            crate::melee_skills::career_level(s.career),
            crate::melee_skills::foe_level(round),
        );
        let divisor =
            crate::control_magic::resist_divisor(s.tactical.skills.percentile(), threshold);
        if divisor == 0 {
            0
        } else {
            let before = round.enemy_hp;
            round.enemy_hp = round.enemy_hp.saturating_sub(1000 / u16::from(divisor));
            if round.enemy_hp == 0 {
                round.finish(crate::practice::Outcome::Won);
            }
            before - round.enemy_hp
        }
    } else if magical {
        let converged = kit_99::converge(s);
        let bonus =
            affinity_accuracy(id, spell.element) + s.blue_book.magic_accuracy() + converged as i16;
        let landing = super::magic_landing(s, spell.native, round, bonus, false);
        let divisor = super::magic_divisor(s, landing);
        if divisor == 0 {
            0
        } else {
            let percent = *empowered.get_or_insert_with(|| s.blue_book.empower(false, true));
            let base = (u32::from(magical_potency(spell.level)) * percent / 100) as u16;
            // The shared player magic attack bonus (traits, merits, Blue
            // buffs) applies to Blue nukes.
            let base = s.magic_atk_potency(base);
            let base = crate::job_traits::scale_up(base, converged);
            let base = s.magic_damage_on(spell.native, id, base, false);
            let base = if spell.name.ends_with("Breath") {
                let more = s.gear(crate::gear_mods::Mod::BreathDamage).clamp(0, 100);
                crate::job_traits_extra::scale_up(base, more as u16)
            } else {
                base
            };
            // Sound Blast's mark (authored): +10% Blue Magic damage taken.
            let base = if s.blue_book.down_on(id) == Some(crate::blue_set::Down::MagicDefense) {
                (u32::from(base) * 110 / 100) as u16
            } else {
                base
            };
            let base = if s.maat_opponent(id) {
                s.maat.magic_damage(base)
            } else {
                base
            };
            let before = round.enemy_hp;
            round.elemental_spell(base / u16::from(divisor));
            before - round.enemy_hp
        }
    } else if s.tactical.skills.roll(rate) {
        // Physical Potency merit (authored +2% per rank).
        let percent = *empowered.get_or_insert_with(|| s.blue_book.empower(true, false))
            * (100 + s.blue_book.physical_percent())
            / 100;
        let percent = percent * kit_99::correlation(s, native, id) / 1000;
        let base = u32::from(a.damage) * multiplier(spell.level) / 100 * percent / 100;
        let pdif = s.tactical.skills.sample_below(1_000_001);
        let fuzz = s.tactical.skills.sample_below(51);
        let damage =
            crate::physical::weapon_skill_damage_with_draws(a, d, base, false, pdif, fuzz, false);
        let before = round.enemy_hp;
        round.enemy_hp = round.enemy_hp.saturating_sub(damage);
        if round.enemy_hp == 0 {
            round.finish(crate::practice::Outcome::Won);
        }
        before - round.enemy_hp
    } else {
        0
    };
    store_control_round(s, round)?;
    if amount > 0 {
        hurt_control_target(s, id, true);
        enmity_damage(s, id, 0, amount);
        // Drains return the actual damage dealt (authored: 1:1).
        match drain(native) {
            Some(Drain::Hp) if s.health.hp > 0 => {
                let before = s.health.hp;
                if s.player_heal(amount) {
                    if let Some(r) = s.practice.as_mut() {
                        r.player_hp = s.health.hp;
                    }
                }
                s.battle.push(
                    s.clock.ticks(),
                    crate::battle::Kind::BlueMagicHealed {
                        native,
                        amount: s.health.hp - before,
                    },
                );
            }
            Some(Drain::Mp) => {
                let cap = s.resource_caps().mp;
                s.magic.mana = s.magic.mana.saturating_add(amount).min(cap);
            }
            _ => {}
        }
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BlueMagicHit {
            native,
            opponent: round.opponent,
            amount,
        },
    );
    beaten(s, round)
}

/// Authored Blue Mage Maat strike damage (doubled in its Azure Lore window).
pub const MAAT_STRIKE: u16 = 120;

/// Blue Mage Maat's requests: a physical Blue Magic strike on the player
/// through the shared player damage path; Azure Lore only opens the window
/// (already set by the controller). The shared loop logged the event.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    use crate::maat::Event;
    let azure = match event {
        Event::BlueStrike { azure } => azure,
        Event::AzureLore => {
            if s.maat.job() != Some(crate::jobs::Job::BlueMage) {
                return Err("Azure Lore lacks its Blue Mage Maat trial".into());
            }
            return Ok(true);
        }
        _ => return Ok(false),
    };
    if s.maat.job() != Some(crate::jobs::Job::BlueMage) {
        return Err("Blue Magic strike lacks its Blue Mage Maat trial".into());
    }
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == actor)
    else {
        return Ok(true);
    };
    hurt_player(s, if azure { MAAT_STRIKE * 2 } else { MAAT_STRIKE });
    round.player_hp = s.health.hp;
    s.practice = Some(round);
    Ok(true)
}

impl State {
    /// Preview of `ClaimBlueArtifact` for the current round evidence.
    pub fn blue_artifact_blocker(
        &self,
        piece: crate::artifact_chains::Piece,
    ) -> Option<&'static str> {
        let round = self.practice;
        if !self.blue_available {
            return Some("This catalog lacks the Blue Mage policy");
        }
        crate::blue_artifacts::blocker(self.career, self.inventory, self.blue_book, piece)
            .or_else(|| {
                (self.moving
                    || self.blue_book.pending().is_some()
                    || self.real_magic.cast().is_some())
                .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                (self.storage.count(crate::blue_artifacts::step(piece).item) > 0)
                    .then_some("This Blue Mage artifact is already stored")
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
                    crate::blue_artifacts::placement(piece),
                    round,
                ) {
                    Ok(live) => crate::blue_artifacts::live_blocker(piece, live),
                    Err(reason) => Some(reason),
                }
            })
            .or_else(|| {
                self.area
                    .is_none()
                    .then_some("Visit the Blue Mage artifact location")
            })
    }
}
impl Authority {
    /// Claim an earned Blue Mage artifact; staged and atomic.
    pub(super) fn claim_blue_artifact(
        &mut self,
        piece: crate::artifact_chains::Piece,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.blue_artifact_blocker(piece).is_some() {
            return Ok(false);
        }
        let Some(area) = self.state.area.clone() else {
            return Ok(false);
        };
        let round = self.state.practice;
        let Ok(live) = self.state.bard_artifact_evidence_for_round(
            &area,
            crate::blue_artifacts::placement(piece),
            round,
        ) else {
            return Ok(false);
        };
        let mut next = self.state.clone();
        let Some(item) = crate::blue_artifacts::claim(
            next.career,
            &mut next.inventory,
            &mut next.blue_book,
            piece,
            live,
        )?
        else {
            return Ok(false);
        };
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: crate::blue_artifacts::placement(piece).actor,
                item,
            },
        );
        self.state = next;
        Ok(true)
    }
}

impl Authority {
    /// Spend one shared merit point on a Blue Mage row: main Blue Mage 75,
    /// the policy and the row/group caps; staged and atomic.
    pub(super) fn spend_blue_merit(&mut self, m: crate::blue_set::Merit) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.blue_available
            || s.career.main() != Some(crate::jobs::Job::BlueMage)
            || crate::melee_skills::career_level(s.career) < crate::blue_set::MERIT_LEVEL
            || !s.blue_book.merit_admits(m)
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut book = s.blue_book;
        if pool.spend_point().is_err() || !book.add_merit(m) {
            return Ok(false);
        }
        book.validate(crate::melee_skills::career_level(s.career))?;
        self.state.merits = pool;
        self.state.blue_book = book;
        Ok(true)
    }
    /// Refund every Blue Mage merit rank; set spells beyond the plain point
    /// cap are dropped from the end, as after a level change.
    pub(super) fn respec_blue_merits(&mut self) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.blue_available
            || s.career.main() != Some(crate::jobs::Job::BlueMage)
            || s.blue_book.merits_spent() == 0
            || s.blue_book.busy()
        {
            return Ok(false);
        }
        let level = crate::melee_skills::career_level(s.career);
        let mut pool = s.merits;
        let mut book = s.blue_book;
        let count = book.clear_merits(level);
        pool.refund_points(u32::from(count))?;
        book.validate(level)?;
        self.state.merits = pool;
        self.state.blue_book = book;
        Ok(true)
    }
}

impl State {
    /// Read-only Blue Magic set/cast and job-action preview, shared with commands.
    pub fn blue_menu_blocker(&self, command: Command, moving: bool) -> Option<&'static str> {
        // A job ability is used on the run.
        let moving = moving && crate::ability_effects::used_ability(&command).is_none();
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        use crate::jobs::Job;
        if let Command::ClaimBlueArtifact(piece) = command {
            return self.blue_artifact_blocker(piece);
        }
        if !self.blue_available {
            return Some("This catalog lacks the Blue Mage policy");
        }
        let level = crate::melee_skills::job_level(self.career, crate::jobs::Job::BlueMage);
        // The SP abilities and the merits stay with the main job.
        let main_only = matches!(
            command,
            Command::UseBlueAbility(crate::blue_set::Ability::AzureLore)
                | Command::SpendBlueMerit(_)
                | Command::RespecBlueMerits
        );
        if level == 0 || main_only && self.career.main() != Some(Job::BlueMage) {
            return Some(if main_only {
                "Blue Mage main job required"
            } else {
                "Blue Mage main or support job required"
            });
        }
        let mut book = self.blue_book;
        let ready = match command {
            Command::SetBlueSpell(native) => {
                !moving
                    && !self.practice.is_some_and(|r| r.active())
                    && self.health.hp > 0
                    && book.set_spell(native, level).unwrap_or(false)
            }
            Command::UnsetBlueSpell(native) => {
                !moving
                    && !self.practice.is_some_and(|r| r.active())
                    && self.health.hp > 0
                    && book.unset_spell(native)
            }
            Command::CastBlueMagic(native) => {
                let Some(spell) = crate::blue_catalog::by_native(native) else {
                    return Some("Unknown Blue Magic");
                };
                if !book.knows(native) {
                    return Some("Learn this Blue Magic from a defeated enemy first");
                }
                if !book.is_set(native) {
                    return Some("Set this Blue Magic first");
                }
                let self_target = on_oneself(spell);
                if !self_target {
                    let reach = if spell.physical { 6. } else { 20. };
                    if let Some(reason) = self.hostile_cast_blocker(reach) {
                        return Some(reason);
                    }
                }
                let supported = spell.physical
                    || spell.magical
                    || drain(native).is_some()
                    || matches!(
                        spell.name,
                        "Self-Destruct"
                            | "1000 Needles"
                            | "Voracious Trunk"
                            | "Feather Tickle"
                            | "Plasma Charge"
                    )
                    || crate::blue_set::Down::for_spell(spell.name).is_some()
                    || dispels(spell.name)
                    || self_target
                    || control(native).is_some();
                supported
                    && level >= spell.level
                    && !moving
                    && !cast_blocked(self)
                    && self.magic.mana >= spell.mp
                    && book.begin(native)
            }
            Command::UseBlueAbility(a) => {
                level >= a.level()
                    && self.health.hp > 0
                    && !self.player_action_blocked()
                    && (a != crate::blue_set::Ability::AzureLore
                        || self.shared_special_recast() == 0)
                    && book.use_ability(a)
            }
            Command::SpendBlueMerit(m) => {
                !moving
                    && level >= crate::blue_set::MERIT_LEVEL
                    && self.merits.points() > 0
                    && book.add_merit(m)
            }
            Command::RespecBlueMerits => !moving && book.merits_spent() > 0 && !book.busy(),
            _ => return Some("Not a Blue Mage menu action"),
        };
        (!ready)
            .then_some("Level, target, MP, set points, recast or merit requirements are not met")
    }
}
