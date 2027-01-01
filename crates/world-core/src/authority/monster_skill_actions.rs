//! re717: ordinary field monsters use their family's TP moves.
//!
//! TP: the engine's existing enemy-TP amounts (`record_dark_enemy_tp`: 100
//! for a landed swing, 60 for a hit taken) are credited to the session-only
//! `monster_skills::Book` from the host's own results: each tick reads the
//! battle feed's new entries, an incoming landed strike gives its monster
//! 100 and a landed player hit of any kind gives the monster hit 60 (the
//! physical melee path does not pass through `record_dark_enemy_tp`, which
//! only keeps the SAM/DRK views). re831: alter egos and character
//! companions too (LandSandBoat credits every physical exchange): 100 for a
//! swing landed on a party member, 60 for a party member's landed melee hit,
//! counter or weapon skill (`credit`, called where those resolve). Use: when a monster with at least
//! `monster_skills::THRESHOLD` TP is winding up a swing (before its impact),
//! that swing becomes a TP move from its family's table. The
//! move resolves through the existing combat paths (the physical melee
//! resolver, the enemy-spell level correction, `hurt_player` /
//! `hurt_companion`, the existing afflictions) and spends the monster's TP,
//! including the existing per-job enemy-TP views. Named and scripted
//! monsters (formations, Maat, trials, the Marauder, finale bodies) never
//! use these moves.
use super::*;
use crate::gear_mods::Mod;
use crate::monster_skills::{self as ms, Effect, Kind, Recipient, Skill};

fn family(state: &State, id: u32) -> Option<&'static str> {
    let area = state.area.as_ref()?;
    let actor = area.actor(id)?;
    if actor.role != crate::area::Role::Hostile {
        return None;
    }
    // An Assault mission's or an orb battlefield's monster LandSandBoat
    // keeps only as templates of its own (Imperial Agent Rescue's Mamool Ja
    // Warders, The Worm's Turn's Flesh Eaters) takes the first one's family.
    let templates = matches!(
        crate::quest_spawns::spawn(id).map(|s| s.caller),
        Some(crate::quest_spawns::Caller::Assault(_) | crate::quest_spawns::Caller::Orb(_))
    );
    let family = if templates {
        ms::table().family_of_variant(&actor.name)?
    } else {
        ms::table().family_of(&actor.name)?
    };
    // A derived family (LandSandBoat's list) is for the field's own
    // monsters and the quest monsters called up into it; a mission's
    // authored battlefield opponents keep their authored behaviour.
    if ms::derived::is(family)
        && crate::field_spawns::kin(area.binding().area_ordinal, id, &actor.name).is_none()
        && crate::quest_spawns::spawn(id).is_none()
    {
        return None;
    }
    Some(family)
}

/// The family of `id` when it is a derived one (tests).
#[cfg(test)]
pub(super) fn derived_family(state: &State, id: u32) -> Option<&'static str> {
    family(state, id).filter(|f| ms::derived::is(f))
}

/// Scripted encounter bodies keep their authored behaviour.
pub(super) fn scripted(state: &State, id: u32) -> bool {
    state.maat_opponent(id)
        || state.puppetmaster_trial_owner(id)
        || crate::native_tp::separately_owned(id)
        || id == crate::nation_mission::rank_seven::MARAUDER
        || state.battle_group.enemy(id).is_some()
        || state.secret_weapon.busy(id)
        || state.fountain.busy(id)
        || state.field_magic.busy(id)
        || state.finale.trion_target(id)
        || state.mixed.owners.used()
            && state.native_body(id).ok().flatten().is_some_and(|b| {
                matches!(
                    b.owner,
                    crate::native_owners::Owner::FormationPrimary
                        | crate::native_owners::Owner::FormationOther(_)
                )
            })
}

/// The same "cannot act" conditions that hold a monster's swing.
pub(super) fn busy(state: &State, id: u32) -> bool {
    state.monster_casts.casting(id).is_some() || held(state, id) || readying(state, id).is_some()
}
/// re830: the TP move monster `id` is readying, if any.
pub(super) fn readying(state: &State, id: u32) -> Option<crate::monster_skills::Readying> {
    state.monster_readying.iter().find(|r| r.id == id).copied()
}

/// re830: advance every readied TP move: it lands once its window has
/// passed (through [`resolve`], as an immediate move does), is interrupted
/// by a stun, sleep or terror (LandSandBoat's SkillInterrupt: nothing
/// lands), and is dropped silently when its fight ended.
fn advance_readying(state: &mut State) -> Result<bool, String> {
    let mut landed = false;
    for mut r in std::mem::take(&mut state.monster_readying) {
        let Some(round) = state
            .round_for_actor(r.id)
            .filter(|round| round.active() && round.enemy_hp > 0)
        else {
            continue;
        };
        if held(state, r.id) || state.health.hp == 0 {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::MonsterSkillInterrupted {
                    opponent: round.opponent,
                    skill: r.skill,
                },
            );
            continue;
        }
        r.left = r.left.saturating_sub(1);
        if r.left > 0 {
            state.monster_readying.push(r);
            continue;
        }
        resolve(state, round, r.skill)?;
        landed = true;
    }
    Ok(landed)
}
/// re723: sleep, stun, terror or a scripted cast (what also interrupts a
/// field caster's own spell).
pub(super) fn held(state: &State, id: u32) -> bool {
    let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
    state.native_asleep(id)
        // Nothing has reached it yet: it has nobody to act on.
        || state.aggro.unaware(id)
        || state.battle_magic.casting(id).is_some()
        || state
            .beastmaster
            .terror(scene, crate::pets::Target::Enemy(id))
        || state
            .mixed
            .control
            .stunned(&state.battle_group.controls, id)
        || state.paladin.stunned(id)
        || state.dark_knight.bash_stunned(id)
        || state.samurai.bash_stunned(id)
        // A risen monster's stun (`crate::monster_reraise`).
        || state.rising.stunned(id, state.clock.ticks())
}

fn live(state: &State, id: u32) -> bool {
    state
        .round_for_actor(id)
        .is_some_and(|r| r.active() && r.enemy_hp > 0)
}

/// The existing enemy-TP amounts (`record_dark_enemy_tp`).
pub(super) const LANDED_SWING_TP: u16 = 100;
pub(super) const HIT_TAKEN_TP: u16 = 60;

/// re831: LandSandBoat credits TP on every physical exchange whoever the
/// other side is (`takePhysicalDamage`: the attacker for a landed hit, the
/// victim for damage taken), so a monster also gains its TP from alter egos
/// and character companions: a swing landed on a party member and a melee
/// hit, counter or weapon skill a party member landed on it. The engine's
/// amounts stay the player's (100 and 60). The authority calls this where
/// those exchanges resolve (they reach the feed as `CompanionAction`, which
/// names no opponent).
pub(super) fn credit(state: &mut State, enemy: u32, amount: u16) {
    if amount > 0 && family(state, enemy).is_some() && !scripted(state, enemy) && live(state, enemy)
    {
        state.monster_tp.credit(enemy, amount);
    }
}

/// re717: credit monster TP from the feed entries since the last read.
pub(super) fn credit_results(state: &mut State) {
    let Some(newest) = state.battle.entries().back().map(|e| e.sequence) else {
        return;
    };
    let from = state.monster_tp.next_entry(newest);
    let credits: Vec<(u32, u16)> = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence >= from)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Hit {
                opponent: crate::practice::Opponent::Area(id),
                outgoing,
                amount,
                source,
                ..
            } if amount > 0 => {
                if outgoing {
                    Some((id, HIT_TAKEN_TP))
                } else if source == crate::battle::Source::Strike {
                    Some((id, LANDED_SWING_TP))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect();
    state.monster_tp.read_to(newest);
    for (id, amount) in credits {
        credit(state, id, amount);
    }
}

fn scale(amount: u16, percent: u16) -> u16 {
    ((u32::from(amount) * u32::from(percent) + 50) / 100).min(u32::from(u16::MAX)) as u16
}

/// One target's damage: (landed, damage before the recipient's mitigation).
fn damage(
    state: &mut State,
    round: crate::practice::Round,
    target: Option<crate::party::Member>,
    m: &ms::Move,
) -> (bool, u16) {
    let duel = crate::physical::duel(state, round, target);
    damage_in(state, round, duel, m)
}
/// What `m` does to the player's pet, for a monster whose enmity it tops.
fn damage_pet(
    state: &mut State,
    round: crate::practice::Round,
    pet: crate::pets::State,
    m: &ms::Move,
) -> Result<u16, String> {
    let id = round.opponent.npc_id();
    let mut duel = crate::physical::duel(state, round, None);
    if let Some(duel) = duel.as_mut() {
        duel.recipient = pet_actions::fighter_with_effects(state, pet)?;
    }
    let (_, amount) = damage_in(state, round, duel, m);
    let amount = if m.kind == Kind::SelfDestruct {
        blast(state, round, None, pet.level(), amount)
    } else {
        amount
    };
    let magical = matches!(m.kind, Kind::Magical | Kind::SelfDestruct);
    strike_pet(state, id, pet, amount, magical, m.area > 0)
}
/// Deal monster `id`'s move or spell to the pet: its own mitigation, the
/// monster's enmity, the log line and its fall.
pub(super) fn strike_pet(
    state: &mut State,
    id: u32,
    pet: crate::pets::State,
    amount: u16,
    magical: bool,
    area: bool,
) -> Result<u16, String> {
    let Some(recipient) = pet.recipient() else {
        return Ok(0);
    };
    let amount = if magical {
        amount
    } else {
        scale(amount, pet.incoming_physical_percent())
    };
    let actual = if amount > 0 {
        beastmaster_actions::hurt_player_pet_from(
            state,
            amount,
            magical,
            Some(crate::pets::Target::Enemy(id)),
            0,
            if magical {
                crate::puppetmaster_effects::AttackKind::Spell
            } else {
                crate::puppetmaster_effects::AttackKind::Special
            },
            area,
        )?
    } else {
        0
    };
    pet_hate!(state).enmity_hurt(id, actual);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: recipient,
            target: crate::pets::Target::Enemy(id),
            amount: actual,
            outgoing: false,
        },
    );
    pet_actions::settle_lifecycle(state)?;
    Ok(actual)
}
fn damage_in(
    state: &mut State,
    round: crate::practice::Round,
    duel: Option<crate::physical::Duel>,
    m: &ms::Move,
) -> (bool, u16) {
    match m.kind {
        Kind::Physical => match duel {
            Some(d) => {
                let mut rng = state.tactical.skills;
                let rate = crate::melee_skills::hit_rate(
                    d.enemy.accuracy,
                    d.recipient.evasion,
                    d.enemy.level,
                    d.recipient.level,
                );
                let landed = rng.roll(rate);
                let raw = if landed {
                    crate::physical::resolve(d.enemy, d.recipient, &mut rng)
                } else {
                    0
                };
                state.tactical.skills = rng;
                (
                    landed,
                    if landed {
                        scale(raw, m.percent).max(1)
                    } else {
                        0
                    },
                )
            }
            // Careers before the physical pack keep the authored flat strike.
            None => (true, scale(round.enemy_base_damage(), m.percent).max(1)),
        },
        Kind::Magical => {
            let level = crate::melee_skills::foe_level(round);
            let target_level = duel.map_or(level, |d| d.recipient.level);
            (
                true,
                crate::battle_magic::level_corrected(
                    scale(round.enemy_base_damage(), m.percent).max(1),
                    level,
                    target_level,
                ),
            )
        }
        // re768: the base is the user's remaining HP / 3 (LandSandBoat's
        // bomb_toss_suicide); each one it reaches resists it ([`blast`]).
        Kind::SelfDestruct => (true, scale(round.enemy_hp / 3, m.percent).max(1)),
        // re778: a breath is the user's remaining HP times its basis
        // points, at most its cap (LandSandBoat's mobBreathMove).
        Kind::Breath => {
            let base = u32::from(round.enemy_hp) * u32::from(m.percent) / 10_000;
            (true, base.clamp(1, u32::from(m.cap)) as u16)
        }
        Kind::Heal | Kind::Buff => (false, 0),
        // re753: lands on every target, deals nothing, afflicts.
        Kind::Enfeeble => (true, 0),
    }
}

/// What the explosion of monster `round` does to friendly `actor` (`None`: the
/// player's pet of `level`) out of `amount`: fire damage, resisted in full,
/// half, quarter or eighth as a monster's Fire is, then lowered by a bar
/// spell, runes and worn fire resistance, Shell and magic defence.
/// ENGINE: the roll that resists a spell altogether leaves an eighth here.
fn blast(
    state: &State,
    round: crate::practice::Round,
    actor: Option<u8>,
    level: u8,
    amount: u16,
) -> u16 {
    use crate::spellbook::Spell::Fire;
    let caster = crate::melee_skills::foe_level(round);
    let evaded = if actor == Some(0) {
        state.gear_evasion_shift(Fire as u16, caster)
    } else {
        0
    };
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        state.clock.ticks(),
        Fire,
        actor.map_or(round.opponent.npc_id(), u32::from),
        caster,
        level,
        evaded,
    );
    let n = (amount / if divisor == 0 { 8 } else { u16::from(divisor) }).max(1);
    let Some(actor) = actor else {
        return n;
    };
    let n = complete_spells::elemental_damage(state, actor, Fire, n);
    let n = state.real_magic.effects.magical(actor, n);
    paladin_actions::magic_damage(state, actor, n)
}

/// re768: a status guard refuses every status (Perfect Defense-style wards,
/// a full status resistance), as for the engine's afflictions.
fn guarded(state: &State, actor: u8) -> bool {
    state.summoner_wards.status_guard(actor)
        || actor == 0 && state.paladin.status_resistance() == 100
}

/// re768: push the feed entry of a status that took hold.
fn announce(state: &mut State, holder: ms::Holder, status: ms::Status) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MonsterStatus {
            holder,
            status,
            gained: true,
        },
    );
    if let (ms::Holder::Friendly(actor), ms::Status::Sleep) = (holder, status) {
        let at = state.battle.entries().back().map_or(0, |e| e.sequence);
        state.monster_statuses.slept_at(actor, at);
    }
}

/// re778: whether friendly `actor` meets monster `id`'s gaze: it faces the
/// monster within 45 degrees (LandSandBoat's mobGazeMove:
/// `target:isFacing(mob)`, a 64 of 256 cone). LandSandBoat's second test,
/// `mob:isInfront(target)`, holds for the move's own target: a monster turns
/// to the target it uses its move on. Facing away avoids the gaze.
pub(super) fn meets_gaze(state: &State, id: u32, actor: u8) -> bool {
    let (at, heading) = match crate::party::Member::decode(actor) {
        Ok(m) if actor > 0 => {
            let a = state.party_battle.actor(m);
            (a.position, a.heading)
        }
        _ => (state.player.position, state.player.heading),
    };
    let monster = state.area_actor_position(id);
    monster.is_finite()
        && crate::aggro::facing(at, heading, monster, crate::aggro::SIGHT_HALF_ANGLE)
}

fn afflict(state: &mut State, actor: u8, m: &ms::Move, potency: u16) {
    if inflict(state, actor, m.effect, m.ticks, potency) {
        super::concealment_actions::struck(state, actor);
    }
}
/// Put `effect` on friendly `actor` for `ticks`, resisted as a monster's:
/// whether it took hold.
pub(super) fn inflict(
    state: &mut State,
    actor: u8,
    effect: Effect,
    ticks: u16,
    potency: u16,
) -> bool {
    let now = state.clock.ticks();
    let Some(status) = effect.status() else {
        return false;
    };
    if actor == 0 {
        let resisted = match status {
            ms::Status::Sleep => Some(Mod::SleepResist),
            ms::Status::Disease => Some(Mod::VirusResist),
            ms::Status::Petrification => Some(Mod::PetrifyResist),
            ms::Status::Stun => Some(Mod::StunResist),
            ms::Status::Bind => Some(Mod::BindResist),
            // Poison, Paralysis, Blindness and Silence: `apply_affliction`.
            s => super::ailment_actions::resisted_by(s),
        };
        if resisted.is_some_and(|m| state.gear_resists_status(m)) {
            return false;
        }
    }
    let landed = match effect {
        Effect::Affliction(effect) => {
            let applied = if potency > 0 {
                state.apply_affliction_potent(actor, effect, ticks, potency)
            } else {
                state.apply_affliction(actor, effect, ticks)
            };
            if applied {
                state.monster_statuses.watch(actor, status);
            }
            applied
        }
        _ if guarded(state, actor) => false,
        // re768: Disease is the trait pack's Virus while the pack is
        // adopted (its TRT1 row carries it; ResistVirus shortens the
        // player's), else a session-only status.
        Effect::Status(ms::Status::Disease) if state.party_battle.traits.enabled() => {
            let applied = ticks > 0 && state.party_battle.traits.apply_virus(actor, ticks) > 0;
            if applied {
                state.monster_statuses.watch(actor, status);
            }
            applied
        }
        // re778: Baleful Gaze's petrification holds the actor as a stun
        // does (session-only, host clock); while the trait pack is adopted
        // its own petrification runs beside it (its Stona, Barpetrify and
        // job checks; ResistPetrify shortens the player's), and curing that
        // one ends this one.
        Effect::Status(ms::Status::Petrification) => {
            if ticks > 0 {
                state.party_battle.traits_extra.apply_petrify(actor, ticks);
                state
                    .monster_statuses
                    .afflict(actor, effect, now, ticks, potency);
            }
            ticks > 0
        }
        // re765/re768: Sleep, Stun, Bind, the stat downs and session
        // Disease, by host tick. re788: NIN Resist Bind (LandSandBoat's
        // `traits`) shortens the player's Bind.
        Effect::Status(status) => {
            let ticks = super::ailment_actions::length(actor, status, ticks);
            if ticks == 0 {
                return false;
            }
            state
                .monster_statuses
                .afflict(actor, effect, now, ticks, potency);
            state.settle_ailment(actor, status);
            true
        }
        _ => false,
    };
    if landed {
        announce(state, ms::Holder::Friendly(actor), status);
    }
    landed
}

/// re768: whether friendly `actor` still holds `status` (a watched status
/// is held by its own system).
pub(super) fn holds(state: &State, actor: u8, status: ms::Status) -> bool {
    use crate::friendly_afflictions::Effect as A;
    let now = state.clock.ticks();
    let affliction = |e: A| state.afflictions.remaining(actor, e) > 0;
    match status {
        ms::Status::Poison => affliction(A::Poison),
        ms::Status::Paralysis => affliction(A::Paralyze),
        ms::Status::Blindness => affliction(A::Blind),
        ms::Status::Silence => affliction(A::Silence),
        ms::Status::Disease => {
            state.party_battle.traits.virus(actor) > 0
                || state.monster_statuses.has(actor, status, now)
        }
        s => state.monster_statuses.has(actor, s, now),
    }
}

/// re768: a friendly actor's damage wakes it from a move's Sleep.
pub(super) fn wake(state: &mut State, actor: u8) {
    let now = state.clock.ticks();
    if state.monster_statuses.wake(actor, now) {
        state.battle.push(
            now,
            crate::battle::Kind::MonsterStatus {
                holder: ms::Holder::Friendly(actor),
                status: ms::Status::Sleep,
                gained: false,
            },
        );
    }
}

/// re778: whether a feed source is magic (Shell halves it).
fn magical(source: crate::battle::Source) -> bool {
    use crate::battle::Source as S;
    matches!(source, S::Real(_) | S::Prototype(_) | S::BardSong)
}

/// re778: a monster's Shell and Stoneskin on the damage the player dealt it
/// since the last read (the feed's outgoing hits that name it): Shell takes
/// its percent off magic damage, then Stoneskin absorbs up to its points;
/// what they take is restored to the monster while its fight goes on (a
/// killing blow stays one), with an `Absorbed` entry, and a Stoneskin used
/// up wears off.
fn ward(state: &mut State) {
    let Some(newest) = state.battle.entries().back().map(|e| e.sequence) else {
        return;
    };
    let from = state.monster_statuses.next_ward(newest);
    let hits: Vec<(u32, u16, bool)> = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence >= from)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Hit {
                opponent: crate::practice::Opponent::Area(id),
                outgoing: true,
                amount,
                source,
                ..
            } if amount > 0 => Some((id, amount, magical(source))),
            _ => None,
        })
        .collect();
    state.monster_statuses.ward_to(newest);
    let now = state.clock.ticks();
    for (id, amount, magic) in hits {
        let shell = if magic {
            u32::from(amount) * u32::from(state.monster_statuses.shell_percent(id, now)) / 100
        } else {
            0
        } as u16;
        let (absorbed, gone) = state.monster_statuses.absorb(id, amount - shell, now);
        let taken = shell + absorbed;
        if taken == 0 {
            continue;
        }
        let Some(mut r) = state
            .round_for_actor(id)
            .filter(|r| r.active() && r.enemy_hp > 0)
        else {
            continue;
        };
        r.enemy_hp = r.enemy_hp.saturating_add(taken).min(r.max_hp());
        if store_control_round(state, r).is_err() {
            continue;
        }
        for (status, n) in [
            (ms::Status::Shell, shell),
            (ms::Status::Stoneskin, absorbed),
        ] {
            if n > 0 {
                state.battle.push(
                    now,
                    crate::battle::Kind::MonsterWard {
                        opponent: crate::practice::Opponent::Area(id),
                        status,
                        amount: n,
                    },
                );
            }
        }
        if gone {
            state.battle.push(
                now,
                crate::battle::Kind::MonsterStatus {
                    holder: ms::Holder::Monster(id),
                    status: ms::Status::Stoneskin,
                    gained: false,
                },
            );
        }
    }
}

/// re768: once per host tick: knocked-out actors lose their statuses,
/// damage taken since the last read wakes a sleeper (damage after its Sleep
/// took hold), and every status that ended is announced (its wear-off line).
pub(super) fn tick_statuses(state: &mut State) {
    if state.health.hp == 0 {
        state.monster_statuses.clear_friendly(0);
    }
    for member in crate::party::Member::ALL {
        if state.party_battle.actor(member).hp == 0 {
            state.monster_statuses.clear_friendly(member as u8);
        }
    }
    if let Some(newest) = state.battle.entries().back().map(|e| e.sequence) {
        let from = state.monster_statuses.next_entry(newest);
        let hurt: Vec<(u8, u64)> = state
            .battle
            .entries()
            .iter()
            .filter(|e| e.sequence >= from)
            .filter_map(|e| {
                let actor = match e.kind {
                    crate::battle::Kind::Hit {
                        outgoing: false,
                        amount,
                        ..
                    } if amount > 0 => 0,
                    crate::battle::Kind::CompanionAction(crate::party_battle::Event::Hurt(
                        m,
                        amount,
                    )) if amount > 0 => m as u8,
                    crate::battle::Kind::MonsterSkill {
                        recipient: Recipient::Companion(m),
                        amount,
                        ..
                    } if amount > 0 => m as u8,
                    crate::battle::Kind::MonsterSpell {
                        event: crate::battle::MonsterSpellEvent::Damaged(m, amount),
                        ..
                    } if amount > 0 => m as u8,
                    _ => return None,
                };
                Some((actor, e.sequence))
            })
            .collect();
        state.monster_statuses.read_to(newest);
        for (actor, sequence) in hurt {
            if state.monster_statuses.slept_before(actor, sequence) {
                wake(state, actor);
            }
        }
    }
    let now = state.clock.ticks();
    // re778: a petrification the adopted trait pack no longer holds (Stona,
    // Barpetrify's halving) ends here too.
    if state.party_battle.traits_extra.enabled() {
        for actor in 0..ms::FRIENDLY {
            if state.monster_statuses.petrified(actor, now)
                && !state.party_battle.traits_extra.petrified(actor)
            {
                state
                    .monster_statuses
                    .end(ms::Holder::Friendly(actor), ms::Status::Petrification);
                state.battle.push(
                    now,
                    crate::battle::Kind::MonsterStatus {
                        holder: ms::Holder::Friendly(actor),
                        status: ms::Status::Petrification,
                        gained: false,
                    },
                );
            }
        }
    }
    ward(state);
    let mut ended = state.monster_statuses.expire(now);
    let unheld: Vec<_> = state
        .monster_statuses
        .watched()
        .into_iter()
        .filter(|(a, s)| !holds(state, *a, *s))
        .collect();
    state.monster_statuses.unwatch(&unheld);
    ended.extend(
        unheld
            .into_iter()
            .map(|(a, s)| (ms::Holder::Friendly(a), s)),
    );
    for (holder, status) in ended {
        state.battle.push(
            now,
            crate::battle::Kind::MonsterStatus {
                holder,
                status,
                gained: false,
            },
        );
    }
}

/// Dispel one of the boosts monster `id` gave itself.
pub(super) fn dispel(state: &mut State, id: u32) -> bool {
    let now = state.clock.ticks();
    let Some(status) = state.monster_statuses.dispel(id, now) else {
        return false;
    };
    state.battle.push(
        now,
        crate::battle::Kind::MonsterStatus {
            holder: ms::Holder::Monster(id),
            status,
            gained: false,
        },
    );
    true
}

/// Resolve one move from `round`'s monster.
pub(super) fn resolve(
    state: &mut State,
    round: crate::practice::Round,
    skill: Skill,
) -> Result<(), String> {
    let id = round.opponent.npc_id();
    let m = skill.definition();
    let now = state.clock.ticks();
    // An Assault gate within reach takes a striking move instead of its
    // target (Imperial Agent Rescue's Mamool Ja Warders).
    if let Some(lsb) = m.lsb_skill() {
        if assault_actions::strike(state, id, lsb.id) {
            return Ok(());
        }
    }
    // re753: a buff is used on itself like a heal and restores nothing.
    // re765: its Defense Boost or Warcry raises its own defense or attack;
    // re768: Evasion Boost its evasion.
    if matches!(m.kind, Kind::Heal | Kind::Buff) {
        if m.effect.on_user() {
            state
                .monster_statuses
                .buff(id, m.effect, now, m.ticks, m.potency);
        }
        let mut r = state.round_for_actor(id).unwrap_or(round);
        let before = r.enemy_hp;
        if m.kind == Kind::Heal {
            r.enemy_hp = r
                .enemy_hp
                .saturating_add(scale(r.max_hp(), m.percent))
                .min(r.max_hp());
        }
        let healed = r.enemy_hp - before;
        store_control_round(state, r)?;
        state.battle.push(
            now,
            crate::battle::Kind::MonsterSkill {
                opponent: round.opponent,
                skill,
                recipient: Recipient::Itself,
                amount: healed,
            },
        );
        if let Some(status) = m.effect.status().filter(|s| s.on_user()) {
            announce(state, ms::Holder::Monster(id), status);
        }
        return Ok(());
    }
    let potency = m
        .potency_rule
        .of(m.potency, crate::melee_skills::foe_level(round));
    // The player's pet, when it tops the monster's enmity, takes the move
    // (its damage: a pet holds none of these statuses).
    let mut pet = pet_actions::defender(state, id);
    let primary = physical_party_defender_for(state, id).filter(|_| pet.is_none());
    let mut targets = if pet.is_some() {
        Vec::new()
    } else {
        vec![primary]
    };
    // The centre of an area round the target, where the target stands now.
    let aimed = match (pet, primary) {
        (Some(p), _) => Some(p.position()),
        (None, Some(member)) => Some(state.party_battle.actor(member).position),
        (None, None) => Some(state.player.position),
    }
    .filter(|_| m.around_target);
    if m.area > 0 {
        if let Some(pose) = state.area_motion.pose(id) {
            // re778: a conal move reaches only the monster's front cone.
            let near = |p: Vec3| {
                aimed.unwrap_or(pose.position).distance(p) <= f32::from(m.area)
                    && (!m.cone
                        || crate::aggro::facing(
                            pose.position,
                            pose.heading,
                            p,
                            crate::aggro::SIGHT_HALF_ANGLE,
                        ))
            };
            if (primary.is_some() || pet.is_some())
                && state.health.hp > 0
                && near(state.player.position)
            {
                targets.push(None);
            }
            for member in state.career.party().members() {
                let actor = state.party_battle.actor(member);
                if primary != Some(member) && actor.placed && actor.hp > 0 && near(actor.position) {
                    targets.push(Some(member));
                }
            }
            // An explosion reaches whoever is near, its target only if it
            // is, and the player's pet too.
            if m.kind == Kind::SelfDestruct {
                targets.retain(|t| match t {
                    None => near(state.player.position),
                    Some(member) => near(state.party_battle.actor(*member).position),
                });
                let (scene, _) = pet_actions::scene(state);
                pet = Some(state.pets.player())
                    .filter(|p| p.alive() && p.placed() && p.scene() == scene)
                    .filter(|p| near(p.position()));
            }
        }
    }
    let mut dealt = match pet {
        Some(pet) => damage_pet(state, round, pet, m)?,
        None => 0,
    };
    for target in targets {
        let (landed, amount) = damage(state, round, target, m);
        match target {
            None => {
                if state.health.hp == 0
                    || !dragoon_actions::targetable(state, crate::pets::Recipient::Player)
                {
                    continue;
                }
                // re796: Foil's chance that the move misses the player.
                let amount = if super::expansion_actions::foiled(state, id) {
                    0
                } else {
                    amount
                };
                let null = match m.kind {
                    Kind::Physical => Some(Mod::NullPhysical),
                    Kind::Magical | Kind::SelfDestruct => Some(Mod::NullMagic),
                    _ => None,
                };
                let amount = if amount > 0 && null.is_some_and(|n| state.gear_nullifies(n)) {
                    0
                } else {
                    amount
                };
                let amount = match m.kind {
                    Kind::Physical => state.gear_taken(amount, Mod::PhysicalTaken),
                    Kind::Magical => state.gear_taken(amount, Mod::MagicTaken),
                    // With the worn gear's share of magic damage.
                    Kind::SelfDestruct if amount > 0 => {
                        let level = crate::melee_skills::career_level(state.career);
                        blast(state, round, Some(0), level, amount)
                    }
                    Kind::SelfDestruct => 0,
                    Kind::Breath => state.gear_taken(amount, Mod::BreathTaken),
                    Kind::Heal | Kind::Buff | Kind::Enfeeble => amount,
                };
                let actual = if amount > 0 {
                    hurt_player(state, amount)
                } else {
                    0
                };
                if actual > 0 {
                    wake_enemy_magic_target(state, 0);
                }
                enmity_hurt(state, id, 0, actual);
                samurai_normal_tp(
                    (store_tp_bonus(state), &mut state.tactical),
                    state.samurai,
                    false,
                    actual,
                    0,
                    0,
                );
                state.battle.push(
                    now,
                    crate::battle::Kind::Hit {
                        opponent: round.opponent,
                        outgoing: false,
                        amount: actual,
                        source: crate::battle::Source::MonsterSkill(skill),
                        braced: false,
                    },
                );
                if landed && state.health.hp > 0 && (!m.gaze || meets_gaze(state, id, 0)) {
                    afflict(state, 0, m, potency);
                }
                dealt = dealt.saturating_add(actual);
            }
            Some(member) => {
                let amount = if m.kind == Kind::SelfDestruct {
                    let level = state.party_battle.level();
                    blast(state, round, Some(member as u8), level, amount)
                } else {
                    amount
                };
                let actual = if amount > 0 {
                    match hurt_companion_untold(state, member, amount) {
                        crate::party_battle::Event::Hurt(_, n) => n,
                        _ => 0,
                    }
                } else {
                    0
                };
                if actual > 0 {
                    wake_enemy_magic_target(state, member as u8);
                }
                enmity_hurt(state, id, member as u8, actual);
                state.battle.push(
                    now,
                    crate::battle::Kind::MonsterSkill {
                        opponent: round.opponent,
                        skill,
                        recipient: Recipient::Companion(member),
                        amount: actual,
                    },
                );
                if landed
                    && state.party_battle.actor(member).hp > 0
                    && (!m.gaze || meets_gaze(state, id, member as u8))
                {
                    afflict(state, member as u8, m, potency);
                }
                dealt = dealt.saturating_add(actual);
            }
        }
    }
    if m.effect == Effect::Drain && dealt > 0 {
        if let Some(mut r) = state.round_for_actor(id).filter(|r| r.active()) {
            r.enemy_hp = r.enemy_hp.saturating_add(dealt).min(r.max_hp());
            store_control_round(state, r)?;
        }
    }
    // re768: the self-destructing Bomb Toss and a bomb's Self-Destruct leave
    // their user dead (its round ends as won on its next step, as any defeat
    // does: as in LandSandBoat, whoever fought it gets its experience and
    // drops).
    if m.kind == Kind::SelfDestruct {
        if let Some(mut r) = state.round_for_actor(id).filter(|r| r.active()) {
            r.enemy_hp = 0;
            if state.practice.is_some_and(|p| p.opponent == r.opponent) {
                store_control_round(state, r)?;
            } else {
                // One beside the one fought has no such step: it ends here, as
                // one an area spell brings down.
                r.finish(crate::practice::Outcome::Won);
                store_control_round(state, r)?;
                award_control_secondary(state, r)?;
            }
        }
    }
    Ok(())
}

/// The swing ticks before its impact (`Round`: impact at 15).
const WIND_UP: u16 = 15;

/// re717: once per tick, before the rounds advance: every monster winding
/// up a swing whose TP is at the threshold uses a move in its place (the
/// swing is withdrawn with the authored recovery).
pub(super) fn act(state: &mut State) -> Result<(), String> {
    credit_results(state);
    let rounds = state.try_combat_rounds()?;
    let fighting: Vec<u32> = rounds
        .iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| r.opponent.npc_id())
        .collect();
    state.monster_tp.retain(|id| fighting.contains(&id));
    // re765: a monster's own buffs end with its fight.
    state.monster_statuses.retain(|id| fighting.contains(&id));
    // re830: a readied move lands (or is interrupted) before new ones start.
    let mut used = advance_readying(state)?;
    if state.monster_tp.is_empty() || state.health.hp == 0 {
        return synchronize(state, used);
    }
    for round in rounds.into_iter().flatten() {
        let id = round.opponent.npc_id();
        if !round.active()
            || round.enemy_hp == 0
            || !round.enemy_swing.is_some_and(|e| e < WIND_UP)
            || state.monster_tp.amount(id) < ms::THRESHOLD
            || state.health.hp == 0
        {
            continue;
        }
        let Some(family) = family(state, id) else {
            continue;
        };
        if scripted(state, id) || busy(state, id) {
            continue;
        }
        let Some(skill) = ms::pick(family, id, state.monster_tp.uses(id), state.clock.ticks())
        else {
            continue;
        };
        let mut withdrawn = round;
        if !withdrawn.interrupt_enemy_swing(crate::campaign_timing::enemy_recovery(state.career)) {
            continue;
        }
        store_control_round(state, withdrawn)?;
        // LandSandBoat spends the TP when the move starts (its readying).
        state.monster_tp.spend(id);
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        enemy_tp::spend_native(state, scene, id)?;
        // re830: a move with a readying window readies first ("readies",
        // category 7); one without lands at once, as before.
        let window = skill.definition().prepare_ticks();
        if window > 0 {
            if skill.definition().readies_message() {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::MonsterReadies {
                        opponent: withdrawn.opponent,
                        skill,
                    },
                );
            }
            state
                .monster_readying
                .push(crate::monster_skills::Readying {
                    id,
                    skill,
                    left: window,
                    total: window,
                });
            continue;
        }
        resolve(state, withdrawn, skill)?;
        used = true;
    }
    synchronize(state, used)
}

/// The party's HP after moves landed this tick.
fn synchronize(state: &mut State, used: bool) -> Result<(), String> {
    if used {
        if state.mixed.owners.used() {
            state.synchronize_native_hp(
                (state.health.hp == 0).then_some(crate::practice::Outcome::Lost),
            )?;
        } else if let Some(r) = state.practice.as_mut() {
            r.sync_character(state.career, state.health.hp)?;
            state
                .battle_group
                .synchronize(r, state.career, state.health.hp)?;
        }
    }
    Ok(())
}
