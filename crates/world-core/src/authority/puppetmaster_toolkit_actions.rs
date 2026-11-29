//! Native automaton spells own their real PET payment and caster context.
use super::*;
use super::{puppetmaster_actions as old, puppetmaster_feedback_actions as feedback};
use crate::{
    attributes::Attribute,
    pets::{Owner, Recipient, Status, Target},
    puppetmaster::{self as pup, Action},
    puppetmaster_damage::PacketRole,
    puppetmaster_effects::AttackKind,
    puppetmaster_toolkit::{self as toolkit, Actor, EffectKind, NativeSpell, Receipt},
    puppetmaster_toolkit_catalog as catalog,
    spellbook::{Effect, Spell},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpellIntent {
    pub spell: NativeSpell,
    pub target: Target,
}
fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_toolkit.hostile
    } else {
        s.puppetmaster_toolkit.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_toolkit.hostile
    } else {
        &mut s.puppetmaster_toolkit.player
    }
}
pub(super) fn owns_action(action: u16) -> bool {
    (toolkit::ACTION_BASE..0xC000).contains(&action)
}
pub(super) fn owns_checkpoint(cp: &Checkpoint, h: bool, q: crate::pets::Pending) -> bool {
    let p = if h {
        cp.pets.hostile()
    } else {
        cp.pets.player()
    };
    cp.puppetmaster_toolkit.adopted()
        && p.kind() == Some(crate::pets::Kind::Automaton)
        && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
        && owns_action(q.action)
}
pub(super) fn legacy_spell(action: Action) -> Option<NativeSpell> {
    Some(NativeSpell::Common(match action {
        Action::Cure => Spell::Cure,
        Action::CureII => Spell::CureII,
        Action::CureIII => Spell::CureIII,
        Action::CureIV => Spell::CureIV,
        Action::CureV => Spell::CureV,
        Action::PoisonCleanse => Spell::Poisona,
        Action::BlindCleanse => Spell::Blindna,
        Action::ParalyzeCleanse => Spell::Paralyna,
        _ => old::spell(action)?,
    }))
}
fn friendly(spell: NativeSpell) -> bool {
    spell.common().is_some_and(|s| {
        s.healing()
            || matches!(
                s,
                Spell::Poisona
                    | Spell::Paralyna
                    | Spell::Blindna
                    | Spell::Silena
                    | Spell::Cursna
                    | Spell::Viruna
                    | Spell::Stona
                    | Spell::Regen
                    | Spell::RegenII
                    | Spell::RegenIII
            )
    })
}
fn live(s: &State, t: Target) -> bool {
    match t {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .is_some_and(|r| r.active() && r.enemy_hp > 0),
        Target::Friendly(Recipient::Player) => s.health.hp > 0,
        Target::Friendly(Recipient::Companion(m)) => {
            s.career.party().is_active(m)
                && s.party_battle.actor(m).placed
                && s.party_battle.actor(m).hp > 0
        }
        Target::Friendly(r) => [s.pets.player(), s.pets.hostile()]
            .iter()
            .any(|p| p.admits(r) && p.placed()),
    }
}
fn permitted(p: crate::pets::State, spell: NativeSpell, t: Target) -> bool {
    old::permitted_target(
        p,
        if friendly(spell) {
            Action::Cure
        } else {
            Action::Fire
        },
        t,
    )
}
fn skill(s: &State, h: bool) -> u16 {
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[2]
    } else {
        a.skill(2, p.level(), old::merits(s))
    }
}
pub(super) fn int_bonus(s: &State, p: crate::pets::State) -> u16 {
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    if s.puppetmaster_toolkit.adopted()
        && old::compatible(s, h)
        && actor(s, h).bound(p, old::assembly(s, h).assembly())
    {
        actor(s, h).int_bonus()
    } else {
        0
    }
}
pub(super) fn retire_target(s: &mut State, t: Target) -> Result<(), String> {
    let mut next = Box::new(s.clone());
    retire_target_in_place(&mut next, t)?;
    *s = *next;
    Ok(())
}
// The outer PFD retirement stages the whole cause-specific transition once;
// its dependent stores reuse that candidate instead of nesting State copies.
pub(super) fn retire_target_in_place(s: &mut State, t: Target) -> Result<(), String> {
    s.validate_pup_composites()?;
    if !s.puppetmaster_toolkit.adopted() {
        return Ok(());
    }
    for h in [false, true] {
        if actor(s, h).pending.is_some_and(|r| r.target == t) {
            actor_mut(s, h).pending = None;
            if old::pet(s, h)
                .pending()
                .is_some_and(|q| owns_action(q.action))
            {
                old::pet_mut(s, h).cancel_action();
            }
        }
    }
    let keys: Vec<_> = s
        .ptk_cells()
        .iter()
        .filter_map(|c| c.key.filter(|k| k.target == t))
        .collect();
    for k in keys {
        s.ptk_remove(k)?;
    }

    Ok(())
}
pub(super) fn reconcile(s: &mut State) -> Result<(), String> {
    let mut next = Box::new(s.clone());
    reconcile_in_place(&mut next)?;
    *s = *next;
    Ok(())
}
// Callers which already own an unpublished full-state candidate may use this
// entry point without another portable-state copy.
pub(super) fn reconcile_in_place(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_toolkit.adopted() {
        return Ok(());
    }
    let retired: Vec<_> = s
        .ptk_cells()
        .iter()
        .filter_map(|c| {
            c.key
                .filter(|k| s.pfd_cell(*k).is_none() || !live(s, k.target))
                .map(|k| k.target)
        })
        .collect();
    for t in retired {
        retire_target(s, t)?;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
            continue;
        }
        let p = old::pet(s, h);
        let assembly = old::assembly(s, h).assembly();
        let legacy = old::runtime(s, h).spell_clock;
        actor_mut(s, h).bind(p, assembly, legacy);
        if actor(s, h).pending.is_some_and(|r| {
            p.pending().is_none_or(|q| {
                q.action != r.spell.action()
                    || q.target != r.target
                    || q.paid_mp != r.paid_mp
                    || q.paid_tp != 0
            }) || super::bard_sleep_actions::pet_blocked(s, p)
                || p.remaining(Status::Silence) > 0
                || !live(s, r.target)
                || r.key.is_some_and(|k| s.pfd_cell(k).is_none())
        }) {
            actor_mut(s, h).pending = None;
            if p.pending().is_some_and(|q| owns_action(q.action)) {
                old::pet_mut(s, h).cancel_action();
            }
        }
        if p.pending().is_some_and(|q| owns_action(q.action)) && actor(s, h).pending.is_none() {
            old::pet_mut(s, h).cancel_action();
        }
    }

    Ok(())
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_toolkit.adopted() {
        return Ok(());
    }
    // The actual frame owns its unpublished full-State candidate.
    reconcile_in_place(s)?;
    let pulses = {
        let pfd = s.puppetmaster_feedback.expanded(&s.mixed.feedback);
        s.puppetmaster_toolkit
            .expanded_mut(&mut s.mixed.toolkit)
            .tick(&pfd)?
    };
    let mut damage = [0u16; 7];
    for (key, spell) in pulses {
        if s.pfd_cell(key).is_none() || !live(s, key.target) {
            retire_target(s, key.target)?;
            continue;
        }
        if matches!(spell, Spell::Regen | Spell::RegenII | Spell::RegenIII) {
            if matches!(key.target, Target::Enemy(_)) {
                old::heal(s, key.target, crate::support_magic::entry(spell).potency)?;
            }
        } else if let Some(a) = slot(key.target) {
            damage[usize::from(a)] =
                damage[usize::from(a)].saturating_add(crate::control_magic::entry(spell).potency);
        }
    }
    if damage.iter().any(|n| *n > 0) {
        apply_friendly_poison_damage(s, damage, [0; 7]);
    }
    s.puppetmaster_toolkit
        .expanded(&s.mixed.toolkit)
        .validate(&s.puppetmaster_feedback.expanded(&s.mixed.feedback))
}
pub(super) fn quote_spell(
    s: &State,
    h: bool,
    spell: NativeSpell,
) -> Option<crate::puppetmaster_circuits::SpellQuote> {
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    toolkit::quote_spell(
        spell,
        a.attachment(2327),
        a.attachment(2410),
        a.attachment(2268),
        r.stacks(1) as u8,
        r.stacks(7) as u8,
        puppetmaster_effects_actions::optic(a) as u8,
    )
    .ok()
}
fn available(s: &State, h: bool, spell: NativeSpell, t: Target) -> bool {
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    catalog::eligible(spell, a.head(), a.frame(), p.level(), skill(s, h))
        && permitted(p, spell, t)
        && live(s, t)
        && old::within(s, p, t, 20.)
        && quote_spell(s, h, spell).is_some_and(|q| p.mp() >= q.quoted_mp)
}
fn ready(s: &State, h: bool) -> bool {
    let p = old::pet(s, h);
    let clock = if actor(s, h).bound(p, old::assembly(s, h).assembly()) {
        actor(s, h).cadence
    } else {
        old::runtime(s, h).spell_clock
    };
    s.puppetmaster_toolkit.adopted()
        && s.tactical.skills.enabled()
        && s.real_magic.control_enabled()
        && s.afflictions.enabled()
        && old::compatible(s, h)
        && p.placed()
        && !super::bard_sleep_actions::pet_blocked(s, p)
        && p.remaining(Status::Silence) == 0
        && p.pending().is_none()
        && p.recovery() == 0
        && clock == 0
}
fn fighter(s: &State, t: Target) -> Option<crate::physical::Fighter> {
    match t {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(|r| crate::physical::enemy(s, r)),
        Target::Friendly(Recipient::Player) => Some(crate::physical::player(s)),
        Target::Friendly(Recipient::Companion(m)) => Some(crate::physical::companion(s, m)),
        Target::Friendly(r) if s.pets.player().admits(r) => {
            pet_actions::fighter_without_smoke_accuracy(s, s.pets.player()).ok()
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            pet_actions::fighter_without_smoke_accuracy(s, s.pets.hostile()).ok()
        }
        _ => None,
    }
}
pub(super) fn int_difference(s: &State, h: bool, t: Target) -> i32 {
    let p = old::pet(s, h);
    let source = p
        .recipient()
        .map(Target::Friendly)
        .and_then(|t| fighter(s, t));
    match (source, fighter(s, t)) {
        (Some(a), Some(d)) => {
            i32::from(a.stats.get(Attribute::Intelligence))
                - i32::from(d.stats.get(Attribute::Intelligence))
        }
        _ => 0,
    }
}
fn resist_spell(spell: NativeSpell) -> Spell {
    spell.common().unwrap_or(Spell::Drain)
}
pub(super) fn adjustment(s: &State, h: bool, spell: NativeSpell, t: Target) -> i16 {
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    let cap = pup::skill_caps(a.head(), a.frame(), p.level())[2];
    (i32::from(feedback::target_threshold_adjustment(
        s,
        t,
        resist_spell(spell),
    )) + (i32::from(skill(s, h)) - i32::from(cap)) / 5
        + int_difference(s, h, t) / 5
        + if a.attachment(2348) {
            10 * i32::from(puppetmaster_effects_actions::optic(a))
        } else {
            0
        })
    .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}
fn scanner(s: &State, h: bool, spell: NativeSpell, t: Target) -> bool {
    if !spell.elemental()
        || !old::assembly(s, h).attachment(2244)
        || old::runtime(s, h).stacks(1) == 0
    {
        return true;
    }
    feedback::target_level(s, t).is_some_and(|l| {
        (i32::from(crate::control_magic::resist_threshold(
            old::pet(s, h).level(),
            l,
        )) + i32::from(adjustment(s, h, spell, t)))
        .clamp(0, 95)
            >= 75
    })
}
fn status_for(spell: Spell) -> Option<Status> {
    Some(match spell {
        Spell::Poisona => Status::Poison,
        Spell::Paralyna => Status::Paralyze,
        Spell::Blindna => Status::Blind,
        Spell::Silena => Status::Silence,
        Spell::Cursna => Status::Curse,
        Spell::Viruna => Status::Virus,
        Spell::Stona => Status::Petrify,
        _ => return None,
    })
}
fn slot(t: Target) -> Option<u8> {
    match t {
        Target::Friendly(Recipient::Player) => Some(0),
        Target::Friendly(Recipient::Companion(m)) => Some(m as u8),
        _ => None,
    }
}
fn ailment(s: &State, t: Target, spell: Spell) -> bool {
    let Some(status) = status_for(spell) else {
        return false;
    };
    if let Some(actor) = slot(t) {
        return match status {
            Status::Poison => {
                s.afflictions
                    .remaining(actor, crate::friendly_afflictions::Effect::Poison)
                    > 0
            }
            Status::Paralyze => {
                s.afflictions
                    .remaining(actor, crate::friendly_afflictions::Effect::Paralyze)
                    > 0
            }
            Status::Blind => {
                s.afflictions
                    .remaining(actor, crate::friendly_afflictions::Effect::Blind)
                    > 0
            }
            Status::Silence => {
                s.afflictions
                    .remaining(actor, crate::friendly_afflictions::Effect::Silence)
                    > 0
            }
            Status::Curse => s.party_battle.combat_curse().remaining(actor) > 0,
            Status::Virus => s.party_battle.traits.virus(actor) > 0,
            Status::Petrify => s.party_battle.traits_extra.petrified(actor),
            _ => false,
        };
    }
    [s.pets.player(), s.pets.hostile()]
        .into_iter()
        .find(|p| p.recipient().map(Target::Friendly) == Some(t))
        .is_some_and(|p| {
            p.remaining(status) > 0
                || status == Status::Poison
                    && matches!(p.dot_spell(), Some(Spell::Poison | Spell::PoisonII))
        })
}
pub(super) fn dot_spell(s: &State, t: Target) -> Option<Spell> {
    slot(t)?;
    let key = s.pfd_key(t)?;
    s.puppetmaster_toolkit
        .expanded(&s.mixed.toolkit)
        .dot(key)?
        .spell
}
fn active(s: &State, t: Target, spell: NativeSpell) -> bool {
    if spell == NativeSpell::AbsorbInt {
        return s.pfd_key(t).is_some_and(|k| {
            s.puppetmaster_toolkit
                .expanded(&s.mixed.toolkit)
                .effect(k, EffectKind::IntelligenceDown)
                .is_some()
        });
    }
    let Some(spell) = spell.common() else {
        return false;
    };
    if matches!(
        spell,
        Spell::Regen
            | Spell::RegenII
            | Spell::RegenIII
            | Spell::Dia
            | Spell::DiaII
            | Spell::Bio
            | Spell::BioII
    ) && s.pfd_key(t).is_some_and(|k| {
        s.puppetmaster_toolkit
            .expanded(&s.mixed.toolkit)
            .periodic(k, spell)
            .is_some()
    }) {
        return true;
    }
    match t {
        Target::Enemy(id) => s
            .mixed
            .control
            .buff_for(&s.battle_group.controls, id, spell)
            .spell
            .is_some(),
        Target::Friendly(r) => {
            let p = [s.pets.player(), s.pets.hostile()]
                .into_iter()
                .find(|p| p.admits(r));
            if matches!(spell, Spell::Regen | Spell::RegenII | Spell::RegenIII) {
                if let Some(p) = p {
                    p.benefit(Spell::Regen).spell.is_some()
                } else {
                    slot(t).is_some_and(|a| {
                        s.real_magic
                            .effects
                            .buff_for(a, Spell::Regen)
                            .spell
                            .is_some()
                    })
                }
            } else if let Some(p) = p {
                match spell {
                    Spell::Poison | Spell::PoisonII => {
                        p.remaining(Status::Poison) > 0
                            || matches!(p.dot_spell(), Some(Spell::Poison | Spell::PoisonII))
                    }
                    Spell::Dia | Spell::DiaII | Spell::Bio | Spell::BioII => matches!(
                        p.dot_spell(),
                        Some(Spell::Dia | Spell::DiaII | Spell::Bio | Spell::BioII)
                    ),
                    Spell::Slow => p.remaining(Status::Slow) > 0,
                    Spell::Paralyze => p.remaining(Status::Paralyze) > 0,
                    Spell::Blind => p.remaining(Status::Blind) > 0,
                    Spell::Silence => p.remaining(Status::Silence) > 0,
                    _ => false,
                }
            } else if let Some(a) = slot(t) {
                match spell {
                    Spell::Slow => s.pfd_key(t).is_some_and(|k| {
                        s.puppetmaster_circuits.expanded(&s.mixed.circuits).slow(k) > 0
                    }),
                    Spell::Poison | Spell::PoisonII => {
                        s.afflictions
                            .remaining(a, crate::friendly_afflictions::Effect::Poison)
                            > 0
                    }
                    Spell::Paralyze => {
                        s.afflictions
                            .remaining(a, crate::friendly_afflictions::Effect::Paralyze)
                            > 0
                    }
                    Spell::Blind => {
                        s.afflictions
                            .remaining(a, crate::friendly_afflictions::Effect::Blind)
                            > 0
                    }
                    Spell::Silence => {
                        s.afflictions
                            .remaining(a, crate::friendly_afflictions::Effect::Silence)
                            > 0
                    }
                    _ => false,
                }
            } else {
                false
            }
        }
    }
}
pub(super) fn candidate(s: &State, h: bool) -> Option<SpellIntent> {
    if !ready(s, h) {
        return None;
    }
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    let targets: Vec<_> = old::support_targets(s, h)
        .into_iter()
        .filter(|t| live(s, *t) && old::within(s, p, *t, 20.))
        .collect();
    let threshold = if a.attachment(2264) { 90 } else { 65 } + 5 * r.stacks(6).min(2);
    if let Some(t) = targets
        .iter()
        .copied()
        .filter_map(|t| old::friend_health(s, t).map(|(hp, cap)| (t, hp, cap)))
        .filter(|(_, hp, cap)| u32::from(*hp) * 100 < u32::from(*cap) * u32::from(threshold))
        .min_by_key(|(_, hp, cap)| u32::from(*hp) * 10000 / u32::from((*cap).max(1)))
        .map(|v| v.0)
    {
        if let Some(row) = catalog::SPELLS
            .iter()
            .filter(|row| {
                row.spell.common().is_some_and(Spell::healing) && available(s, h, row.spell, t)
            })
            .max_by_key(|row| row.skill)
        {
            return Some(SpellIntent {
                spell: row.spell,
                target: t,
            });
        }
    }
    for spell in [
        Spell::Poisona,
        Spell::Paralyna,
        Spell::Blindna,
        Spell::Silena,
        Spell::Cursna,
        Spell::Viruna,
        Spell::Stona,
    ] {
        for t in targets.iter().copied() {
            let n = NativeSpell::Common(spell);
            if ailment(s, t, spell) && available(s, h, n, t) {
                return Some(SpellIntent {
                    spell: n,
                    target: t,
                });
            }
        }
    }
    for t in targets.iter().copied() {
        if old::friend_health(s, t).is_some_and(|(hp, cap)| hp < cap) {
            if let Some(row) = catalog::SPELLS
                .iter()
                .filter(|row| {
                    matches!(
                        row.spell.common(),
                        Some(Spell::Regen | Spell::RegenII | Spell::RegenIII)
                    ) && !active(s, t, row.spell)
                        && available(s, h, row.spell, t)
                })
                .max_by_key(|row| row.skill)
            {
                return Some(SpellIntent {
                    spell: row.spell,
                    target: t,
                });
            }
        }
    }
    if p.order() != crate::pets::Order::Attack {
        return None;
    }
    let t = p
        .target()
        .filter(|t| live(s, *t) && old::within(s, p, *t, 20.))?;
    for (n, need) in [
        (
            NativeSpell::Common(Spell::Drain),
            p.hp() < old::effective_caps(s, p).hp / 2,
        ),
        (
            NativeSpell::Common(Spell::Aspir),
            p.mp() < old::effective_caps(s, p).mp / 3,
        ),
        (
            NativeSpell::AbsorbInt,
            actor(s, h).int_bonus() == 0 && !active(s, t, NativeSpell::AbsorbInt),
        ),
    ] {
        if need && available(s, h, n, t) {
            return Some(SpellIntent {
                spell: n,
                target: t,
            });
        }
    }
    if r.stacks(1) == 0 {
        // Authored selection takes the strongest admitted native tier first.
        for row in catalog::SPELLS.iter().rev() {
            if !friendly(row.spell)
                && !row.spell.elemental()
                && !matches!(
                    row.spell,
                    NativeSpell::AbsorbInt | NativeSpell::Common(Spell::Drain | Spell::Aspir)
                )
                && !active(s, t, row.spell)
                && available(s, h, row.spell, t)
            {
                return Some(SpellIntent {
                    spell: row.spell,
                    target: t,
                });
            }
        }
    }
    catalog::SPELLS
        .iter()
        .filter(|row| {
            row.spell.elemental() && available(s, h, row.spell, t) && scanner(s, h, row.spell, t)
        })
        .max_by_key(|row| {
            let e = match row.spell.common().unwrap().definition().effect {
                Effect::FireDamage => 0,
                Effect::IceDamage => 1,
                Effect::WindDamage => 2,
                Effect::EarthDamage => 3,
                Effect::LightningDamage => 4,
                _ => 5,
            };
            (r.stacks(e), std::cmp::Reverse(e), row.skill)
        })
        .map(|row| SpellIntent {
            spell: row.spell,
            target: t,
        })
}
pub(super) fn begin_spell(
    s: &mut State,
    h: bool,
    spell: NativeSpell,
    target: Target,
) -> Result<bool, String> {
    if s.bard_sleep_available && super::bard_sleep_actions::pet_blocked(s, old::pet(s, h)) {
        return Ok(false);
    }
    if !ready(s, h) || !available(s, h, spell, target) || !scanner(s, h, spell, target) {
        return Ok(false);
    }
    let row = catalog::row(spell).ok_or("PTK native row missing")?;
    let quote = quote_spell(s, h, spell).ok_or("PTK quote missing")?;
    let mut n = s.clone();
    feedback::reconcile(&mut n)?;
    reconcile(&mut n)?;
    let key = if friendly(spell) && !matches!(target, Target::Enemy(_)) {
        feedback::key(&mut n, target)?
    } else {
        let Some(key) = feedback::key(&mut n, target)? else {
            return Ok(false);
        };
        Some(key)
    };
    let p = old::pet(&n, h);
    let a = old::assembly(&n, h);
    let payment = actor_mut(&mut n, h).pay_quote(quote)?;
    if !old::pet_mut(&mut n, h).begin_action(
        spell.action(),
        target,
        row.windup,
        row.recovery,
        payment.paid_mp,
        0,
    ) {
        return Ok(false);
    }
    if quote.ice > 0
        && puppetmaster_effects_actions::consume(old::runtime_mut(&mut n, h), 1, quote.ice)
            != quote.ice
    {
        return Err("PTK Ice changed during payment".into());
    }
    let cadence =
        (if a.attachment(2242) { 900 } else { 1200 }) + if a.attachment(2327) { 300 } else { 0 };
    actor_mut(&mut n, h).cadence = cadence;
    actor_mut(&mut n, h).pending = Some(Receipt {
        spell,
        target,
        key,
        generation: p.generation(),
        scene: p.scene(),
        population: p.population(),
        assembly: a.assembly(),
        windup: row.windup,
        recovery: row.recovery,
        cadence,
        base_mp: quote.base_mp,
        quoted_mp: quote.quoted_mp,
        paid_mp: payment.paid_mp,
        ice: quote.ice,
        dark: quote.dark,
        optic: quote.optic,
        channeler: quote.channeler,
        ice_maker: quote.ice_maker,
        conserver: quote.conserver,
        booster: a.attachment(2242),
        rng_before: payment.rng_before,
        rng_after: payment.rng_after,
        roll: payment.roll,
        saving: payment.saving,
    });
    *s = n;
    Ok(true)
}
fn cleanse(s: &mut State, t: Target, spell: Spell) -> bool {
    let Some(status) = status_for(spell) else {
        return false;
    };
    if let Some(a) = slot(t) {
        return match status {
            Status::Poison => s
                .afflictions
                .remove(a, crate::friendly_afflictions::Effect::Poison),
            Status::Paralyze => s
                .afflictions
                .remove(a, crate::friendly_afflictions::Effect::Paralyze),
            Status::Blind => s
                .afflictions
                .remove(a, crate::friendly_afflictions::Effect::Blind),
            Status::Silence => s
                .afflictions
                .remove(a, crate::friendly_afflictions::Effect::Silence),
            Status::Curse => {
                let active = s.party_battle.combat_curse().remaining(a) > 0;
                s.party_battle.clear_combat_curse(a);
                active
            }
            Status::Virus => {
                let active = s.party_battle.traits.virus(a) > 0;
                s.party_battle.traits.clear_virus(a);
                active
            }
            Status::Petrify => {
                let active = s.party_battle.traits_extra.petrified(a);
                s.party_battle.traits_extra.clear_petrify(a);
                active
            }
            _ => false,
        };
    }
    if !matches!(t, Target::Friendly(_)) {
        return false;
    }
    let p = if s.pets.player().recipient().map(Target::Friendly) == Some(t) {
        s.pets.player_mut()
    } else {
        s.pets.hostile_mut()
    };
    if status == Status::Poison {
        p.clear_poison()
    } else {
        p.clear_status(status)
    }
}
fn apply_control(s: &mut State, r: Receipt, spell: Spell, divisor: u16) -> Result<bool, String> {
    if let Target::Enemy(id) = r.target {
        let rounds = s.combat_rounds();
        control_ops!(s).prepare_pools(&rounds);
        return Ok(control_ops!(s).apply(id, spell, divisor));
    }
    if let Target::Friendly(victim) = r.target {
        if s.pets.player().admits(victim) || s.pets.hostile().admits(victim) {
            let p = if s.pets.player().admits(victim) {
                s.pets.player_mut()
            } else {
                s.pets.hostile_mut()
            };
            return Ok(match spell {
                Spell::Poison | Spell::PoisonII => p.apply_status(
                    Status::Poison,
                    crate::control_magic::duration(spell).min(toolkit::MAX_EFFECT) / divisor,
                    crate::control_magic::entry(spell).potency,
                ),
                Spell::Dia | Spell::DiaII | Spell::Bio | Spell::BioII => {
                    p.apply_dot(spell, divisor)
                }
                Spell::Slow => p.apply_status(Status::Slow, 1800 / divisor, 0),
                Spell::Paralyze => p.apply_status(Status::Paralyze, 1800 / divisor, 0),
                Spell::Blind => p.apply_status(Status::Blind, 1800 / divisor, 0),
                Spell::Silence => p.apply_status(Status::Silence, 1800 / divisor, 0),
                _ => false,
            });
        }
        if let Some(a) = slot(r.target) {
            if spell == Spell::Slow {
                if s.summoner_wards.status_guard(a)
                    || a == 0 && s.paladin.status_resistance() == 100
                {
                    return Ok(false);
                }
                if s.puppetmaster_resists_slow(r.target) {
                    return Ok(false);
                }
                s.pct_update(r.key.ok_or("Native Slow target key missing")?, |cell| {
                    if cell.slow_power <= 15 {
                        cell.slow_power = 15;
                        cell.slow_remaining = cell.slow_remaining.max(600 / divisor);
                    }
                    Ok(())
                })?;
                return Ok(true);
            }
            if matches!(spell, Spell::Dia | Spell::DiaII | Spell::Bio | Spell::BioII) {
                return s.ptk_set_periodic(
                    r.key.ok_or("Native DOT key missing")?,
                    spell,
                    crate::control_magic::duration(spell).min(toolkit::MAX_EFFECT) / divisor,
                );
            }
            let e = match spell {
                Spell::Poison | Spell::PoisonII => crate::friendly_afflictions::Effect::Poison,
                Spell::Paralyze => crate::friendly_afflictions::Effect::Paralyze,
                Spell::Blind => crate::friendly_afflictions::Effect::Blind,
                Spell::Silence => crate::friendly_afflictions::Effect::Silence,
                _ => return Ok(false),
            };
            return Ok(if matches!(spell, Spell::Poison | Spell::PoisonII) {
                s.apply_affliction_potent(
                    a,
                    e,
                    crate::control_magic::duration(spell).min(toolkit::MAX_EFFECT) / divisor,
                    crate::control_magic::entry(spell).potency,
                )
            } else {
                s.apply_affliction(a, e, 1800 / divisor)
            });
        }
    }
    Ok(false)
}
fn target_mp(s: &State, t: Target) -> u16 {
    match t {
        Target::Enemy(id) => s
            .mixed
            .control
            .mp(&s.battle_group.controls, id)
            .unwrap_or(0),
        Target::Friendly(Recipient::Player) => s.magic.mana,
        Target::Friendly(Recipient::Companion(m)) => s.party_battle.actor(m).mp,
        Target::Friendly(r) if s.pets.player().admits(r) => s.pets.player().mp(),
        Target::Friendly(r) if s.pets.hostile().admits(r) => s.pets.hostile().mp(),
        _ => 0,
    }
}
fn drain_mp(s: &mut State, t: Target, power: u16) -> u16 {
    match t {
        Target::Enemy(id) => control_ops!(s).drain_mp(id, power),
        Target::Friendly(Recipient::Player) => {
            let n = power.min(s.magic.mana);
            s.magic.mana -= n;
            n
        }
        Target::Friendly(Recipient::Companion(m)) => s.party_battle.drain_mp(m, power),
        Target::Friendly(r) if s.pets.player().admits(r) => {
            let n = power.min(s.pets.player().mp());
            s.pets.player_mut().spend_mp(n);
            n
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            let n = power.min(s.pets.hostile().mp());
            s.pets.hostile_mut().spend_mp(n);
            n
        }
        _ => 0,
    }
}
pub(super) fn impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    q: crate::pets::Pending,
) -> Result<bool, String> {
    if !s.puppetmaster_toolkit.adopted() || !owns_action(q.action) {
        return Ok(false);
    }
    let Some(r) = actor_mut(s, h).pending.take() else {
        return Ok(true);
    };
    let a = old::assembly(s, h);
    if r.validate().is_err()
        || !r.bound(p, a.assembly())
        || !actor(s, h).bound(p, a.assembly())
        || r.rng_after != actor(s, h).conserve_rng
        || r.spell.action() != q.action
        || r.target != q.target
        || r.generation != q.generation
        || r.scene != q.scene
        || r.windup != q.windup
        || q.paid_mp != r.paid_mp
        || q.paid_tp != 0
        || q.remaining != 0
        || old::pet(s, h).pending().is_some()
        || !p.alive()
        || super::bard_sleep_actions::pet_blocked(s, p)
        || p.remaining(Status::Silence) > 0
        || !live(s, r.target)
        || !permitted(p, r.spell, r.target)
        || !old::within(s, p, r.target, 20.)
        || r.key.is_some_and(|k| s.pfd_cell(k).is_none())
        || r.key.is_none() && (!friendly(r.spell) || matches!(r.target, Target::Enemy(_)))
        || !catalog::eligible(r.spell, a.head(), a.frame(), p.level(), skill(s, h))
    {
        return Ok(true);
    }
    let mut amount = 0;
    if friendly(r.spell) {
        let spell = r.spell.common().ok_or("PTK friendly token")?;
        if status_for(spell).is_some() {
            cleanse(s, r.target, spell);
        } else if matches!(spell, Spell::Regen | Spell::RegenII | Spell::RegenIII) {
            if let Some(slot) = slot(r.target) {
                s.real_magic.effects.apply(slot, spell);
            } else if let Target::Enemy(_) = r.target {
                s.ptk_set_periodic(
                    r.key.ok_or("NPC Regen key missing")?,
                    spell,
                    crate::support_magic::duration(spell).min(u32::from(toolkit::MAX_EFFECT))
                        as u16,
                )?;
            } else if let Target::Friendly(v) = r.target {
                let b = crate::pets::Benefit {
                    spell: Some(spell),
                    remaining: crate::support_magic::duration(spell),
                    pool: 0,
                };
                if s.pets.player().admits(v) {
                    s.pets.player_mut().apply_benefit(b);
                } else if s.pets.hostile().admits(v) {
                    s.pets.hostile_mut().apply_benefit(b);
                }
            }
        } else {
            let power = crate::campaign_magic::entry(spell).potency + skill(s, h) / 3;
            let power = if !h
                && matches!(
                    spell,
                    Spell::Cure | Spell::CureII | Spell::CureIII | Spell::CureIV | Spell::CureV
                ) {
                crate::puppetmaster_gear_effects::cure_power(
                    s.puppetmaster_gear_effects,
                    s.career,
                    s.inventory,
                    power,
                )
            } else {
                power
            };
            amount = if r.target == Target::Friendly(Recipient::Player) {
                let before = s.health.hp;
                s.player_heal(power);
                sync_player_hp(s);
                s.health.hp.saturating_sub(before)
            } else {
                old::heal(s, r.target, power)?
            };
            super::bard_sleep_actions::direct_heal(s, r.target, amount);
        }
    } else {
        let target_level =
            feedback::target_level(s, r.target).ok_or("PTK target level disappeared")?;
        let id = match r.target {
            Target::Enemy(id) => id,
            Target::Friendly(Recipient::HostilePet { owner, .. }) => owner,
            _ => 0,
        };
        let spell = resist_spell(r.spell);
        let div = if r.spell == NativeSpell::AbsorbInt {
            let mut key = b"PTK-native-resist-1".to_vec();
            key.extend(s.clock.ticks().to_le_bytes());
            key.extend(r.spell.native_id().to_le_bytes());
            key.extend(id.to_le_bytes());
            let roll = (crate::area::fingerprint(&key) % 100) as u8;
            let threshold = (i32::from(crate::control_magic::resist_threshold(
                p.level(),
                target_level,
            )) + i32::from(adjustment(s, h, r.spell, r.target)))
            .clamp(0, 95) as u8;
            crate::control_magic::resist_divisor(roll, threshold)
        } else {
            crate::campaign_magic::resistance_divisor_with_adjustment(
                s.clock.ticks(),
                spell,
                id,
                p.level(),
                target_level,
                adjustment(s, h, r.spell, r.target),
            )
        };
        let immune = if let Target::Enemy(id) = r.target {
            s.round_for_actor(id).is_none_or(|target| {
                target.barrier() == crate::shadow_battle::Barrier::Magic
                    || matches!(r.spell, NativeSpell::Common(Spell::Drain | Spell::Aspir))
                        && crate::control_magic::undead(target)
            })
        } else {
            false
        };
        if div > 0 && !immune {
            if r.spell == NativeSpell::AbsorbInt {
                let target_int =
                    fighter(s, r.target).map_or(0, |f| f.stats.get(Attribute::Intelligence));
                let power =
                    (5 + skill(s, h) / 15).min(target_int.saturating_sub(1)) / u16::from(div);
                if power > 0 {
                    let key = r.key.ok_or("AbsorbINT key absent")?;
                    s.ptk_set_effect(key, EffectKind::IntelligenceDown, power, 1800)?;
                    actor_mut(s, h).set_int_boost(power, 1800);
                }
            } else if spell == Spell::Aspir {
                let power = crate::control_magic::entry(spell).potency + skill(s, h) / 4;
                let power = r
                    .key
                    .and_then(|k| feedback::burst(s, k, spell))
                    .map_or(power, |(_, percent)| old::percent(power, percent));
                let room = old::effective_caps(s, p)
                    .mp
                    .saturating_sub(old::pet(s, h).mp());
                let stolen = drain_mp(
                    s,
                    r.target,
                    (power / u16::from(div))
                        .min(target_mp(s, r.target))
                        .min(room),
                );
                let cap = old::effective_caps(s, p).mp;
                amount = old::pet_mut(s, h).restore_mp_capped(stolen, cap);
            } else {
                let control = !r.spell.elemental() && spell != Spell::Drain;
                let initial = match spell {
                    Spell::Dia | Spell::DiaII => 1,
                    Spell::Bio => 5,
                    Spell::BioII => 10,
                    _ => 0,
                };
                if r.spell.elemental() || spell == Spell::Drain || initial > 0 {
                    let raw = if control {
                        initial
                    } else if spell == Spell::Drain {
                        crate::control_magic::entry(spell).potency + skill(s, h) / 3
                    } else {
                        crate::campaign_magic::entry(spell).potency
                            + skill(s, h) / 3
                            + (int_difference(s, h, r.target).max(0) / 2) as u16
                    };
                    let optic = u16::from(r.optic);
                    let bonus = 5 * u16::from(if h { 0 } else { old::merits(s).optimization })
                        + optic
                            * (if a.attachment(2243) { 10 } else { 0 }
                                + if a.attachment(2245) { 20 } else { 0 }
                                + if a.attachment(2327) { 15 } else { 0 })
                        + 10 * u16::from(r.ice) * optic;
                    let raw = if control {
                        raw
                    } else {
                        old::percent(raw, 100 + bonus)
                    };
                    let raw = r
                        .key
                        .and_then(|k| feedback::burst(s, k, spell))
                        .map_or(raw, |(_, percent)| old::percent(raw, percent));
                    amount = feedback::packet_v2(
                        s,
                        Target::Friendly(p.recipient().ok_or("PTK source retired")?),
                        r.target,
                        raw / u16::from(div),
                        true,
                        r.spell.action(),
                        AttackKind::Spell,
                        false,
                        true,
                        crate::puppetmaster_damage_catalog::spell(spell),
                        PacketRole::Primary,
                    )?
                    .actual;
                    if spell == Spell::Drain {
                        let cap = old::effective_caps(s, p).hp;
                        old::pet_mut(s, h).heal_capped(amount, cap);
                    }
                }
                if control && live(s, r.target) {
                    apply_control(s, r, spell, u16::from(div))?;
                }
            }
        }
    }
    if !h && friendly(r.spell) && amount > 0 {
        for round in s
            .combat_rounds()
            .into_iter()
            .flatten()
            .filter(|r| r.active())
        {
            pet_hate!(s).enmity_claim(round.opponent.npc_id(), amount, amount.saturating_mul(3))?;
        }
    }
    if !h && old::compatible(s, h) && actor_mut(s, h).roll_skill(50) {
        s.puppetmaster.award_skill(2, p.level());
    }
    if let Some(pet) = p.recipient() {
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet,
                target: r.target,
                amount,
                outgoing: true,
            },
        );
    }
    feedback::settle(s, r.target)?;
    Ok(true)
}
fn checkpoint_live(cp: &Checkpoint, t: Target) -> bool {
    match t {
        Target::Enemy(id) => cp
            .combat_rounds()
            .into_iter()
            .flatten()
            .any(|r| r.opponent.npc_id() == id && r.active() && r.enemy_hp > 0),
        Target::Friendly(Recipient::Player) => cp.health.hp > 0,
        Target::Friendly(Recipient::Companion(m)) => {
            cp.career.party().is_active(m)
                && cp.party_battle.actor(m).placed
                && cp.party_battle.actor(m).hp > 0
        }
        Target::Friendly(r) => [cp.pets.player(), cp.pets.hostile()]
            .into_iter()
            .any(|p| p.admits(r) && p.placed()),
    }
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.puppetmaster_toolkit
        .expanded(&cp.mixed.toolkit)
        .validate(&cp.puppetmaster_feedback.expanded(&cp.mixed.feedback))?;
    if !cp.puppetmaster_toolkit.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_damage.adopted()
        || !cp.puppetmaster_rewards.starter_earned()
        || !cp.tactical.skills.enabled()
        || !cp.real_magic.control_enabled()
        || !cp.afflictions.enabled()
    {
        return Err("PTK lacks prior earned policies".into());
    }
    for cell in cp.ptk_cells().iter().filter(|c| c.key.is_some()) {
        let key = cell.key.unwrap();
        if cp.pfd_cell(key).is_none() {
            return Err("PTK effect references retired key".into());
        }
    }
    for h in [false, true] {
        let a = if h {
            cp.puppetmaster_toolkit.hostile
        } else {
            cp.puppetmaster_toolkit.player
        };
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        if a.generation == 0 {
            if p.pending().is_some_and(|q| owns_checkpoint(cp, h, q)) {
                return Err("Unbound PTK paid action".into());
            }
            continue;
        }
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PTK profile absent")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        if !p.alive()
            || p.kind() != Some(crate::pets::Kind::Automaton)
            || p.profile_reference()
                .and_then(|r| pup::assembly_from_profile(r.id))
                != Some((config.head(), config.frame()))
            || !a.bound(p, config.assembly())
            || a.scene != 0 && (a.scene != scene || a.population != cp.area_identity)
        {
            return Err("PTK actor binding differs".into());
        }
        match (a.pending, p.pending()) {
            (Some(r), Some(q)) => {
                let magic = if h {
                    pup::skill_caps(config.head(), config.frame(), p.level())[2]
                } else {
                    config.skill(
                        2,
                        p.level(),
                        if cp.career.main() == Some(crate::jobs::Job::Puppetmaster)
                            && pup::effective_level(cp.career) >= 75
                        {
                            cp.puppetmaster_rewards.merits()
                        } else {
                            Default::default()
                        },
                    )
                };
                if !owns_checkpoint(cp, h, q)
                    || r.spell.action() != q.action
                    || r.target != q.target
                    || !checkpoint_live(cp, r.target)
                    || r.generation != q.generation
                    || r.scene != q.scene
                    || r.windup != q.windup
                    || q.paid_mp != r.paid_mp
                    || q.paid_tp != 0
                    || q.remaining > q.windup
                    || a.cadence
                        != r.cadence
                            .saturating_sub(q.windup.saturating_sub(q.remaining))
                    || !catalog::eligible(r.spell, config.head(), config.frame(), p.level(), magic)
                    || !permitted(p, r.spell, r.target)
                    || r.key.is_none()
                        && (!friendly(r.spell) || matches!(r.target, Target::Enemy(_)))
                    || r.key.is_some_and(|k| cp.pfd_cell(k).is_none())
                    || r.conserver != config.attachment(2268)
                    || r.channeler != config.attachment(2327)
                    || r.ice_maker != config.attachment(2410)
                    || r.booster != config.attachment(2242)
                    || u16::from(r.optic) != puppetmaster_effects_actions::optic(config)
                {
                    return Err("PTK native payment differs from real PET".into());
                }
                let old = if h {
                    cp.puppetmaster.hostile
                } else {
                    cp.puppetmaster.player
                };
                let pae = if h {
                    cp.puppetmaster_effects.hostile
                } else {
                    cp.puppetmaster_effects.player
                };
                let pax = if h {
                    cp.puppetmaster_triggers.hostile
                } else {
                    cp.puppetmaster_triggers.player
                };
                let pfd = if h {
                    cp.puppetmaster_feedback.hostile
                } else {
                    cp.puppetmaster_feedback.player
                };
                let pct = if h {
                    cp.puppetmaster_circuits.hostile
                } else {
                    cp.puppetmaster_circuits.player
                };
                if old.pending.is_some()
                    || pae.pending.is_some()
                    || pae.augment.is_some()
                    || pax.wind.is_some()
                    || pax.spikes.is_some()
                    || pfd.pending.is_some()
                    || pfd.channel.is_some()
                    || pct.pending.is_some()
                {
                    return Err("PTK cannot borrow frozen action receipts".into());
                }
            }
            (None, Some(q)) if !owns_checkpoint(cp, h, q) => {}
            (None, None) => {}
            _ => return Err("PTK native receipt missing".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::puppetmaster::{Ability, Frame, Head, Maneuver};
    use crate::puppetmaster_rewards::Component;
    pub(crate) fn setup(head: Head, ids: &[u16]) -> Authority {
        let mut a = old::fixture(75);
        let c = a.state.career;
        a.state.tactical.adopt(c);
        a.state.tactical.adopt_melee(c, [0; 4]).unwrap();
        a.state.real_magic.adopt(c).unwrap();
        a.state.real_magic.adopt_party(c).unwrap();
        a.state.real_magic.adopt_support(c).unwrap();
        a.state.real_magic.adopt_control(c, true).unwrap();
        a.state.afflictions.adopt(c, true).unwrap();
        for component in [
            Component::ValoredgeKit,
            Component::SharpshotKit,
            Component::StormwakerKit,
            Component::SoulsootherHead,
            Component::SpiritreaverHead,
        ] {
            a.state
                .puppetmaster_rewards
                .acquire_component(component)
                .unwrap();
        }
        a.state
            .puppetmaster
            .configure(
                head,
                Frame::Stormwaker,
                a.state.puppetmaster_rewards.owned_heads(),
                a.state.puppetmaster_rewards.owned_frames(),
                false,
            )
            .unwrap();
        for (slot, id) in ids.iter().copied().enumerate() {
            a.state.puppetmaster_rewards.learn_attachment(id).unwrap();
            a.state
                .puppetmaster
                .equip_attachment(
                    slot as u8,
                    id,
                    a.state.puppetmaster_rewards.owned_attachments(),
                    false,
                )
                .unwrap();
        }
        for _ in 0..400 {
            a.state.puppetmaster.award_skill(2, 75);
        }
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        a.state.puppetmaster_feedback.adopt();
        a.state.puppetmaster_circuits.adopt();
        a.state.puppetmaster_damage.adopt();
        a.state.puppetmaster_toolkit.adopt();
        assert!(a.use_puppetmaster_ability(Ability::Activate).unwrap());
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        assert!(a.state.pets.player_mut().place(scene, pop, pos, 0.));
        feedback::reconcile(&mut a.state).unwrap();
        reconcile(&mut a.state).unwrap();
        a
    }
    pub(crate) fn hostile_mage(a: &mut Authority) -> Target {
        let owner = crate::nation_mission::finale::COMMANDERS[0];
        let world = physical_authority_tests::fixture_for_opponent(false, true, owner);
        let area = world.state.area.as_ref().unwrap().clone();
        a.state.pets.arrive();
        a.state.puppetmaster.arrive();
        a.state.puppetmaster_effects.arrive();
        a.state.puppetmaster_triggers.arrive();
        a.state.puppetmaster_feedback.arrive();
        a.state.puppetmaster_circuits.arrive();
        a.state.puppetmaster_damage.arrive();
        a.state.puppetmaster_toolkit.arrive();
        a.state.practice = None;
        a.state.battle_group = Default::default();
        a.state.battle_magic = Default::default();
        a.state.enmity = Default::default();
        a.state.party_battle = a.state.party_battle.without_poses();
        a.state.area_combat = crate::area_combat::Population::new(&area);
        a.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &a.state.area_combat, None);
        a.state.area = Some(area);
        a.state.npcs = world.state.npcs.clone();
        a.state.collision = world.state.collision.clone();
        a.state.spawn = world.state.spawn;
        a.state.player.position = world.state.player.position;
        a.state.selected_target = Some(owner);
        a.start_encounter(crate::practice::Opponent::Area(owner))
            .unwrap();
        let level = crate::melee_skills::foe_level(a.state.practice.unwrap());
        assert!(level >= 70);
        let (scene, pop) = pet_actions::scene(&a.state);
        let mut admission = crate::pets::Admission::called(
            Owner::Hostile(owner),
            pup::profile(Head::Soulsoother, Frame::Stormwaker),
            level,
            scene,
            pop,
        )
        .unwrap();
        let mut config = pup::State::default();
        config
            .configure(Head::Soulsoother, Frame::Stormwaker, 63, 15, false)
            .unwrap();
        let caps = puppetmaster_effects_actions::configured_caps(config, level, true);
        admission.hp = caps.hp;
        admission.mp = caps.mp;
        assert!(a.state.pets.hostile_mut().admit(admission).unwrap());
        a.state.player.position = Vec3::ZERO;
        assert!(a
            .state
            .pets
            .player_mut()
            .place(scene, pop, Vec3::X * 0.5, 0.));
        assert!(a
            .state
            .pets
            .hostile_mut()
            .place(scene, pop, Vec3::X * 1.5, 0.));
        old::reconcile(&mut a.state);
        puppetmaster_effects_actions::reconcile(&mut a.state);
        puppetmaster_triggers_actions::reconcile(&mut a.state);
        feedback::reconcile(&mut a.state).unwrap();
        puppetmaster_circuits_actions::reconcile(&mut a.state).unwrap();
        puppetmaster_damage_actions::reconcile(&mut a.state);
        reconcile(&mut a.state).unwrap();
        Target::Friendly(a.state.pets.hostile().recipient().unwrap())
    }
    fn advance(a: &mut Authority, ticks: u16) {
        for _ in 0..ticks {
            a.state.clock.tick();
            a.state.pets.player_mut().tick();
            a.state.pets.hostile_mut().tick();
            old::tick(&mut a.state).unwrap();
            feedback::tick(&mut a.state).unwrap();
            tick(&mut a.state).unwrap();
        }
    }
    fn finish_side(a: &mut Authority, h: bool) -> crate::pets::Pending {
        let ticks = old::pet(&a.state, h).pending().unwrap().remaining;
        advance(a, ticks);
        // The production PET loop captures its source before taking the ready
        // action. Keep this snapshot contract in every native resolution test.
        let p = old::pet(&a.state, h);
        assert_eq!(p.pending().unwrap().remaining, 0);
        let q = old::pet_mut(&mut a.state, h).take_ready_action().unwrap();
        assert!(old::impact(&mut a.state, h, p, q).unwrap());
        q
    }
    fn resolve_effect(
        a: &mut Authority,
        h: bool,
        spell: NativeSpell,
        target: Target,
        done: impl Fn(&State) -> bool,
    ) {
        let base = a.state.clone();
        for offset in 0..200 {
            a.state = base.clone();
            advance(a, offset);
            assert!(begin_spell(&mut a.state, h, spell, target).unwrap());
            finish_side(a, h);
            if done(&a.state) {
                return;
            }
        }
        panic!("native effect never resolved");
    }
    fn finish(a: &mut Authority) -> crate::pets::Pending {
        finish_side(a, false)
    }
    #[test]
    fn puppetmaster_toolkit_full_quote_refuses_before_rng_then_owns_native_payment() {
        let mut a = setup(Head::Spiritreaver, &[2268, 2327, 2410, 2353]);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        a.state.puppetmaster.player.maneuvers[0] = Maneuver {
            element: 1,
            remaining: 1800,
        };
        let q = quote_spell(&a.state, false, NativeSpell::Common(Spell::Fire)).unwrap();
        assert_eq!(q.quoted_mp, 39);
        let mp = a.state.pets.player().mp();
        assert!(a.state.pets.player_mut().spend_mp(mp - (q.quoted_mp - 1)));
        let before = a.checkpoint();
        assert!(!begin_spell(
            &mut a.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        assert_eq!(a.checkpoint(), before);
        let p = a.state.pets.player();
        let cap = old::effective_caps(&a.state, p).mp;
        a.state.pets.player_mut().restore_mp_capped(cap, cap);
        assert!(begin_spell(
            &mut a.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        let paid = a.state.puppetmaster_toolkit.player.pending.unwrap();
        assert_eq!(paid.spell, NativeSpell::Common(Spell::Fire));
        assert_eq!(paid.quoted_mp, 39);
        assert_eq!(paid.ice, 1);
        assert_eq!(old::runtime(&a.state, false).stacks(1), 0);
        assert!(a.state.puppetmaster.player.pending.is_none());
        assert!(a.state.puppetmaster_circuits.player.pending.is_none());
        assert!(a.state.puppetmaster_feedback.player.pending.is_none());
        assert!(a.state.puppetmaster_feedback.player.channel.is_none());
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
        let cp = a.checkpoint();
        let (scene, _) = pet_actions::scene(&a.state);
        old::validate_checkpoint(&cp, scene).unwrap();
        feedback::validate_checkpoint(&cp, scene).unwrap();
        validate_checkpoint(&cp, scene).unwrap();
        let mut forged = cp.clone();
        forged.pets.player_mut().cancel_action();
        assert!(validate_checkpoint(&forged, scene).is_err());
    }
    #[test]
    fn puppetmaster_toolkit_native_high_tier_continue_and_duplicate_are_single_resolution() {
        let mut a = setup(Head::Spiritreaver, &[]);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        assert!(begin_spell(
            &mut a.state,
            false,
            NativeSpell::Common(Spell::BlizzardIV),
            target
        )
        .unwrap());
        let bytes = a.state.puppetmaster_toolkit.encode();
        let mut b = setup(Head::Spiritreaver, &[]);
        b.state = a.state.clone();
        b.state.puppetmaster_toolkit = toolkit::Field::decode(&bytes).unwrap();
        let q = finish(&mut a);
        finish(&mut b);
        assert_eq!(a.checkpoint(), b.checkpoint());
        assert!(a.state.puppetmaster_toolkit.player.pending.is_none());
        assert!(a.state.puppetmaster_toolkit.player.skill_rng != 0);
        let before = a.checkpoint();
        let p = a.state.pets.player();
        assert!(old::impact(&mut a.state, false, p, q).unwrap());
        assert_eq!(a.checkpoint(), before);
    }
    #[test]
    fn puppetmaster_toolkit_idle_cast_and_target_retirement_keep_spent_clock() {
        let mut a = setup(Head::Soulsoother, &[]);
        a.state.practice = None;
        a.state.battle_group = Default::default();
        a.state.health.hp = a.state.health.hp.saturating_sub(100);
        feedback::reconcile(&mut a.state).unwrap();
        reconcile(&mut a.state).unwrap();
        let before = a.checkpoint();
        let intent = candidate(&a.state, false).unwrap();
        assert!(friendly(intent.spell));
        assert_eq!(a.checkpoint(), before);
        assert!(begin_spell(&mut a.state, false, intent.spell, intent.target).unwrap());
        let mp = a.state.pets.player().mp();
        let paid = a.state.puppetmaster_toolkit.player;
        retire_target(&mut a.state, intent.target).unwrap();
        assert!(a.state.pets.player().pending().is_none());
        assert!(a.state.puppetmaster_toolkit.player.pending.is_none());
        assert_eq!(a.state.pets.player().mp(), mp);
        assert_eq!(a.state.puppetmaster_toolkit.player.cadence, paid.cadence);
        assert_eq!(
            a.state.puppetmaster_toolkit.player.conserve_rng,
            paid.conserve_rng
        );
        assert!(!begin_spell(&mut a.state, false, intent.spell, intent.target).unwrap());
    }
    #[test]
    fn puppetmaster_toolkit_actual_paid_poison_ii_and_dia_then_poisona_keep_families_separate() {
        let mut a = setup(Head::Soulsoother, &[]);
        let target = hostile_mage(&mut a);
        let owner = a.state.practice.unwrap().opponent.npc_id();
        let level = a.state.pets.hostile().level();
        for spell in [Spell::PoisonII, Spell::Dia] {
            let wait = a.state.puppetmaster_toolkit.player.cadence;
            advance(&mut a, wait);
            for _ in 0..100 {
                let div = crate::campaign_magic::resistance_divisor_with_adjustment(
                    a.state.clock.ticks() + 120,
                    spell,
                    owner,
                    75,
                    level,
                    adjustment(&a.state, false, NativeSpell::Common(spell), target),
                );
                if div > 0 {
                    break;
                }
                advance(&mut a, 1);
            }
            assert!(begin_spell(&mut a.state, false, NativeSpell::Common(spell), target).unwrap());
            finish(&mut a);
            if spell == Spell::PoisonII {
                assert!(a.state.pets.hostile().remaining(Status::Poison) > 0);
                assert_eq!(a.state.pets.hostile().potency(Status::Poison), 5);
            }
        }
        assert_eq!(a.state.pets.hostile().dot_spell(), Some(Spell::Dia));
        assert!(a.state.pets.hostile().remaining(Status::Poison) > 0);
        assert!(begin_spell(
            &mut a.state,
            true,
            NativeSpell::Common(Spell::Poisona),
            target
        )
        .unwrap());
        finish_side(&mut a, true);
        assert_eq!(a.state.pets.hostile().remaining(Status::Poison), 0);
        assert_eq!(a.state.pets.hostile().dot_spell(), Some(Spell::Dia));
        assert!(a.state.pets.hostile().dot_remaining() > 0);
    }
    #[test]
    fn puppetmaster_toolkit_actual_aspir_burst_uses_live_target_window_and_finite_mp() {
        use crate::skillchains::Chain;
        let mut boosted = setup(Head::Spiritreaver, &[]);
        let target = hostile_mage(&mut boosted);
        let mp = boosted.state.pets.player().mp();
        boosted.state.pets.player_mut().spend_mp(mp - 100);
        for _ in 0..100 {
            let p = boosted.state.pets.hostile();
            let owner = match p.owner().unwrap() {
                Owner::Hostile(id) => id,
                _ => unreachable!(),
            };
            if crate::campaign_magic::resistance_divisor_with_adjustment(
                boosted.state.clock.ticks() + 120,
                Spell::Aspir,
                owner,
                75,
                p.level(),
                adjustment(
                    &boosted.state,
                    false,
                    NativeSpell::Common(Spell::Aspir),
                    target,
                ),
            ) > 0
            {
                break;
            }
            advance(&mut boosted, 1);
        }
        let key = feedback::key(&mut boosted.state, target).unwrap().unwrap();
        let cell = boosted.state.puppetmaster_feedback.find_mut(key).unwrap();
        cell.burst = Some(Chain::Compression);
        cell.burst_remaining = 180;
        let mut plain = setup(Head::Spiritreaver, &[]);
        plain.state = boosted.state.clone();
        let c = plain.state.puppetmaster_feedback.find_mut(key).unwrap();
        c.burst = None;
        c.burst_remaining = 0;
        let mut retired = setup(Head::Spiritreaver, &[]);
        retired.state = boosted.state.clone();
        feedback::retire_target(&mut retired.state, target).unwrap();
        let fresh = feedback::key(&mut retired.state, target).unwrap().unwrap();
        assert_ne!(fresh, key);
        let before = boosted.state.pets.hostile().mp();
        assert!(before > 160);
        for a in [&mut boosted, &mut plain, &mut retired] {
            assert!(begin_spell(
                &mut a.state,
                false,
                NativeSpell::Common(Spell::Aspir),
                target
            )
            .unwrap());
        }
        let admitted = boosted.state.pets.player().mp();
        finish(&mut boosted);
        finish(&mut plain);
        finish(&mut retired);
        let burst = before - boosted.state.pets.hostile().mp();
        let ordinary = before - plain.state.pets.hostile().mp();
        assert!(ordinary > 0 && burst > ordinary && burst < before);
        assert_eq!(boosted.state.pets.player().mp() - admitted, burst);
        assert_eq!(before - retired.state.pets.hostile().mp(), ordinary);
        assert!(
            boosted.state.pets.player().mp()
                < old::effective_caps(&boosted.state, boosted.state.pets.player()).mp
        );
    }
    #[test]
    fn puppetmaster_toolkit_actual_absorb_int_changes_caster_target_and_nuke_then_expires() {
        let mut a = setup(Head::Spiritreaver, &[]);
        let target = hostile_mage(&mut a);
        let caster = Target::Friendly(a.state.pets.player().recipient().unwrap());
        let master_int = crate::physical::player(&a.state)
            .stats
            .get(Attribute::Intelligence);
        let caster_int = fighter(&a.state, caster)
            .unwrap()
            .stats
            .get(Attribute::Intelligence);
        let target_int = fighter(&a.state, target)
            .unwrap()
            .stats
            .get(Attribute::Intelligence);
        let accuracy = adjustment(&a.state, false, NativeSpell::Common(Spell::Fire), target);
        resolve_effect(&mut a, false, NativeSpell::AbsorbInt, target, |s| {
            s.puppetmaster_toolkit.player.int_bonus() > 0
        });
        let power = a.state.puppetmaster_toolkit.player.int_bonus();
        let key = a.state.puppetmaster_feedback.key(target).unwrap();
        assert_eq!(
            a.state
                .puppetmaster_toolkit
                .effect(key, EffectKind::IntelligenceDown)
                .unwrap()
                .power,
            power
        );
        assert_eq!(
            fighter(&a.state, caster)
                .unwrap()
                .stats
                .get(Attribute::Intelligence),
            caster_int + power
        );
        assert_eq!(
            fighter(&a.state, target)
                .unwrap()
                .stats
                .get(Attribute::Intelligence),
            target_int - power
        );
        assert_eq!(
            crate::physical::player(&a.state)
                .stats
                .get(Attribute::Intelligence),
            master_int
        );
        assert!(adjustment(&a.state, false, NativeSpell::Common(Spell::Fire), target) > accuracy);
        let wait = a.state.puppetmaster_toolkit.player.cadence;
        advance(&mut a, wait);
        let mut plain = setup(Head::Spiritreaver, &[]);
        plain.state = a.state.clone();
        plain.state.puppetmaster_toolkit.player.int_boost = 0;
        plain.state.puppetmaster_toolkit.player.int_boost_remaining = 0;
        plain.state.puppetmaster_toolkit.remove(key);
        let before = a.state.pets.hostile().hp();
        assert!(begin_spell(
            &mut a.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        assert!(begin_spell(
            &mut plain.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        finish(&mut a);
        finish(&mut plain);
        assert!(before - a.state.pets.hostile().hp() > before - plain.state.pets.hostile().hp());
        let remaining = a.state.puppetmaster_toolkit.player.int_boost_remaining;
        assert!(remaining > 0);
        let mut restored = setup(Head::Spiritreaver, &[]);
        restored.state = a.state.clone();
        restored.state.puppetmaster_toolkit =
            toolkit::Field::decode(&a.state.puppetmaster_toolkit.encode()).unwrap();
        advance(&mut a, remaining);
        advance(&mut restored, remaining);
        assert_eq!(a.checkpoint(), restored.checkpoint());
        assert_eq!(a.state.puppetmaster_toolkit.player.int_bonus(), 0);
        assert!(a
            .state
            .puppetmaster_toolkit
            .effect(key, EffectKind::IntelligenceDown)
            .is_none());
        assert_eq!(
            fighter(&a.state, caster)
                .unwrap()
                .stats
                .get(Attribute::Intelligence),
            caster_int
        );
        assert_eq!(
            fighter(&a.state, target)
                .unwrap()
                .stats
                .get(Attribute::Intelligence),
            target_int
        );
    }
    #[test]
    fn puppetmaster_toolkit_actual_dia_bio_periodic_and_stats_survive_caster_and_encounter() {
        for (spell, defense, attack, pulse) in
            [(Spell::DiaII, 85, 100, 2), (Spell::BioII, 100, 90, 3)]
        {
            let mut a = setup(Head::Soulsoother, &[]);
            hostile_mage(&mut a);
            let target = Target::Friendly(Recipient::Player);
            let before = crate::physical::player(&a.state);
            resolve_effect(&mut a, true, NativeSpell::Common(spell), target, |s| {
                dot_spell(s, target) == Some(spell)
            });
            let f = crate::physical::player(&a.state);
            assert_eq!(f.defense, old::percent(before.defense, defense));
            assert_eq!(f.attack, old::percent(before.attack, attack));
            let hp = a.state.health.hp;
            advance(&mut a, 180);
            assert_eq!(hp - a.state.health.hp, pulse);
            a.state.pets.hostile_mut().receive_damage(u16::MAX);
            old::reconcile(&mut a.state);
            a.state.practice = None;
            a.state.battle_group = Default::default();
            feedback::reconcile(&mut a.state).unwrap();
            reconcile(&mut a.state).unwrap();
            assert_eq!(dot_spell(&a.state, target), Some(spell));
            let hp = a.state.health.hp;
            advance(&mut a, 180);
            assert_eq!(hp - a.state.health.hp, pulse);
        }
    }
    #[test]
    fn puppetmaster_toolkit_actual_npc_regen_keeps_finite_healing_after_caster_death() {
        let mut a = setup(Head::Soulsoother, &[]);
        hostile_mage(&mut a);
        let owner = a.state.practice.unwrap().opponent.npc_id();
        let target = Target::Enemy(owner);
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = pet_actions::target_position(&a.state, target).unwrap() + Vec3::X;
        assert!(a.state.pets.hostile_mut().place(scene, pop, pos, 0.));
        let mut r = a.state.round_for_actor(owner).unwrap();
        assert!(r.support_damage(100) > 0);
        store_control_round(&mut a.state, r).unwrap();
        let hp = a.state.round_for_actor(owner).unwrap().enemy_hp;
        assert!(begin_spell(
            &mut a.state,
            true,
            NativeSpell::Common(Spell::RegenIII),
            target
        )
        .unwrap());
        let paid = a.state.puppetmaster_toolkit.hostile.pending.unwrap();
        assert!(paid.paid_mp > 0);
        finish_side(&mut a, true);
        let key = a.state.puppetmaster_feedback.key(target).unwrap();
        assert_eq!(
            a.state
                .puppetmaster_toolkit
                .periodic(key, Spell::RegenIII)
                .unwrap()
                .spell,
            Some(Spell::RegenIII)
        );
        advance(&mut a, 180);
        assert_eq!(a.state.round_for_actor(owner).unwrap().enemy_hp, hp + 20);
        a.state.pets.hostile_mut().receive_damage(u16::MAX);
        old::reconcile(&mut a.state);
        feedback::reconcile(&mut a.state).unwrap();
        reconcile(&mut a.state).unwrap();
        advance(&mut a, 180);
        assert_eq!(a.state.round_for_actor(owner).unwrap().enemy_hp, hp + 40);
    }
    #[test]
    fn puppetmaster_toolkit_actual_stona_viruna_cursna_clear_distinct_hero_statuses() {
        for spell in [Spell::Stona, Spell::Viruna, Spell::Cursna] {
            let mut a = setup(Head::Soulsoother, &[]);
            if !a.state.party_battle.used() {
                a.state.party_battle = crate::party_battle::State::adopt(a.state.career).unwrap();
            }
            a.state
                .party_battle
                .traits
                .adopt(a.state.career, true)
                .unwrap();
            a.state
                .party_battle
                .traits_extra
                .adopt(a.state.career, true)
                .unwrap();
            a.state.party_battle.adopt_shared_spells().unwrap();
            a.state.party_battle.adopt_tiered_magic().unwrap();
            a.state.party_battle.adopt_status_recovery().unwrap();
            a.state.party_battle.adopt_cursna().unwrap();
            match spell {
                Spell::Stona => {
                    assert!(a.state.party_battle.traits_extra.apply_petrify(0, 1800) > 0);
                }
                Spell::Viruna => {
                    assert!(a.state.party_battle.traits.apply_virus(0, 1800) > 0);
                }
                _ => {
                    assert!(a.state.party_battle.apply_combat_curse(0) > 0);
                }
            }
            a.state.health.hp = a.state.health.hp.min(a.state.resource_caps().hp);
            sync_player_hp(&mut a.state);
            let target = Target::Friendly(Recipient::Player);
            assert!(ailment(&a.state, target, spell));
            assert!(begin_spell(&mut a.state, false, NativeSpell::Common(spell), target).unwrap());
            let paid = a.state.puppetmaster_toolkit.player.pending.unwrap();
            assert!(paid.paid_mp > 0);
            let hp = a.state.health.hp;
            finish(&mut a);
            assert!(!ailment(&a.state, target, spell));
            assert_eq!(a.state.health.hp, hp);
        }
    }
}
