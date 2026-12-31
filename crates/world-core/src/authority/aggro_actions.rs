//! re774: field monster aggression and linking on the host (`crate::aggro`).
//!
//! Every [`crate::aggro::SCAN_TICKS`] ticks, with the session's "Monster
//! aggression" rule on and outside the arrival grace:
//! - linking: each field monster in a fight (the focus or a parked body)
//!   calls its linking kin near it into the fight;
//! - aggression: the nearest aggressive field monster that notices the
//!   player or a companion, and does not check "Too weak", engages;
//! - re778: losing interest: a field monster in the fight that has not
//!   detected its target for [`crate::aggro::DEAGGRO_TICKS`] (no sense
//!   reaching it, no line of sight beyond melee reach, no scent to track,
//!   not held in place) stops fighting and walks home.
//!
//! A monster that engages while the player has no live target becomes the
//! focus (the player is not made to swing: the monster attacks, the player
//! engages it back); otherwise it enters the fight as a parked body of the
//! ordinary roster (seven beside the focus), the way Charm returns admit
//! bodies, so it attacks without taking the player's focus. Each admission is staged on a copy and dropped when
//! any rule refuses it. Nothing here is saved: a fight it begins is an
//! ordinary fight, saved and restored as one (re770).
//!
//! Never: without an area, while riding a chocobo, downed, paused,
//! talking, shopping, in a scripted encounter (battlefields, trials,
//! challenges), with a mission event pending, while the viewer holds
//! aggression off (cutscenes) or in the grace after arriving.
use super::*;
use crate::aggro::{self, Senses};

/// Whether an accepted command is a job ability or weapon skill (noticed
/// by ability detectors) or a spell (noticed by magic detectors).
pub(super) fn noticed(command: &Command) -> (bool, bool) {
    let ability = matches!(
        command,
        Command::UseBardAbility { .. }
            | Command::UsePuppetmasterAbility { .. }
            | Command::UseBloodPact { .. }
            | Command::UseSummonerAbility { .. }
            | Command::UseMijinGakure
            | Command::UseNinjaStance { .. }
            | Command::UseBlueAbility { .. }
            | Command::PhantomRoll { .. }
            | Command::DoubleUp
            | Command::QuickDraw { .. }
            | Command::UseTabulaRasa
            | Command::RandomDeal
            | Command::SnakeEye
            | Command::Fold
            | Command::WildCard
            | Command::UseWaltz { .. }
            | Command::UseSamba { .. }
            | Command::UseStep { .. }
            | Command::UseFlourish { .. }
            | Command::UseTrance
            | Command::UseChocoboJig
            | Command::UseArts { .. }
            | Command::UseStratagem { .. }
            | Command::UseWeaponSkill { .. }
            | Command::UseThfAbility { .. }
            | Command::UseSupportAbility { .. }
            | Command::UseMnkToolkitAbility { .. }
            | Command::UseMeritAbility { .. }
            | Command::UsePartyAbility { .. }
            | Command::Steal
            | Command::UseSpecial { .. }
            | Command::UsePaladinAbility { .. }
            | Command::UseRangerAbility { .. }
            | Command::UseBeastmasterAbility { .. }
            | Command::UseBeastmasterReady { .. }
            | Command::UseDragoonAbility { .. }
            | Command::UseSamuraiAbility { .. }
            | Command::UseDarkKnightAbility { .. }
            | Command::UseJobAbility { .. }
            | Command::HeavySwing
            | Command::WaspSting
            | Command::Combo
            | Command::FastBlade
            | Command::Benediction
            | Command::Manafont
    );
    // Songs and ninjutsu cost no MP and go unnoticed by magic detectors.
    let magic = matches!(
        command,
        Command::CastReal { .. }
            | Command::CastFriendly { .. }
            | Command::CastLearned { .. }
            | Command::CastSpark
            | Command::CastRestore
            | Command::CastDark { .. }
            | Command::CastBlueMagic { .. }
            | Command::CastHelix { .. }
            | Command::CastEmbrava
            | Command::CastPaladinReprisal
    );
    (ability, magic)
}

/// Note an accepted command for the ability and magic senses.
pub(super) fn note(state: &mut State, command: &Command) {
    let (ability, magic) = noticed(command);
    let now = state.clock.ticks();
    if ability {
        state.aggro.note_ability(now);
    }
    if magic {
        state.aggro.note_magic(now);
    }
}

/// Whether the player has a spell, ninjutsu, song or shot under way.
fn acting(s: &State) -> bool {
    s.real_magic.cast().is_some()
        || s.magic.casting.is_some()
        || s.dark_magic.cast().is_some()
        || s.ninja_runtime.pending().is_some()
        || s.blue_book.pending().is_some()
        || s.scholar_state.helix_pending().is_some()
        || s.bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some()
        || s.projectile.aiming()
}

/// Whether anything fights the player's side, or an action is under way:
/// then a new cast leaves nobody unaware.
pub(super) fn busy(s: &State) -> bool {
    acting(s)
        || s.practice.is_some_and(|r| r.active())
        || !s.ambient.is_empty()
        || s.mixed.owners.used()
}

/// A request that found the player at peace ([`busy`]) was accepted. When
/// it began a spell, song or shot at a field monster, the monster does not
/// know of it: its fight is only prepared (the cast is bound to it) and it
/// stands where it is, calls nobody and strikes nobody until something
/// reaches it ([`landed`]), resisted or not. An action that takes effect at
/// once has reached it already.
pub(super) fn begun(s: &mut State) {
    let Some(crate::practice::Opponent::Area(id)) =
        s.practice.filter(|r| r.active()).map(|r| r.opponent)
    else {
        return;
    };
    if acting(s) && engage_actions::applies(s, id) && !s.mixed.owners.used() {
        s.aggro.keep_unaware(id);
    }
}

/// The player's spell, song or shot reached monster `id`, whatever it did
/// there: one that knew nothing of it turns on the player.
pub(super) fn landed(s: &mut State, id: u32) {
    if s.aggro.unaware(id) {
        enmity_action(s, id, 0);
    }
}

/// One host tick: a monster still unaware when the player's action is over
/// was never reached (the action was interrupted, or it got away). Its
/// prepared fight is dropped and it goes on with what it did.
pub(super) fn settle_unaware(s: &mut State) {
    let Some(id) = s.aggro.unaware_target() else {
        return;
    };
    let fights = s
        .practice
        .is_some_and(|r| r.active() && r.opponent.npc_id() == id);
    if fights && acting(s) {
        return;
    }
    s.aggro.rouse(id);
    if !fights {
        return;
    }
    let mut next = s.clone();
    let opponent = crate::practice::Opponent::Area(id);
    next.practice = None;
    next.area_motion.stand_down(id);
    next.party_battle.reset_encounter(0);
    // A player engaged on it from afar stays so.
    if next.auto_attack == Some(opponent) {
        next.engage_pending = Some(opponent);
    }
    bard_hostile_actions::reconcile(&mut next);
    if next.validate_native_owners().is_ok() {
        *s = next;
    }
}

/// Whether aggression may act now at all.
pub(super) fn eligible(s: &State) -> bool {
    s.area.is_some()
        && s.health.hp > 0
        && !s.paused
        && !s.conversation.is_open()
        && s.shop.is_none()
        && s.mission_pending.is_none()
        && s.teleport.is_none()
        && s.warp_request.is_none()
        && s.career.encounters_enabled()
        // A chocobo rider goes unnoticed (`crate::chocobo`).
        && s.ride.is_none()
        && !s.battle_group.active()
        && !s.stars.inside()
        && !s.puppetmaster_instance.active()
        && !s.puppetmaster_trial.progress.inside()
        && s.qubia_challenge.phase() != crate::qubia_challenge::Phase::Active
        && s.horlais_challenge.phase() != crate::horlais_challenge::Phase::Active
        && s.castle_zvahl_challenge.phase() != crate::castle_zvahl_challenge::Phase::Active
}

pub(super) fn player_level(s: &State) -> Option<u8> {
    let job = s.career.main()?;
    let rules = crate::job_content::rules_for(s.career).ok()?;
    Some(s.career.progress(job, rules).ok()?.level)
}

/// A field monster standing ready (not in a fight, returning or down), up
/// now, with its LandSandBoat behaviour, its position and heading.
fn ready(s: &State, id: u32) -> Option<(aggro::Behaviour, Vec3, f32)> {
    let b = aggro::behaviour(id)?;
    let pose = s.area_motion.pose(id)?;
    // One that a cast is only under way at still notices things itself.
    if !s.aggro.unaware(id)
        && (pose.phase != crate::area_motion::Phase::Ready
            || s.round_for_actor(id).is_some_and(|r| r.active()))
        || !s.area_combat.available(id)
    {
        return None;
    }
    Some((b, pose.position, pose.heading))
}

/// The admission rules a new body must pass besides its senses: visible,
/// leashed to the player where it stands, and clear of every target rule.
fn admissible(s: &State, id: u32, at: Vec3) -> bool {
    let Some(area) = s.area.as_ref() else {
        return false;
    };
    s.npc_visible(id)
        && crate::field_spawns::is_field_spawn(area, id)
        && s.battle_group
            .leashes(area, id, at, s.player.position, s.chase_range)
        && dragoon_actions::npc_targetable(s, id)
        && !pet_actions::suppressed(s, id)
}

fn clear(s: &State, from: Vec3, to: Vec3) -> bool {
    s.collision
        .segment_hit(from + Vec3::Y, to + Vec3::Y)
        .is_none()
}

/// Enter `id` into the fight: the focus when the player has none, else a
/// parked body. Staged: `s` changes only on success.
pub(super) fn admit(s: &mut State, id: u32, victim: u8) -> bool {
    let mut next = s.clone();
    let opponent = crate::practice::Opponent::Area(id);
    let focused = next.practice.is_some_and(|r| r.active());
    let admitted = if !focused {
        next.encounter_target_blocker(id).is_none()
            && start_encounter_state(&mut next, opponent).is_ok()
            && next
                .practice
                .is_some_and(|r| r.active() && r.opponent == opponent)
    } else {
        park(&mut next, opponent).is_ok()
    };
    if !admitted || next.validate_native_owners().is_err() {
        return false;
    }
    enmity_action(&mut next, id, victim);
    // A monster's attack wakes a resting player (as the first blow would).
    next.health.resting = None;
    *s = next;
    true
}

/// A parked body beside the player's focus: the ordinary roster (seven
/// bodies beside the focus), or the native owner overflow when a session
/// already uses it. Aggression never adopts the overflow itself (that policy
/// stays for the rest of the session and checks every tick), so at most
/// eight monsters fight the party at once through it.
fn park(s: &mut State, opponent: crate::practice::Opponent) -> Result<(), String> {
    let id = opponent.npc_id();
    if s.mixed.owners.used() {
        return ambient_actions::admit_parked(s, opponent);
    }
    if s.ambient.len() >= crate::ambient_combat::MAX_OTHERS {
        return Err("The ordinary combat roster is full".into());
    }
    if let Some(reason) = ambient_actions::admission_blocker(s, id) {
        return Err(reason.into());
    }
    let world = s
        .area
        .as_ref()
        .map(|a| (a.binding().scene, a.identity()))
        .ok_or("Aggression requires a real area")?;
    let mut round = crate::practice::Round::for_career(opponent, s.health.hp, s.career)?;
    round.park_player();
    if !s.ambient.insert(round, Default::default(), world)? {
        return Err("The body is already in the fight".into());
    }
    s.ambient.synchronize(s.practice, s.career, s.health.hp)
}

/// One host tick of aggression and linking. Returns the actors admitted.
pub(super) fn tick(s: &mut State) -> Vec<u32> {
    let now = s.clock.ticks();
    let enabled = s.session_rules.aggression();
    let scan = s.aggro.tick(enabled, now);
    if !enabled || s.aggro.in_grace() || !eligible(s) {
        // re778: tracking starts afresh whenever the scan cannot run.
        s.aggro.reset_tracking();
        return Vec::new();
    }
    if !scan {
        return Vec::new();
    }
    lose_interest(s);
    let mut admitted = link(s);
    if let Some((id, victim)) = aggressor(s) {
        if s.aggro.unaware(id) {
            enmity_action(s, id, victim);
        } else if admit(s, id, victim) {
            admitted.push(id);
        }
    }
    admitted
}

/// re778: what friendly actor `actor` (0 the player) shows the monsters'
/// senses: Invisible (or hidden) and Sneak from its own effects (a
/// companion's too), its HP percent; casting and abilities are the
/// player's.
pub(super) fn senses(s: &State, actor: u8) -> Senses {
    let now = s.clock.ticks();
    let effects = s.real_magic.complete_effects();
    let has = |spell| effects.has(u32::from(actor), spell);
    if actor == 0 {
        let cap = s.resource_caps().hp.max(1);
        return Senses {
            invisible: s.thf.hidden()
                || s.ranger.hidden()
                || has(crate::spellbook::Spell::Invisible),
            sneak: has(crate::spellbook::Spell::Sneak),
            hp_percent: (u32::from(s.health.hp) * 100 / u32::from(cap)).min(100) as u8,
            casting: s.aggro.casting(now)
                || s.magic.casting.is_some()
                || s.real_magic.cast().is_some()
                || s.dark_magic.cast().is_some(),
            ability: s.aggro.ability(now),
            stealth: s.trait_value(crate::trait_book::id::STEALTH).min(20) as u8,
        };
    }
    let (hp, cap) = crate::party::Member::decode(actor).map_or((0, 1), |m| {
        (
            s.party_battle.actor(m).hp,
            s.party_battle.member_caps(m).hp.max(1),
        )
    });
    Senses {
        invisible: has(crate::spellbook::Spell::Invisible),
        sneak: has(crate::spellbook::Spell::Sneak),
        hp_percent: (u32::from(hp) * 100 / u32::from(cap)).min(100) as u8,
        casting: false,
        ability: false,
        stealth: 0,
    }
}

/// re778: every field monster in the fight that has gone
/// [`crate::aggro::DEAGGRO_TICKS`] without detecting its target stops
/// fighting (as the leash stops it) and walks home. Formations, scripted
/// bodies and the native owner overflow keep their own rules.
fn lose_interest(s: &mut State) {
    let Ok(rounds) = s.try_combat_rounds() else {
        return;
    };
    let now = s.clock.ticks();
    let fighting: Vec<u32> = rounds
        .iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| r.opponent.npc_id())
        .collect();
    s.aggro.retain_tracked(|id| fighting.contains(&id));
    if s.mixed.owners.used() {
        return;
    }
    let effects = s.real_magic.complete_effects();
    let mut lost = Vec::new();
    for id in fighting {
        let Some(b) = aggro::behaviour(id) else {
            continue;
        };
        if monster_skill_actions::scripted(s, id) || s.aggro.unaware(id) {
            continue;
        }
        let at = s.area_actor_position(id);
        let actor = physical_party_defender_for(s, id).map_or(0, |m| m as u8);
        let target = match crate::party::Member::decode(actor) {
            Ok(m) if actor > 0 => s.party_battle.actor(m).position,
            _ => s.player.position,
        };
        // The player's pet it fights is before it, wherever the player stands.
        let pet = super::pet_actions::defender(s, id).map(|p| p.position());
        let held = monster_skill_actions::held(s, id)
            || pet.is_some_and(|p| {
                at.distance(p) <= aggro::MELEE_REACH || at.distance(p) <= 20. && clear(s, at, p)
            });
        let deodorized = effects.has(u32::from(actor), crate::spellbook::Spell::Deodorize);
        let sees = at.distance(target) <= aggro::MELEE_REACH || clear(s, at, target);
        let detected =
            held || aggro::keeps_track(&b, at, target, senses(s, actor), deodorized, sees);
        if s.aggro.track(id, now, detected) {
            lost.push(id);
        }
    }
    for id in lost {
        stop(s, id);
    }
}

/// ENGINE: a field monster that has found no way at all to its target for
/// some seconds (`area_motion::gives_up`: no path, nothing to climb and no
/// edge to go over) stops fighting and walks home.
pub(super) fn give_up(
    s: &mut State,
    navigation: &std::collections::BTreeMap<u32, crate::navigation::Navigator>,
) {
    let Ok(rounds) = s.try_combat_rounds() else {
        return;
    };
    let Some(scene) = s.area.as_ref().map(|a| a.binding().scene) else {
        return;
    };
    let lost: Vec<u32> = rounds
        .iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| r.opponent.npc_id())
        .filter(|id| s.battle_group.field_actor(*id, scene))
        .filter(|id| {
            let actor = physical_party_defender_for(s, *id);
            let target = super::pet_actions::defender_position(s, *id).unwrap_or_else(|| {
                actor.map_or(s.player.position, |m| s.party_battle.actor(m).position)
            });
            navigation.get(id).is_some_and(|n| {
                crate::area_motion::gives_up(n, s.area_actor_position(*id).distance(target))
            })
        })
        .collect();
    for id in lost {
        stop(s, id);
    }
}

/// re778: monster `id` stops fighting and walks home, as a leash stops it:
/// the player's focus ends `Stopped` (auto-attack and casts end), a parked
/// body leaves the roster.
pub(super) fn stop(s: &mut State, id: u32) {
    if let Some(round) = s
        .practice
        .as_mut()
        .filter(|r| r.active() && r.opponent.npc_id() == id)
    {
        round.finish(crate::practice::Outcome::Stopped);
        round.notice = "Enemy encounter stopped; recovering at home.";
        s.auto_attack = None;
        s.magic.interrupt();
        s.real_magic.interrupt();
        s.summoner.cancel_summon();
        s.dark_knight.clear_sealed_cast();
        return;
    }
    let Some(mut r) = s
        .ambient
        .rounds()
        .into_iter()
        .flatten()
        .find(|r| r.active() && r.opponent.npc_id() == id)
    else {
        return;
    };
    r.finish(crate::practice::Outcome::Stopped);
    let mut next = s.clone();
    if next.ambient.update_enemy(r).is_err() {
        return;
    }
    next.area_combat.resolve(Some(r));
    next.area_motion
        .resolve_participants(next.area.as_deref(), &next.area_combat, &[Some(r)]);
    *s = next;
}

/// The linking kin of every field monster in the fight.
fn link(s: &mut State) -> Vec<u32> {
    let Ok(rounds) = s.try_combat_rounds() else {
        return Vec::new();
    };
    let fighting: Vec<(aggro::Behaviour, Vec3)> = rounds
        .iter()
        .flatten()
        .filter(|r| r.active())
        .filter_map(|r| {
            let id = r.opponent.npc_id();
            let b = aggro::behaviour(id).filter(|_| !s.aggro.unaware(id))?;
            Some((b, s.area_actor_position(id)))
        })
        .collect();
    if fighting.is_empty() {
        return Vec::new();
    }
    let Some(area) = s.area.clone() else {
        return Vec::new();
    };
    let mut joined = Vec::new();
    for actor in area.actors() {
        let Some((b, at, heading)) = ready(s, actor.id) else {
            continue;
        };
        let calls = fighting
            .iter()
            .any(|(e, kin)| aggro::links_to(&b, at, heading, e, *kin) && clear(s, at, *kin));
        if calls && s.aggro.unaware(actor.id) {
            enmity_action(s, actor.id, 0);
        } else if calls && admissible(s, actor.id, at) && admit(s, actor.id, 0) {
            joined.push(actor.id);
        }
    }
    joined
}

/// The nearest aggressive field monster that notices the player or a
/// companion and would engage, with the friendly actor it noticed.
fn aggressor(s: &State) -> Option<(u32, u8)> {
    let area = s.area.as_ref()?;
    let level = player_level(s)?;
    let mut targets = vec![(0u8, s.player.position, senses(s, 0))];
    // re778: a companion's own Sneak, Invisible and HP count.
    for m in s.career.party().members() {
        let a = s.party_battle.actor(m);
        if a.hp > 0 {
            targets.push((m as u8, a.position, senses(s, m as u8)));
        }
    }
    let resting = s.health.resting.is_some();
    let mut best: Option<(f32, u32, u8)> = None;
    for actor in area.actors() {
        let Some(pose) = s.area_motion.pose(actor.id) else {
            continue;
        };
        // Cheap prefilter before any table or rule lookup.
        let near = targets
            .iter()
            .map(|(_, p, _)| pose.position.distance_squared(*p))
            .fold(f32::INFINITY, f32::min);
        if near > aggro::MAX_RANGE * aggro::MAX_RANGE || best.is_some_and(|(d, ..)| near >= d) {
            continue;
        }
        let Some((b, at, heading)) = ready(s, actor.id) else {
            continue;
        };
        if !b.hostile() {
            continue;
        }
        let Some(&(victim, target, _)) = targets.iter().find(|(_, p, senses)| {
            aggro::notices(&b, at, heading, *p, *senses) && clear(s, at, *p)
        }) else {
            continue;
        };
        let weak = crate::enemies::builtin()
            .ok()
            .and_then(|c| c.actor(actor.id).ok())
            .is_none_or(|d| d.too_weak(level));
        if weak && !resting && !b.always_aggro {
            continue;
        }
        if !admissible(s, actor.id, at) {
            continue;
        }
        let d = at.distance_squared(target);
        if best.is_none_or(|(bd, ..)| d < bd) {
            best = Some((d, actor.id, victim));
        }
    }
    best.map(|(_, id, victim)| (id, victim))
}
