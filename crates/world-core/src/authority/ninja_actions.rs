//! Ninjutsu consumers. Ninja stays gated: ordinary jobs never reach these
//! paths. Live release consumers: Utsusemi shadows, elemental ninjutsu
//! damage with its resistance-down rider, enfeebling ninjutsu through the
//! shared control store, and Tonko and Monomi, which hide the ninja as
//! Invisible and Sneak do. Each cast consumes one typed family tool at
//! payment (no refund on interruption or no effect). Tool acquisition
//! (supplier/toolbags) is an explicit, listed gap.
use super::*;
use crate::ninja_catalog::{Element, Kind};
use crate::ninja_shadows::Tier;

/// Authored offline elemental ninjutsu base damage by tier (before Maat's
/// magic factor and the resistance divisor); not certified retail values.
fn elemental_potency(tier: u8) -> u16 {
    match tier {
        1 => 40,
        2 => 100,
        _ => 180,
    }
}
/// The element each elemental family's rider weakens (the enspell cycle).
fn weakens(element: Element) -> Option<Element> {
    Some(match element {
        Element::Fire => Element::Water,
        Element::Ice => Element::Fire,
        Element::Wind => Element::Ice,
        Element::Earth => Element::Wind,
        Element::Lightning => Element::Earth,
        Element::Water => Element::Lightning,
        _ => return None,
    })
}
/// Enfeebling families resolve as the shared control kind they share with
/// enfeebling magic: one store, one status per kind per enemy.
fn control_spell(family: crate::ninja_catalog::Family) -> Option<crate::spellbook::Spell> {
    use crate::ninja_catalog::Family as F;
    use crate::spellbook::Spell;
    Some(match family {
        F::Kurayami => Spell::Blind,
        F::Hojo => Spell::Slow,
        F::Jubaku => Spell::Paralyze,
        F::Dokumori => Spell::Poison,
        _ => return None,
    })
}
/// The spell whose effect Tonko and Monomi give the ninja. ENGINE: they last
/// as long as that spell, five minutes, the most its record keeps
/// (LandSandBoat: seven, and ten for Tonko: Ni).
fn concealment(family: crate::ninja_catalog::Family) -> Option<crate::spellbook::Spell> {
    use crate::ninja_catalog::Family as F;
    match family {
        F::Tonko => Some(crate::spellbook::Spell::Invisible),
        F::Monomi => Some(crate::spellbook::Spell::Sneak),
        _ => None,
    }
}
fn element_index(element: Element) -> Option<u8> {
    Some(match element {
        Element::Fire => 0,
        Element::Ice => 1,
        Element::Wind => 2,
        Element::Earth => 3,
        Element::Lightning => 4,
        Element::Water => 5,
        _ => return None,
    })
}
/// The authored affinity (a resistance) as magic accuracy, where
/// LandSandBoat does not rank the monster.
fn affinity_accuracy(id: u32, element: Element) -> i16 {
    if crate::magic_hit::ranked(id) {
        0
    } else {
        -affinity(id, element)
    }
}
fn affinity(id: u32, element: Element) -> i16 {
    use crate::enemies::Element as E;
    let e = match element {
        Element::Fire => E::Fire,
        Element::Ice => E::Ice,
        Element::Wind => E::Wind,
        Element::Earth => E::Earth,
        Element::Lightning => E::Lightning,
        Element::Water => E::Water,
        Element::Light => E::Light,
        Element::Dark => return 0,
    };
    crate::enemies::builtin()
        .ok()
        .and_then(|catalog| catalog.actor(id).ok())
        .map_or(0, |enemy| i16::from(enemy.resistance_adjustment(e)))
}

impl Authority {
    /// Policy for the Utsusemi shadow consumers; set before creation/restore.
    pub fn with_ninja_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Ninja shadows before creation or restore".into());
        }
        self.state.ninja_available = available;
        Ok(self)
    }
}

/// Authored offline casting/recast (ticks), taken from the retained
/// resource's cast and recast seconds; not certified historical values.
fn quote(native: u16) -> Option<crate::ninja_runtime::Quote> {
    let row = crate::ninja_catalog::by_native(native)?;
    let (casting, recast) = match native {
        crate::ninja_shadows::ICHI => (4 * 60, 30 * 60),
        crate::ninja_shadows::NI => (90, 45 * 60),
        _ if row.family.kind() == Kind::Elemental => match row.tier {
            1 => (4 * 60, 30 * 60),
            2 => (90, 45 * 60),
            _ => (90, 60 * 60),
        },
        _ if row.family.kind() == Kind::Enfeebling => match row.tier {
            1 => (4 * 60, 60 * 60),
            _ => (90, 60 * 60),
        },
        // LandSandBoat's spell table: 1.5 s, and 30 s or 45 s.
        _ if concealment(row.family).is_some() => match row.tier {
            1 => (90, 30 * 60),
            _ => (90, 45 * 60),
        },
        _ => return None,
    };
    Some(crate::ninja_runtime::Quote {
        native,
        casting,
        recast,
    })
}
fn tier(native: u16) -> Option<Tier> {
    match native {
        crate::ninja_shadows::ICHI => Some(Tier::Ichi),
        crate::ninja_shadows::NI => Some(Tier::Ni),
        _ => None,
    }
}
fn cast_blocked(s: &State) -> bool {
    s.health.hp == 0
        || s.moving
        || s.player.motion.airborne()
        || s.afflictions.silenced(0)
        || s.player_action_blocked()
}

impl Authority {
    /// Begin a gated ninjutsu: Ninja at the row's level, a live consumer
    /// family, and an able caster. `Ok(false)` refuses without payment.
    pub(super) fn cast_ninjutsu(&mut self, native: u16) -> Result<bool, String> {
        if crate::ninja_catalog::by_native(native).is_some()
            && self
                .state
                .ninja_menu_blocker(Command::CastNinjutsu(native), self.movement != Vec2::ZERO)
                .is_some()
        {
            return Ok(false);
        }

        let s = &mut self.state;
        let row = crate::ninja_catalog::by_native(native).ok_or("Unknown ninjutsu")?;
        if !s.ninja_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Ninja) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Ninja) < row.level
            || !s.ninja_runtime.knows(native)
            || self.movement != Vec2::ZERO
            || cast_blocked(s)
        {
            return Ok(false);
        }
        let Some(quote) = quote(native) else {
            return Ok(false);
        };
        let hostile = matches!(row.family.kind(), Kind::Elemental | Kind::Enfeebling);
        let tool = row.family.tool_item();
        if s.inventory.count(tool) <= s.inventory.equipped_count(tool) {
            return Ok(false);
        }
        if !s.ninja_runtime.begin(quote)? {
            return Ok(false);
        }
        s.ninja_runtime.hurry(s.fast_cast());
        let expert = s.merit("ninja_tool_expertise") as u8;
        let expert = expert > 0 && s.tactical.skills.roll(expert);
        if expert || s.gear_resists(crate::gear_mods::Mod::NinjaTool) {
            // The tool is not spent.
        } else if !s.inventory.remove(tool, 1) {
            return Err("Ninja tool payment changed after its check".into());
        }
        if hostile {
            self.meet_cast_target()?;
        }
        Ok(true)
    }
}

impl Authority {
    /// Learn a ninjutsu from its typed scroll: Ninja policy, Ninja at the
    /// row's level, not yet known, standing still. The scroll is consumed.
    pub(super) fn learn_ninjutsu(&mut self, native: u16) -> Result<bool, String> {
        if crate::ninja_catalog::by_native(native).is_some()
            && self
                .state
                .ninja_menu_blocker(Command::LearnNinjutsu(native), self.movement != Vec2::ZERO)
                .is_some()
        {
            return Ok(false);
        }

        let s = &mut self.state;
        let row = crate::ninja_catalog::by_native(native).ok_or("Unknown ninjutsu")?;
        let Some(scroll) = crate::ninja_catalog::scroll_item(row) else {
            return Ok(false);
        };
        if !s.ninja_available
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Ninja) == 0
            || crate::melee_skills::job_level(s.career, crate::jobs::Job::Ninja) < row.level
            || self.movement != Vec2::ZERO
            || s.ninja_runtime.knows(native)
            || s.inventory.count(scroll) <= s.inventory.equipped_count(scroll)
        {
            return Ok(false);
        }
        let mut bag = s.inventory;
        let mut rt = s.ninja_runtime;
        if !bag.remove(scroll, 1) || !rt.learn(native)? {
            return Ok(false);
        }
        s.inventory = bag;
        s.ninja_runtime = rt;
        Ok(true)
    }
}

impl State {
    /// Preview of `ClaimNinjaArtifact` for the given round evidence.
    pub fn ninja_artifact_blocker(
        &self,
        piece: crate::artifact_chains::Piece,
    ) -> Option<&'static str> {
        let round = self.practice;
        if !self.ninja_available {
            return Some("This catalog lacks the Ninja policy");
        }
        crate::ninja_artifacts::blocker(self.career, self.inventory, self.ninja_runtime, piece)
            .or_else(|| {
                (self.moving
                    || self.ninja_runtime.pending().is_some()
                    || self.real_magic.cast().is_some())
                .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                (self.storage.count(crate::ninja_artifacts::step(piece).item) > 0)
                    .then_some("This Ninja artifact is already stored")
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
                    crate::ninja_artifacts::placement(piece),
                    round,
                ) {
                    Ok(live) => crate::ninja_artifacts::live_blocker(piece, live),
                    Err(reason) => Some(reason),
                }
            })
            .or_else(|| {
                self.area
                    .is_none()
                    .then_some("Visit the Ninja artifact location")
            })
    }
    /// Preview of `BuyNinjaItem`: the policy, the authored supplier in reach,
    /// gil, an unknown and uncarried scroll, and bag space.
    pub fn ninja_supply_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        let Some(offer) = crate::ninja_supply::offer(item) else {
            return Some("Not Ninja stock");
        };
        if !self.ninja_available {
            return Some("This catalog lacks the Ninja policy");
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
        if !self.wallet.enabled() || self.wallet.gil() < offer.price {
            return Some("Not enough gil");
        }
        if offer
            .teaches
            .is_some_and(|n| self.ninja_runtime.knows(n) || self.inventory.count(item) > 0)
        {
            return Some("This ninjutsu is already learned or carried");
        }
        let mut bag = self.inventory;
        (!bag.add(item, offer.count)).then_some("Make space in your bag")
    }
}
impl Authority {
    pub(super) fn buy_ninja_item(&mut self, item: crate::inventory::Item) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.ninja_supply_blocker(item).is_some() {
            return Ok(false);
        }
        let offer = crate::ninja_supply::offer(item).ok_or("Not Ninja stock")?;
        let mut staged = self.state.clone();
        if !staged.wallet.debit(offer.price) || !staged.inventory.add(item, offer.count) {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased Ninja supplies from Valeriano."),
        );
        self.state = staged;
        Ok(true)
    }
}

impl Authority {
    /// Claim an earned Ninja artifact; staged and atomic.
    pub(super) fn claim_ninja_artifact(
        &mut self,
        piece: crate::artifact_chains::Piece,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.ninja_artifact_blocker(piece).is_some() {
            return Ok(false);
        }
        let Some(area) = self.state.area.clone() else {
            return Ok(false);
        };
        let round = self.state.practice;
        let Ok(live) = self.state.bard_artifact_evidence_for_round(
            &area,
            crate::ninja_artifacts::placement(piece),
            round,
        ) else {
            return Ok(false);
        };
        let mut next = self.state.clone();
        let earned = crate::ninja_artifacts::claim(
            next.career,
            &mut next.inventory,
            &mut next.ninja_runtime,
            piece,
            live,
        )?;
        let Some(item) = earned else {
            return Ok(false);
        };
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: crate::ninja_artifacts::placement(piece).actor,
                item,
            },
        );
        self.state = next;
        Ok(true)
    }
    /// Yonin/Innin: main Ninja level 40 (authored), alive and able to act.
    pub(super) fn use_ninja_stance(&mut self, stance: crate::ninja_runtime::Stance) -> bool {
        if self
            .state
            .ninja_menu_blocker(Command::UseNinjaStance(stance), self.movement != Vec2::ZERO)
            .is_some()
        {
            return false;
        }

        let s = &mut self.state;
        if !s.ninja_available
            || s.career.main() != Some(crate::jobs::Job::Ninja)
            || crate::melee_skills::career_level(s.career) < 40
            || s.health.hp == 0
            || s.player_action_blocked()
            || !s.ninja_runtime.enter_stance(stance)
        {
            return false;
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(match stance {
                crate::ninja_runtime::Stance::Yonin => "You enter Yonin.",
                crate::ninja_runtime::Stance::Innin => "You enter Innin.",
            }),
        );
        true
    }
    /// Mijin Gakure: the shared two-hour special. Actual HP damage equal to
    /// the caster's current HP (authored offline policy) to the engaged target
    /// in 20 m line of sight, then the caster is knocked out.
    pub(super) fn use_mijin_gakure(&mut self) -> Result<bool, String> {
        if self
            .state
            .ninja_menu_blocker(Command::UseMijinGakure, self.movement != Vec2::ZERO)
            .is_some()
        {
            return Ok(false);
        }

        let s = &mut self.state;
        if !s.ninja_available
            || s.career.main() != Some(crate::jobs::Job::Ninja)
            || self.movement != Vec2::ZERO
            || s.health.hp == 0
            || s.player_action_blocked()
            || s.ninja_runtime.pending().is_some()
            || s.shared_special_recast() > 0
            || !ranged_reachable(s, HOSTILE_RANGE)
        {
            return Ok(false);
        }
        let Some(mut round) = s.practice.filter(|r| r.active()) else {
            return Ok(false);
        };
        let id = round.opponent.npc_id();
        let damage = s.job_scale(s.health.hp, "mijin_gakure_effect", 3);
        s.ninja_runtime.pay_mijin();
        super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
        enmity_action(s, id, 0);
        let before = round.enemy_hp;
        round.enemy_hp = round.enemy_hp.saturating_sub(damage);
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
            crate::battle::Kind::MijinGakure {
                opponent: round.opponent,
                amount,
            },
        );
        if round.outcome == crate::practice::Outcome::Won {
            s.ninja_runtime.clear_rider();
            award_victory(s)?;
        }
        s.health.hp = 0;
        if let Some(r) = s.practice.as_mut() {
            r.player_hp = 0;
        }
        Ok(true)
    }
}

/// One of Ninja Maat's shadows takes a landed player strike: the already
/// applied damage is refunded and the strike becomes zero. Returns the
/// shadows left.
pub(super) fn maat_shadow_absorb(
    maat: &mut crate::maat::Duel,
    round: &mut crate::practice::Round,
    amount: &mut u16,
) -> Option<u8> {
    if *amount == 0 || !maat.absorb_ninja_shadow() {
        return None;
    }
    round.enemy_hp = round.enemy_hp.saturating_add(*amount).min(round.max_hp());
    if round.outcome == crate::practice::Outcome::Won && round.enemy_hp > 0 {
        round.outcome = crate::practice::Outcome::Active;
    }
    *amount = 0;
    Some(maat.ninja_shadows())
}
/// Ninja Maat's requests. Utsusemi was already applied by the controller (an
/// authored instant cast). Mijin Gakure deals a quarter of Maat's current HP
/// to the player through the shared player damage path (authored); the
/// ordinary concession and defeat rules are unchanged.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    use crate::maat::Event;
    if !matches!(event, Event::NinjaUtsusemi | Event::MijinGakure) {
        return Ok(false);
    }
    if s.maat.job() != Some(crate::jobs::Job::Ninja) {
        return Err("Ninja request lacks its Ninja Maat trial".into());
    }
    // The shared Maat loop already logged `MaatAction(event)`.
    if event == Event::NinjaUtsusemi {
        return Ok(true);
    }
    let Some(mut round) = s
        .practice
        .filter(|r| r.active() && r.opponent.npc_id() == actor)
    else {
        return Ok(true);
    };
    hurt_player(s, round.enemy_hp / 4);
    round.player_hp = s.health.hp;
    s.practice = Some(round);
    Ok(true)
}

/// A released Utsusemi on the player. `Ok(false)` means no effect (Ichi over a
/// shadow), with the payment kept by the caller.
pub(super) fn release_utsusemi(s: &mut State, tier: Tier) -> Result<bool, String> {
    if !s.ninja_available {
        return Err("Utsusemi requires the Ninja shadow policy".into());
    }
    if s.health.hp == 0 {
        return Ok(false);
    }
    Ok(s.ninja_shadows.cast(tier))
}

/// Accepted frames only: the image counts down and a KO ends it; a blocked
/// caster's ninjutsu is interrupted (its recast returns, its tool does not); a completed one releases.
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if s.health.hp == 0 {
        s.ninja_shadows.clear();
        s.ninja_runtime.end_stance();
    } else {
        s.ninja_shadows.tick();
    }
    if s.ninja_runtime.pending().is_some() && cast_blocked(s) {
        s.ninja_runtime.interrupt();
    }
    if s.ninja_runtime
        .rider()
        .is_some_and(|r| s.combat_target() != Some(r.target))
    {
        s.ninja_runtime.clear_rider();
    }
    s.ninja_runtime.tick();
    if let Some(p) = s.ninja_runtime.take_ready() {
        let row = crate::ninja_catalog::by_native(p.quote.native)
            .ok_or("Released ninjutsu lacks its row")?;
        let foe = s.practice.filter(|r| {
            r.active() && matches!(row.family.kind(), Kind::Elemental | Kind::Enfeebling)
        });
        super::train_magic(s, row.native, foe);
        match row.family.kind() {
            Kind::Elemental => return release_elemental(s, *row),
            Kind::Enfeebling => return release_enfeebling(s, *row),
            _ => {}
        }
        let applied = if let Some(spell) = concealment(row.family) {
            let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Ninja);
            let power = crate::complete_magic::strength(spell, level);
            s.real_magic.additional_enabled()
                && super::complete_spells::cm_apply(s, 0, spell, power)?
        } else {
            let tier = tier(p.quote.native).ok_or("Released ninjutsu lacks its consumer")?;
            release_utsusemi(s, tier)?
        };
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::NinjutsuReleased {
                native: p.quote.native,
                applied,
            },
        );
    }
    Ok(())
}

/// The range of ninjutsu on an enemy (BG-Wiki's figure).
const HOSTILE_RANGE: f32 = 17.;
/// Elemental ninjutsu at release: the current engaged target in [`HOSTILE_RANGE`] and
/// sight, one shared percentile draw against the shared resist threshold plus
/// the target's affinity and a matching rider, then actual HP damage, enmity,
/// victory and this cast's own rider. An invalid target spends the cast.
fn release_elemental(s: &mut State, row: crate::ninja_catalog::Ninjutsu) -> Result<(), String> {
    let Some(mut round) = s.practice.filter(|r| r.active()) else {
        return released(s, row.native, false);
    };
    if s.health.hp == 0 || !ranged_reachable(s, HOSTILE_RANGE) {
        return released(s, row.native, false);
    }
    let id = round.opponent.npc_id();
    let rider_bonus = s
        .ninja_runtime
        .rider()
        .filter(|r| r.target == id && Some(r.element) == element_index(row.element))
        .map_or(0, |r| i16::from(r.bonus));
    let bonus =
        affinity_accuracy(id, row.element) + rider_bonus + s.ninja_runtime.merits().accuracy();
    let landing = super::magic_landing(s, row.native, round, bonus, false);
    let divisor = super::magic_divisor(s, landing);
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let mut amount = 0;
    if divisor > 0 {
        // Elemental ninjutsu merit (authored +2% potency per rank).
        let percent = 100
            + element_index(row.element).map_or(0, |e| s.ninja_runtime.merits().element_percent(e));
        let base = (u32::from(elemental_potency(row.tier)) * u32::from(percent) / 100) as u16
            + 2 * s.job_rank("elemental_ninjutsu_effect");
        // Ninjutsu takes no other magic attack bonus here.
        let mut more = s.gear(crate::gear_mods::Mod::NinjutsuDamage).clamp(0, 100)
            + i32::from(s.merit("nin_magic_bonus"));
        if s.ninja_runtime.stance() == Some(crate::ninja_runtime::Stance::Innin) {
            more += i32::from(s.merit("innin_effect"));
        }
        let futae = crate::post75_abilities::Ability::Futae;
        more += i32::from(s.post75_abilities.rate(futae));
        s.post75_abilities.consume(futae);
        let base = crate::job_traits_extra::scale_up(base, more as u16);
        let base = s.magic_damage_on(row.native, id, base, false);
        let base = if s.maat_opponent(id) {
            s.maat.magic_damage(base)
        } else {
            base
        };
        let before = round.enemy_hp;
        round.elemental_spell(base / u16::from(divisor));
        amount = before - round.enemy_hp;
        store_control_round(s, round)?;
        if amount > 0 {
            hurt_control_target(s, id, true);
            enmity_damage(s, id, 0, amount);
        }
        if round.active() {
            if let Some(element) = weakens(row.element).and_then(element_index) {
                s.ninja_runtime.set_rider(crate::ninja_runtime::Rider {
                    target: id,
                    element,
                    bonus: 5 * row.tier.min(3),
                    remaining: crate::ninja_runtime::RIDER_DURATION,
                })?;
            }
        }
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::NinjutsuDamage {
            native: row.native,
            opponent: round.opponent,
            amount,
            divisor,
        },
    );
    if round.outcome == crate::practice::Outcome::Won {
        s.ninja_runtime.clear_rider();
        award_victory(s)?;
    }
    Ok(())
}
/// Enfeebling ninjutsu at release: the same target, reach and shared draw as
/// elemental ninjutsu (no rider). A landed status enters the shared control
/// store; Ichi lasts half as long (authored offline policy).
fn release_enfeebling(s: &mut State, row: crate::ninja_catalog::Ninjutsu) -> Result<(), String> {
    let spell = control_spell(row.family).ok_or("Enfeebling ninjutsu lacks its control kind")?;
    let Some(round) = s.practice.filter(|r| r.active()) else {
        return released(s, row.native, false);
    };
    if s.health.hp == 0 || !ranged_reachable(s, HOSTILE_RANGE) {
        return released(s, row.native, false);
    }
    let id = round.opponent.npc_id();
    let bonus = affinity_accuracy(id, row.element) + s.ninja_runtime.merits().accuracy();
    let landing = super::magic_landing(s, row.native, round, bonus, false);
    let divisor = super::magic_divisor(s, landing);
    super::concealment_actions::shed(s, super::concealment_actions::Shed::Detectable);
    enmity_action(s, id, 0);
    let applied = divisor > 0 && {
        let scaled = if row.tier == 1 {
            (u16::from(divisor) * 2).min(8)
        } else {
            u16::from(divisor)
        };
        control_ops!(s).apply(id, spell, scaled)
    };
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::NinjutsuEnfeeble {
            native: row.native,
            opponent: round.opponent,
            applied,
            divisor,
        },
    );
    Ok(())
}
fn released(s: &mut State, native: u16, applied: bool) -> Result<(), String> {
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::NinjutsuReleased { native, applied },
    );
    Ok(())
}

/// One shadow takes a landed physical melee hit aimed at the player, exactly
/// where Blink intercepts it.
pub(super) fn absorb_melee_hit(
    image: &mut crate::ninja_shadows::Image,
    target: u8,
    strike: &mut Option<crate::practice::Strike>,
    player_hp: &mut u16,
    hp_cap: u16,
) -> Option<u8> {
    if target != 0
        || image.shadows() == 0
        || !strike.is_some_and(|strike| !strike.outgoing && strike.amount > 0)
    {
        return None;
    }
    image.absorb();
    let absorbed = strike.take().expect("checked incoming melee hit");
    *player_hp = player_hp.saturating_add(absorbed.amount).min(hp_cap);
    Some(image.shadows())
}

impl Authority {
    /// Spend one shared merit point on a Ninja row: main Ninja 75, the
    /// policy, and the row/group caps; staged and atomic.
    pub(super) fn spend_ninja_merit(
        &mut self,
        m: crate::ninja_merits::Merit,
    ) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.ninja_available
            || s.career.main() != Some(crate::jobs::Job::Ninja)
            || crate::melee_skills::career_level(s.career) < crate::ninja_merits::EARNED_LEVEL
            || !s.ninja_runtime.merits().admits(m)
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut rt = s.ninja_runtime;
        if pool.spend_point().is_err() || !rt.add_merit(m) {
            return Ok(false);
        }
        rt.validate()?;
        self.state.merits = pool;
        self.state.ninja_runtime = rt;
        Ok(true)
    }
    /// Refund every Ninja merit rank to the shared pool.
    pub(super) fn respec_ninja_merits(&mut self) -> Result<bool, String> {
        let s = &self.state;
        if self.movement != Vec2::ZERO
            || !s.ninja_available
            || s.career.main() != Some(crate::jobs::Job::Ninja)
            || s.ninja_runtime.merits().spent() == 0
        {
            return Ok(false);
        }
        let mut pool = s.merits;
        let mut rt = s.ninja_runtime;
        let count = rt.clear_merits();
        pool.refund_points(u32::from(count))?;
        self.state.merits = pool;
        self.state.ninja_runtime = rt;
        Ok(true)
    }
}

impl State {
    /// Command-envelope exclusions shared by all newly exposed job rows.
    pub(crate) fn menu_action_context_blocker(&self) -> Option<&'static str> {
        if self.summoner.summon().is_some() {
            return Some("Summoning");
        }
        if self.dragoon.super_jumping() {
            return Some("Super Jump is in progress");
        }
        if let Some(reason) = self.projectile_equipment_blocker() {
            return Some(reason);
        }
        if self.kazham.busy() {
            return Some("Airship travel is in progress");
        }
        if self.item_use.busy() || self.medicine.locked(0) {
            return Some("Using an item");
        }
        if self.player.motion.airborne() {
            return Some("Wait until landing");
        }
        if self.shop.is_some() {
            return Some("Close the shop first");
        }
        if self.player_action_blocked() {
            return Some("Cannot act in the current state");
        }
        if self
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some()
        {
            return Some("Singing");
        }
        None
    }
    /// Read-only Ninja menu preview. Clock checks use a small copied record;
    /// tools, scrolls, saved clocks and random streams remain untouched.
    pub fn ninja_menu_blocker(&self, command: Command, moving: bool) -> Option<&'static str> {
        // A job ability is used on the run.
        let moving = moving && crate::ability_effects::used_ability(&command).is_none();
        if let Some(reason) = self.menu_action_context_blocker() {
            return Some(reason);
        }
        use crate::{jobs::Job, ninja_catalog as n};
        match command {
            Command::ClaimNinjaArtifact(piece) => return self.ninja_artifact_blocker(piece),
            Command::BuyNinjaItem(item) => {
                return moving
                    .then_some("Stop moving first")
                    .or_else(|| self.ninja_supply_blocker(item))
            }
            _ => {}
        }
        if !self.ninja_available {
            return Some("This catalog lacks the Ninja policy");
        }
        let level = crate::melee_skills::job_level(self.career, crate::jobs::Job::Ninja);
        // The stances, the SP abilities and the merits stay with the main job.
        let main_only = matches!(
            command,
            Command::UseNinjaStance(_)
                | Command::UseMijinGakure
                | Command::SpendNinjaMerit(_)
                | Command::RespecNinjaMerits
        );
        if level == 0 || main_only && self.career.main() != Some(Job::Ninja) {
            return Some(if main_only {
                "Ninja main job required"
            } else {
                "Ninja main or support job required"
            });
        }
        let mut clocks = self.ninja_runtime;
        let ready = match command {
            Command::CastNinjutsu(native) => {
                let Some(row) = n::by_native(native) else {
                    return Some("Unknown ninjutsu");
                };
                if matches!(row.family.kind(), Kind::Elemental | Kind::Enfeebling) {
                    if let Some(reason) = self.hostile_cast_blocker(HOSTILE_RANGE) {
                        return Some(reason);
                    }
                }
                let Some(cost) = quote(native) else {
                    return Some("This ninjutsu is not available yet");
                };
                // Their effects live in the additional spells' record.
                if concealment(row.family).is_some() && !self.real_magic.additional_enabled() {
                    return Some("This ninjutsu is not available yet");
                }
                if !clocks.knows(native) {
                    return Some("Learn this ninjutsu from its scroll first");
                }
                if self.inventory.count(row.family.tool_item())
                    <= self.inventory.equipped_count(row.family.tool_item())
                {
                    return Some("Carry the matching Ninja tool");
                }
                level >= row.level
                    && !moving
                    && !cast_blocked(self)
                    && clocks.begin(cost).unwrap_or(false)
            }
            Command::LearnNinjutsu(native) => {
                let Some(row) = n::by_native(native) else {
                    return Some("Unknown ninjutsu");
                };
                let Some(scroll) = n::scroll_item(row) else {
                    return Some("No supported scroll source");
                };
                if clocks.knows(native) {
                    return Some("Already learned");
                }
                if level < row.level {
                    return Some("Current job/level cannot learn");
                }
                if moving {
                    return Some("Stop moving first");
                }
                self.inventory.count(scroll) > self.inventory.equipped_count(scroll)
            }
            Command::UseNinjaStance(stance) => {
                level >= 40
                    && self.health.hp > 0
                    && !self.player_action_blocked()
                    && clocks.enter_stance(stance)
            }
            Command::UseMijinGakure => {
                !moving
                    && self.health.hp > 0
                    && !self.player_action_blocked()
                    && clocks.pending().is_none()
                    && self.shared_special_recast() == 0
                    && ranged_reachable(self, 20.)
                    && self.practice.is_some_and(|r| r.active())
            }
            Command::SpendNinjaMerit(m) => {
                !moving
                    && level >= crate::ninja_merits::EARNED_LEVEL
                    && self.merits.points() > 0
                    && clocks.add_merit(m)
            }
            Command::RespecNinjaMerits => !moving && clocks.merits().spent() > 0,
            _ => return Some("Not a Ninja menu action"),
        };
        (!ready).then_some("Level, target, tools, recast or merit requirements are not met")
    }
}
