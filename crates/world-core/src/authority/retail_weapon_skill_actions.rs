//! re784: the retail weapon skills' own host rules (crate::retail_weapon_skills):
//! who takes a shared Puppetmaster id, the quest-row station steps, the
//! magical and special resolvers, the added effects and the MP rows.
use super::puppetmaster_auxiliary_actions as aux;
use super::*;
use crate::{
    jobs::Job,
    pets::Target,
    retail_weapon_skills::{self as retail, Gate, Kind, Quest, Row},
    skillchains::Element,
    spellbook::Spell,
    weapon_skills::Id,
};

/// The authored gil price of a retail quest row's station step (the same
/// price the WSU1 and Samurai station steps already take).
pub(super) const QUEST_FEE: u32 = crate::weapon_skill_unlocks::FEE;

/// A Puppetmaster keeps the auxiliary and toolkit rows that share a retail id.
pub(super) fn pup_owned(s: &State, id: Id) -> bool {
    s.career.main() == Some(Job::Puppetmaster)
        && (crate::puppetmaster_auxiliary::requires_policy(id)
            || crate::puppetmaster_toolkit_master::native_row(id).is_some())
}

/// The retail row `id` resolves as for this career (none for a Puppetmaster's
/// own shared rows).
pub(super) fn row(s: &State, id: Id) -> Option<&'static Row> {
    retail::row(id).filter(|_| !pup_owned(s, id))
}

/// Whether the quest row's station step is done.
pub(super) fn quest_learned(s: &State, id: Id) -> bool {
    match retail::quest(id) {
        None => true,
        Some(Quest::Placeholder(p)) => {
            s.weapon_skill_unlocks.learned(p)
                || (p == Id::QuestedPolearm
                    && s.career.main() == Some(Job::Dragoon)
                    && s.dragoon_rewards.quested_weapon_skill())
                || (p == Id::QuestedStaff
                    && s.career.main() == Some(Job::Summoner)
                    && s.summoner_rewards.quested_weapon_skill())
                || (p == Id::QuestedAxe
                    && s.career.main() == Some(Job::Beastmaster)
                    && s.beastmaster_rewards.quested_weapon_skill())
        }
        Some(Quest::Samurai) => s.samurai_rewards.quested_weapon_skill(),
        Some(Quest::Own(bit)) => s.weapon_skill_unlocks.learned_bit(bit),
    }
}

/// The use gate a retail row adds: a quest row before its station step.
pub(super) fn use_blocker(s: &State, id: Id) -> Option<&'static str> {
    let r = row(s, id)?;
    // re794: with retail merits a merit row is learned by its merit's first
    // upgrade (LandSandBoat's wsunlock), and used from main level 96.
    if r.gate == Gate::Merit && s.merits.retail.active() {
        if !s
            .merits
            .retail
            .knows_weapon_skill(&crate::retail_merits::weapon_skill_key(r.name))
        {
            return Some("Raise this weapon skill's merit first (merit menu)");
        }
        if crate::melee_skills::career_level(s.career) < crate::retail_merits::WEAPON_SKILL_LEVEL {
            return Some("Merit weapon skills need main job level 96");
        }
    }
    (r.gate == Gate::Quest && !quest_learned(s, id))
        .then_some("Complete this weapon skill's quest at your home job station first")
}

/// The station step a quest row with its own WSU1 bit takes: main job at the
/// earned level cap, the row's skill earned, the fee.
pub(super) fn own_quest_blocker(s: &State, id: Id) -> Option<&'static str> {
    let r = retail::row(id)?;
    if s.weapon_skill_unlocks.learned_bit(match retail::quest(id) {
        Some(Quest::Own(bit)) => bit,
        _ => return Some("This weapon skill is earned by combat skill"),
    }) {
        return Some("Weapon skill already awakened");
    }
    let Some(main) = s.career.main() else {
        return Some("Earned campaign job required");
    };
    if !r.permits(main) {
        return Some("Job does not permit this weapon skill");
    }
    if crate::melee_skills::career_level(s.career) < crate::weapon_skill_unlocks::LEVEL {
        return Some("Main job must reach the earned level cap");
    }
    if s.tactical.skills.effective(s.career, r.family) < r.level {
        return Some("Earn the required combat skill");
    }
    if s.wallet.gil() < QUEST_FEE {
        return Some("Not enough gil");
    }
    None
}

/// The resistance proxy spell of an element (the engine's own elemental
/// resistance reads a spell of that element).
fn proxy(element: Element) -> Spell {
    match element {
        Element::Fire => Spell::Fire,
        Element::Ice => Spell::Blizzard,
        Element::Wind => Spell::Aero,
        Element::Earth => Spell::Stone,
        Element::Lightning => Spell::Thunder,
        Element::Water => Spell::Water,
        Element::Light => Spell::Banish,
        Element::Darkness => Spell::Bio,
    }
}

/// A magical row's damage on the engaged enemy: the retail formula
/// (`retail::magical_damage`) divided by the engine's elemental resistance.
pub(super) fn magical_amount(
    s: &State,
    r: &Row,
    tp: u16,
    friendly: crate::physical::Fighter,
    enemy: crate::physical::Fighter,
    opponent: crate::practice::Opponent,
) -> u16 {
    let raw = retail::magical_damage(
        r.id,
        tp,
        crate::melee_skills::career_level(s.career),
        friendly.stats.0,
        enemy.stats.get(crate::attributes::Attribute::Intelligence),
    );
    let spell = proxy(r.element.unwrap_or(Element::Light));
    let divisor = aux::magic_divisor(s, Target::Enemy(opponent.npc_id()), spell, enemy.level);
    raw.checked_div(u32::from(divisor))
        .unwrap_or(0)
        .min(u32::from(u16::MAX)) as u16
}

/// The landed retail row's added effect on the engaged enemy, onto the
/// enemy-status store of its kind. The chance and the resistance draw from the
/// saved melee stream only when the row has an effect the engine applies.
pub(super) fn added_effect(
    s: &mut State,
    id: Id,
    opponent: crate::practice::Opponent,
    tp: u16,
    landed: bool,
) -> Result<(), String> {
    let Some(r) = row(s, id) else { return Ok(()) };
    // Shield Break keeps its own evasion-down path (the WSE1 field).
    if !landed || r.id == Id::ShieldBreak || !s.practice.is_some_and(|p| p.active()) {
        return Ok(());
    }
    let Some((added, chance, ticks)) = retail::added_quote(id, tp) else {
        return Ok(());
    };
    let Some(spell) = added.status.spell() else {
        return Ok(());
    };
    let target = Target::Enemy(opponent.npc_id());
    if !aux::current_hostile(s, target) {
        return Ok(());
    }
    if added.chance.is_some() && !s.tactical.skills.roll(chance) {
        return Ok(());
    }
    let divisor = aux::control_divisor(s, target, spell);
    if divisor == 0 {
        return Ok(());
    }
    let ticks = (ticks / divisor).min(crate::control_magic::duration(spell));
    if ticks == 0 {
        return Ok(());
    }
    if control_ops!(s).apply_duration(opponent.npc_id(), spell, ticks) {
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::WeaponSkillStatus {
                opponent,
                id,
                status: added.status,
            },
        );
    }
    Ok(())
}

/// The MP rows (Energy Steal, Energy Drain, Starlight, Moonlight) for a job
/// other than Puppetmaster: the same MP quotes and recipients as the
/// auxiliary rows, paid by the ordinary weapon-skill payment.
pub(super) fn mp_row(s: &mut State, id: Id, tp: u16) -> Result<(), String> {
    let skill = s.tactical.skills.effective(s.career, id.family());
    match id {
        Id::PupEnergySteal | Id::PupEnergyDrain => {
            let round = s.practice.ok_or("MP weapon skill requires its enemy")?;
            aux::drain(s, id, Target::Enemy(round.opponent.npc_id()), tp, skill)
        }
        Id::PupStarlight => aux::recover(s, id, tp, skill, false),
        Id::PupMoonlight => aux::recover(s, id, tp, skill, true),
        _ => Err("Not an MP weapon skill".into()),
    }
}

/// Whether `id` is resolved by [`mp_row`] for this career.
pub(super) fn is_mp_row(s: &State, id: Id) -> bool {
    row(s, id).is_some_and(|r| r.kind == Kind::Special) && id != Id::SpiritsWithin
}

/// Spirit Taker returns the damage it deals as MP (LandSandBoat `addMP`).
pub(super) fn spirit_taker_mp(s: &mut State, id: Id, amount: u16) {
    if id == Id::SpiritTaker && !pup_owned(s, id) {
        let cap = s.resource_caps().mp;
        s.magic.mana = s.magic.mana.saturating_add(amount).min(cap);
    }
}

impl State {
    /// The retail row `id` resolves as for this career (none for a
    /// Puppetmaster's own shared auxiliary and toolkit rows).
    pub fn retail_weapon_skill(&self, id: Id) -> Option<&'static Row> {
        row(self, id)
    }
    /// Whether a retail quest row's station step is done (true for a row
    /// that has none).
    pub fn retail_weapon_skill_quest_learned(&self, id: Id) -> bool {
        quest_learned(self, id)
    }
}

impl Authority {
    /// An MP row for a job other than Puppetmaster: the ordinary payment, the
    /// MP quote, then the Dragoon master's completion hook as every other row.
    pub(super) fn use_retail_mp_weapon_skill(&mut self, id: Id) -> Result<bool, String> {
        if self.state.weapon_skill_blocker(id).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let drains = matches!(id, Id::PupEnergySteal | Id::PupEnergyDrain);
        if drains && self.state.practice.is_none_or(|r| !r.active()) {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let current = next.tactical.amount();
        let payment = next
            .samurai
            .weapon_skill_payment(current)
            .ok_or("Accepted weapon skill lacks its TP cost")?;
        let actor = next.practice.map_or(0, |r| r.opponent.npc_id());
        if payment.mode > 0
            && !next.samurai.accept_weapon_skill(
                payment,
                id,
                actor,
                next.area.as_ref().map_or(0, |a| a.binding().scene),
                false,
            )
        {
            return Err("Samurai WS payment disagrees with admission".into());
        }
        next.tactical.clear();
        next.tactical.weapon_skill_return(current - payment.cost);
        puppetmaster_auxiliary_shared::commit_recovery(&mut next)?;
        mp_row(&mut next, id, payment.effective_tp)?;
        let target = if drains {
            Target::Enemy(actor)
        } else {
            Target::Friendly(crate::pets::Recipient::Player)
        };
        master_completion::instant_weapon_skill(
            &mut next,
            id,
            target,
            payment.cost,
            payment.effective_tp,
        )?;
        self.state = next;
        Ok(true)
    }
    /// The station step of a quest row with its own WSU1 bit.
    pub(super) fn learn_own_retail_quest(&mut self, id: Id) -> Result<bool, String> {
        let Some(Quest::Own(bit)) = retail::quest(id) else {
            return Ok(false);
        };
        if self.state.merit_station_blocker().is_some()
            || own_quest_blocker(&self.state, id).is_some()
            || self.movement != Vec2::ZERO
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.weapon_skill_unlocks.learn_bit(bit) || !next.wallet.debit(QUEST_FEE) {
            return Ok(false);
        }
        next.weapon_skill_unlocks.validate()?;
        self.state = next;
        Ok(true)
    }
}
