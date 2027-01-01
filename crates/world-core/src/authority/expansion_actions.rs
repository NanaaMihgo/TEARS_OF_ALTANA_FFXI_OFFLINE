//! re796: the Geomancer's and Rune Fencer's actions, aura pulses and the
//! consumers that feed their effects into the engine's existing systems
//! (physical fighters, haste, attributes, magic attack/defense/accuracy, the
//! elemental resistance rule and incoming magic damage). The rules are
//! `geomancy`'s, `rune_fencer`'s and `expansion_runtime`'s.
use super::*;
use crate::expansion_runtime::{
    self as xr, Ability, Aura, Casting, Event, Intent, Luopan, Mark, Timer,
};
use crate::geomancy::{self, Effect, Element, Kind};
use crate::jobs::Job;
use crate::rune_fencer::{self as rf, Rune};

const SECOND: u64 = geomancy::TICKS_PER_SECOND;
/// Geo- spells on an enemy and Concentric Pulse reach 20 m and 10 m.
const GEO_RANGE: f32 = 20.;
const PULSE_RANGE: f32 = 10.;

fn push(s: &mut State, e: Event) {
    s.battle
        .push(s.clock.ticks(), crate::battle::Kind::Expansion(e));
}

fn scene(s: &State) -> u64 {
    s.area.as_ref().map_or(0, |a| a.binding().scene)
}

fn enemy_position(s: &State, id: u32) -> Option<Vec3> {
    s.area_motion
        .pose(id)
        .map(|p| p.position)
        .or_else(|| s.npcs.iter().find(|n| n.id == id).map(|n| n.position))
}

fn friendly_position(s: &State, id: u8) -> Option<Vec3> {
    if id == 0 {
        return Some(s.player.position);
    }
    let m = crate::party::Member::decode(id).ok()?;
    let a = s.party_battle.actor(m);
    (s.career.party().is_active(m) && a.placed && a.hp > 0).then_some(a.position)
}

fn caster_ready(s: &State) -> bool {
    s.health.hp > 0 && !s.player_action_blocked()
}

/// The Rune Fencer level for runes and wards (main or support).
fn run_level(s: &State) -> Option<(u8, bool)> {
    xr::job_level(s.career, Job::RuneFencer)
}

impl State {
    /// The auras that cover a position: (effect, potency in tenths), the
    /// strongest of each effect (an Indi- and a Geo- aura of one effect do
    /// not stack).
    pub(crate) fn expansion_auras_at(&self, at: Vec3, hostile: bool) -> Vec<(Effect, u16)> {
        let rt = &self.expansion;
        if rt == &xr::Runtime::default() {
            return Vec::new();
        }
        let now = self.clock.ticks();
        let radius = rt.radius(now);
        let bolster = rt.active(Timer::Bolster, now);
        let mut sources: Vec<(Vec3, Aura, bool)> = Vec::new();
        if let Some(a) = rt.indi {
            sources.push((self.player.position, a, bolster));
        }
        if let Some((m, a)) = rt.entrusted {
            if let Some(p) = friendly_position(self, m) {
                sources.push((p, a, false));
            }
        }
        if let Some(l) = rt.luopan {
            if l.scene == scene(self) {
                sources.push((l.position, l.aura, bolster && l.bolstered));
            }
        }
        let mut out: Vec<(Effect, u16)> = Vec::new();
        for (centre, aura, doubled) in sources {
            let spell = aura.spell();
            if spell.effect.hostile() != hostile || centre.distance(at) > radius {
                continue;
            }
            let p = if doubled {
                aura.potency_tenths.saturating_mul(2)
            } else {
                aura.potency_tenths
            };
            match out.iter_mut().find(|(e, _)| *e == spell.effect) {
                Some(slot) => slot.1 = slot.1.max(p),
                None => out.push((spell.effect, p)),
            }
        }
        out
    }
    fn expansion_friendly(&self, id: u8, effect: Effect) -> u16 {
        friendly_position(self, id).map_or(0, |p| {
            self.expansion_auras_at(p, false)
                .into_iter()
                .find(|(e, _)| *e == effect)
                .map_or(0, |(_, v)| v)
        })
    }
    fn expansion_hostile(&self, id: u32, effect: Effect) -> u16 {
        enemy_position(self, id).map_or(0, |p| {
            self.expansion_auras_at(p, true)
                .into_iter()
                .find(|(e, _)| *e == effect)
                .map_or(0, |(_, v)| v)
        })
    }
    /// The physical modifiers on a friendly fighter (the player 0 or a
    /// companion): Geo-/Indi-Fury (attack %), Barrier (defense %),
    /// Precision (accuracy), Voidance (evasion), and the player's Swordplay.
    pub(crate) fn expansion_friendly_fighter(&self, id: u8, f: &mut crate::physical::Fighter) {
        let pct = |e| self.expansion_friendly(id, e) / 10;
        f.attack = crate::job_traits::scale_up(f.attack, pct(Effect::Attack));
        f.defense = crate::job_traits::scale_up(f.defense, pct(Effect::Defense));
        f.accuracy = f.accuracy.saturating_add(pct(Effect::Accuracy));
        f.evasion = f.evasion.saturating_add(pct(Effect::Evasion));
        if id == 0 {
            let sword = self.expansion.swordplay;
            f.accuracy = f.accuracy.saturating_add(sword);
            f.evasion = f.evasion.saturating_add(sword);
        }
    }
    /// The enemy fighter under the hostile auras: Wilt (attack %), Frailty
    /// (defense %), Slip (accuracy), Torpor (evasion).
    pub(crate) fn expansion_enemy_fighter(&self, id: u32, f: &mut crate::physical::Fighter) {
        let pct = |e| self.expansion_hostile(id, e) / 10;
        f.attack = crate::job_traits::reduce(f.attack, pct(Effect::AttackDown).min(100));
        f.defense = crate::job_traits::reduce(f.defense, pct(Effect::DefenseDown).min(100));
        f.accuracy = f.accuracy.saturating_sub(pct(Effect::AccuracyDown));
        f.evasion = f.evasion.saturating_sub(pct(Effect::EvasionDown));
    }
    /// Geo-/Indi-Haste on the player, in percent.
    pub(crate) fn expansion_haste_percent(&self, id: u8) -> u16 {
        (self.expansion_friendly(id, Effect::Haste) / 10).min(50)
    }
    /// The STR..CHR auras on a friendly actor.
    pub(crate) fn expansion_attributes(&self, id: u8) -> [u16; 7] {
        let mut out = [0; 7];
        if self.expansion == xr::Runtime::default() {
            return out;
        }
        if let Some(p) = friendly_position(self, id) {
            for (e, v) in self.expansion_auras_at(p, false) {
                if let Some(i) = e.attribute() {
                    out[i] = v / 10;
                }
            }
        }
        out
    }
    /// Acumen: the player's magic attack bonus percent.
    pub(crate) fn expansion_magic_attack(&self) -> u16 {
        self.expansion_friendly(0, Effect::MagicAttack) / 10
    }
    /// Fend: the player's magic defense bonus percent.
    pub(crate) fn expansion_magic_defense(&self) -> u16 {
        self.expansion_friendly(0, Effect::MagicDefense) / 10
    }
    /// Focus: the player's magic accuracy (resist threshold points).
    pub(crate) fn expansion_magic_accuracy(&self) -> i16 {
        (self.expansion_friendly(0, Effect::MagicAccuracy) / 10) as i16
    }
    /// The percent the player's spell on the engaged target gains from
    /// Malaise (magic defense down) and the target's Gambit and Rayke marks
    /// for the spell's element.
    pub(crate) fn expansion_target_magic_percent(&self, element: Option<Element>) -> u16 {
        let Some(target) = self.combat_target() else {
            return 0;
        };
        let now = self.clock.ticks();
        let mut pct = self.expansion_hostile(target, Effect::MagicDefenseDown) / 10;
        if let (Some(m), Some(e)) = (self.expansion.mark_of(target), element) {
            if m.gambit_until > now {
                pct += u16::from(m.gambit[e as usize]) * rf::GAMBIT_PERCENT;
            }
            if m.rayke_until > now {
                pct += u16::from(m.rayke[e as usize]) * rf::RAYKE_PERCENT;
            }
        }
        pct
    }
    /// Incoming magic damage on the player: Elemental Sforzo takes it all,
    /// Fade and Odyllic Subterfuge on the engaged attacker lower it, One for
    /// All's shield absorbs it.
    pub(crate) fn expansion_incoming_magic(&self, actor: u8, damage: u16) -> u16 {
        let rt = &self.expansion;
        if actor != 0 || damage == 0 || rt == &xr::Runtime::default() {
            return damage;
        }
        let now = self.clock.ticks();
        if rt.active(Timer::ElementalSforzo, now) {
            return 0;
        }
        let mut down = 0;
        if let Some(target) = self.combat_target() {
            down = self.expansion_hostile(target, Effect::MagicAttackDown) / 10;
            if rt.mark_of(target).is_some_and(|m| m.odyllic_until > now) {
                down =
                    down.max(rf::ODYLLIC_PERCENT + 2 * self.job_rank("odyllic_subterfuge_effect"));
            }
        }
        let damage = crate::job_traits::reduce(damage, down.min(100));
        if rt.active(Timer::OneForAll, now) {
            let left = u32::from(rt.one_for_all).saturating_sub(rt.shield_spent.get());
            let taken = left.min(u32::from(damage));
            rt.shield_spent.add(taken);
            return damage - taken as u16;
        }
        damage
    }
    /// The elemental resistance rule for the player: held runes resist their
    /// opposed element, Vallation/Valiance add 15% per ward rune, Liement
    /// absorbs it (the tick heals what was absorbed).
    pub(crate) fn expansion_elemental(&self, actor: u8, element: Element, amount: u16) -> u16 {
        let rt = &self.expansion;
        if amount == 0 || rt.runes.is_empty() && rt.ward_runes.is_empty() {
            return amount;
        }
        let now = self.clock.ticks();
        if actor != 0 {
            // re801: Valiance and Liement on the party members they reached.
            if !(1..=6).contains(&actor) || rt.ward_party & (1 << actor) == 0 {
                return amount;
            }
            let ward = rt
                .ward_runes
                .iter()
                .filter(|r| r.resists() == element)
                .count() as u16;
            if ward == 0 {
                return amount;
            }
            if rt.active(Timer::Liement, now) {
                let healed = u32::from(amount) * (85 + 15 * u32::from(ward)) / 100;
                rt.member_absorbed[usize::from(actor) - 1].add(healed);
                return 0;
            }
            if rt.active(Timer::Valiance, now) {
                return crate::job_traits::reduce(
                    amount,
                    (ward * (rf::WARD_PERCENT + self.merit("vallation_effect"))).min(90),
                );
            }
            return amount;
        }
        let ward = rt
            .ward_runes
            .iter()
            .filter(|r| r.resists() == element)
            .count() as u16;
        if ward > 0 && rt.active(Timer::Liement, now) {
            let healed = u32::from(amount) * (85 + 15 * u32::from(ward)) / 100;
            rt.absorbed.add(healed);
            return 0;
        }
        let points: u16 = rt
            .runes(now)
            .iter()
            .filter(|r| r.rune.resists() == element)
            .map(|r| u16::from(r.power))
            .sum();
        let mut pct = rf::resistance_percent(points);
        if rt.active(Timer::Vallation, now) || rt.active(Timer::Valiance, now) {
            pct += ward * (rf::WARD_PERCENT + self.merit("vallation_effect"));
        }
        crate::job_traits::reduce(amount, pct.min(90))
    }
    /// Pflug: the status resistance percent for an affliction on the player
    /// (per ward rune; a plain reading of LandSandBoat's per-element lists).
    pub(crate) fn expansion_status_resistance(&self) -> u8 {
        let now = self.clock.ticks();
        let rt = &self.expansion;
        if !rt.active(Timer::Pflug, now) {
            return 0;
        }
        let per = self.merit("pflug_effect") as u8
            + if rt.ward_support {
                rf::PFLUG_SUPPORT
            } else {
                rf::PFLUG_MAIN
            };
        (per as usize * rt.ward_runes.len()).min(90) as u8
    }
    /// Foil's chance (percent) that a monster TP move misses the player.
    pub(crate) fn expansion_foil_percent(&self) -> u8 {
        (self.expansion.foil / 10).min(100) as u8
    }
}

/// Whether Foil turns a monster TP move from `source` aside (a draw from the
/// host tick and the source, as the engine's other gear rolls).
pub(super) fn foiled(s: &State, source: u32) -> bool {
    let chance = s.expansion_foil_percent();
    if chance == 0 {
        return false;
    }
    let mut key = b"re796-foil".to_vec();
    key.extend(s.clock.ticks().to_le_bytes());
    key.extend(source.to_le_bytes());
    crate::area::fingerprint(&key) % 100 < u64::from(chance)
}

/// The element of an engine spell's damage effect.
pub(super) fn spell_element(s: crate::spellbook::Spell) -> Option<Element> {
    use crate::spellbook::Effect as E;
    Some(match s.definition().effect {
        E::FireDamage => Element::Fire,
        E::IceDamage => Element::Ice,
        E::WindDamage => Element::Wind,
        E::EarthDamage => Element::Earth,
        E::LightningDamage => Element::Thunder,
        E::WaterDamage => Element::Water,
        E::LightDamage => Element::Light,
        _ => return None,
    })
}

impl Authority {
    pub(super) fn use_expansion_intent(&mut self, intent: Intent) -> Result<bool, String> {
        if self.state.expansion_blocker(intent).is_some() {
            return Ok(false);
        }
        let moving = self.movement != Vec2::ZERO;
        match intent {
            Intent::Cast(_) | Intent::Foil if moving => Ok(false),
            Intent::Cast(index) => Ok(begin_cast(&mut self.state, intent, index)),
            Intent::Foil => Ok(begin_cast(&mut self.state, intent, u8::MAX)),
            Intent::Rune(rune) => Ok(use_rune(&mut self.state, rune)),
            Intent::Ability(a) => use_ability(&mut self.state, a),
        }
    }
}

impl State {
    /// Why an expansion-job intent is refused now (`None`: it is accepted);
    /// the menus read the same gate.
    pub fn expansion_blocker(&self, intent: Intent) -> Option<&'static str> {
        let now = self.clock.ticks();
        let rt = &self.expansion;
        if !caster_ready(self) {
            return Some("Unable to act now");
        }
        match intent {
            Intent::Cast(index) => {
                let spell = geomancy::spell(index)?;
                if geomancy::caster_level(self.career, spell.kind).is_none() {
                    return Some(if spell.kind == Kind::Geo {
                        "Geo- spells need a main Geomancer"
                    } else {
                        "Wrong job for this spell"
                    });
                }
                if !geomancy::knows(self.career, spell) {
                    return Some("Level too low");
                }
                if self.afflictions.silenced(0) {
                    return Some("Silenced");
                }
                if rt.casting.is_some()
                    || self.magic.casting.is_some()
                    || self.real_magic.cast().is_some()
                {
                    return Some("Already casting");
                }
                if rt.spell_recast(index, now) > 0 {
                    return Some("Spell not ready");
                }
                if self.magic.mana < spell.mp {
                    return Some("Not enough MP");
                }
                if spell.kind == Kind::Geo {
                    if rt.luopan.is_some() {
                        return Some("A luopan is already placed");
                    }
                    if self.pets.player().present() {
                        return Some("Another pet is out");
                    }
                    if spell.effect.hostile() && geo_target(self).is_none() {
                        return Some("Engage a target within 20m");
                    }
                }
                if spell.kind == Kind::Indi
                    && rt.active(Timer::Entrust, now)
                    && entrust_member(self).is_none()
                {
                    return Some("Entrust needs a party member nearby");
                }
                None
            }
            Intent::Foil => {
                match run_level(self) {
                    Some((l, _)) if l >= rf::FOIL_LEVEL => {}
                    Some(_) => return Some("Level too low"),
                    None => return Some("Wrong job for this spell"),
                }
                if self.afflictions.silenced(0) {
                    return Some("Silenced");
                }
                if rt.casting.is_some()
                    || self.magic.casting.is_some()
                    || self.real_magic.cast().is_some()
                {
                    return Some("Already casting");
                }
                if rt.foil_ready > now {
                    return Some("Spell not ready");
                }
                (self.magic.mana < rf::FOIL_MP).then_some("Not enough MP")
            }
            Intent::Rune(_) => match run_level(self) {
                None => Some("Wrong job for this ability"),
                Some((l, _)) if l < rf::RUNE_LEVEL => Some("Level too low"),
                _ if rt.rune_ready > now => Some("Ability not ready"),
                _ => None,
            },
            Intent::Ability(a) => {
                if let Some(why) = xr::ability_blocker(self.career, a) {
                    return Some(why);
                }
                if rt.ability_recast(a, now) > 0 {
                    return Some("Ability not ready");
                }
                let luopan = rt.luopan.filter(|l| l.scene == scene(self));
                if a.needs_luopan() && luopan.is_none() {
                    return Some("That action requires a luopan");
                }
                if a.needs_runes() && rt.runes(now).is_empty() {
                    return Some("That action requires a rune");
                }
                if a.on_target() && !reachable(self, GEO_RANGE) {
                    return Some("Engage a target in range");
                }
                match a {
                    Ability::LifeCycle if self.health.hp <= 2 => Some("Not enough HP"),
                    Ability::EclipticAttrition if luopan.is_some_and(|l| l.ecliptic) => {
                        Some("Already used on this luopan")
                    }
                    Ability::ConcentricPulse => {
                        let target = self.combat_target();
                        let near = target
                            .and_then(|t| enemy_position(self, t))
                            .zip(luopan)
                            .is_some_and(|(p, l)| p.distance(l.position) <= PULSE_RANGE);
                        (!near).then_some("The target is out of the luopan's range")
                    }
                    Ability::Valiance if rt.active(Timer::Vallation, now) => {
                        Some("No effect while Vallation lasts")
                    }
                    _ => None,
                }
            }
        }
    }
    /// The Geomancy spell or Foil being cast: its name, its whole casting
    /// time and when it is done.
    pub(super) fn expansion_cast(&self) -> Option<(&'static str, u16, u64)> {
        let cast = self.expansion.casting?;
        let (name, ticks) = match cast.intent {
            Intent::Cast(index) => {
                let spell = geomancy::spell(index)?;
                (spell.name, spell.cast_ticks())
            }
            Intent::Foil => ("Foil", rf::FOIL_CAST_TICKS),
            Intent::Ability(_) | Intent::Rune(_) => return None,
        };
        Some((name, ticks as u16, cast.ready_at))
    }
    /// The menu row's live text for a Geomancy spell.
    pub fn expansion_spell_recast(&self, index: u8) -> u64 {
        self.expansion.spell_recast(index, self.clock.ticks())
    }
}

fn reachable(s: &State, range: f32) -> bool {
    s.combat_target()
        .and_then(|id| enemy_position(s, id))
        .is_some_and(|p| p.distance(s.player.position) <= range)
}

fn geo_target(s: &State) -> Option<(u32, Vec3)> {
    let id = s.combat_target()?;
    let p = enemy_position(s, id)?;
    (p.distance(s.player.position) <= GEO_RANGE).then_some((id, p))
}

/// Entrust's ally: the first active, placed and living companion in 20 m.
fn entrust_member(s: &State) -> Option<u8> {
    crate::party::Member::ALL.into_iter().find_map(|m| {
        friendly_position(s, m as u8)
            .filter(|p| p.distance(s.player.position) <= GEO_RANGE)
            .map(|_| m as u8)
    })
}

fn begin_cast(s: &mut State, intent: Intent, index: u8) -> bool {
    let now = s.clock.ticks();
    let (mp, ticks) = match intent {
        Intent::Cast(_) => {
            let spell = geomancy::spell(index).expect("gated spell");
            (spell.mp, spell.cast_ticks())
        }
        _ => (rf::FOIL_MP, rf::FOIL_CAST_TICKS),
    };
    s.magic.mana -= mp;
    s.expansion.casting = Some(Casting {
        intent,
        ready_at: now + ticks - u64::from(crate::real_magic::ahead(ticks as u16, s.fast_cast())),
        target: s.combat_target(),
        mp,
    });
    push(s, Event::Casting(intent));
    true
}

fn use_rune(s: &mut State, rune: Rune) -> bool {
    let Some((level, _)) = run_level(s) else {
        return false;
    };
    let now = s.clock.ticks();
    let power = rf::rune_power(level)
        + s.merit("rune_enhance") as u8
        + s.job_rank("rune_enchantment_effect") as u8;
    s.expansion.add_rune(rune, power, rf::max_runes(level), now);
    s.expansion.rune_ready = now + rf::RUNE_RECAST_TICKS;
    push(s, Event::Rune(rune));
    true
}

/// Damage the engaged round's enemy; whether it fell.
pub(super) fn strike(s: &mut State, target: u32, amount: u16) -> Result<u16, String> {
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == target)
    else {
        return Ok(0);
    };
    let before = round.enemy_hp;
    round.enemy_hp = round.enemy_hp.saturating_sub(amount);
    if round.enemy_hp == 0 {
        round.finish(crate::practice::Outcome::Won);
    }
    let dealt = before - round.enemy_hp;
    store_control_round(s, round)?;
    if dealt > 0 {
        enmity_damage(s, target, 0, dealt);
    }
    if round.outcome == crate::practice::Outcome::Won {
        award_victory(s)?;
    }
    Ok(dealt)
}

fn foe_level(s: &State, target: u32) -> u8 {
    s.practice
        .filter(|r| r.opponent.npc_id() == target)
        .map_or(1, crate::melee_skills::foe_level)
}

fn dismiss_luopan(s: &mut State) {
    if s.expansion.luopan.take().is_some() {
        push(s, Event::LuopanGone);
    }
}

fn use_ability(s: &mut State, a: Ability) -> Result<bool, String> {
    let now = s.clock.ticks();
    let level = xr::job_level(s.career, a.row().job).map_or(1, |(l, _)| l);
    let caps = s.resource_caps();
    s.expansion.spend_ability(a, now);
    let mut event = Event::Ability(a);
    match a {
        Ability::Bolster
        | Ability::BlazeOfGlory
        | Ability::TheurgicFocus
        | Ability::WidenedCompass
        | Ability::Entrust
        | Ability::Embolden
        | Ability::ElementalSforzo => {
            let t = match a {
                Ability::Bolster => Timer::Bolster,
                Ability::BlazeOfGlory => Timer::BlazeOfGlory,
                Ability::TheurgicFocus => Timer::TheurgicFocus,
                Ability::WidenedCompass => Timer::WidenedCompass,
                Ability::Entrust => Timer::Entrust,
                Ability::Embolden => Timer::Embolden,
                _ => Timer::ElementalSforzo,
            };
            s.expansion.start(t, now);
        }
        Ability::FullCircle => {
            let l = s.expansion.luopan.expect("gated luopan");
            // LandSandBoat: half the cost by the luopan's HP, a tenth more for
            // each point of the merit; Curative Recantation gives HP too.
            let share = |tenths: u32| {
                (u32::from(l.mp_cost) * tenths * u32::from(l.hp) / u32::from(l.max_hp.max(1)) / 10)
                    as u16
            };
            let back = share(5 + u32::from(s.merit("full_circle_effect")));
            let cure = s.merit("curative_recantation");
            let healed = if cure > 0 {
                share(5 + 7 * u32::from(cure)).min(caps.hp - s.health.hp.min(caps.hp))
            } else {
                0
            };
            s.health.hp += healed;
            s.magic.mana = s.magic.mana.saturating_add(back).min(caps.mp);
            dismiss_luopan(s);
            event = Event::Restored {
                ability: a,
                hp: healed,
                mp: back,
            };
        }
        Ability::LastingEmanation => {
            let l = s.expansion.luopan.as_mut().expect("gated luopan");
            if !l.lasting {
                l.lasting = true;
                l.drain = l.drain.saturating_sub(u16::from(l.level / 14));
            }
        }
        Ability::EclipticAttrition => {
            let bolster = s.expansion.active(Timer::Bolster, now);
            let l = s.expansion.luopan.as_mut().expect("gated luopan");
            l.ecliptic = true;
            l.drain += u16::from(l.level / 16);
            if !bolster {
                l.aura.potency_tenths = l.aura.potency_tenths.saturating_mul(5) / 4;
            }
        }
        Ability::LifeCycle => {
            let amount = s.health.hp / 4;
            s.health.hp -= amount;
            let more = s.job_scale(amount, "life_cycle_effect", 1);
            let l = s.expansion.luopan.as_mut().expect("gated luopan");
            let gained = more.min(l.max_hp - l.hp);
            l.hp += gained;
        }
        Ability::Dematerialize => {
            let more = u64::from(s.job_rank("dematerialize_duration"));
            let l = s.expansion.luopan.as_mut().expect("gated luopan");
            l.dematerialized_until = now + (60 + more) * SECOND;
        }
        Ability::ConcentricPulse => {
            let l = s.expansion.luopan.expect("gated luopan");
            let target = s.combat_target().expect("gated target");
            let power = s.job_scale(l.hp, "concentric_pulse_effect", 1);
            let damage = strike(s, target, power)?;
            dismiss_luopan(s);
            event = Event::Effusion { ability: a, damage };
        }
        Ability::MendingHalation | Ability::RadialArcana => {
            let l = s.expansion.luopan.expect("gated luopan");
            let party = s.career.party();
            let (mut hp, mut mp) = (0, 0);
            if a == Ability::MendingHalation {
                // 5% a rank (LandSandBoat `mending_halation.lua`).
                let n = 7 * u16::from(l.level) * (100 + 5 * s.merit("mending_halation")) / 100;
                hp = n.min(caps.hp - s.health.hp.min(caps.hp));
                s.health.hp += hp;
                for m in party.members() {
                    s.party_battle.heal_member(party, m, n);
                }
            } else {
                // 3% a rank (`radial_arcana.lua`).
                let n = 3 * u16::from(l.level) * (100 + 3 * s.merit("radial_arcana")) / 100;
                mp = n.min(caps.mp - s.magic.mana.min(caps.mp));
                s.magic.mana += mp;
                for m in party.members() {
                    s.party_battle.refresh_member(party, m, n);
                }
            }
            dismiss_luopan(s);
            event = Event::Restored { ability: a, hp, mp };
        }
        Ability::Vallation
        | Ability::Valiance
        | Ability::Pflug
        | Ability::Battuta
        | Ability::Liement => {
            let held: Vec<Rune> = s.expansion.runes(now).iter().map(|r| r.rune).collect();
            let rt = &mut s.expansion;
            rt.ward_runes = held;
            rt.ward_support = run_level_is_support(s.career);
            // re801: Valiance and Liement reach the party within 10 m.
            let party_ward = matches!(a, Ability::Valiance | Ability::Liement);
            let center = s.player.position;
            let reached = s
                .career
                .party()
                .members()
                .filter(|m| {
                    party_ward
                        && friendly_position(s, *m as u8).is_some_and(|p| p.distance(center) <= 10.)
                })
                .fold(0u8, |mask, m| mask | (1 << (m as u8)));
            let ward = SECOND * u64::from(s.job_rank("vallation_duration"));
            let rt = &mut s.expansion;
            rt.ward_party = reached;
            match a {
                Ability::Vallation => {
                    rt.end(Timer::Valiance);
                    rt.start(Timer::Vallation, now);
                    rt.timers[Timer::Vallation as usize] += ward;
                }
                Ability::Valiance => {
                    rt.start(Timer::Valiance, now);
                    rt.timers[Timer::Valiance as usize] += ward;
                }
                Ability::Pflug => rt.start(Timer::Pflug, now),
                Ability::Battuta => rt.start(Timer::Battuta, now),
                _ => {
                    rt.end(Timer::Vallation);
                    rt.end(Timer::Valiance);
                    rt.start(Timer::Liement, now);
                }
            }
        }
        Ability::Swordplay => {
            s.expansion.swordplay = rf::SWORDPLAY_START;
            s.expansion.start(Timer::Swordplay, now);
        }
        Ability::OneForAll => {
            s.expansion.one_for_all = caps.hp / 5;
            s.expansion.shield_spent.take();
            s.expansion.start(Timer::OneForAll, now);
            s.expansion.timers[Timer::OneForAll as usize] +=
                SECOND * u64::from(s.job_rank("one_for_all_effect_duration"));
        }
        Ability::VivaciousPulse => {
            let divine = crate::melee_skills::grade_cap(rf::DIVINE_GRADE, level);
            let attributes = s.player_attributes();
            let runes = s.expansion.runes(now);
            let mut hp = rf::pulse_base(divine);
            let mut tenebrae = 0u16;
            for r in &runes {
                match r.rune.pulse_attribute() {
                    Some(i) => hp = hp.saturating_add(attributes.0[i] / 2),
                    None => tenebrae += 1,
                }
            }
            let hp = s
                .job_scale(hp, "vivacious_pulse", 1)
                .min(caps.hp - s.health.hp.min(caps.hp));
            s.health.hp += hp;
            let mp = if tenebrae > 0 {
                s.job_scale(divine / 10 * (tenebrae + 1), "vivacious_pulse", 1)
                    .min(caps.mp - s.magic.mana.min(caps.mp))
            } else {
                0
            };
            s.magic.mana += mp;
            event = Event::Restored { ability: a, hp, mp };
        }
        Ability::Swipe | Ability::Lunge => {
            let target = s.combat_target().expect("gated target");
            let held = s.expansion.runes(now);
            let hits = if a == Ability::Swipe { 1 } else { held.len() };
            let weapon = crate::melee_skills::weapon(s.inventory);
            let main = s.career.main().unwrap_or(Job::RuneFencer);
            let skill =
                crate::melee_skills::cap(main, crate::melee_skills::career_level(s.career), weapon);
            let skill = s.job_scale(skill, "swipe_effect", 1);
            let foe = foe_level(s, target);
            let player = crate::melee_skills::career_level(s.career);
            let mut total = 0u16;
            for _ in 0..hits {
                let Some(r) = s.expansion.take_newest_rune(now) else {
                    break;
                };
                let strength = held.iter().filter(|h| h.rune == r.rune).count() as u16;
                let base = rf::effusion_damage(skill, strength);
                let base = crate::battle_magic::level_corrected(base, player, foe);
                let bonus = s.expansion_target_magic_percent(Some(r.rune.element()));
                let n = crate::job_traits::scale_up(base, bonus).max(1);
                total = total.saturating_add(strike(s, target, n)?);
                if s.practice.is_none_or(|r| !r.active()) {
                    break;
                }
            }
            event = Event::Effusion {
                ability: a,
                damage: total,
            };
        }
        Ability::Gambit | Ability::Rayke => {
            let target = s.combat_target().expect("gated target");
            let held = s.expansion.runes(now);
            s.expansion.clear_runes();
            let rayke = u64::from(s.merit("rayke"));
            let gambit = u64::from(s.job_rank("gambit_effect_duration"));
            let m: &mut Mark = s.expansion.mark(target);
            for r in held {
                let e = r.rune.element() as usize;
                if a == Ability::Gambit {
                    m.gambit[e] += 1;
                } else {
                    m.rayke[e] += 1;
                }
            }
            if a == Ability::Gambit {
                m.gambit_until = now + (60 + gambit) * SECOND;
            } else {
                m.rayke_until = now + (27 + rayke) * SECOND;
            }
        }
        Ability::OdyllicSubterfuge => {
            let target = s.combat_target().expect("gated target");
            s.expansion.mark(target).odyllic_until = now + 30 * SECOND;
        }
    }
    push(s, event);
    Ok(true)
}

fn run_level_is_support(c: crate::jobs::Career) -> bool {
    c.main() != Some(Job::RuneFencer)
}

fn release(s: &mut State, cast: Casting) {
    let now = s.clock.ticks();
    let bolster = s.expansion.active(Timer::Bolster, now);
    match cast.intent {
        Intent::Foil => {
            let mut power = rf::FOIL_POWER;
            let mut ticks = rf::FOIL_TICKS;
            if s.expansion.active(Timer::Embolden, now) {
                power += power / 2;
                ticks /= 2;
                s.expansion.end(Timer::Embolden);
            }
            s.expansion.foil = power;
            s.expansion.timers[Timer::Foil as usize] = now + ticks;
            s.expansion.foil_ready = now + u64::from(s.recast_after(rf::FOIL_RECAST_TICKS as u32));
            push(s, Event::Foil);
        }
        Intent::Cast(index) => {
            let spell = *geomancy::spell(index).expect("gated spell");
            let Some(level) = geomancy::caster_level(s.career, spell.kind) else {
                return;
            };
            let recast = s.recast_after(spell.recast_ticks() as u32);
            s.expansion.spend_spell(index, now, recast.into());
            let entrusting = spell.kind == Kind::Indi && s.expansion.active(Timer::Entrust, now);
            let (skill, bonus) = geomancy_skill(s, level);
            // LandSandBoat: Geomancy +N does not reach an entrusted aura.
            let bonus = if entrusting { 0 } else { bonus };
            let bell = handbell_main(s);
            let roll = s.tactical.skills.percentile();
            s.real_magic.geomancy_skills.train(level, bell, roll);
            match spell.kind {
                Kind::Indi => {
                    let aura = Aura {
                        spell: index,
                        potency_tenths: xr::potency(&spell, skill, bonus, false, false),
                        until: now
                            + geomancy::INDI_TICKS
                            + 2 * SECOND * u64::from(s.job_rank("indicolure_spell_effect_dur")),
                    };
                    let entrusted = s.expansion.active(Timer::Entrust, now);
                    match entrusted.then(|| entrust_member(s)).flatten() {
                        Some(m) => {
                            s.expansion.entrusted = Some((m, aura));
                            s.expansion.end(Timer::Entrust);
                        }
                        None => s.expansion.indi = Some(aura),
                    }
                    push(
                        s,
                        Event::Indi {
                            spell: index,
                            entrusted: s.expansion.entrusted.is_some_and(|(_, a)| a == aura),
                        },
                    );
                }
                Kind::Geo => {
                    let blaze = s.expansion.active(Timer::BlazeOfGlory, now);
                    let position = if spell.effect.hostile() {
                        cast.target
                            .and_then(|t| enemy_position(s, t))
                            .unwrap_or(s.player.position)
                    } else {
                        s.player.position
                    };
                    let max_hp = geomancy::luopan_max_hp(level);
                    let hp = if blaze {
                        max_hp / 2 + max_hp * s.job_rank("blaze_of_glory_effect") / 100
                    } else {
                        max_hp
                    };
                    s.expansion.luopan = Some(Luopan {
                        aura: Aura {
                            spell: index,
                            potency_tenths: xr::potency(&spell, skill, bonus, false, blaze),
                            until: u64::MAX,
                        },
                        hp,
                        max_hp,
                        level,
                        position,
                        drain: geomancy::luopan_drain(level),
                        ecliptic: false,
                        lasting: false,
                        dematerialized_until: 0,
                        mp_cost: spell.mp,
                        bolstered: bolster,
                        scene: scene(s),
                    });
                    if blaze {
                        s.expansion.end(Timer::BlazeOfGlory);
                    }
                    push(s, Event::Luopan { spell: index, hp });
                }
            }
        }
        _ => {}
    }
}

/// The aura pulse: Regen and Refresh on the player, Poison on the engaged
/// target, the luopan's HP drain, Swordplay's rise and Foil's decay.
fn pulse(s: &mut State) -> Result<(), String> {
    let caps = s.resource_caps();
    for (effect, v) in s.expansion_auras_at(s.player.position, false) {
        let n = (v / 10).max(1);
        match effect {
            Effect::Regen if s.health.hp > 0 => {
                s.health.hp = s.health.hp.saturating_add(n).min(caps.hp);
            }
            Effect::Refresh if s.health.hp > 0 => {
                s.magic.mana = s.magic.mana.saturating_add(n).min(caps.mp);
            }
            _ => {}
        }
    }
    if let Some(target) = s
        .practice
        .filter(|r| r.active())
        .map(|r| r.opponent.npc_id())
    {
        let poison = s.expansion_hostile(target, Effect::Poison);
        if poison > 0 {
            strike(s, target, (poison / 10).max(1))?;
        }
    }
    if let Some(l) = s.expansion.luopan.as_mut() {
        l.hp = l.hp.saturating_sub(l.drain.max(1));
        if l.hp == 0 {
            dismiss_luopan(s);
        }
    }
    let cap = rf::SWORDPLAY_CAP + s.job_rank("swordplay_effect");
    let rt = &mut s.expansion;
    if rt.swordplay > 0 {
        rt.swordplay = (rt.swordplay + rf::SWORDPLAY_STEP).min(cap);
    }
    rt.foil = rt.foil.saturating_sub(rf::FOIL_DECAY);
    Ok(())
}

pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if s.expansion == xr::Runtime::default() {
        return Ok(());
    }
    let now = s.clock.ticks();
    // Knocked out, a job change or another area ends what the jobs hold.
    if s.health.hp == 0 {
        s.expansion = Default::default();
        return Ok(());
    }
    if geomancy::caster_level(s.career, Kind::Geo).is_none() {
        dismiss_luopan(s);
    }
    if geomancy::caster_level(s.career, Kind::Indi).is_none() {
        s.expansion.indi = None;
        s.expansion.entrusted = None;
    }
    if run_level(s).is_none() {
        s.expansion.clear_runes();
        s.expansion.ward_runes.clear();
    }
    if s.expansion.luopan.is_some_and(|l| l.scene != scene(s)) {
        dismiss_luopan(s);
    }
    // One for All's spent shield and Liement's absorbed damage settle here.
    let spent = s.expansion.shield_spent.take();
    s.expansion.one_for_all = s.expansion.one_for_all.saturating_sub(spent as u16);
    let healed = s.expansion.absorbed.take();
    if healed > 0 {
        let cap = s.resource_caps().hp;
        s.health.hp = (u32::from(s.health.hp) + healed).min(u32::from(cap)) as u16;
    }
    let party = s.career.party();
    for m in crate::party::Member::ALL {
        let healed = s.expansion.member_absorbed[m as usize - 1].take();
        if healed > 0 && party.is_active(m) {
            s.party_battle
                .heal_member(party, m, healed.min(u32::from(u16::MAX)) as u16);
        }
    }
    // A cast is interrupted by moving, silence or being unable to act.
    if let Some(cast) = s.expansion.casting {
        if s.moving || s.afflictions.silenced(0) || s.player_action_blocked() {
            s.expansion.casting = None;
            s.magic.owe(cast.mp);
        } else if cast.ready_at <= now {
            s.expansion.casting = None;
            release(s, cast);
        }
    }
    if s.expansion.next_pulse <= now {
        s.expansion.next_pulse = now + geomancy::PULSE_TICKS;
        pulse(s)?;
    }
    for t in s.expansion.expire(now) {
        push(s, Event::Wore(t));
    }
    if s.expansion.active(Timer::OneForAll, now)
        && s.expansion.one_for_all == 0
        && s.expansion.timers[Timer::OneForAll as usize] != 0
    {
        s.expansion.end(Timer::OneForAll);
        push(s, Event::Wore(Timer::OneForAll));
    }
    if !s.expansion.active(Timer::Vallation, now)
        && !s.expansion.active(Timer::Valiance, now)
        && !s.expansion.active(Timer::Pflug, now)
        && !s.expansion.active(Timer::Battuta, now)
        && !s.expansion.active(Timer::Liement, now)
    {
        s.expansion.ward_runes.clear();
    }
    Ok(())
}

/// re801: whether the main Geomancer holds a handbell in the ranged slot.
pub(crate) fn handbell_main(s: &State) -> bool {
    s.career.main() == Some(crate::jobs::Job::Geomancer)
        && crate::expansion_gear::handbell(s.career, s.inventory).is_some()
}
/// re801: the combined Geomancy + Handbell skill (trained plus gear, capped
/// at LandSandBoat's 900) and the strongest "Geomancy +N" for a caster level.
pub(crate) fn geomancy_skill(s: &State, level: u8) -> (u16, u16) {
    let bell = handbell_main(s);
    let (geo, hb) = s.real_magic.geomancy_skills.effective(level, bell);
    let (gear_geo, gear_bell, bonus) = crate::expansion_gear::bonuses(s.career, s.inventory);
    let combined = geo + gear_geo + if bell { hb + gear_bell } else { 0 };
    (combined.min(crate::expansion_gear::COMBINED_LIMIT), bonus)
}
