//! Enemy Bard cast driver (step 2 of `docs/BARD_ENEMY_SONG_CONTRACT.md`).
//!
//! An enemy life begins an authored song through the runtime's single enemy
//! channel. The quote carries the authored casting time and recast; MP is
//! owned by the authored controller that calls `begin`. On release, a hostile
//! aim at the player draws the player's own resistance through the shared
//! harmful store. A beneficial aim lands on the singer's own life; only Minuet
//! has a native consumer (`melee_percent`), so other self families are refused
//! before payment. Interruption, KO or retirement of the caster cancels the
//! cast with no refund: the paid recast stays.
use super::*;
use crate::{
    bard_catalog::Family,
    bard_music::{Aim, Key, Quote, Source},
    pets::{Recipient, Target},
};

fn world(s: &State) -> (u64, u64) {
    s.area
        .as_ref()
        .map_or((0, 0), |a| (a.binding().scene, a.identity()))
}

/// The bound enemy Bard life, if any.
fn bound(s: &State) -> Option<(Key, u32)> {
    let key = s.bard_runtime.enemy_key()?;
    match key.target {
        Target::Enemy(id) => Some((key, id)),
        _ => None,
    }
}

/// Families the enemy driver may release on the player.
fn player_consumer(s: &State, family: Family) -> bool {
    match family {
        Family::Requiem => s.bard_hostile_available,
        Family::Finale => s.bard_hostile_available && s.bard_enfeebling_available,
        _ => false,
    }
}

/// Whether a saved enemy pending song has its actual release consumer.
pub(super) fn consumer_for(
    p: crate::bard_runtime::Pending,
    hostile: bool,
    enfeebling: bool,
) -> bool {
    let family = crate::bard_catalog::definition(p.quote.song).family;
    match p.aim {
        Aim::Hostile(k) => {
            k.target == Target::Friendly(Recipient::Player)
                && match family {
                    Family::Requiem => hostile,
                    Family::Finale => hostile && enfeebling,
                    _ => false,
                }
        }
        Aim::EnemyParty | Aim::BeneficialEnemy(_) => hostile && family == Family::Minuet,
        _ => false,
    }
}

/// The singer's own Minuet attack bonus `A` scales its melee by
/// `(100 + 2A) / 100`: the exact inverse of the engine's shared defense rule
/// (`loadout::physical_damage`), not a decoded retail coefficient.
/// Borrows only the three Bard fields, so a caller may hold its round.
pub(super) fn melee_percent(
    runtime: &crate::bard_runtime::Runtime,
    effects: &crate::bard_effects::Field,
    overflow: &crate::bard_effects::expanded::Overflow,
    id: u32,
    percent: u16,
) -> u16 {
    let Some(key) = runtime
        .enemy_key()
        .filter(|k| k.target == Target::Enemy(id))
    else {
        return percent;
    };
    let attack = effects.expanded(overflow).enemy_modifiers(key).attack;
    if attack == 0 {
        return percent;
    }
    (u32::from(percent) * (100 + 2 * u32::from(attack)) / 100).min(u32::from(u16::MAX)) as u16
}

/// Begin the singer's own authored Minuet.
pub(super) fn begin_self(s: &mut State, caster: u32, quote: Quote) -> Result<bool, String> {
    begin_aimed(s, caster, quote, false)
}

/// Begin an authored enemy song aimed at the player. Staged: a refusal leaves every key and binding
/// unchanged. `Ok(false)` means the caster is not alive or is still busy.
pub(super) fn begin(s: &mut State, caster: u32, quote: Quote) -> Result<bool, String> {
    begin_aimed(s, caster, quote, true)
}
fn begin_aimed(s: &mut State, caster: u32, quote: Quote, hostile: bool) -> Result<bool, String> {
    if !s.bard_hostile_available || !s.bard_knowledge.adopted() {
        return Err("Enemy Bard songs require the adopted hostile song policy".into());
    }
    let definition = crate::bard_catalog::definition(quote.song);
    if hostile && !player_consumer(s, definition.family) {
        return Err("Enemy song lacks its actual player consumer".into());
    }
    if !hostile
        && (definition.family != Family::Minuet
            || definition.target != crate::bard_catalog::TargetKind::PartyArea
            || quote.capture.pianissimo)
    {
        return Err("Enemy self song lacks its actual native consumer".into());
    }
    if !bard_hostile_actions::native_live(s, caster) || s.health.hp == 0 {
        return Ok(false);
    }
    let world = world(s);
    let mut next = s.clone();
    // A previous singer whose life ended (an earlier attempt, a departed
    // scene) is retired first; a living different singer keeps the channel.
    if let Some((old, id)) = bound(&next) {
        if id != caster || (old.scene, old.population) != world {
            if bard_hostile_actions::native_live(&next, id) && (old.scene, old.population) == world
            {
                return Ok(false);
            }
            next.bard_runtime.retire_enemy(old)?;
        }
    }
    let key = bard_fx!(next).ensure_key(Target::Enemy(caster), world)?;
    next.bard_runtime.bind_enemy(key)?;
    let aim = if hostile {
        Aim::Hostile(bard_fx!(next).ensure_key(Target::Friendly(Recipient::Player), world)?)
    } else {
        Aim::EnemyParty
    };
    if !next
        .bard_runtime
        .begin(Source::Enemy(key), world, quote, aim)?
    {
        return Ok(false);
    }
    *s = next;
    Ok(true)
}

/// Cancel the bound caster's pending song with no refund (interruption).
pub(super) fn interrupt(s: &mut State, caster: u32) -> bool {
    match bound(s) {
        Some((key, id)) if id == caster => s.bard_runtime.interrupt(Source::Enemy(key)),
        _ => false,
    }
}

/// A KO'd or unreachable caster loses its pending song with no refund.
pub(super) fn reconcile(s: &mut State) {
    if let Some((key, id)) = bound(s) {
        if s.bard_runtime.pending(Source::Enemy(key)).is_some()
            && (!bard_hostile_actions::native_live(s, id)
                || (key.scene, key.population) != world(s))
        {
            s.bard_runtime.interrupt(Source::Enemy(key));
        }
    }
}

/// Release a completed enemy song. Runs after the runtime tick.
pub(super) fn release(s: &mut State) -> Result<(), String> {
    let Some((key, caster)) = bound(s) else {
        return Ok(());
    };
    let source = Source::Enemy(key);
    let Some(p) = s.bard_runtime.pending(source).filter(|p| p.remaining == 0) else {
        return Ok(());
    };
    if p.world != world(s) || !bard_hostile_actions::native_live(s, caster) {
        s.bard_runtime.take_ready(source)?;
        return Ok(());
    }
    let mut next = s.clone();
    let (target, divisor, applied) = match p.aim {
        Aim::Hostile(target) => {
            let (divisor, applied) = hostile(&mut next, caster, target, p)?;
            (target.target, divisor, applied)
        }
        Aim::EnemyParty => (
            Target::Enemy(caster),
            None,
            bard_fx!(next).apply_beneficial(
                crate::bard_effects::BuffTarget::Enemy(key),
                p.origin,
                p.quote,
            )?,
        ),
        _ => return Err("Enemy Bard release lacks its actual consumer".into()),
    };
    next.bard_runtime.take_ready(source)?;
    next.battle.push(
        next.clock.ticks(),
        crate::battle::Kind::BardSongResolved {
            song: p.quote.song,
            target,
            divisor,
            applied,
        },
    );
    *s = next;
    Ok(())
}

/// The player's own resistance draw against the captured enemy singer.
fn hostile(
    s: &mut State,
    caster: u32,
    key: Key,
    p: crate::bard_runtime::Pending,
) -> Result<(Option<u8>, bool), String> {
    if key.target != Target::Friendly(Recipient::Player) {
        return Err("Enemy song consumer supports only the player recipient".into());
    }
    let family = crate::bard_catalog::definition(p.quote.song).family;
    if !player_consumer(s, family) {
        return Err("Enemy song lacks its actual player consumer".into());
    }
    if s.health.hp == 0
        || !s
            .bard_effects
            .expanded(&s.mixed.bard)
            .hostile_release_fresh(key, p.origin)?
    {
        return Ok((None, false));
    }
    let origin = control_position(s, caster).ok_or("Enemy singer lacks its actual pose")?;
    let reach = f32::from(p.quote.range) / 100.;
    let in_reach = origin.distance_squared(s.player.position) <= reach * reach
        && s.collision
            .segment_hit(origin + Vec3::Y, s.player.position + Vec3::Y)
            .is_none();
    let mut divisor = None;
    let mut applied = false;
    if in_reach {
        let level = crate::melee_skills::career_level(s.career);
        // The player has no authored elemental resistance stat; zero is the
        // exact neutral adjustment, not an estimate.
        let roll = s.bard_effects.sample_percentile()?;
        let d = crate::control_magic::resist_divisor(
            roll,
            crate::bard_hostile::threshold(p.quote.capture, level, 0),
        );
        divisor = Some(d);
        if d != 0 && family == Family::Finale {
            applied = bard_enfeebling_actions::dispel_target(
                s,
                Target::Friendly(Recipient::Player),
                u16::from(roll),
            );
        } else if d != 0 {
            applied = bard_fx!(s).apply_hostile(key, p.origin, p.quote, d)?;
        }
    }
    if !applied {
        bard_fx!(s).consume_hostile_release(key, p.origin)?;
    }
    Ok((divisor, applied))
}

/// The authored Bard Maat singer: a level-75 main Bard, voice only. This is an
/// offline authored capture, not a decoded retail Maat statistic.
const MAAT_CAPTURE: crate::bard_music::Capture = crate::bard_music::Capture {
    main_bard: true,
    level: 75,
    singing: 270,
    instrument_skill: 0,
    instrument: None,
    charisma: 60,
    ranks: [0; 9],
    magic_haste: 0,
    soul_voice: false,
    nightingale: false,
    troubadour: false,
    pianissimo: false,
};
/// Foe Requiem VI (level 67), Magic Finale (level 33), Valor Minuet IV (63).
pub(super) const MAAT_REQUIEM: u16 = 373;
pub(super) const MAAT_FINALE: u16 = 462;
pub(super) const MAAT_MINUET: u16 = 397;

/// Bard Maat's song request: Magic Finale against the player's own songs when
/// available, otherwise Foe Requiem VI. The runtime's paid recasts are the
/// cadence; a busy or recasting channel simply sings nothing this request.
pub(super) fn maat_event(
    s: &mut State,
    event: crate::maat::Event,
    actor: u32,
) -> Result<bool, String> {
    if !matches!(event, crate::maat::Event::BardSong) {
        return Ok(false);
    }
    if s.maat.job() != Some(crate::jobs::Job::Bard) {
        return Err("Bard song request lacks its Bard Maat trial".into());
    }
    if !s.bard_hostile_available || !s.bard_knowledge.adopted() {
        return Err("Bard Maat requires the adopted hostile song policy".into());
    }
    // Soul Voice once at half HP, on the bound channel; later quotes carry
    // the actual window flag, which the runtime checks at begin.
    if let Some((key, _)) = bound(s).filter(|(_, b)| *b == actor) {
        let source = Source::Enemy(key);
        let hp = s
            .practice
            .filter(|r| r.opponent.npc_id() == actor)
            .map_or(u16::MAX, |r| r.enemy_hp);
        let max = crate::limit_break::stars::trial(crate::jobs::Job::Bard).hp;
        if u32::from(hp) * 2 <= u32::from(max)
            && s.bard_runtime
                .ability_recast(source, crate::bard_music::Ability::SoulVoice)
                == 0
            && s.bard_runtime.use_ability(
                source,
                crate::bard_music::Ability::SoulVoice,
                MAAT_CAPTURE,
                0,
            )?
        {
            s.battle.push(
                s.clock.ticks(),
                crate::battle::Kind::LimitBreakEvent("Maat uses Soul Voice."),
            );
        }
    }
    let recast = |s: &State, id: u16| {
        let song = crate::bard_catalog::SongId::new(id).expect("authored Maat song");
        bound(s)
            .filter(|(_, bound)| *bound == actor)
            .map_or(0, |(key, _)| {
                s.bard_runtime.song_recast(Source::Enemy(key), song)
            })
    };
    let player_songs = s
        .bard_effects
        .expanded(&s.mixed.bard)
        .beneficial_songs()
        .any(|(t, _)| t == crate::bard_effects::BuffTarget::Friendly(Recipient::Player));
    let own_minuet = bound(s)
        .filter(|(_, b)| *b == actor)
        .is_some_and(|(key, _)| {
            s.bard_effects
                .expanded(&s.mixed.bard)
                .beneficial_songs()
                .any(|(t, _)| t == crate::bard_effects::BuffTarget::Enemy(key))
        });
    let (id, hostile) =
        if player_songs && s.bard_enfeebling_available && recast(s, MAAT_FINALE) == 0 {
            (MAAT_FINALE, true)
        } else if !own_minuet && recast(s, MAAT_MINUET) == 0 {
            (MAAT_MINUET, false)
        } else if recast(s, MAAT_REQUIEM) == 0 {
            (MAAT_REQUIEM, true)
        } else {
            return Ok(true);
        };
    let song = crate::bard_catalog::SongId::new(id).ok_or("Unknown authored Maat song")?;
    let soul_voice = bound(s).is_some_and(|(key, _)| {
        s.bard_runtime
            .ability_remaining(Source::Enemy(key), crate::bard_music::Ability::SoulVoice)
            > 0
    });
    let quote = crate::bard_music::quote(
        song,
        crate::bard_music::Capture {
            soul_voice,
            ..MAAT_CAPTURE
        },
    )?;
    if hostile {
        begin(s, actor, quote)?;
    } else {
        begin_self(s, actor, quote)?;
    }
    Ok(true)
}
