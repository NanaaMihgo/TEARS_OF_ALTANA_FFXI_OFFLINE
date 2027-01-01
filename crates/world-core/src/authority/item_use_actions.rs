//! The uses of items (`crate::item_uses`): what refuses one, the time it
//! takes, what it does, and what of it lasts.
//!
//! `Command::Craft(CraftIntent::Use(id))` starts a use, of an item the
//! character holds or of a worn piece. Moving, falling or a status that stops
//! every action breaks it off and keeps the item; `Command::CancelItemUse`
//! does too. An engaged player stays engaged: the swing waits.
use super::*;
use crate::{
    battle::Kind,
    complete_magic as cm,
    item_uses::{self as uses, Act, Event, Points, Row, Using},
    meals::Cure,
    monster_skills as ms,
    spellbook::Spell,
    warp_network as wn,
};

fn log(state: &mut State, event: Event) {
    state.battle.push(state.clock.ticks(), Kind::Item(event));
}

/// The strength an item's timed spell has: the spell's own at the top level
/// (LandSandBoat's scripts give the items fixed powers near it).
fn power(s: Spell, level: u8) -> u16 {
    match s {
        // Spartan Hoplon's Phalanx.
        Spell::Phalanx => 10,
        _ => cm::strength(s, level),
    }
}

impl State {
    fn timed_spell(&self, category: u16) -> Option<cm::TimedEffect> {
        let effects = &self.real_magic.additional.effects;
        if self.mixed.owners.used() {
            effects.expanded(&self.mixed.complete_magic).at(0, category)
        } else {
            effects.at(0, category)
        }
    }
    fn end_timed_spell(&mut self, category: u16) -> Result<(), String> {
        if self.mixed.owners.used() {
            self.real_magic
                .additional
                .effects
                .expanded_mut(&mut self.mixed.complete_magic)
                .remove(0, category)?;
        } else {
            self.real_magic.additional.effects.remove(0, category);
        }
        Ok(())
    }
    fn ails(&self, cure: Cure) -> bool {
        match cure {
            Cure::Affliction(a) => self.afflictions.remaining(0, a) > 0,
            Cure::Status(s) => super::monster_skill_actions::holds(self, 0, s),
        }
    }
    /// Whether the character has `item` anywhere.
    pub(super) fn keeps(&self, item: u16) -> bool {
        !self.piece_gone(item)
    }
    /// Whether every copy of `item` is gone from the character's keeping.
    fn piece_gone(&self, item: u16) -> bool {
        let Ok(piece) = crate::inventory::Item::decode(u32::from(item)) else {
            return true;
        };
        self.inventory.count(piece) == 0
            && self.storage.count(piece) == 0
            && (0..crate::mog_bags::BAGS).all(|b| self.mog_room.bags.count(b, piece) == 0)
            && !self.capped_gear.iter().any(|(_, i)| *i == piece)
    }
    /// Why `act` would do nothing now, or cannot be done.
    fn act_blocker(&self, act: &Act) -> Option<&'static str> {
        const NOTHING: Option<&str> = Some("It would have no effect");
        let caps = self.resource_caps();
        match act {
            Act::Hp(..) | Act::HpShare(_) => (self.health.hp >= caps.hp).then_some("HP is full"),
            Act::Mp(..) | Act::MpShare(_) => (self.magic.mana >= caps.mp).then_some("MP is full"),
            Act::Tp(_) => (self.tactical.amount() >= 3000).then_some("TP is full"),
            Act::Exp(..) => self.career.main().is_none().then_some("Choose a job first"),
            Act::Medicated(_) => NOTHING,
            Act::Medicine => NOTHING,
            Act::Cure { of, .. } => {
                if of.iter().any(|c| self.ails(*c)) {
                    None
                } else {
                    NOTHING
                }
            }
            Act::Digest => (!self.meal.active()).then_some("You have not eaten"),
            // A save without the additional magic keeps no such effect.
            Act::Spell(..) if !self.real_magic.additional_enabled() => NOTHING,
            Act::Spell(s, _) => {
                let level = crate::melee_skills::career_level(self.career);
                self.timed_spell(cm::slot(*s))
                    .is_some_and(|r| r.strength > power(*s, level))
                    .then_some("A stronger effect is active")
            }
            Act::Support(s) => {
                (!self.real_magic.effects.can_apply(0, *s)).then_some("A stronger effect is active")
            }
            Act::Skin(n, _) => {
                if !self.party_battle.absorption.enabled() {
                    NOTHING
                } else {
                    (self.party_battle.absorption.at(0).capacity >= *n)
                        .then_some("A stronger effect is active")
                }
            }
            Act::Points { .. } => (self.item_uses.up(uses::DEDICATION)
                || self.item_uses.up(uses::COMMITMENT))
            .then_some("Such an effect is already active"),
            Act::WarpHome => crate::spell_travel::blocker(self, Spell::Warp),
            Act::WarpOutpost => match self.region_outpost().and_then(wn::destination) {
                None => Some("No outpost of this region is registered"),
                Some(d) if !wn::carried(d.arrival.zone) => Some("There is no way there"),
                Some(d) => self.warp_gate(d.arrival.zone),
            },
            Act::To(p) => {
                if !wn::carried(p.zone) || self.area.is_none() {
                    Some("There is no way there")
                } else {
                    self.warp_gate(p.zone)
                }
            }
            Act::Firework
            | Act::Give(..)
            | Act::Pick(_)
            | Act::Bad(..)
            | Act::Sleep(_)
            | Act::Status { .. } => None,
        }
    }
    /// The registered outpost of the region the character is in. ENGINE
    /// POLICY: every region is allied, as for the outpost teleporters.
    fn region_outpost(&self) -> Option<wn::Key> {
        let zone = self.area.as_ref()?.binding().area_ordinal;
        let key = wn::Key {
            network: wn::Network::Outpost,
            index: crate::field_drops::region(zone),
        };
        self.warp_book.registered(key).then_some(key)
    }
    /// Whether every item `row` may give has room, once it is spent.
    fn use_room(&self, row: &Row) -> bool {
        let gives: Vec<(u16, u16)> = row
            .acts
            .iter()
            .flat_map(|a| match a {
                Act::Give(item, n) => vec![(*item, *n)],
                Act::Pick(items) => items.iter().map(|i| (*i, 1)).collect(),
                _ => Vec::new(),
            })
            .collect();
        if gives.is_empty() {
            return true;
        }
        let pick = row.acts.iter().any(|a| matches!(a, Act::Pick(_)));
        let mut trial = self.clone();
        if !row.enchantment() {
            trial.craft_take(row.item, 1);
        }
        if pick {
            return gives.iter().any(|(i, n)| trial.clone().craft_give(*i, *n));
        }
        gives.iter().all(|(i, n)| trial.craft_give(*i, *n))
    }
    fn worn_piece(&self, item: u16) -> bool {
        crate::kept_gear::worn(self.career, self.inventory).any(|r| r.item as u16 == item)
    }
    /// Why `item` cannot be used now, a use under way aside.
    fn use_refusal(&self, row: &Row) -> Option<&'static str> {
        if row.enchantment() {
            if !self.worn_piece(row.item) {
                return Some("Put it on first");
            }
            if self.item_uses.charges_left(row) == 0 {
                return Some("It has no charges left");
            }
            if self.item_uses.charge(row.item).wait > 0 {
                return Some("It cannot be used again yet");
            }
            if self.item_run.equip_wait(row) > 0 {
                return Some("Wear it a little longer first");
            }
        } else if self.craft_held(row.item) == 0 {
            return Some("You have none");
        }
        if self.health.hp == 0 {
            return Some("You are down");
        }
        if self.player_action_blocked() {
            return Some("You cannot act");
        }
        if row.medicates() && self.item_uses.medicated() > 0 {
            return Some("You are still medicated");
        }
        if row.acts == [Act::Medicine] {
            let medicine = crate::meals::medicine(row.item)?;
            let caps = self.resource_caps();
            let heals = (medicine.hp > 0 && self.health.hp < caps.hp)
                || (medicine.mp > 0 && self.magic.mana < caps.mp);
            return (!heals && self.medicine_cures(medicine).is_empty())
                .then_some("It would have no effect");
        }
        // One act that does something is enough; a way there must be open.
        let mut why = None;
        for act in &row.acts {
            match self.act_blocker(act) {
                None => {
                    why = None;
                    break;
                }
                blocker => why = why.or(blocker),
            }
        }
        why.or_else(|| (!self.use_room(row)).then_some("You have no room for what is in it"))
    }
    /// Why `item` (held, or a worn piece) cannot be used now.
    pub fn use_blocker(&self, item: u16) -> Option<&'static str> {
        let Some(row) = uses::row(item) else {
            return Some("It cannot be used");
        };
        self.use_refusal(row)
            .or_else(|| self.lifecycle_with_combat(false, true))
    }
    /// What Use does with a bag item: a worn piece's enchantment, else
    /// [`item_use_command`]'s.
    pub fn item_command(&self, item: crate::inventory::Item) -> Option<Command> {
        if self.wears_enchantment(item) {
            return Some(Command::Craft(CraftIntent::Use(item as u16)));
        }
        item_use_command(item)
    }
    /// Whether `item` is worn and has an enchantment to use.
    pub(super) fn wears_enchantment(&self, item: crate::inventory::Item) -> bool {
        self.inventory.equipped_count(item) > 0 && uses::enchantment(item as u16).is_some()
    }
    /// "Charges 49/50, ready in 0:58": what the item window says of a piece's
    /// enchantment.
    pub fn enchantment_note(&self, item: u16) -> Option<String> {
        let row = uses::enchantment(item)?;
        let left = self.item_uses.charges_left(row);
        let mut out = format!("Charges {left}/{}", row.charges);
        let charge = self.item_uses.charge(item).wait.div_ceil(uses::TICKS);
        let wait = if self.worn_piece(item) {
            charge.max(self.item_run.equip_wait(row))
        } else {
            charge
        };
        if left == 0 {
        } else if wait > 0 {
            out += &format!(", ready in {}:{:02}", wait / 60, wait % 60);
        } else if self.worn_piece(item) {
            out += ", ready";
        } else {
            out += &format!(", ready {} s after it is put on", row.equip);
        }
        Some(out)
    }
}

/// Start using `item`.
pub(super) fn begin(state: &mut State, item: u16) -> bool {
    let Some(row) = uses::row(item) else {
        return false;
    };
    if state.moving || state.use_blocker(item).is_some() {
        return false;
    }
    if let Some(round) = state.practice.as_mut() {
        round.player_swing = None;
    }
    if paralyzed_attempt(state, 0, crate::friendly_afflictions::Action::Item) {
        return row.enchantment() || state.craft_take(item, 1);
    }
    state.item_run.using = Some(Using {
        item,
        left: row.cast,
        total: row.cast,
    });
    true
}

/// Break the use under way off; the item is kept. `false`: there was none.
pub(super) fn break_off(state: &mut State) -> bool {
    let Some(u) = state.item_run.using.take() else {
        return false;
    };
    log(state, Event::BrokenOff(u.item));
    true
}

fn draws(state: &State, item: u16) -> impl FnMut(u32) -> u32 {
    let mut n = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(item).rotate_left(13);
    move |of| {
        n = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (crate::treasure::mix(n) % u64::from(of.max(1))) as u32
    }
}

fn use_medicine(state: &mut State, item: u16) {
    let Some(medicine) = crate::meals::medicine(item) else {
        return;
    };
    let caps = state.resource_caps();
    let before = (state.health.hp, state.magic.mana);
    if medicine.hp > 0 {
        state.health.heal_for_cap(medicine.hp, caps.hp);
    }
    state.magic.mana = state.magic.mana.saturating_add(medicine.mp).min(caps.mp);
    let cures = state.medicine_cures(medicine);
    super::crafting_actions::remove_cures(state, &cures);
    state.battle.push(
        state.clock.ticks(),
        Kind::SatchelUsed {
            item,
            ate: false,
            hp: state.health.hp.saturating_sub(before.0),
            mp: state.magic.mana.saturating_sub(before.1),
            removed: cures.len() as u8,
        },
    );
}

/// The use is complete: the item is spent and does what it does.
fn finish(state: &mut State, row: &'static Row) -> Result<(), String> {
    // What ended the reason to use it during the cast keeps it.
    if state.use_refusal(row).is_some() {
        log(state, Event::BrokenOff(row.item));
        return Ok(());
    }
    if row.enchantment() {
        state.item_uses.spend(row);
    } else if !state.craft_take(row.item, 1) {
        return Ok(());
    }
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Unseen);
    if row.acts == [Act::Medicine] {
        use_medicine(state, row.item);
        return Ok(());
    }
    log(state, Event::Used(row.item));
    let mut draw = draws(state, row.item);
    let mut between = |a: u16, b: u16| a + draw(u32::from(b - a) + 1) as u16;
    let caps = state.resource_caps();
    let before = (state.health.hp, state.magic.mana);
    let share = |cap: u16, p: u8| (u32::from(cap) * u32::from(p) / 100) as u16;
    for (at, act) in row.acts.iter().enumerate() {
        match act {
            Act::Hp(a, b) => {
                let n = between(*a, *b);
                state.health.heal_for_cap(n, caps.hp);
            }
            Act::HpShare(p) => {
                state
                    .health
                    .heal_for_cap(share(caps.hp, *p).max(1), caps.hp);
            }
            Act::Mp(a, b) => {
                let n = between(*a, *b);
                state.magic.mana = state.magic.mana.saturating_add(n).min(caps.mp);
            }
            Act::MpShare(p) => {
                let n = share(caps.mp, *p);
                state.magic.mana = state.magic.mana.saturating_add(n).min(caps.mp);
            }
            Act::Tp(n) => {
                state.tactical.weapon_skill_return(*n);
                log(state, Event::Tp(*n));
            }
            Act::Exp(a, b) => {
                let n = a + u32::from(between(0, (b - a) as u16));
                let got = super::regime_actions::award_exp(state, n);
                if got > 0 {
                    log(state, Event::Experience(got));
                }
            }
            Act::Medicated(s) => state.item_uses.medicate(*s),
            Act::Medicine => {}
            Act::Cure { most, of } => {
                let cures: Vec<Cure> = of
                    .iter()
                    .copied()
                    .filter(|c| state.ails(*c))
                    .take(usize::from(*most))
                    .collect();
                super::crafting_actions::remove_cures(state, &cures);
                for c in cures {
                    let status = match c {
                        Cure::Status(s) => s,
                        Cure::Affliction(a) => ms::Effect::Affliction(a)
                            .status()
                            .ok_or("affliction status")?,
                    };
                    log(state, Event::Cured(status.id()));
                }
            }
            Act::Digest => {
                state.meal = Default::default();
                super::crafting_actions::settle_meal(state);
                log(state, Event::Digested);
            }
            Act::Firework => {}
            Act::Give(item, n) => {
                if state.craft_give(*item, *n) {
                    log(
                        state,
                        Event::Received {
                            item: *item,
                            count: *n,
                        },
                    );
                }
            }
            Act::Pick(items) => {
                let first = usize::from(between(0, items.len() as u16 - 1));
                // The next that has room.
                for i in 0..items.len() {
                    let item = items[(first + i) % items.len()];
                    if state.craft_give(item, 1) {
                        log(state, Event::Received { item, count: 1 });
                        break;
                    }
                }
            }
            Act::Spell(..) if !state.real_magic.additional_enabled() => {}
            Act::Spell(s, _) => {
                let level = crate::melee_skills::career_level(state.career);
                if super::complete_spells::cm_apply(state, 0, *s, power(*s, level))? {
                    state.item_uses.raise(row, at);
                    if let Some(id) = spell_status(*s) {
                        log(state, Event::Gained(id));
                    }
                }
            }
            Act::Support(s) => {
                if state.real_magic.effects.apply(0, *s) {
                    if let Some(id) = spell_status(*s) {
                        log(state, Event::Gained(id));
                    }
                }
            }
            Act::Skin(n, seconds) => {
                state.party_battle.absorption.clear(0);
                if state
                    .party_battle
                    .absorption
                    .apply(0, *n, (seconds * uses::TICKS) as u16)
                {
                    log(state, Event::Gained(37));
                }
            }
            Act::Bad(effect, power, seconds) => {
                super::monster_skill_actions::inflict(
                    state,
                    0,
                    ms::Effect::Affliction(*effect),
                    (seconds * uses::TICKS) as u16,
                    *power,
                );
            }
            Act::Sleep(seconds) => {
                super::monster_skill_actions::inflict(
                    state,
                    0,
                    ms::Effect::Status(ms::Status::Sleep),
                    (seconds * uses::TICKS) as u16,
                    0,
                );
            }
            Act::Status { id, .. } => {
                state.item_uses.raise(row, at);
                log(state, Event::Gained(*id));
            }
            Act::Points { kind, .. } => {
                state.item_uses.raise(row, at);
                log(
                    state,
                    Event::Gained(match kind {
                        Points::Experience => uses::DEDICATION,
                        Points::Capacity => uses::COMMITMENT,
                    }),
                );
            }
            Act::WarpHome => state.real_magic.additional.travel = Some(Spell::Warp),
            Act::To(_) | Act::WarpOutpost => {
                let key = match act {
                    Act::WarpOutpost => state.region_outpost().ok_or("item outpost")?,
                    _ => wn::Key {
                        network: wn::Network::Item,
                        index: uses::places()
                            .find(|(_, r, _)| r.item == row.item)
                            .map(|(i, ..)| i)
                            .ok_or("item place")?,
                    },
                };
                let scene = state
                    .area
                    .as_ref()
                    .ok_or("item place area")?
                    .binding()
                    .scene;
                state.warp_request = Some(wn::Request {
                    key,
                    scene,
                    site: 0,
                    home: state.player.position,
                    fee: 0,
                });
                state.moving = false;
            }
        }
    }
    let (hp, mp) = (
        state.health.hp.saturating_sub(before.0),
        state.magic.mana.saturating_sub(before.1),
    );
    if hp > 0 || mp > 0 {
        log(state, Event::Recovered { hp, mp });
    }
    if let Some(round) = &mut state.practice {
        round.player_hp = state.health.hp;
    }
    Ok(())
}

/// The client's number of a spell's status.
fn spell_status(s: Spell) -> Option<u16> {
    Some(match s {
        Spell::Blink => 36,
        Spell::BlazeSpikes => 34,
        Spell::IceSpikes => 35,
        Spell::ShockSpikes => 38,
        Spell::Protect => 40,
        Spell::Shell => 41,
        Spell::Invisible => 69,
        Spell::Deodorize => 70,
        Spell::Sneak => 71,
        Spell::Enfire => 94,
        Spell::Enblizzard => 95,
        Spell::Enaero => 96,
        Spell::Enstone => 97,
        Spell::Enthunder => 98,
        Spell::Enwater => 99,
        Spell::Reraise | Spell::ReraiseII | Spell::ReraiseIII => 113,
        Spell::Phalanx => 116,
        _ => return None,
    })
}

/// The item's time of a spell's effect, over the spell's own: a longer one is
/// renewed while more than the spell's is left, a shorter one ended.
fn settle_spells(state: &mut State) -> Result<(), String> {
    let held: Vec<(Spell, u32)> = state.item_uses.spells().collect();
    let level = crate::melee_skills::career_level(state.career);
    for (s, left) in held {
        match state.timed_spell(cm::slot(s)) {
            Some(r) if r.spell == s as u16 => {
                let own = cm::duration(s);
                if left >= own && (left - own).is_multiple_of(600) {
                    super::complete_spells::cm_apply(state, 0, s, power(s, level))?;
                } else if left == 1 {
                    // A caster's fresh one of the same spell stays.
                    let total = uses::rows()
                        .iter()
                        .flat_map(|r| &r.acts)
                        .filter_map(|a| match a {
                            Act::Spell(t, seconds) if *t == s => Some(seconds * uses::TICKS),
                            _ => None,
                        })
                        .min()
                        .unwrap_or(own);
                    if r.remaining <= own.saturating_sub(total.min(own)) + 1 {
                        state.end_timed_spell(cm::slot(s))?;
                    }
                }
            }
            // Spent (Reraise), dispelled, or another took its place.
            _ => state.item_uses.end_spell(s),
        }
    }
    Ok(())
}

/// One 60 Hz tick.
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    let worn: Vec<u16> = crate::kept_gear::worn(state.career, state.inventory)
        .map(|r| r.item as u16)
        .filter(|i| uses::enchantment(*i).is_some())
        .collect();
    state.item_run.wear(&worn);
    if !state.item_uses.is_default() {
        if state.health.hp == 0 {
            state.item_uses.fall();
        }
        settle_spells(state)?;
        for id in state.item_uses.tick(|i| worn.contains(&i)) {
            log(state, Event::WoreOff(id));
            super::crafting_actions::settle_meal(state);
        }
        if state.clock.ticks().is_multiple_of(60) {
            let mut kept = std::mem::take(&mut state.item_uses);
            kept.forget(|item| !state.piece_gone(item));
            state.item_uses = kept;
        }
    }
    let Some(mut using) = state.item_run.using else {
        return Ok(());
    };
    if state.health.hp == 0
        || state.player_action_blocked()
        || state.moving
        || state.player.motion.airborne()
    {
        break_off(state);
        return Ok(());
    }
    using.left -= 1;
    if using.left > 0 {
        state.item_run.using = Some(using);
        return Ok(());
    }
    state.item_run.using = None;
    finish(state, uses::row(using.item).ok_or("item use row")?)
}
