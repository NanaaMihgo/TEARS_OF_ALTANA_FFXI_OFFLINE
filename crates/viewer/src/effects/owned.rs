//! Presentation-only accepted-action history. Host ticks own time. Scene or
//! feed epoch changes retire resources; incomplete durable result history is
//! reconstructed only where the persisted recast proves an unambiguous age.
mod fire;
#[cfg(test)]
mod synthesis_tests;
#[cfg(test)]
mod transfer_tests;
use asset_cache::{
    action_effects::{
        holds, scheduler as vm, Cache, CastFamily, Key, CAST_CATEGORY, SPELL_CATEGORY,
    },
    original_emote_effect::presentation,
    original_emote_particle as px,
};
pub(crate) use fire::bridge::PendingFire;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::collections::BTreeMap;
use world_core::{
    authority::State,
    battle::{Entry, Kind, Source},
    party::Member,
    spellbook::Spell,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorId {
    Player,
    Companion(Member),
    Npc(u32),
}
#[derive(Clone)]
pub struct SemanticBinding {
    pub rig: asset_cache::action_effects::semantic::RigIdentity,
    pub points: std::sync::Arc<Vec<px::Point>>,
}
#[derive(Clone)]
pub struct ActorPose {
    /// Bound once against the actual selected rig, independently of race and
    /// action-cache source points. None retains the preexisting adapter.
    pub semantics: Option<SemanticBinding>,
    /// The effect points of a monster's own model, out of its baked melee
    /// routines ([`super::battle::BattleEffects::place_points`]): a spell
    /// lands on its body. Without them it lands on its root, on the ground.
    pub body_points: Option<std::sync::Arc<Vec<px::Point>>>,
    /// Explicit engine-authored ordinary creature contract, never native state
    /// bytes. Requires the opt-in Stone policy and a living, own-bank recipient.
    pub authored_stone_ordinary: bool,
    /// Explicit current actor predicates, if a trusted presentation producer
    /// supplies them; never inferred from health, equipment or cast state.
    pub reaction_state: Option<vm::ReactionActor>,
    /// Actual actor-owned presentation controller count, when supplied by that
    /// model (currently Mammet ini59). It is not inferred from movement/busy.
    pub reaction_control_holds: Option<u32>,
    pub head_model: Option<u8>,
    pub ranged: asset_cache::action_effects::RangedEquipment,
    pub id: ActorId,
    pub race: u8,
    pub world: Mat4,
    pub bones: Vec<Mat4>,
    pub size: f32,
    /// Stable renderer actor allocation, retained across appearance changes.
    pub generation: u64,
}
fn points_for_pose<'a>(
    cache: &'a Cache,
    key: Key,
    root: &'a [px::Point],
    pose: &'a ActorPose,
) -> &'a [px::Point] {
    if let Some(binding) = pose
        .semantics
        .as_ref()
        .filter(|binding| binding.rig.is_valid())
    {
        return &binding.points;
    }
    if pose.race == 0 {
        return pose.body_points.as_ref().map_or(root, |p| p.as_slice());
    }
    cache
        .entry(Key {
            race: pose.race,
            ..key
        })
        // An effect kept once: the race's points are those of its own body
        // in any entry (Provoke's stands for every race in every cache).
        .or_else(|| {
            let (category, action) = world_core::ability_effects::by_name("Provoke")?.key();
            cache.entry(Key {
                category,
                action,
                race: pose.race,
            })
        })
        .map_or(root, |entry| entry.points.as_slice())
}

#[derive(Clone, Debug, PartialEq)]
struct Accepted {
    category: u8,
    action: u16,
    source: ActorId,
    targets: Vec<ActorId>,
    /// Per-target presentation facts from accepted receipts, never recalculated
    /// damage. Unretained native fields follow the VM's unavailable-zero rule.
    variables: Vec<BTreeMap<u32, vm::Value>>,
    /// Provenance remains associated with each retained target/result.
    presentations: Vec<Option<world_core::battle::ResultPresentation>>,
    tick: u64,
}
fn actor_context(id: ActorId) -> vm::Actor {
    // Explicit offline identity policy: companions are NPC presentation actors.
    // These identities never replace authority ids or authenticate actions.
    let entity = match id {
        ActorId::Player => 0,
        ActorId::Companion(m) => 0x01000000 | u32::from(m as u8),
        ActorId::Npc(id) => id,
    };
    vm::Actor {
        entity,
        predicates: Default::default(),
        state: None,
        invocation: None,
        reaction: None,
    }
}
fn authored_stone_target(accepted: &Accepted, target: ActorId) -> bool {
    accepted.category == 4
        && accepted.action == Spell::Stone as u16
        && accepted
            .targets
            .iter()
            .zip(&accepted.presentations)
            .any(|(id, meta)| {
                *id == target
                    && meta.and_then(|m| m.effect_b).is_some_and(|b| {
                        b.origin() == world_core::battle::EffectBOrigin::EngineAuthored
                            && b.value() == 1
                    })
            })
}
fn authored_stone_actor(mut actor: vm::Actor, accepted: &Accepted, pose: &ActorPose) -> vm::Actor {
    if pose.authored_stone_ordinary && authored_stone_target(accepted, pose.id) {
        // This deliberate host ordinary-family contract does not invent native
        // state codes, forced displacement flags or completion/alternate facts.
        actor.reaction.get_or_insert(vm::ReactionActor {
            state_backed: true,
            suppressed: false,
            excluded: false,
            alternate: false,
        });
    }
    actor
}
fn accepted_variables(entry: &Entry) -> BTreeMap<u32, vm::Value> {
    let amount = match entry.kind {
        Kind::Hit { amount, .. }
        | Kind::Healed { amount, .. }
        | Kind::FriendlyMagic { amount, .. }
        | Kind::BlueMagicHit { amount, .. }
        | Kind::BlueMagicHealed { amount, .. }
        | Kind::ControlMagic { amount, .. }
        | Kind::MonsterSkill { amount, .. } => Some(amount),
        Kind::EnemyMagic(world_core::battle_magic::Event::Impact(_, _, _, amount))
        | Kind::CompanionAction(world_core::party_battle::Event::SpellHeal(_, _, _, amount))
        | Kind::CompanionAction(world_core::party_battle::Event::SpellHit(_, _, amount)) => {
            Some(amount)
        }
        _ => None,
    };
    let mut values = BTreeMap::new();
    if let Some(field) = entry.presentation.and_then(|p| p.effect_b) {
        values.insert(0x2c, vm::Value::Unsigned(u32::from(field.value())));
    }
    if let Some(amount) = amount {
        values.insert(0x2d, vm::Value::Unsigned(u32::from(amount)));
        // A positive accepted hit/heal is an ordinary result in this host.
        // Zero-amount events do not establish a native dodge/parry reaction.
        if amount > 0 {
            values.insert(0x28, vm::Value::Unsigned(0));
        }
    }
    values
}
fn friendly(actor: u8) -> Option<ActorId> {
    if actor == 0 {
        Some(ActorId::Player)
    } else {
        Member::decode(actor).ok().map(ActorId::Companion)
    }
}
fn member(actor: Option<Member>) -> ActorId {
    actor.map_or(ActorId::Player, ActorId::Companion)
}
fn result(state: &State, e: &Entry) -> Option<Accepted> {
    let (category, action, source, target) = match e.kind {
        // re723: the player's spikes damage is part of the attacker's melee
        // result (`dam0`'s spikes branch), not a cast of the spikes spell.
        Kind::Hit {
            outgoing: true,
            source: Source::Real(spell),
            ..
        } if world_core::battle::spikes_value(spell).is_some() => return None,
        // re723: a field monster's spell lands its own effect file (2800 +
        // spell) from the caster on its target, as an enemy caster's does.
        Kind::Hit {
            opponent: opponent @ world_core::practice::Opponent::Area(_),
            outgoing: false,
            source: Source::Real(spell),
            ..
        } => (
            4,
            spell as u16,
            ActorId::Npc(opponent.npc_id()),
            ActorId::Player,
        ),
        Kind::MonsterSpell {
            opponent,
            spell,
            event,
        } => {
            use world_core::battle::{MonsterSpellEvent as Ev, SpellTarget};
            let caster = ActorId::Npc(opponent.npc_id());
            let on = |t: SpellTarget| match t {
                SpellTarget::Player => ActorId::Player,
                SpellTarget::Companion(m) => ActorId::Companion(m),
                // A pet has no body of its own here yet.
                SpellTarget::Itself | SpellTarget::Pet(_) => caster,
            };
            let target = match event {
                Ev::Casting(_) | Ev::Interrupted => return None,
                Ev::Resisted(t) | Ev::Enfeebled { target: t, .. } => on(t),
                Ev::Healed(_) => caster,
                Ev::Damaged(m, _) => ActorId::Companion(m),
            };
            (4, spell as u16, caster, target)
        }
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::Real(spell),
            ..
        } => (
            4,
            spell as u16,
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        Kind::Healed {
            source: Source::Real(spell),
            ..
        } => (
            4,
            spell as u16,
            ActorId::Player,
            member(state.real_magic.friend()),
        ),
        Kind::FriendlyMagic {
            spell, member: m, ..
        }
        | Kind::SupportMagic { spell, member: m } => (4, spell as u16, ActorId::Player, member(m)),
        Kind::ControlMagic {
            spell, opponent, ..
        }
        | Kind::MagicResisted {
            spell, opponent, ..
        } => (
            4,
            spell as u16,
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::WeaponSkill(id),
            ..
        } => (3, id.id(), ActorId::Player, ActorId::Npc(opponent.npc_id())),
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::FastBlade,
            ..
        } => (
            3,
            world_core::weapon_skills::Id::LegacyFastBlade.id(),
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::HeavySwing,
            ..
        } => (
            3,
            world_core::weapon_skills::Id::LegacyHeavySwing.id(),
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::WaspSting,
            ..
        } => (
            3,
            world_core::weapon_skills::Id::LegacyWaspSting.id(),
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        Kind::Hit {
            opponent,
            outgoing: true,
            source: Source::Combo,
            ..
        } => (
            3,
            world_core::weapon_skills::Id::LegacyCombo.id(),
            ActorId::Player,
            ActorId::Npc(opponent.npc_id()),
        ),
        // An MP weapon skill (Starlight, Moonlight, Energy Steal, Energy
        // Drain) reports the MP it moved instead of a hit.
        Kind::AuxiliaryMp { id, target, .. } => (
            3,
            id.id(),
            ActorId::Player,
            match target {
                world_core::pets::Target::Enemy(npc) => ActorId::Npc(npc),
                world_core::pets::Target::Friendly(world_core::pets::Recipient::Player) => {
                    ActorId::Player
                }
                world_core::pets::Target::Friendly(world_core::pets::Recipient::Companion(m)) => {
                    ActorId::Companion(m)
                }
                world_core::pets::Target::Friendly(_) => return None,
            },
        ),
        Kind::BlueMagicHit {
            native, opponent, ..
        }
        | Kind::BlueMagicEnfeeble {
            native, opponent, ..
        }
        | Kind::NinjutsuDamage {
            native, opponent, ..
        }
        | Kind::NinjutsuEnfeeble {
            native, opponent, ..
        } => (4, native, ActorId::Player, ActorId::Npc(opponent.npc_id())),
        Kind::BlueMagicHealed { native, .. }
        | Kind::NinjutsuReleased {
            native,
            applied: true,
        } => (4, native, ActorId::Player, ActorId::Player),
        Kind::HelixHit {
            native, dot: false, ..
        } => (
            4,
            native,
            ActorId::Player,
            ActorId::Npc(state.practice?.opponent.npc_id()),
        ),
        // re717: a monster TP move presents its effect file (category 11,
        // the engine-authored animation) from the monster on its target.
        Kind::Hit {
            opponent,
            outgoing: false,
            source: Source::MonsterSkill(skill),
            ..
        } => (
            world_core::monster_skills::CATEGORY,
            skill.definition().animation,
            ActorId::Npc(opponent.npc_id()),
            ActorId::Player,
        ),
        Kind::MonsterSkill {
            opponent,
            skill,
            recipient,
            ..
        } => (
            world_core::monster_skills::CATEGORY,
            skill.definition().animation,
            ActorId::Npc(opponent.npc_id()),
            match recipient {
                world_core::monster_skills::Recipient::Companion(m) => ActorId::Companion(m),
                world_core::monster_skills::Recipient::Itself => ActorId::Npc(opponent.npc_id()),
            },
        ),
        // A jug pet's Ready move presents its effect file from the pet.
        Kind::BeastmasterMove { id, target, .. } => {
            let pet = ActorId::Npc(crate::pet_body::entity(0));
            (
                world_core::monster_skills::CATEGORY,
                world_core::pet_looks::animation(id)?,
                pet,
                match target {
                    world_core::pets::Target::Enemy(npc) => ActorId::Npc(npc),
                    world_core::pets::Target::Friendly(_) => pet,
                },
            )
        }
        // re711: job abilities present from the accepted command by their
        // owned client id (`present_ability`), not from this log entry.
        Kind::FieldMagic(world_core::field_magic::Event::Resolve(source, spell, target)) => {
            (4, spell as u16, ActorId::Npc(source), friendly(target)?)
        }
        Kind::EnemyMagic(world_core::battle_magic::Event::Impact(source, spell, target, _)) => {
            let spell = match spell {
                world_core::battle_magic::Spell::Stone => Spell::Stone,
                world_core::battle_magic::Spell::Freeze => Spell::Freeze,
                world_core::battle_magic::Spell::SleepgaII => Spell::SleepgaII,
            };
            (4, spell as u16, ActorId::Npc(source), friendly(target)?)
        }
        Kind::CompanionAction(world_core::party_battle::Event::SpellHeal(
            source,
            spell,
            target,
            _,
        ))
        | Kind::CompanionAction(world_core::party_battle::Event::Support(source, spell, target))
        | Kind::CompanionAction(world_core::party_battle::Event::StatusRemoved(
            source,
            spell,
            target,
        )) => (
            4,
            spell as u16,
            ActorId::Companion(source),
            friendly(target)?,
        ),
        Kind::CompanionAction(world_core::party_battle::Event::SpellHit(source, spell, _)) => (
            4,
            spell as u16,
            ActorId::Companion(source),
            ActorId::Npc(state.practice?.opponent.npc_id()),
        ),
        // re824: an alter ego's enfeeble presents its spell on the enemy.
        Kind::CompanionAction(world_core::party_battle::Event::Enfeeble(source, spell)) => (
            4,
            spell as u16,
            ActorId::Companion(source),
            ActorId::Npc(state.practice?.opponent.npc_id()),
        ),
        // An alter ego's song sounds from the singer.
        Kind::CompanionAction(world_core::party_battle::Event::Song(source, song)) => (
            4,
            song,
            ActorId::Companion(source),
            ActorId::Companion(source),
        ),
        Kind::CompanionAction(event) => {
            let (category, action, source, on_enemy) = companion_key(event)?;
            let target = if on_enemy {
                ActorId::Npc(state.practice?.opponent.npc_id())
            } else {
                ActorId::Companion(source)
            };
            (category, action, ActorId::Companion(source), target)
        }
        _ => return None,
    };
    let target = e.presentation.map_or(target, |p| match p.target {
        world_core::battle::ResultTarget::Player => ActorId::Player,
        world_core::battle::ResultTarget::Companion(m) => ActorId::Companion(m),
        world_core::battle::ResultTarget::Npc(id) => ActorId::Npc(id),
    });
    Some(Accepted {
        category,
        action,
        source,
        targets: vec![target],
        variables: vec![accepted_variables(e)],
        presentations: vec![e.presentation],
        tick: e.tick,
    })
}
/// The effect key of a companion's own action (a TP move, Provoke, a job
/// ability), its user, and whether it is used on the enemy.
fn companion_key(
    event: world_core::party_battle::Event,
) -> Option<(u8, u16, world_core::party::Member, bool)> {
    use world_core::{ability_effects as rows, party_battle::Event};
    let by_name = |source, name| {
        let row = rows::by_name(name)?;
        let (category, action) = row.key();
        Some((category, action, source, row.target == rows::Target::Enemy))
    };
    match event {
        // A companion's own weapon skill (0) names no client skill.
        Event::WeaponSkill(source, skill, _) if skill > 0 => {
            let (category, action) = tp_move_key(skill)?;
            Some((category, action, source, true))
        }
        Event::Provoke(source) => by_name(source, "Provoke"),
        Event::Ability(source, ability) => by_name(source, ability.definition().label),
        // re824: an alter ego's own ability presents its owned client row
        // (Despoil on the enemy, the others on the user).
        Event::TrustAbility(source, action) => {
            let (category, id) = rows::key_of_client(action.lsb_id())?;
            let enemy = action == world_core::trust_combat::Action::Despoil;
            Some((category, id, source, enemy))
        }
        _ => None,
    }
}
/// The effect key of an alter ego's TP move by its LandSandBoat mob skill id.
/// A move numbered below 256 is a player weapon skill, sent as one: it
/// presents the weapon skill's bank of the user's race (category 3). Any
/// other presents the move's own effect file (category 11).
fn tp_move_key(skill: u16) -> Option<(u8, u16)> {
    const PLAYER_SKILLS: u16 = 256;
    if skill < PLAYER_SKILLS {
        return Some((3, skill));
    }
    let row = world_core::lsb_battle::tables().mob_skills.get(&skill)?;
    Some((world_core::monster_skills::CATEGORY, row.animation))
}
/// The system routines that apply an action's result: a blow's and a
/// spell's (`crate::result_hold`).
const RESULT_ROUTINES: [[u8; 4]; 2] = [*b"dada", *b"mdam"];

fn coalesce(actions: impl IntoIterator<Item = Accepted>) -> Vec<Accepted> {
    let mut out: Vec<Accepted> = Vec::new();
    for action in actions {
        if let Some(prior) = out.iter_mut().find(|p| {
            p.tick == action.tick
                && p.category == action.category
                && p.action == action.action
                && p.source == action.source
        }) {
            for (n, target) in action.targets.into_iter().enumerate() {
                // The first accepted result for a target owns its retained
                // fields. Later same-tick entries must not overwrite effectB.
                if !prior.targets.contains(&target) {
                    prior.targets.push(target);
                    prior
                        .variables
                        .push(action.variables.get(n).cloned().unwrap_or_default());
                    prior
                        .presentations
                        .push(action.presentations.get(n).copied().flatten());
                }
            }
        } else {
            out.push(action);
        }
    }
    out
}
/// When the player's last cast, of `spell`, landed by the battle log; `None`
/// while that cast has no result (still going, interrupted).
pub(super) fn landed(state: &State, spell: u16) -> Option<u64> {
    for e in state.battle.entries().iter().rev() {
        if matches!(e.kind, Kind::Casting(Source::Real(_))) {
            return None;
        }
        if let Some(a) = result(state, e) {
            if a.category == 4 && a.source == ActorId::Player {
                return (a.action == spell).then_some(a.tick);
            }
        }
    }
    None
}
fn collect(state: &State, entries: impl IntoIterator<Item = Entry>) -> Vec<Accepted> {
    coalesce(entries.into_iter().filter_map(|e| result(state, &e)))
}

fn sound_position(
    sound: &vm::Sound,
    accepted: &Accepted,
    source: &ActorPose,
    poses: &[ActorPose],
) -> Option<Vec3> {
    let target = accepted
        .targets
        .get(sound.target)
        .and_then(|id| poses.iter().find(|p| p.id == *id))?;
    let (s, t) = if sound.swapped {
        (target, source)
    } else {
        (source, target)
    };
    Some(match sound.anchor {
        // Gameplay actions do not present a 60 non-spatial sound yet; it
        // stays unplayed rather than borrowing an actor's position.
        vm::SoundAnchor::NonSpatial => return None,
        vm::SoundAnchor::SchedulerSource => s.world.w_axis.truncate(),
        vm::SoundAnchor::SchedulerTarget => t.world.w_axis.truncate(),
        vm::SoundAnchor::NearestRetainedTarget => poses
            .iter()
            .filter(|p| accepted.targets.contains(&p.id))
            .min_by(|a, b| {
                a.world
                    .w_axis
                    .truncate()
                    .distance_squared(source.world.w_axis.truncate())
                    .total_cmp(
                        &b.world
                            .w_axis
                            .truncate()
                            .distance_squared(source.world.w_axis.truncate()),
                    )
            })
            .unwrap_or(s)
            .world
            .w_axis
            .truncate(),
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Casting {
    source: ActorId,
    spell: u16,
    start: u64,
}
fn casting(state: &State, poses: &[ActorPose]) -> Vec<Casting> {
    let now = state.clock.ticks();
    let mut out = Vec::new();
    if state.health.hp > 0 {
        if let Some(cast) = state.real_magic.cast() {
            if let Some(start) = now.checked_sub(u64::from(cast.elapsed)) {
                out.push(Casting {
                    source: ActorId::Player,
                    spell: cast.spell as u16,
                    start,
                });
            }
        }
    }
    for m in state.career.party().members() {
        let actor = state.party_battle.actor(m);
        if actor.hp > 0 && actor.cast != u16::MAX && CastFamily::spell(actor.spell).is_some() {
            if let Some(start) = now.checked_sub(u64::from(actor.cast)) {
                out.push(Casting {
                    source: ActorId::Companion(m),
                    spell: actor.spell,
                    start,
                });
            }
        }
    }
    for pose in poses.iter().filter(|p| p.race != 0) {
        if let ActorId::Npc(id) = pose.id {
            if let Some((spell, elapsed, _)) = state.battle_magic.casting(id) {
                let spell = match spell {
                    world_core::battle_magic::Spell::Freeze => Spell::Freeze,
                    world_core::battle_magic::Spell::SleepgaII => Spell::SleepgaII,
                    world_core::battle_magic::Spell::Stone => Spell::Stone,
                };
                if let Some(start) = now.checked_sub(u64::from(elapsed)) {
                    out.push(Casting {
                        source: pose.id,
                        spell: spell as u16,
                        start,
                    });
                }
            }
        }
    }
    out
}
/// The player's cast outside the spell book (`State::other_magic`), as last
/// seen: the host tells its ticks left, not when it began or how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OtherCast {
    view: Casting,
    left: u16,
    target: ActorId,
}
impl OtherCast {
    /// What to remember once the host shows `cast`, and the cast that is
    /// over, if one is and it was completed: one within
    /// `avatar::OtherCast::DONE` ticks of its end was, an earlier one was
    /// interrupted.
    fn follow(
        last: Option<Self>,
        cast: Option<world_core::authority::OtherMagic>,
        now: u64,
    ) -> (Option<Self>, Option<Self>) {
        use world_core::pets::{Recipient, Target};
        if let (Some(last), Some(cast)) = (last, cast) {
            if last.view.spell == cast.spell && cast.left <= last.left {
                let left = cast.left;
                return (Some(Self { left, ..last }), None);
            }
        }
        let next = cast.map(|cast| Self {
            view: Casting {
                source: ActorId::Player,
                spell: cast.spell,
                start: now,
            },
            left: cast.left,
            target: match cast.target {
                Target::Enemy(id) => ActorId::Npc(id),
                Target::Friendly(Recipient::Companion(m)) => ActorId::Companion(m),
                Target::Friendly(_) => ActorId::Player,
            },
        });
        (
            next,
            last.filter(|c| c.left <= crate::avatar::OtherCast::DONE),
        )
    }
}
struct CastOwner {
    view: Casting,
    ended: bool,
}
struct Track {
    /// Its simulation failed: it draws nothing more.
    failed: bool,
    audio_id: usize,
    flags: u8,
    target: ActorId,
    schedule: px::Schedule,
    simulation: px::Simulation,
    pool: crate::emote_effect::ParticlePool,
    draws: Vec<px::Draw>,
    life: Option<holds::ActorHandle>,
    commands: Option<Vec<px::ActionCommand>>,
    /// Linked 3F transfers of this track's work, in tick order, applied in
    /// this track's own simulation at their tick.
    transfers: Vec<px::ActionTransfer>,
    mute_initial_audio: bool,
    /// Exact source palette used by the most recent simulation service.
    last_source: Option<px::cast_checkpoint::SourcePose>,
    /// Program-derived roots captured before interruption clears the schedule.
    cancelled_roots: Option<Result<Vec<u16>, String>>,
}
struct Running {
    fire: Option<fire::Action>,
    /// Host action serial, assigned only as its unique live result is consumed.
    host_fire_action: Option<u64>,
    cast: Option<CastOwner>,
    release_hook: Option<[u8; 4]>,
    accepted: Accepted,
    entry: usize,
    tracks: Vec<Track>,
    instance: u64,
    holds: Vec<holds::Event>,
    sounds: Vec<vm::Sound>,
    reactions: Vec<vm::ReactionRequest>,
    next_reaction: usize,
    /// re714: the op 0x05 clip requests on the actors (`action_motions`),
    /// in dispatch order, and the next not yet handed to a body.
    motions: Vec<vm::MotionRequest>,
    next_motion: usize,
    visibility: Vec<vm::VisibilityRequest>,
    next_visibility: usize,
    /// Op 0x5E knockbacks, in dispatch order, and the next not yet handed
    /// out.
    knockbacks: Vec<vm::KnockbackRequest>,
    next_knockback: usize,
    visibility_live: bool,
    next_sound: usize,
    mute_initial_audio: bool,
    source_life: Option<holds::ActorHandle>,
    /// Op 0x2C weapon trails still to come or showing.
    trails: Vec<super::trail::Trail>,
}
fn advance_reactions(
    running: &mut Running,
    age: u64,
    lives: &[Life],
    out: &mut Vec<(u64, vm::ReactionRequest)>,
) {
    while let Some(request) = running
        .reactions
        .get(running.next_reaction)
        .filter(|r| u64::from(r.at) <= age)
    {
        let bound = |entity, life| {
            lives
                .iter()
                .any(|l| l.handle.entity == entity && Some(l.handle) == life)
        };
        if !running.mute_initial_audio
            && bound(request.recipient, request.recipient_life)
            && bound(request.other, request.other_life)
        {
            if out.len() < 1024 {
                out.push((running.instance, request.clone()));
            }
            log::debug!(
                "owned reaction request at{} recipient={:08x} other={:08x} slot{} direction{} effectB-category={:?}; native target motion adapter/exclusions unrendered",
                request.at,
                request.recipient,
                request.other,
                request.slot,
                request.fields[5],
                request.category
            );
        }
        running.next_reaction += 1;
    }
}
/// Scheduler 3F transitions met by gameplay-presented programs
/// (SPEC-action-3f-active-transfer). None is dropped silently: each lands
/// in `applied`, `empty` or `unsupported`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TransferCensus {
    /// Linked 3F scheduled into the caller track's own simulation.
    pub applied: usize,
    /// Of `applied`: FROM work another simulation may also hold (another
    /// live run, or for shared non-attached FROM another track of this run).
    /// Only the caller track's own work transfers; that other work stays.
    pub partial: usize,
    /// FROM is proven absent (no other live run by this source and no
    /// earlier launch in this evaluation produced it): a native no-op.
    pub empty: usize,
    /// Not performed although FROM work may be active: the 3F is unlinked
    /// (a generator is not presentable) or no owned track simulates the
    /// caller's work.
    pub unsupported: usize,
}
impl TransferCensus {
    fn add(&mut self, other: Self) {
        self.applied += other.applied;
        self.partial += other.partial;
        self.empty += other.empty;
        self.unsupported += other.unsupported;
    }
}
/// Why the simulation would refuse transferring `from` work into `to`, judged
/// from the cached generators: FROM bears sound particles, or TO's creation
/// chain needs an unimplemented parent inheritance op.
fn transfer_refusal(generators: &[px::Generator], from: u16, to: u16) -> Option<String> {
    let from = generators.get(usize::from(from))?;
    if from.create().kind() == px::KIND_SOUND && from.wave().is_some() {
        return Some(format!(
            "3F active transfer of {} sound-particle elements is not implemented",
            String::from_utf8_lossy(&from.name())
        ));
    }
    px::transfer_inheritance_refusal(generators.get(usize::from(to))?)
}
/// Route an evaluation's 3F transitions onto owned tracks, mirroring the
/// event host's admission (`event_motion::action_start`) but counting what
/// it would refuse instead of refusing the gameplay action. `tracks[n]` is
/// evaluated track `n` and `owned[n]` the owned track simulating it (`None`
/// when none does); `generator` names a cached generator and its 3F branch;
/// `earlier(name, any_source)` says whether another live run (by this
/// source, or by any source) may hold that generator's work. Ticks shift by
/// `offset`; transitions at or past `window` drop as the commands do.
/// `refusal(from, to)` names a transfer the simulation would refuse (FROM
/// sound particles, an unimplemented TO inheritance op): it is counted, not
/// scheduled, so the gameplay runtime never fails on it.
#[allow(clippy::too_many_arguments)]
fn route_transitions(
    transitions: &[vm::TransitionRequest],
    tracks: &[vm::Track],
    owned: &[Option<usize>],
    owned_tracks: usize,
    generator: impl Fn(u16) -> Option<([u8; 4], px::TransferBranch)>,
    earlier: impl Fn([u8; 4], bool) -> bool,
    refusal: impl Fn(u16, u16) -> Option<String>,
    offset: u16,
    window: u16,
) -> (Vec<Vec<px::ActionTransfer>>, TransferCensus) {
    let mut out = vec![Vec::new(); owned_tracks];
    let mut census = TransferCensus::default();
    let launches: Vec<(u16, [u8; 4], usize)> = tracks
        .iter()
        .enumerate()
        .flat_map(|(n, t)| {
            t.commands.iter().filter_map(move |c| match c.op {
                px::ActionOp::Launch { generator, .. } => Some((c.at, generator, n)),
                _ => None,
            })
        })
        .filter_map(|(at, g, n)| Some((at, generator(g)?.0, n)))
        .collect();
    let active = |name: [u8; 4], at: u16| {
        earlier(name, false) || launches.iter().any(|&(l, n, _)| n == name && l <= at)
    };
    for t in transitions {
        let pair = format!(
            "{}->{}",
            String::from_utf8_lossy(&t.from),
            String::from_utf8_lossy(&t.to)
        );
        let Some(at) = t.at.checked_add(offset).filter(|at| *at < window) else {
            continue;
        };
        let own = tracks
            .iter()
            .position(|k| k.swapped == t.swapped && k.target == t.track_target);
        let slot = own.and_then(|n| owned.get(n).copied().flatten());
        let resolved = t.generators.and_then(|(from, to)| {
            generator(to)?;
            Some((from, to, generator(from)?.1))
        });
        let (Some((from, to, branch)), Some(slot)) = (resolved, slot) else {
            if active(t.from, t.at) {
                census.unsupported += 1;
                log::warn!(
                    "owned generator transition {pair} at{at} {}; active FROM work is not transferred",
                    if resolved.is_none() {
                        "is unlinked (a generator is not presentable)"
                    } else {
                        "has no owned track simulating the caller's work"
                    }
                );
            } else {
                census.empty += 1;
                log::debug!("owned generator transition {pair} at{at}: empty registry, no-op");
            }
            continue;
        };
        if let Some(reason) = refusal(from, to) {
            if active(t.from, t.at) {
                census.unsupported += 1;
                log::warn!("owned generator transition {pair} at{at}: {reason}; active FROM work is not transferred");
            } else {
                census.empty += 1;
            }
            continue;
        }
        let shared = branch == px::TransferBranch::Shared;
        if earlier(t.from, shared)
            || (shared
                && launches
                    .iter()
                    .any(|&(l, n, k)| n == t.from && l <= t.at && Some(k) != own))
        {
            census.partial += 1;
            log::warn!(
                "owned generator transition {pair} at{at}: FROM work another simulation may hold is not transferred; the caller track's own work is"
            );
        }
        census.applied += 1;
        out[slot].push(px::ActionTransfer {
            at,
            after: t.after,
            from,
            to,
        });
    }
    for transfers in &mut out {
        transfers.sort_by_key(|t| t.at);
    }
    (out, census)
}
struct Life {
    authored_stone_ordinary: bool,
    reaction_state: Option<vm::ReactionActor>,
    id: ActorId,
    race: u8,
    base: u64,
    external_control_holds: Option<u32>,
    handle: holds::ActorHandle,
}
/// One knockback (op 0x5E) an owned action presents: `target` pushed from
/// `source` (pulled toward it when `pull`) from host tick `started`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KnockbackEvent {
    pub source: ActorId,
    pub target: ActorId,
    pub started: u64,
    pub push: asset_cache::action_effects::knockback::Push,
    pub pull: bool,
}
/// re714: one op 0x05 body clip an owned action asks its actor to play:
/// the actor, its generation, the host tick the request is due and the
/// action's own effect file (searched first for the clip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MotionEvent {
    pub actor: ActorId,
    pub generation: u64,
    pub started: u64,
    pub file: u32,
    pub request: vm::MotionRequest,
}
/// Generation-bound presentation event. Host tick, not renderer delta, owns
/// slot5 phase. Producer facts remain mandatory before this event is emitted.
pub(crate) struct NativeReactionEvent {
    pub recipient: ActorId,
    pub generation: u64,
    pub started: u64,
    pub request: vm::ResolvedReaction,
}
/// Explicit engine-authored, same-tick weapon visibility event. The scheduler
/// life has already been joined to this exact playback generation.
pub(crate) struct AuthoredWeaponEvent {
    pub request: vm::VisibilityRequest,
    pub generation: u64,
}
pub struct Owned {
    /// re804: shared by every world of the process (`shared_cache`).
    pub(super) cache: std::sync::Arc<Cache>,
    /// Explicit opt-in normal-visible g005 owner, with no external overrides.
    fire_normal_visible: bool,
    root_points: Vec<px::Point>,
    running: Vec<Running>,
    seen: Option<u64>,
    last_tick: Option<u64>,
    scene: Option<u64>,
    lives: Vec<Life>,
    hold_book: holds::Book,
    next_instance: u64,
    pub(super) voices: super::voices::Voices,
    reaction_requests: Vec<(u64, vm::ReactionRequest)>,
    haptic_requests: Vec<(u64, px::HapticRequest)>,
    fire_tick: Option<u64>,
    fire_published: BTreeMap<holds::ActorHandle, fire::Frame>,
    fire_colors: asset_cache::action_effects::color::Book,
    /// Every 3F transition gameplay programs met, by outcome.
    transfers: TransferCensus,
    /// re711: accepted job-ability uses, presented at the next synchronize.
    abilities: Vec<Accepted>,
    /// The last drawn pose of each actor ([`Self::with_held`]).
    held: Vec<ActorPose>,
    other: Option<OtherCast>,
}
impl Owned {
    /// Drop the prior epoch's CPU, holds and colors, retaining its verified
    /// cache and extracting asynchronous voices for independent retirement.
    pub(super) fn into_fresh_for_restore(mut self) -> (Self, super::voices::Voices) {
        let voices = std::mem::take(&mut self.voices);
        self.running.clear();
        self.seen = None;
        self.last_tick = None;
        self.scene = None;
        self.lives.clear();
        self.hold_book = Default::default();
        self.next_instance = 1;
        self.reaction_requests.clear();
        self.haptic_requests.clear();
        self.fire_tick = None;
        self.fire_published.clear();
        self.fire_colors = Default::default();
        self.transfers = Default::default();
        self.abilities.clear();
        self.held.clear();
        self.other = None;
        (self, voices)
    }
    /// The effects of actions: the main cache joined by the smaller ones.
    /// A build without the main one still plays what the others hold (the
    /// crystals of a synthesis, an alter ego's call); with none, `None`.
    pub fn load() -> Option<Self> {
        let path = std::env::var_os("FFXI_ACTION_EFFECTS").unwrap_or_default();
        if path.is_empty() && EXTRA_CACHES.iter().all(|n| std::env::var_os(n).is_none()) {
            return None;
        }
        match shared_cache(&path) {
            Ok(cache) => Some(Self {
                cache,
                fire_normal_visible: std::env::var_os("FFXI_FIRE_DISTORTION")
                    .is_some_and(|v| v == "normal"),
                root_points: px::Point::root_table(),
                running: Vec::new(),
                seen: None,
                last_tick: None,
                scene: None,
                lives: Vec::new(),
                hold_book: Default::default(),
                next_instance: 1,
                voices: Default::default(),
                reaction_requests: Vec::new(),
                haptic_requests: Vec::new(),
                fire_tick: None,
                fire_published: BTreeMap::new(),
                fire_colors: Default::default(),
                transfers: Default::default(),
                abilities: Vec::new(),
                held: Vec::new(),
                other: None,
            }),
            Err(error) => {
                log::warn!("owned action effects cache: {error}");
                None
            }
        }
    }
    pub fn covers_cast(&self) -> bool {
        self.running.iter().any(|r| {
            r.cast
                .as_ref()
                .is_some_and(|c| c.view.source == ActorId::Player && !c.ended)
                && r.tracks.iter().any(|t| !t.schedule.launches().is_empty())
        })
    }
    /// re711: an accepted job ability (category 6, the owned client id) by
    /// the player on itself or on an NPC, presented from its tick. re748: a
    /// body-bank row's key (category 3, `BODY_ACTION_BASE` + client id).
    pub fn present_ability(&mut self, category: u8, action: u16, tick: u64, target: Option<u32>) {
        if self.abilities.len() < 64 {
            self.abilities.push(Accepted {
                category,
                action,
                source: ActorId::Player,
                targets: vec![target.map_or(ActorId::Player, ActorId::Npc)],
                variables: vec![BTreeMap::new()],
                presentations: vec![None],
                tick,
            });
        }
    }
    /// The lengths of a synthesis's work and result schedulers for the
    /// player's body, when the cache holds both.
    pub fn synthesis_lengths(
        &self,
        request: crate::synth_show::Request,
        poses: &[ActorPose],
    ) -> Option<(u16, u16)> {
        use asset_cache::action_effects::{synthesis, SYNTHESIS_CATEGORY};
        let player = poses.iter().find(|p| p.id == ActorId::Player)?;
        let race = if player.race == 0 { 1 } else { player.race };
        let effect = synthesis::effect(request.element)?;
        let length = |stage| {
            synthesis::length(self.cache.entry(Key {
                category: SYNTHESIS_CATEGORY,
                action: synthesis::action(effect, stage)?,
                race,
            })?)
        };
        Some((length(synthesis::Stage::Work)?, length(request.result)?))
    }
    /// Ends a show category's effects still running or waiting to start
    /// (a synthesis's, a Trust call's).
    pub fn stop_show(&mut self, category: u8) {
        self.abilities.retain(|a| a.category != category);
        self.running.retain(|r| r.accepted.category != category);
    }
    /// Whether the cache holds a show category's entry for the player's
    /// body.
    pub fn has_show(&self, category: u8, action: u16, poses: &[ActorPose]) -> bool {
        poses
            .iter()
            .find(|p| p.id == ActorId::Player)
            .is_some_and(|p| {
                self.cache
                    .entry(Key {
                        category,
                        action,
                        race: if p.race == 0 { 1 } else { p.race },
                    })
                    .is_some()
            })
    }
    /// The frame's poses, with the last pose of an actor that a running (or
    /// just accepted) weapon skill, job ability or monster move still plays
    /// on but that is no longer drawn: the enemy a weapon skill killed, one
    /// at the edge of the drawn range. Without it the whole effect, and the
    /// user's own motion, ended with the actor. Spells keep retiring with
    /// theirs. ENGINE: the pose is held where it was last drawn.
    fn with_held<'a>(
        &mut self,
        state: &State,
        playing: bool,
        poses: &'a [ActorPose],
    ) -> std::borrow::Cow<'a, [ActorPose]> {
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        if !playing || self.scene != Some(scene) {
            self.held.clear();
        }
        let missing = |id: &ActorId| !poses.iter().any(|p| p.id == *id);
        let mut wanted: Vec<ActorId> = Vec::new();
        if playing && self.held.iter().any(|h| missing(&h.id)) {
            let fresh = collect(
                state,
                state
                    .battle
                    .entries()
                    .iter()
                    .filter(|e| self.seen.is_some_and(|s| e.sequence > s))
                    .copied(),
            );
            wanted = self
                .running
                .iter()
                .map(|r| &r.accepted)
                .chain(&fresh)
                .filter(|a| asset_cache::action_motions::presents(a.category))
                .flat_map(|a| a.targets.iter().copied().chain([a.source]))
                .filter(missing)
                .collect();
        }
        self.held
            .retain(|h| missing(&h.id) && wanted.contains(&h.id));
        let out = if self.held.is_empty() {
            std::borrow::Cow::Borrowed(poses)
        } else {
            std::borrow::Cow::Owned(poses.iter().chain(&self.held).cloned().collect())
        };
        if playing {
            self.held.extend(poses.iter().cloned());
        }
        out
    }
    pub fn prepare(&mut self, state: &State, playing: bool, poses: &[ActorPose]) -> bool {
        let poses = self.with_held(state, playing, poses);
        let poses = &*poses;
        self.synchronize(state, playing, poses);
        self.covers_result()
    }
    pub(super) fn covers_result(&self) -> bool {
        self.running.iter().any(|r| {
            r.cast.is_none()
                && (r.fire.is_some() || r.tracks.iter().any(|t| !t.schedule.launches().is_empty()))
        })
    }
    pub fn hold_count(&self, id: ActorId, generation: u64) -> u32 {
        self.lives
            .iter()
            .find(|l| l.id == id && l.base == generation)
            .map_or(0, |l| self.hold_book.state(l.handle).count)
    }
    #[cfg(test)]
    pub(crate) fn take_native_reactions(&mut self, now: u64) -> Vec<NativeReactionEvent> {
        self.take_reactions(now, None)
    }
    /// re708: field play's reactions. A recipient with no native predicates
    /// takes the field policy (not state-backed: full strength, never
    /// suppressed, excluded or alternate; the host has no status code or
    /// effectB), and `front` gives the recipient's facing dot toward the
    /// other actor for the automatic front/back choice.
    pub(crate) fn take_field_reactions(
        &mut self,
        now: u64,
        front: &dyn Fn(ActorId, ActorId) -> Option<f32>,
    ) -> Vec<NativeReactionEvent> {
        self.take_reactions(now, Some(front))
    }
    fn take_reactions(
        &mut self,
        now: u64,
        field: Option<&dyn Fn(ActorId, ActorId) -> Option<f32>>,
    ) -> Vec<NativeReactionEvent> {
        for running in &mut self.running {
            advance_reactions(
                running,
                now.saturating_sub(running.accepted.tick),
                &self.lives,
                &mut self.reaction_requests,
            );
        }
        let mut out = Vec::new();
        for (instance, mut request) in self.reaction_requests.drain(..) {
            let Some(running) = self.running.iter().find(|r| r.instance == instance) else {
                continue;
            };
            let Some(life) = self
                .lives
                .iter()
                .find(|l| Some(l.handle) == request.recipient_life)
            else {
                continue;
            };
            let started = running.accepted.tick.saturating_add(u64::from(request.at));
            // The scheduled request's actor field was a pre-evaluation
            // snapshot, not evidence of current recipient predicates.
            request.actor = life.reaction_state;
            if authored_stone_target(&running.accepted, life.id) {
                if !life.authored_stone_ordinary {
                    log::debug!(
                        "authored Stone reaction declined: recipient left supported ordinary presentation"
                    );
                    continue;
                }
                // Eligibility is a live, allocation-bound authored contract:
                // a target moving at impact may be stationary at this dispatch.
                // Preserve received predicates, especially any native veto.
                request.actor.get_or_insert(vm::ReactionActor {
                    state_backed: true,
                    suppressed: false,
                    excluded: false,
                    alternate: false,
                });
            }
            if self.hold_book.state(life.handle).control_count != 0
                || life.external_control_holds.is_some_and(|count| count != 0)
            {
                log::debug!(
                    "owned reaction vetoed by actual generation-scoped59 control task/model controller"
                );
                continue;
            }
            let mut facing = None;
            if let Some(front) = field {
                request.actor.get_or_insert(vm::ReactionActor {
                    state_backed: false,
                    suppressed: false,
                    excluded: false,
                    alternate: false,
                });
                let other = self
                    .lives
                    .iter()
                    .find(|l| Some(l.handle) == request.other_life)
                    .map_or(running.accepted.source, |l| l.id);
                facing = front(life.id, other);
            }
            match request.resolve(facing) {
                Ok(Some(request)) => out.push(NativeReactionEvent {
                    recipient: life.id,
                    generation: life.base,
                    started,
                    request,
                }),
                Ok(None) => {}
                Err(error) => log::debug!("owned native target reaction unresolved: {error}"),
            }
        }
        out.sort_by_key(|event| event.started);
        out
    }
    /// re714: the op 0x05 body clips of the running actions due by `now`,
    /// for the actors still alive in their generation (a reconstructed or
    /// restored run hands out none: its past clips are not replayed).
    pub(crate) fn take_motions(&mut self, now: u64) -> Vec<MotionEvent> {
        let mut out = Vec::new();
        for running in &mut self.running {
            let age = now.saturating_sub(running.accepted.tick);
            while let Some(request) = running
                .motions
                .get(running.next_motion)
                .filter(|m| u64::from(m.at) <= age)
            {
                running.next_motion += 1;
                if running.mute_initial_audio {
                    continue;
                }
                let Some(life) = self
                    .lives
                    .iter()
                    .find(|l| l.handle.entity == request.actor && Some(l.handle) == request.life)
                else {
                    continue;
                };
                if out.len() < 256 {
                    out.push(MotionEvent {
                        actor: life.id,
                        generation: life.base,
                        started: running.accepted.tick.saturating_add(u64::from(request.at)),
                        file: self.cache.entries[running.entry].motion_file(life.race),
                        request: *request,
                    });
                }
            }
        }
        out.sort_by_key(|event| event.started);
        out
    }
    /// The op 0x5E knockbacks of the running actions due by `now`, between
    /// actors still alive in their generation (a reconstructed run hands
    /// out none). The action form takes the action's knockback level: a
    /// monster TP move's is the one LandSandBoat gives the move
    /// (`world_core::monster_skills::knockback_of_animation`); every other
    /// action's is 0 (the host gives none), so only the explicit form
    /// pushes.
    pub(crate) fn take_knockbacks(&mut self, now: u64) -> Vec<KnockbackEvent> {
        use asset_cache::action_effects::knockback::Push;
        let mut out = Vec::new();
        for running in &mut self.running {
            let age = now.saturating_sub(running.accepted.tick);
            while let Some(request) = running
                .knockbacks
                .get(running.next_knockback)
                .filter(|k| u64::from(k.at) <= age)
            {
                running.next_knockback += 1;
                if running.mute_initial_audio {
                    continue;
                }
                let life = |entity, handle| {
                    self.lives
                        .iter()
                        .find(|l| l.handle.entity == entity && Some(l.handle) == handle)
                        .map(|l| l.id)
                };
                let (Some(source), Some(target)) = (
                    life(request.source, request.source_life),
                    life(request.target, request.target_life),
                ) else {
                    continue;
                };
                let level = if running.accepted.category == world_core::monster_skills::CATEGORY {
                    world_core::monster_skills::knockback_of_animation(running.accepted.action)
                } else {
                    0
                };
                let Some(push) = request.push.or_else(|| Push::level(level)) else {
                    continue;
                };
                if out.len() < 256 {
                    out.push(KnockbackEvent {
                        source,
                        target,
                        started: running.accepted.tick.saturating_add(u64::from(request.at)),
                        push,
                        pull: request.pull,
                    });
                }
            }
        }
        out.sort_by_key(|event| event.started);
        out
    }
    pub(crate) fn take_authored_weapon_events(&mut self, now: u64) -> Vec<AuthoredWeaponEvent> {
        let mut ready = Vec::new();
        for r in &mut self.running {
            let white = r.accepted.source == ActorId::Player
                && ((r.cast.is_some()
                    && r.accepted.category == CAST_CATEGORY
                    && r.accepted.action == CastFamily::White as u16)
                    || (r.cast.is_none()
                        && r.accepted.category == 4
                        && CastFamily::spell(r.accepted.action) == Some(CastFamily::White)
                        && r.release_hook == Some(CastFamily::White.routines()[2])));
            if !white {
                continue;
            }
            while let Some(request) = r.visibility.get(r.next_visibility).copied() {
                let Some(at) = r.accepted.tick.checked_add(u64::from(request.at)) else {
                    log::warn!(
                        "authored weapon75 event has invalid host time; retired unsupported"
                    );
                    r.next_visibility += 1;
                    continue;
                };
                if at > now {
                    break;
                }
                r.next_visibility += 1;
                let life = self.lives.iter().find(|l| {
                    l.id == ActorId::Player
                        && Some(l.handle) == r.source_life
                        && request.source_life == Some(l.handle)
                        && request.source == l.handle.entity
                });
                if !r.visibility_live || at != now || life.is_none() {
                    log::warn!(
                        "authored weapon75 event lacks same-tick live source history; retired unsupported"
                    );
                    continue;
                }
                let life = life.unwrap();
                let mut request = request;
                // Playback has its own generation; the scheduler's distinct
                // handle has just been resolved through the current Life.
                request.source_life = Some(holds::ActorHandle {
                    entity: life.handle.entity,
                    generation: life.base,
                });
                ready.push((
                    at,
                    r.instance,
                    r.next_visibility,
                    AuthoredWeaponEvent {
                        request,
                        generation: life.base,
                    },
                ));
            }
        }
        ready.sort_by_key(|(at, instance, order, _)| (*at, *instance, *order));
        ready.into_iter().map(|(_, _, _, event)| event).collect()
    }
    pub(super) fn reconcile_lives(&mut self, poses: &[ActorPose]) {
        for life in self
            .lives
            .iter()
            .filter(|l| !poses.iter().any(|p| p.id == l.id && p.generation == l.base))
        {
            self.fire_colors.retire_actor(life.handle);
        }
        self.lives
            .retain(|l| poses.iter().any(|p| p.id == l.id && p.generation == l.base));
        for pose in poses {
            if let Some(life) = self
                .lives
                .iter_mut()
                .find(|l| l.id == pose.id && l.base == pose.generation)
            {
                life.external_control_holds = pose.reaction_control_holds;
                life.authored_stone_ordinary = pose.authored_stone_ordinary;
                life.reaction_state = pose.reaction_state;
                life.race = pose.race;
            } else {
                self.lives.push(Life {
                    authored_stone_ordinary: pose.authored_stone_ordinary,
                    reaction_state: pose.reaction_state,
                    id: pose.id,
                    race: pose.race,
                    base: pose.generation,
                    external_control_holds: pose.reaction_control_holds,
                    handle: holds::ActorHandle {
                        entity: actor_context(pose.id).entity,
                        generation: super::fresh_actor_generation(),
                    },
                });
            }
        }
    }
    fn actor_context(&self, id: ActorId) -> vm::Actor {
        let mut actor = actor_context(id);
        if let Some(life) = self.lives.iter().find(|l| l.id == id) {
            actor.state = Some(life.handle);
            actor.reaction = life.reaction_state;
        }
        actor
    }
    fn actor_context_for_asset(
        &self,
        id: ActorId,
        entry: &asset_cache::action_effects::Entry,
        poses: &[ActorPose],
    ) -> vm::Actor {
        let mut actor = self.actor_context(id);
        if let Some(pose) = poses
            .iter()
            .find(|p| p.id == id && p.race == entry.key.race)
        {
            let mut resources = Vec::new();
            if let Some(model) = pose.head_model.filter(|m| {
                entry
                    .actor_resources
                    .as_ref()
                    .is_some_and(|r| usize::from(*m) < r.heads.len())
            }) {
                resources.push(3 + u16::from(model));
            }
            resources.extend([1, u16::MAX]);
            let class = match pose.ranged {
                asset_cache::action_effects::RangedEquipment::Unknown => None,
                asset_cache::action_effects::RangedEquipment::Empty => {
                    entry.actor_resources.as_ref().map(|r| r.empty_ranged_class)
                }
                asset_cache::action_effects::RangedEquipment::Class(class) => Some(class),
            };
            actor.invocation = Some(vm::Invocation {
                resources,
                ranged_class: class,
                // Engine presentation policy: this offline host has no native
                // selection-suppression flag. Do not infer a gameplay meaning.
                selection_suppressed: Some(false),
            });
        }
        actor
    }
    fn scheduler_context(
        &self,
        accepted: &Accepted,
        asset: &asset_cache::action_effects::Entry,
        poses: &[ActorPose],
    ) -> vm::Context {
        vm::Context {
            category: if accepted.category == CAST_CATEGORY {
                8
            } else {
                u32::from(accepted.category)
            },
            header: [0; 4],
            source: self.actor_context_for_asset(accepted.source, asset, poses),
            targets: accepted
                .targets
                .iter()
                .enumerate()
                .map(|(n, id)| {
                    let mut variables = accepted.variables.get(n).cloned().unwrap_or_default();
                    variables.insert(0x2a, vm::Value::Signed(i32::from(asset.animation)));
                    vm::Target {
                        actor: poses.iter().find(|p| p.id == *id).map_or_else(
                            || self.actor_context_for_asset(*id, asset, poses),
                            |pose| {
                                authored_stone_actor(
                                    self.actor_context_for_asset(*id, asset, poses),
                                    accepted,
                                    pose,
                                )
                            },
                        ),
                        variables,
                    }
                })
                .collect(),
            enabled_content: 1,
            seed: accepted.tick
                ^ (u64::from(accepted.action) << 16)
                ^ u64::from(actor_context(accepted.source).entity),
            skip_unpresented_2c: true,
            ..Default::default()
        }
    }
    /// Re-evaluate the exact selected self-cast program using the same
    /// accepted-context builder as live playback. This only supplies cue
    /// partitions for a candidate; it does not bind or publish an owner.
    pub(super) fn white_cast_candidate_cues(
        &self,
        start: u64,
        poses: &[ActorPose],
    ) -> Result<(Vec<u16>, Vec<u16>), String> {
        let (_, evaluation) = self.white_cast_candidate_program(start, poses)?;
        Ok((
            evaluation.sounds.iter().map(|s| s.at).collect(),
            evaluation.reactions.iter().map(|r| r.at).collect(),
        ))
    }
    pub(super) fn white_cast_candidate_program(
        &self,
        start: u64,
        poses: &[ActorPose],
    ) -> Result<(usize, vm::Evaluation), String> {
        let mut matches = poses
            .iter()
            .filter(|p| p.id == ActorId::Player && p.race != 0);
        let pose = matches.next().ok_or("cast source pose missing")?;
        if matches.next().is_some()
            || !self
                .lives
                .iter()
                .any(|life| life.id == ActorId::Player && life.base == pose.generation)
        {
            return Err("cast source pose is ambiguous or has no current life".into());
        }
        let key = Key {
            category: CAST_CATEGORY,
            action: CastFamily::White as u16,
            race: pose.race,
        };
        let index = self
            .cache
            .entries
            .binary_search_by_key(&key, |e| e.key)
            .map_err(|_| "selected White cast cache entry missing")?;
        let entry = &self.cache.entries[index];
        let program = entry
            .program
            .as_ref()
            .ok_or("selected White cast has no structured program")?;
        let accepted = Accepted {
            category: CAST_CATEGORY,
            action: CastFamily::White as u16,
            source: ActorId::Player,
            targets: vec![ActorId::Player],
            variables: vec![BTreeMap::new()],
            presentations: vec![None],
            tick: start,
        };
        let evaluation = program.evaluate(
            &self.scheduler_context(&accepted, entry, poses),
            entry.window,
        );
        // The clean cast-start and action-consumer specs identify hwmg's75
        // operations as independent weapon-visibility consumers, not VM guards,
        // particle/sound cues or scheduler branches. They remain unsupported
        // for restoration; this exception validates cue timing only.
        const VISIBILITY_PENDING: &str = "independent actor control/visibility consumer op75 remains pending; scheduler timeline continues";
        if evaluation
            .diagnostics
            .iter()
            .any(|d| d != VISIBILITY_PENDING)
        {
            return Err(format!(
                "selected White cast evaluation diagnostics: {:?}",
                evaluation.diagnostics
            ));
        }
        if evaluation.sounds.len() > 4096
            || evaluation.reactions.len() > 4096
            || evaluation.tracks.len() > 256
        {
            return Err("selected White cast evaluation is incomplete or exceeds bounds".into());
        }
        Ok((index, evaluation))
    }
    pub(super) fn candidate_cache(&self) -> &Cache {
        &self.cache
    }
    fn rebuild_holds(&mut self, now: u64) {
        // Reconstruct the bounded live action window. This handles late feed
        // receipts and cold loads without advancing twice on a paused redraw.
        let mut book = holds::Book::default();
        book.reconcile_actors(self.lives.iter().map(|l| l.handle));
        let mut events = Vec::new();
        for r in &self.running {
            book.register_instance(r.instance);
            for (order, event) in r.holds.iter().enumerate() {
                let at = r.accepted.tick.saturating_add(u64::from(event.at));
                if at <= now {
                    events.push((at, r.instance, order, *event));
                }
            }
        }
        events.sort_by_key(|(at, instance, order, _)| (*at, *instance, *order));
        let mut clock = events.first().map_or(now, |e| e.0);
        for (at, instance, _, event) in events {
            if at > clock {
                let _ = book.advance((at - clock) as f32);
                clock = at;
            }
            book.apply(instance, event);
        }
        if now > clock {
            let _ = book.advance((now - clock) as f32);
        }
        self.hold_book = book;
    }
    /// Whether a live run other than `except` (by `source`, or by any source
    /// with `any_source`) launched generator `name` in its ordered commands:
    /// FROM work a 3F here could also select but cannot reach, since each run
    /// and track simulates separately.
    fn other_run_launched(
        &self,
        except: Option<u64>,
        source: ActorId,
        name: [u8; 4],
        any_source: bool,
    ) -> bool {
        self.running
            .iter()
            .filter(|r| Some(r.instance) != except && (any_source || r.accepted.source == source))
            .any(|r| {
                let generators = self.cache.entries[r.entry].particles.generators();
                r.tracks
                    .iter()
                    .flat_map(|t| t.commands.iter().flatten())
                    .any(|c| match c.op {
                        px::ActionOp::Launch { generator, .. } => generators
                            .get(usize::from(generator))
                            .is_some_and(|g| g.name() == name),
                        _ => false,
                    })
            })
    }
    /// The census so far of 3F transitions gameplay programs met.
    #[cfg(test)]
    pub(crate) fn transfer_census(&self) -> TransferCensus {
        self.transfers
    }
    fn record_transfers(&mut self, census: TransferCensus) {
        if census == TransferCensus::default() {
            return;
        }
        self.transfers.add(census);
        let total = self.transfers;
        log::debug!(
            "owned 3F census: applied {} (partial {}), empty {}, unsupported {}",
            total.applied,
            total.partial,
            total.empty,
            total.unsupported
        );
    }
    /// How long after the host's tick the routine of `e`'s action (a spell, a
    /// weapon skill, a monster's move) reaches its first result step.
    pub(super) fn result_delay(
        &self,
        state: &State,
        e: &Entry,
        poses: &[ActorPose],
    ) -> Option<u16> {
        let accepted = result(state, e)?;
        let race = poses.iter().find(|p| p.id == accepted.source)?.race;
        let asset = &self.cache.entries[self.entry_of(&accepted, race)?];
        let context = self.scheduler_context(&accepted, asset, poses);
        let calls = asset
            .program
            .as_ref()?
            .evaluate(&context, asset.window)
            .calls;
        calls
            .iter()
            .filter(|c| RESULT_ROUTINES.contains(&c.name))
            .map(|c| c.at)
            .min()
    }
    /// The baked entry of an action for a user of `race` (0: not a player
    /// race). An effect every race shares may be kept once, for race 1.
    fn entry_of(&self, accepted: &Accepted, race: u8) -> Option<usize> {
        // A spell's entry is keyed by its effect, which spells can share.
        let action = match accepted.category {
            SPELL_CATEGORY => world_core::spell_groups::animation(accepted.action)?,
            _ => accepted.action,
        };
        let of = |race| {
            let key = Key {
                category: accepted.category,
                action,
                race,
            };
            self.cache
                .entries
                .binary_search_by_key(&key, |e| e.key)
                .ok()
        };
        of(race.max(1)).or_else(|| {
            asset_cache::action_effects::shared_by_races(accepted.category)
                .then(|| of(1))
                .flatten()
        })
    }
    fn add(&mut self, accepted: Accepted, poses: &[ActorPose]) {
        self.add_mode(accepted, poses, false)
    }
    fn add_mode(&mut self, accepted: Accepted, poses: &[ActorPose], reconstruct: bool) {
        if self.running.iter().any(|r| r.accepted == accepted) {
            return;
        }
        let Some(source) = poses.iter().find(|p| p.id == accepted.source) else {
            return;
        };
        let Some(entry) = self.entry_of(&accepted, source.race) else {
            return;
        };
        let asset = &self.cache.entries[entry];
        // The Fire checkpoint's own owner (an opt-in, for its tests); without
        // it Fire plays as every other spell.
        let fire_requested = self.fire_normal_visible
            && accepted.category == 4
            && accepted.action == Spell::Fire as u16;
        if fire_requested && (reconstruct || !asset.has_fire_provenance()) {
            // Past proxy captures and moving emitters cannot be recovered from
            // a saved recast plus the latest body pose. Keep the ordinary cue.
            return;
        }
        for (target, presentation) in accepted.targets.iter().zip(&accepted.presentations) {
            if let Some(field) = presentation.and_then(|p| p.effect_b) {
                log::debug!(
                    "accepted target{target:?} full effectB={} provenance={:?}; no renderer-derived intensity",
                    field.value(),
                    field.origin()
                );
            }
        }
        let mut tracks = Vec::new();
        let mut hold_events = Vec::new();
        let mut sounds = Vec::new();
        let mut release_hook = None;
        let mut reactions = Vec::new();
        let mut motions = Vec::new();
        let mut visibility = Vec::new();
        let mut knockbacks = Vec::new();
        let mut trails = Vec::new();
        let mut fire = None;
        let mut census = TransferCensus::default();
        if let Some(program) = &asset.program {
            // Base content enabled by explicit offline policy; expansion
            // permissions stay disabled until a corresponding host join.
            let context = self.scheduler_context(&accepted, asset, poses);
            let evaluated = if fire_requested {
                program.evaluate_operations(&context, asset.window)
            } else {
                program.evaluate(&context, asset.window)
            };
            if fire_requested {
                match fire::Action::new(asset, evaluated.operations.clone(), context.seed) {
                    Ok(action) => fire = Some(action),
                    Err(error) => {
                        log::warn!("owned Fire unavailable: {error}");
                        return;
                    }
                }
            }
            release_hook = evaluated.calls.iter().map(|c| c.name).find(|name| {
                CastFamily::ALL
                    .iter()
                    .any(|family| family.routines()[2] == *name)
            });
            reactions = evaluated.reactions;
            if asset_cache::action_motions::presents(accepted.category) {
                motions = evaluated.motions;
                motions.sort_by_key(|m| m.at);
                asset_cache::action_motions::loop_until_next(&mut motions);
            }
            visibility = evaluated.visibility;
            knockbacks = evaluated.knockbacks;
            knockbacks.sort_by_key(|k| k.at);
            hold_events = evaluated.holds;
            sounds = evaluated.sounds;
            // ENGINE: the weapon trail of a dance or an effusion kept once is
            // drawn over race 1's body; another race goes without it.
            let own = !matches!(
                accepted.category,
                world_core::ability_effects::DANCE_CATEGORY
                    | world_core::ability_effects::WARD_CATEGORY
            ) || source.race.max(1) == asset.key.race;
            if own {
                trails = super::trail::Trail::all(asset, &evaluated.trails);
            }
            for diagnostic in evaluated.diagnostics {
                log::warn!(
                    "owned action {}:{}: {diagnostic}",
                    accepted.category,
                    accepted.action
                );
            }
            // The owned track simulating each evaluated track. A Fire run
            // presents through its own operations, so it owns none.
            let mut simulated = 0;
            let owned_tracks: Vec<Option<usize>> = evaluated
                .tracks
                .iter()
                .map(|t| {
                    (!fire_requested && t.target < accepted.targets.len()).then(|| {
                        simulated += 1;
                        simulated - 1
                    })
                })
                .collect();
            let generators = asset.particles.generators();
            let (mut routed, routed_census) = route_transitions(
                &evaluated.transitions,
                &evaluated.tracks,
                &owned_tracks,
                simulated,
                |g| {
                    generators
                        .get(usize::from(g))
                        .map(|g| (g.name(), g.transfer_branch()))
                },
                |name, any| self.other_run_launched(None, accepted.source, name, any),
                |from, to| transfer_refusal(generators, from, to),
                0,
                asset.window,
            );
            census = routed_census;
            for (n, track) in evaluated.tracks.into_iter().enumerate() {
                if fire_requested {
                    continue;
                }
                if let Some(target) = accepted.targets.get(track.target) {
                    let audio_id = tracks.len();
                    // re708: hits land on the special points 0x31/0x32 (the
                    // chest-ring point facing the other actor).
                    let mut simulation = px::Simulation::new(context.seed ^ ((n as u64) << 32));
                    simulation.set_hit_points(true);
                    tracks.push(Track {
                        audio_id,
                        flags: u8::from(track.swapped),
                        target: *target,
                        schedule: track.schedule,
                        simulation,
                        pool: Default::default(),
                        draws: Vec::new(),
                        life: self.actor_context(*target).state,
                        commands: Some(track.commands),
                        transfers: std::mem::take(&mut routed[audio_id]),
                        mute_initial_audio: reconstruct,
                        last_source: None,
                        cancelled_roots: None,
                        failed: false,
                    });
                }
            }
        } else {
            for (i, (flags, schedule)) in asset.tracks.iter().enumerate() {
                let targets: &[ActorId] = if flags & 2 != 0 {
                    &accepted.targets
                } else {
                    accepted.targets.get(..1).unwrap_or(&[])
                };
                for target in targets {
                    let audio_id = tracks.len();
                    tracks.push(Track {
                        audio_id,
                        flags: *flags,
                        target: *target,
                        schedule: schedule.clone(),
                        simulation: px::Simulation::new(
                            accepted.tick ^ u64::from(accepted.action) ^ ((i as u64) << 32),
                        ),
                        pool: Default::default(),
                        draws: Vec::new(),
                        life: self.actor_context(*target).state,
                        commands: None,
                        transfers: Vec::new(),
                        mute_initial_audio: reconstruct,
                        last_source: None,
                        cancelled_roots: None,
                        failed: false,
                    });
                }
            }
        }
        self.record_transfers(census);
        if self.running.len() == 32 {
            self.running.remove(0);
        }
        let source_life = self.actor_context(accepted.source).state;
        self.running.push(Running {
            fire,
            host_fire_action: None,
            cast: None,
            release_hook,
            accepted,
            entry,
            tracks,
            instance: self.next_instance,
            holds: hold_events,
            sounds,
            reactions,
            next_reaction: 0,
            motions,
            next_motion: 0,
            visibility,
            next_visibility: 0,
            knockbacks,
            next_knockback: 0,
            visibility_live: !reconstruct,
            next_sound: 0,
            mute_initial_audio: reconstruct,
            source_life,
            trails,
        });
        self.next_instance = self.next_instance.wrapping_add(1).max(1);
    }
    fn persisted_release(state: &State) -> Option<Accepted> {
        use world_core::real_magic::Event;
        if !matches!(state.real_magic.event(), Event::Healed | Event::Hit)
            || state.real_magic.cast().is_some()
        {
            return None;
        }
        let spell = state.real_magic.spell()?;
        let def = state.real_magic.definition(spell);
        let remaining = state.real_magic.remaining(spell);
        let post = def.recast_ticks.checked_sub(def.casting_ticks)?;
        // Once the recast has expired, the record no longer proves when this
        // result happened. Do not invent a fresh start on a cold Continue.
        if remaining == 0 || remaining > post {
            return None;
        }
        let age = u64::from(post - remaining);
        let target = if state.real_magic.event() == Event::Healed || spell.friendly() {
            member(state.real_magic.friend())
        } else {
            ActorId::Npc(state.real_magic.target()?.npc_id())
        };
        Some(Accepted {
            category: 4,
            action: spell as u16,
            source: ActorId::Player,
            targets: vec![target],
            variables: vec![BTreeMap::new()],
            presentations: vec![None],
            tick: state.clock.ticks().checked_sub(age)?,
        })
    }
    fn synchronize_casts(&mut self, state: &State, poses: &[ActorPose], reconstruct: bool) {
        let mut active = casting(state, poses);
        active.extend(self.other.map(|o| o.view));
        for view in &active {
            if self
                .running
                .iter()
                .any(|r| r.cast.as_ref().is_some_and(|c| c.view == *view))
            {
                continue;
            }
            let Some(family) = CastFamily::spell(view.spell) else {
                continue;
            };
            let Some(pose) = poses.iter().find(|p| p.id == view.source && p.race != 0) else {
                continue;
            };
            let key = Key {
                category: CAST_CATEGORY,
                action: family as u16,
                race: pose.race,
            };
            if self.cache.entry(key).is_none() {
                continue;
            }
            let accepted = Accepted {
                category: CAST_CATEGORY,
                action: family as u16,
                source: view.source,
                targets: vec![view.source],
                variables: vec![BTreeMap::new()],
                presentations: vec![None],
                tick: view.start,
            };
            self.add_mode(
                accepted.clone(),
                poses,
                reconstruct || self.last_tick.is_none_or(|last| view.start < last),
            );
            if let Some(r) = self.running.iter_mut().find(|r| r.accepted == accepted) {
                r.cast = Some(CastOwner {
                    view: *view,
                    ended: false,
                });
                if !reconstruct
                    && self.fire_normal_visible
                    && view.source == ActorId::Player
                    && view.spell == Spell::Fire as u16
                {
                    if let Ok(Some(receipt)) = fire::bridge::host_receipt(state) {
                        let starts = state
                            .battle
                            .entries()
                            .iter()
                            .filter(|entry| {
                                entry.tick == receipt.paid_tick
                                    && matches!(
                                        entry.kind,
                                        Kind::Casting(Source::Real(Spell::Fire))
                                    )
                            })
                            .count();
                        if starts == 1
                            && receipt.paid_tick == view.start
                            && matches!(receipt.phase, world_core::fire_witness::Phase::Casting)
                        {
                            r.host_fire_action = Some(receipt.action);
                        }
                    }
                }
            }
        }
        // Cold successful release: saved recast proves both release age and
        // nominal start. No historical one-shot is replayed during reconstruction.
        if reconstruct {
            if let Some(result) = Self::persisted_release(state) {
                let spell = Spell::decode(result.action).ok();
                if let Some((spell, family, pose)) = spell.and_then(|s| {
                    Some((
                        s,
                        CastFamily::spell(s as u16)?,
                        poses
                            .iter()
                            .find(|p| p.id == ActorId::Player && p.race != 0)?,
                    ))
                }) {
                    if self
                        .cache
                        .entry(Key {
                            category: CAST_CATEGORY,
                            action: family as u16,
                            race: pose.race,
                        })
                        .is_some()
                    {
                        if let Some(start) = result.tick.checked_sub(u64::from(
                            state.real_magic.definition(spell).casting_ticks,
                        )) {
                            let view = Casting {
                                source: ActorId::Player,
                                spell: spell as u16,
                                start,
                            };
                            let accepted = Accepted {
                                category: CAST_CATEGORY,
                                action: family as u16,
                                source: view.source,
                                targets: vec![view.source],
                                variables: vec![BTreeMap::new()],
                                presentations: vec![None],
                                tick: start,
                            };
                            self.add_mode(accepted.clone(), poses, true);
                            if let Some(r) =
                                self.running.iter_mut().find(|r| r.accepted == accepted)
                            {
                                r.cast = Some(CastOwner { view, ended: false });
                            }
                        }
                    }
                }
            }
        }
        let finishes: Vec<_> = self
            .running
            .iter()
            .enumerate()
            .filter_map(|(index, r)| {
                let owner = r.cast.as_ref()?;
                if owner.ended || active.contains(&owner.view) {
                    return None;
                }
                let family = CastFamily::spell(owner.view.spell)?;
                let result = self
                    .running
                    .iter()
                    .filter(|a| {
                        a.cast.is_none()
                            && a.accepted.category == 4
                            && a.accepted.action == owner.view.spell
                            && a.accepted.source == owner.view.source
                            && a.accepted.tick >= owner.view.start
                    })
                    .max_by_key(|a| a.accepted.tick);
                let persisted = (owner.view.source == ActorId::Player)
                    .then(|| Self::persisted_release(state))
                    .flatten()
                    .filter(|a| a.action == owner.view.spell && a.tick >= owner.view.start);
                let at = result
                    .map(|a| a.accepted.tick)
                    .or_else(|| persisted.as_ref().map(|a| a.tick));
                Some((
                    index,
                    at.map(|tick| {
                        (
                            tick.saturating_sub(owner.view.start).min(3599) as u16,
                            result.is_none_or(|a| a.release_hook != Some(family.routines()[2])),
                        )
                    }),
                ))
            })
            .collect();
        for (index, completion) in finishes {
            if let Some((at, release)) = completion {
                self.finish_cast(index, at, release, poses);
            } else {
                self.cancel_cast(index);
            }
        }
    }
    fn cancel_cast(&mut self, index: usize) {
        let r = &mut self.running[index];
        if let Some(owner) = &mut r.cast {
            owner.ended = true;
        }
        // Explicit interruption adaptation: hard cleanup this one cast owner,
        // preserve voice total-life fades, never dispatch successful release.
        for track in &mut r.tracks {
            track.cancelled_roots = Some(fire::bridge::track_roots(track));
            track.commands = Some(Vec::new());
            track.transfers.clear();
            track.schedule = Default::default();
            for generator in 0..self.cache.entries[r.entry].particles.generators().len() {
                track.simulation.cleanup_generator(generator, true);
            }
            for event in track.simulation.drain_sound_events() {
                if let px::SoundEvent::Stop {
                    particle, total, ..
                } = event
                {
                    self.voices
                        .stop((r.instance, track.audio_id, particle), total);
                }
            }
        }
        r.sounds.truncate(r.next_sound);
        r.reactions.truncate(r.next_reaction);
        r.visibility.truncate(r.next_visibility);
    }
    fn finish_cast(&mut self, index: usize, at: u16, release: bool, poses: &[ActorPose]) {
        let r = &self.running[index];
        let asset = &self.cache.entries[r.entry];
        let Some(hooks) = asset.cast else {
            return;
        };
        let mut program = asset.program.clone().expect("validated cast program");
        program.entry = if release { hooks.release } else { hooks.stop };
        let context = vm::Context {
            category: 8,
            source: self.actor_context_for_asset(r.accepted.source, asset, poses),
            targets: vec![vm::Target {
                actor: self.actor_context_for_asset(r.accepted.source, asset, poses),
                variables: BTreeMap::new(),
            }],
            enabled_content: 1,
            seed: r.accepted.tick
                ^ (u64::from(r.accepted.action) << 16)
                ^ u64::from(actor_context(r.accepted.source).entity),
            ..Default::default()
        };
        let finish = program.evaluate(&context, asset.window);
        for diagnostic in &finish.diagnostics {
            log::debug!("owned cast finish: {diagnostic}");
        }
        let finish_reactions = finish.reactions.clone();
        let finish_visibility = finish.visibility.clone();
        let finish_transitions = finish.transitions.clone();
        let finish_tracks = finish.tracks.clone();
        let generators = asset.particles.generators();
        let name = |g: u16| generators.get(usize::from(g)).map(|g| g.name());
        // This run's own work launched before the finish. It may sit on the
        // caller track (reachable) or another (not), so it is counted as
        // possibly elsewhere: a conservative census, never a missed transfer.
        let prior: Vec<[u8; 4]> = r
            .tracks
            .iter()
            .flat_map(|t| t.commands.iter().flatten())
            .filter(|c| c.at < at)
            .filter_map(|c| match c.op {
                px::ActionOp::Launch { generator, .. } => name(generator),
                _ => None,
            })
            .collect();
        let r = &mut self.running[index];
        for track in &mut r.tracks {
            track.transfers.retain(|t| t.at < at);
        }
        let mut tracks: Vec<_> = r
            .tracks
            .iter()
            .map(|t| vm::Track {
                swapped: t.flags & 1 != 0,
                target: 0,
                schedule: t.schedule.clone(),
                commands: t.commands.clone().unwrap_or_default(),
            })
            .collect();
        asset_cache::action_effects::casts::splice(
            &mut tracks,
            &mut r.sounds,
            finish,
            at,
            asset.window,
        );
        r.reactions.retain(|r| r.at < at);
        for mut request in finish_reactions {
            if let Some(tick) = request.at.checked_add(at).filter(|t| *t < asset.window) {
                request.at = tick;
                r.reactions.push(request);
            }
        }
        r.reactions.sort_by_key(|r| r.at);
        // Already dispatched immediate writes survive; no destructor reveals
        // them. Undispatched start events cannot be replayed after finishing.
        r.visibility.truncate(r.next_visibility);
        for mut request in finish_visibility {
            if let Some(tick) = request.at.checked_add(at).filter(|t| *t < asset.window) {
                if r.visibility.len() < 1024 {
                    request.at = tick;
                    r.visibility.push(request);
                } else {
                    log::warn!("authored weapon75 release event exceeds bounded capacity");
                }
            }
        }
        for incoming in tracks {
            if let Some(track) = r
                .tracks
                .iter_mut()
                .find(|t| (t.flags & 1 != 0) == incoming.swapped)
            {
                track.commands = Some(incoming.commands);
                track.schedule = incoming.schedule;
            } else {
                let audio_id = r.tracks.len();
                r.tracks.push(Track {
                    audio_id,
                    flags: u8::from(incoming.swapped),
                    target: r.accepted.source,
                    schedule: incoming.schedule,
                    commands: Some(incoming.commands),
                    transfers: Vec::new(),
                    simulation: px::Simulation::new(context.seed ^ ((audio_id as u64) << 32)),
                    pool: Default::default(),
                    draws: Vec::new(),
                    life: r.source_life,
                    mute_initial_audio: r.mute_initial_audio,
                    last_source: None,
                    cancelled_roots: None,
                    failed: false,
                });
            }
        }
        if let Some(owner) = &mut r.cast {
            owner.ended = true;
        }
        // The finish's 3Fs land on the owned track that took its commands.
        let r = &self.running[index];
        let owned_tracks: Vec<Option<usize>> = finish_tracks
            .iter()
            .map(|f| {
                r.tracks
                    .iter()
                    .position(|t| (t.flags & 1 != 0) == f.swapped)
            })
            .collect();
        let (instance, source, count) = (r.instance, r.accepted.source, r.tracks.len());
        let (routed, census) = route_transitions(
            &finish_transitions,
            &finish_tracks,
            &owned_tracks,
            count,
            |g| {
                generators
                    .get(usize::from(g))
                    .map(|g| (g.name(), g.transfer_branch()))
            },
            |name, any| {
                prior.contains(&name) || self.other_run_launched(Some(instance), source, name, any)
            },
            |from, to| transfer_refusal(generators, from, to),
            at,
            asset.window,
        );
        for (track, transfers) in self.running[index].tracks.iter_mut().zip(routed) {
            track.transfers.extend(transfers);
            track.transfers.sort_by_key(|t| t.at);
        }
        self.record_transfers(census);
    }
    fn synchronize(&mut self, state: &State, playing: bool, poses: &[ActorPose]) {
        let now = state.clock.ticks();
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        let newest = state.battle.entries().back().map(|e| e.sequence);
        let reset = (self.seen.is_some() && newest.is_none())
            || self.scene != Some(scene)
            || self.last_tick.is_some_and(|t| now < t)
            || self.seen.zip(newest).is_some_and(|(old, new)| new < old);
        if !playing {
            self.abilities.clear();
            self.reaction_requests.clear();
            self.running.clear();
            self.scene = Some(scene);
            self.seen = newest;
            self.last_tick = Some(now);
            self.lives.clear();
            self.hold_book = Default::default();
            self.fire_tick = None;
            self.fire_published.clear();
            self.fire_colors = Default::default();
            return;
        }
        if reset {
            self.reaction_requests.clear();
            self.running.clear();
            self.scene = Some(scene);
            self.seen = newest;
            self.lives.clear();
            self.fire_tick = None;
            self.fire_published.clear();
            self.fire_colors = Default::default();
            self.reconcile_lives(poses);
            if let Some(accepted) = Self::persisted_release(state) {
                self.add_mode(accepted, poses, true);
            }
        } else {
            self.reconcile_lives(poses);
            let entries: Vec<_> = state
                .battle
                .entries()
                .iter()
                .filter(|e| self.seen.is_none_or(|s| e.sequence > s))
                .copied()
                .collect();
            let binding = fire::bridge::host_receipt(state)
                .ok()
                .flatten()
                .and_then(|receipt| {
                    let expected = fire::bridge::accepted(receipt).ok()?;
                    let matches = entries
                        .iter()
                        .filter(|entry| result(state, entry).as_ref() == Some(&expected))
                        .count();
                    (matches == 1).then_some((receipt.action, expected))
                });
            let actions = collect(state, entries);
            for action in actions {
                let action_binding = binding
                    .as_ref()
                    .filter(|(_, expected)| *expected == action)
                    .map(|(serial, _)| *serial);
                // re717: proof trace of each monster TP move presented.
                let monster =
                    (action.category == world_core::monster_skills::CATEGORY).then_some((
                        action.action,
                        action.source,
                        action.tick,
                        self.running.len(),
                    ));
                self.add(action, poses);
                if let Some((animation, source, tick, before)) = monster {
                    let started = self.running.get(before);
                    log::info!(
                        "owned monster TP move animation {animation} (file {}) from {source:?} at tick {tick}: {}",
                        world_core::monster_skills::effect_file(animation),
                        started.map_or("no baked effect or source pose".to_string(), |r| format!(
                            "{} tracks, {} launches, {} reactions, {} motions",
                            r.tracks.len(),
                            r.tracks.iter().map(|t| t.schedule.launches().len()).sum::<usize>(),
                            r.reactions.len(),
                            r.motions.len()
                        ))
                    );
                }
                if let Some(serial) = action_binding {
                    if let Some(running) = self.running.iter_mut().find(|running| {
                        running.fire.is_some()
                            && binding
                                .as_ref()
                                .is_some_and(|(_, expected)| running.accepted == *expected)
                    }) {
                        running.host_fire_action = Some(serial);
                    }
                }
            }
            self.seen = newest;
            self.follow_other(state, poses);
            for ability in std::mem::take(&mut self.abilities) {
                if !self
                    .cache
                    .entries
                    .iter()
                    .any(|e| e.key.category == ability.category && e.key.action == ability.action)
                {
                    log::info!("job ability client {} has no baked effect", ability.action);
                }
                let (client, before) = (ability.action, self.running.len());
                self.add(ability, poses);
                if let Some(r) = self.running.get(before) {
                    log::info!(
                        "owned job ability {client} started: {} tracks, {} launches, {} reactions",
                        r.tracks.len(),
                        r.tracks
                            .iter()
                            .map(|t| t.schedule.launches().len())
                            .sum::<usize>(),
                        r.reactions.len()
                    );
                }
            }
        }
        self.abilities.clear();
        self.synchronize_casts(state, poses, reset);
        self.last_tick = Some(now);
        self.retire_running(now);
        self.rebuild_holds(now);
    }
    /// Follow the player's cast outside the spell book; one that was
    /// completed without a result of its own in the log (a song on the
    /// party, Geomancy, a summoning, a Blue Magic buff) plays its effect.
    fn follow_other(&mut self, state: &State, poses: &[ActorPose]) {
        let now = state.clock.ticks();
        let cast = (state.health.hp > 0).then(|| state.other_magic()).flatten();
        let (next, done) = OtherCast::follow(self.other, cast, now);
        self.other = next;
        let Some(done) = done else {
            return;
        };
        let told = self.running.iter().any(|r| {
            r.accepted.category == SPELL_CATEGORY
                && r.accepted.action == done.view.spell
                && r.accepted.source == ActorId::Player
                && r.accepted.tick >= done.view.start
        });
        if !told {
            self.add(
                Accepted {
                    category: SPELL_CATEGORY,
                    action: done.view.spell,
                    source: ActorId::Player,
                    targets: vec![done.target],
                    variables: vec![BTreeMap::new()],
                    presentations: vec![None],
                    tick: now,
                },
                poses,
            );
        }
    }
    fn retire_running(&mut self, now: u64) {
        let current_lives = &self.lives;
        self.running.retain_mut(|r| {
            r.tracks.retain(|track| {
                current_lives
                    .iter()
                    .any(|l| l.id == track.target && Some(l.handle) == track.life)
            });
            (r.fire.is_some()
                || !r.sounds.is_empty()
                || !r.tracks.is_empty()
                || !r.trails.is_empty()
                || r.next_motion < r.motions.len()
                || r.holds.iter().any(|e| {
                    matches!(
                        e.kind,
                        holds::Kind::Begin { .. } | holds::Kind::BeginControl { .. }
                    )
                }))
                && now >= r.accepted.tick
                && now - r.accepted.tick < u64::from(self.cache.entries[r.entry].window)
                && current_lives
                    .iter()
                    .any(|l| l.id == r.accepted.source && Some(l.handle) == r.source_life)
        });
    }
    /// Publish the current body palette and service each missing host tick once.
    /// Skipped ticks deliberately retain the previous published palette; a later
    /// pose never backfills an earlier capture. This is an explicit engine order.
    pub fn prepare_fire(&mut self, state: &State, playing: bool, poses: &[ActorPose]) {
        let poses = self.with_held(state, playing, poses);
        let poses = &*poses;
        self.synchronize(state, playing, poses);
        if !playing {
            return;
        }
        let now = state.clock.ticks();
        if self.fire_tick == Some(now) {
            return;
        }
        let published = fire::publish(poses, &self.lives, now);
        let mut start = self.fire_tick.and_then(|t| t.checked_add(1)).unwrap_or(now);
        // With no intervening Fire work, jump the independent color clocks
        // directly. A quiet session must not replay millions of empty ticks.
        let first = self
            .running
            .iter()
            .filter(|r| r.fire.is_some())
            .map(|r| r.accepted.tick)
            .min()
            .unwrap_or(now.saturating_add(1))
            .max(start);
        if first > start {
            let _ = self.fire_colors.advance((first - start) as f32);
            start = first;
        }
        for tick in start..=now {
            let frames = if tick == now {
                &published
            } else {
                &self.fire_published
            };
            for running in &mut self.running {
                if let Some(action) = &mut running.fire {
                    if let Some(age) = tick
                        .checked_sub(running.accepted.tick)
                        .and_then(|age| u16::try_from(age).ok())
                    {
                        if let Err(error) = action.service(
                            age,
                            running.instance,
                            &self.cache.entries[running.entry],
                            frames,
                            &mut self.fire_colors,
                        ) {
                            log::warn!("owned Fire retired: {error}");
                            self.fire_colors.cancel_instance(running.instance);
                            running.fire = None;
                        }
                    }
                }
            }
            // New color drives receive their first eligible service after this
            // tick's ordered action dispatch. Repeated draws never advance them.
            if let Err(error) = self.fire_colors.advance(1.) {
                log::warn!("Fire body color: {error}");
            }
        }
        self.fire_published = published;
        self.fire_tick = Some(now);
    }
    /// The point lights of the running effects' light particles (tracks
    /// and fire clones), in engine world space (the draws' presentation
    /// transform), for dynamic lighting. They are the state of the last
    /// service: read before this frame's service, they are a frame behind
    /// the draws (ENGINE).
    pub fn point_lights(&self, out: &mut viewer::particle_lights::ParticleLights) {
        for running in &self.running {
            let Some(entry) = self.cache.entries.get(running.entry) else {
                continue;
            };
            let generators = entry.particles.generators();
            let clones = running.fire.iter().flat_map(|f| &f.clones);
            let simulations = clones
                .map(|c| &c.simulation)
                .chain(running.tracks.iter().map(|t| &t.simulation));
            for simulation in simulations {
                let lights = simulation.lights();
                out.add(
                    lights
                        .iter()
                        .filter_map(|l| Some((generators.get(l.generator)?.name(), l))),
                    presentation(),
                    renderer::lighting::LightKind::Effect,
                );
            }
        }
    }
    pub fn fire_body_color(
        &self,
        id: ActorId,
        generation: u64,
    ) -> Option<renderer::mesh::actor_color::FireBodyColor> {
        let life = self
            .lives
            .iter()
            .find(|l| l.id == id && l.base == generation)?;
        renderer::mesh::actor_color::FireBodyColor::from_packed(
            self.fire_colors.color(life.handle)?,
        )
        .ok()
    }
    /// Rebuild GPU visuals from already retained CPU state only. Save fences
    /// and the first restored draw must not consume an event, callback or tick.
    pub(super) fn render_frozen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        eye: Vec3,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let mut out = Vec::new();
        for running in &mut self.running {
            let entry = &self.cache.entries[running.entry];
            if let Some(fire) = &mut running.fire {
                for clone in &mut fire.clones {
                    clone.draws = clone.simulation.draws(&entry.particles);
                    for draw in &mut clone.draws {
                        draw.fire_prepared_alpha = draw
                            .fire_stored_alpha
                            .and_then(|stored| px::prepare_fire_alpha(stored, 1., 1., false, true));
                        draw.matrix = presentation() * draw.matrix;
                    }
                    out.extend(clone.pool.update(
                        device,
                        queue,
                        format,
                        entry.particles.visuals(),
                        &clone.draws,
                        eye,
                    )?);
                }
            }
            for track in &mut running.tracks {
                track.draws = track.simulation.draws(&entry.particles);
                for draw in &mut track.draws {
                    if entry.has_fire_provenance() {
                        draw.fire_prepared_alpha = draw
                            .fire_stored_alpha
                            .and_then(|stored| px::prepare_fire_alpha(stored, 1., 1., false, true));
                    }
                    draw.matrix = presentation() * draw.matrix;
                }
                out.extend(track.pool.update(
                    device,
                    queue,
                    format,
                    entry.particles.visuals(),
                    &track.draws,
                    eye,
                )?);
            }
        }
        Ok(out)
    }
    /// Reconcile real worker completions without advancing emitters or
    /// clearing reaction/haptic requests. Caller must redraw and submit a
    /// replacement frame before retrying a paused-host save fence.
    pub(super) fn reconcile_audio_capture(
        &mut self,
        state: &State,
        eye: Vec3,
        audio: &crate::music::Bgm,
    ) -> Result<(), String> {
        let tick = state.clock.ticks();
        if self.fire_tick != Some(tick) || self.last_tick != Some(tick) {
            return Err("audio reconciliation requires the serviced host tick".into());
        }
        self.refresh_audio_callbacks(Some(audio), eye);
        Ok(())
    }
    fn refresh_audio_callbacks(
        &mut self,
        audio: Option<&crate::music::Bgm>,
        eye: Vec3,
    ) -> Vec<(u64, usize)> {
        let owners: Vec<_> = self
            .running
            .iter()
            .flat_map(|r| {
                std::iter::once((r.instance, usize::MAX))
                    .chain(r.tracks.iter().map(move |t| (r.instance, t.audio_id)))
                    .chain(r.fire.iter().flat_map(move |f| {
                        f.clones
                            .iter()
                            .map(move |c| (r.instance, fire::AUDIO_BASE + c.id))
                    }))
            })
            .collect();
        for (instance, track, particle) in self.voices.refresh(audio, eye, &owners) {
            if track >= fire::AUDIO_BASE && track != usize::MAX {
                if let Some(clone) = self
                    .running
                    .iter_mut()
                    .find(|r| r.instance == instance)
                    .and_then(|r| r.fire.as_mut())
                    .and_then(|f| {
                        f.clones
                            .iter_mut()
                            .find(|c| fire::AUDIO_BASE + c.id == track)
                    })
                {
                    clone.simulation.finish_sound_particle(particle);
                }
            }
            if let Some(t) = self
                .running
                .iter_mut()
                .find(|r| r.instance == instance)
                .and_then(|r| r.tracks.iter_mut().find(|t| t.audio_id == track))
            {
                t.simulation.finish_sound_particle(particle);
            }
        }
        owners
    }
    /// Without a camera or day (tests and capture tools).
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &State,
        playing: bool,
        eye: Vec3,
        poses: &[ActorPose],
        audio: Option<&crate::music::Bgm>,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let mut flashes = Vec::new();
        self.update_with_view(
            device,
            queue,
            format,
            state,
            playing,
            eye,
            None,
            &mut flashes,
            poses,
            audio,
        )
    }
    /// [`Self::update`] with the frame's camera and day (`view`, ops_j);
    /// the tracks' update-0x60 screen flashes are added to `flashes`.
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &State,
        playing: bool,
        eye: Vec3,
        view: Option<px::ops_j::PathView>,
        flashes: &mut Vec<px::weather::ScreenFlash>,
        poses: &[ActorPose],
        audio: Option<&crate::music::Bgm>,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        self.prepare_fire(state, playing, poses);
        let poses = self.with_held(state, playing, poses);
        let poses = &*poses;
        let now = state.clock.ticks();
        let to_source = presentation().inverse();
        let owners = self.refresh_audio_callbacks(audio, eye);
        self.reaction_requests.clear();
        self.haptic_requests.clear();
        let mut out = Vec::new();
        for running in &mut self.running {
            let entry = &self.cache.entries[running.entry];
            let Some(source) = poses.iter().find(|p| p.id == running.accepted.source) else {
                continue;
            };
            let age = now.saturating_sub(running.accepted.tick);
            advance_reactions(running, age, &self.lives, &mut self.reaction_requests);
            while let Some(sound) = running
                .sounds
                .get(running.next_sound)
                .filter(|s| u64::from(s.at) <= age)
            {
                let key = (running.instance, usize::MAX, running.next_sound as u32);
                if !running.mute_initial_audio {
                    if let Some(position) = sound_position(sound, &running.accepted, source, poses)
                    {
                        let pcm = entry
                            .sounds
                            .iter()
                            .find(|s| s.wave == sound.wave)
                            .map(|s| s.pcm.as_ref());
                        let started = self.voices.start_owned(
                            running.host_fire_action.is_some(),
                            key,
                            pcm,
                            position,
                            eye,
                            audio,
                            (running.entry, sound.wave),
                        );
                        if world_core::ability_effects::is_ability_key(
                            entry.key.category,
                            entry.key.action,
                        ) {
                            // re711: the job-ability audio trace.
                            log::info!(
                                "owned job ability {} wave {} at tick {now} started={started}",
                                entry.key.action,
                                sound.wave
                            );
                        }
                        if !started {
                            log::debug!("owned direct sound{} unavailable/inaudible", sound.wave);
                        }
                    }
                }
                running.next_sound += 1;
            }
            for (index, sound) in running.sounds[..running.next_sound].iter().enumerate() {
                if let Some(position) = sound_position(sound, &running.accepted, source, poses) {
                    self.voices
                        .position((running.instance, usize::MAX, index as u32), position);
                }
            }
            running.mute_initial_audio = false;
            if let Some(fire) = &mut running.fire {
                for clone in &mut fire.clones {
                    let track = fire::AUDIO_BASE + clone.id;
                    for event in clone.simulation.drain_sound_events() {
                        match event {
                            px::SoundEvent::Start {
                                particle,
                                wave,
                                position,
                                ..
                            } => {
                                let pcm = entry
                                    .sounds
                                    .iter()
                                    .find(|s| s.wave == wave)
                                    .map(|s| s.pcm.as_ref());
                                if !self.voices.start_owned(
                                    running.host_fire_action.is_some(),
                                    (running.instance, track, particle),
                                    pcm,
                                    presentation().transform_point3(Vec3::from(position)),
                                    eye,
                                    audio,
                                    (running.entry, wave),
                                ) {
                                    clone.simulation.finish_sound_particle(particle);
                                }
                            }
                            px::SoundEvent::Stop {
                                particle, total, ..
                            } => self.voices.stop((running.instance, track, particle), total),
                        }
                    }
                    for (particle, position) in clone.simulation.sound_positions() {
                        self.voices.position(
                            (running.instance, track, particle),
                            presentation().transform_point3(Vec3::from(position)),
                        );
                    }
                    // Rebuild only draw transforms; the CPU service has already
                    // advanced once and may be rendered repeatedly while paused.
                    clone.draws = clone.simulation.draws(&entry.particles);
                    for draw in &mut clone.draws {
                        draw.fire_prepared_alpha = draw
                            .fire_stored_alpha
                            .and_then(|stored| px::prepare_fire_alpha(stored, 1., 1., false, true));
                        draw.matrix = presentation() * draw.matrix;
                    }
                    out.extend(clone.pool.update(
                        device,
                        queue,
                        format,
                        entry.particles.visuals(),
                        &clone.draws,
                        eye,
                    )?);
                }
            }
            running.trails.retain(|t| !t.finished());
            for trail in &mut running.trails {
                // Only while the body that swung is still the one drawn.
                let body = poses.iter().find(|p| {
                    actor_context(p.id).entity == trail.actor
                        && self
                            .lives
                            .iter()
                            .any(|l| l.id == p.id && Some(l.handle) == trail.life)
                });
                if let Some(body) = body {
                    trail.advance(entry, age, body.world * presentation());
                    out.extend(trail.draw(device, queue, format)?);
                }
            }
            for track in &mut running.tracks {
                track.draws.clear();
                if track.failed {
                    continue;
                }
                let Some(target) = poses.iter().find(|p| p.id == track.target) else {
                    continue;
                };
                let (source, target) = if track.flags & 1 != 0 {
                    (target, source)
                } else {
                    (source, target)
                };
                let source_pose = px::Pose {
                    world: to_source * source.world * presentation(),
                    bones: &source.bones,
                    size: source.size,
                    light: None,
                    ground: None,
                };
                let target_pose = px::Pose {
                    world: to_source * target.world * presentation(),
                    bones: &target.bones,
                    size: target.size,
                    light: None,
                    ground: None,
                };
                track.simulation.set_actor_scope(Some(px::ActorScope {
                    source: Some(actor_context(source.id).entity),
                    target: Some(actor_context(target.id).entity),
                    local: Some(actor_context(ActorId::Player).entity),
                }));
                // Explicit offline diagnostic policy: collect eligible typed
                // feedback without claiming native configuration or hardware.
                track
                    .simulation
                    .set_feedback_context(Some(px::FeedbackContext {
                        eye: to_source.transform_point3(eye).to_array(),
                        eligible: true,
                    }));
                // The frame's camera and day (ops_j): 0x60 flashes, 0x0A
                // and 2E distances, the day curves.
                let mut step = track.simulation.set_path_view(view);
                let age = (now - running.accepted.tick).min(u64::from(entry.window)) as u32 + 1;
                let before_tick = track.simulation.tick();
                if let Some(commands) = &track.commands {
                    step = step.and_then(|()| {
                        track
                            .simulation
                            .advance_actions_with_transfers_between_points(
                                &entry.particles,
                                commands,
                                &track.transfers,
                                age,
                                &source_pose,
                                &target_pose,
                                points_for_pose(&self.cache, entry.key, &self.root_points, source),
                                points_for_pose(&self.cache, entry.key, &self.root_points, target),
                            )
                            .map(|_| ())
                    });
                } else {
                    track.simulation.advance_to_between_points(
                        &entry.particles,
                        &track.schedule,
                        age,
                        &source_pose,
                        &target_pose,
                        points_for_pose(&self.cache, entry.key, &self.root_points, source),
                        points_for_pose(&self.cache, entry.key, &self.root_points, target),
                    );
                }
                if let Err(error) = step {
                    // Only this effect ends: the others of the frame stay.
                    log::warn!(
                        "owned action {}:{} stopped: {error}",
                        entry.key.category,
                        entry.key.action
                    );
                    track.failed = true;
                    continue;
                }
                if track.simulation.tick() > before_tick {
                    track.last_source = Some(px::cast_checkpoint::SourcePose {
                        world: source_pose.world,
                        bones: source_pose.bones.to_vec(),
                        size: source_pose.size,
                        light: source_pose.light,
                    });
                }
                // The update-0x60 screen flashes of this update.
                flashes.extend_from_slice(track.simulation.screen_flashes());
                let feedback = track.simulation.drain_haptic_requests();
                if !track.mute_initial_audio {
                    for request in feedback {
                        if self.haptic_requests.len() < 4096 {
                            self.haptic_requests.push((running.instance, request));
                        }
                    }
                }
                let sounds = track.simulation.drain_sound_events();
                for event in sounds {
                    match event {
                        px::SoundEvent::Start {
                            particle,
                            wave,
                            position,
                            ..
                        } => {
                            let key = (running.instance, track.audio_id, particle);
                            let pcm = entry
                                .sounds
                                .iter()
                                .find(|s| s.wave == wave)
                                .map(|s| s.pcm.as_ref());
                            let started = !track.mute_initial_audio
                                && self.voices.start_owned(
                                    running.host_fire_action.is_some(),
                                    key,
                                    pcm,
                                    presentation().transform_point3(Vec3::from(position)),
                                    eye,
                                    audio,
                                    (running.entry, wave),
                                );
                            if world_core::ability_effects::is_ability_key(
                                entry.key.category,
                                entry.key.action,
                            ) {
                                // re711: the job-ability audio trace.
                                log::info!(
                                    "owned job ability {} particle wave {wave} at tick {now} started={started}",
                                    entry.key.action
                                );
                            }
                            if !started {
                                track.simulation.finish_sound_particle(particle);
                            }
                        }
                        px::SoundEvent::Stop {
                            particle, total, ..
                        } => self
                            .voices
                            .stop((running.instance, track.audio_id, particle), total),
                    }
                }
                for (particle, position) in track.simulation.sound_positions() {
                    self.voices.position(
                        (running.instance, track.audio_id, particle),
                        presentation().transform_point3(Vec3::from(position)),
                    );
                }
                track.mute_initial_audio = false;
                track.draws = track.simulation.draws(&entry.particles);
                for draw in &mut track.draws {
                    if entry.has_fire_provenance() {
                        // The specifically admitted normal owner has V=1,
                        // O=1, no external override and a visible category.
                        // The stored byte is not reconstructed from /128 tint.
                        draw.fire_prepared_alpha = draw
                            .fire_stored_alpha
                            .and_then(|stored| px::prepare_fire_alpha(stored, 1., 1., false, true));
                    }
                    draw.matrix = presentation() * draw.matrix;
                }
                out.extend(track.pool.update(
                    device,
                    queue,
                    format,
                    entry.particles.visuals(),
                    &track.draws,
                    eye,
                )?);
            }
        }
        if !self.haptic_requests.is_empty() {
            log::debug!(
                "owned native feedback contributions={} (unclamped); final device/camera consumers unavailable",
                self.haptic_requests.len()
            );
        }
        // Apply current-frame starts and cleanup stops in FIFO order. Refresh
        // after creation also dispatches same-frame hard stops; no replay on pause.
        let finished = self.voices.refresh(audio, eye, &owners);
        self.voices.defer_finished(finished);
        Ok(out)
    }
}

/// re804: the decoded action effects cache (about 1.3 GB with the re796
/// extra cache) is read once and shared by every world that is alive. A
/// world is built while the one it replaces still runs (travel publishes
/// only a complete world), so a per-world read held two copies, plus the
/// file's bytes, at every crossing. Only a weak handle is kept here: the
/// cache is freed once no world holds it, and a different
/// `FFXI_ACTION_EFFECTS`/`FFXI_ACTION_EFFECTS_EXTRA` pair reads afresh.
fn shared_cache(path: &std::ffi::OsStr) -> Result<std::sync::Arc<Cache>, String> {
    use std::sync::{Arc, Mutex, Weak};
    type Held = Option<(std::ffi::OsString, Option<std::ffi::OsString>, Weak<Cache>)>;
    static SHARED: Mutex<Held> = Mutex::new(None);
    // Every cache joined to the main one names the shared copy.
    let extra = Some(
        EXTRA_CACHES
            .iter()
            .map(|name| std::env::var_os(name).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(std::ffi::OsStr::new("\n")),
    );
    // Holding the lock through a read keeps two worlds from reading at once.
    let mut held = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, x, weak)) = held.as_ref() {
        if p.as_os_str() == path && *x == extra {
            if let Some(cache) = weak.upgrade() {
                return Ok(cache);
            }
        }
    }
    // An unreadable main cache is reported; the others still play.
    let main = if path.is_empty() {
        Err("not in this build".to_string())
    } else {
        Cache::read(std::path::Path::new(path))
    }
    .unwrap_or_else(|error| {
        log::warn!("owned action effects cache: {error}; most spells show a stand-in");
        Cache {
            entries: Vec::new(),
        }
    });
    let cache = merge_extra(main);
    if cache.entries.is_empty() {
        return Err("no action effects".into());
    }
    let cache = Arc::new(cache);
    *held = Some((path.to_owned(), extra, Arc::downgrade(&cache)));
    Ok(cache)
}

/// re796: `FFXI_ACTION_EFFECTS_EXTRA` names a second cache baked on its own
/// (the Geomancer's and Rune Fencer's abilities, Indi-/Geo- spells and
/// Foil): its entries join the main cache's, a key the main cache already
/// holds keeping the main cache's entry. A package keeps the main cache
/// unchanged and ships the small extra file beside it. An unreadable extra
/// cache is reported and left out.
///
/// `FFXI_SHOW_EFFECTS` names the effects of the shows played on a PC body
/// outside the host's action categories (a synthesis's crystal effects,
/// a Trust call's cast effects; `asset_cache::action_effects::synthesis`
/// and `trust_cast`), joined the same way.
const EXTRA_CACHES: [&str; 2] = ["FFXI_ACTION_EFFECTS_EXTRA", "FFXI_SHOW_EFFECTS"];
fn merge_extra(mut cache: Cache) -> Cache {
    for name in EXTRA_CACHES {
        let Some(path) = std::env::var_os(name) else {
            continue;
        };
        match Cache::read(std::path::Path::new(&path)) {
            Ok(extra) => {
                let joined = join_extra(&mut cache, extra);
                log::info!("owned action effects: {joined} entries from {name}");
            }
            Err(error) => log::warn!("{name}: {error}"),
        }
    }
    cache
}
/// The extra cache's entries join `cache`'s, a key `cache` already holds
/// keeping `cache`'s entry; the number joined.
pub(crate) fn join_extra(cache: &mut Cache, extra: Cache) -> usize {
    let before = cache.entries.len();
    let mut held: std::collections::BTreeSet<_> = cache.entries.iter().map(|e| e.key).collect();
    for e in extra.entries {
        if held.insert(e.key) {
            cache.entries.push(e);
        }
    }
    cache.entries.sort_by_key(|e| e.key);
    cache.entries.len() - before
}

#[cfg(test)]
mod tests {
    use super::*;
    /// re717: a monster TP move's results present its engine-authored effect
    /// file (category 11) from the monster on the player, a companion or
    /// itself.
    #[test]
    fn monster_tp_moves_present_their_effect_file_from_the_monster() {
        use world_core::monster_skills::{table, Recipient, CATEGORY};
        let authority = world_core::authority::Authority::new(
            world_core::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
        )
        .unwrap();
        let state = authority.state();
        let skill = table().skills("rabbit")[0];
        let rabbit = world_core::practice::Opponent::Area(0x01064006);
        let entry = |kind| Entry {
            sequence: 1,
            tick: 9,
            kind,
            presentation: None,
        };
        let hit = result(
            state,
            &entry(Kind::Hit {
                opponent: rabbit,
                outgoing: false,
                amount: 12,
                source: Source::MonsterSkill(skill),
                braced: false,
            }),
        )
        .unwrap();
        assert_eq!(
            (hit.category, hit.action, hit.source, hit.targets.clone()),
            (
                CATEGORY,
                skill.definition().animation,
                ActorId::Npc(0x01064006),
                vec![ActorId::Player]
            )
        );
        assert_eq!(hit.variables[0].get(&0x2d), Some(&vm::Value::Unsigned(12)));
        // An MP weapon skill logs no hit; its MP event starts its effect.
        let starlight = world_core::weapon_skills::Id::PupStarlight;
        let moved = result(
            state,
            &entry(Kind::AuxiliaryMp {
                id: starlight,
                target: world_core::pets::Target::Friendly(world_core::pets::Recipient::Player),
                amount: 30,
            }),
        )
        .unwrap();
        assert_eq!(
            (moved.category, moved.action, moved.source, moved.targets),
            (3, starlight.id(), ActorId::Player, vec![ActorId::Player])
        );
        let pollen = table().skills("bee")[1];
        let healed = result(
            state,
            &entry(Kind::MonsterSkill {
                opponent: rabbit,
                skill: pollen,
                recipient: Recipient::Itself,
                amount: 5,
            }),
        )
        .unwrap();
        assert_eq!(healed.targets, vec![ActorId::Npc(0x01064006)]);
        let companion = result(
            state,
            &entry(Kind::MonsterSkill {
                opponent: rabbit,
                skill,
                recipient: Recipient::Companion(Member::ALL[0]),
                amount: 5,
            }),
        )
        .unwrap();
        assert_eq!(companion.targets, vec![ActorId::Companion(Member::ALL[0])]);
    }
    #[test]
    fn authored_stone_result_policy_requires_explicit_ordinary_recipient_and_authored_field() {
        use world_core::battle::{EffectB, EffectBOrigin, ResultPresentation, ResultTarget};
        let id = ActorId::Npc(101);
        let mut accepted = Accepted {
            category: 4,
            action: Spell::Stone as u16,
            source: ActorId::Player,
            targets: vec![id],
            variables: vec![BTreeMap::new()],
            presentations: vec![Some(ResultPresentation {
                target: ResultTarget::Npc(101),
                effect_b: Some(EffectB::new(1, EffectBOrigin::EngineAuthored).unwrap()),
            })],
            tick: 20,
        };
        let mut pose = ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            id,
            race: 0,
            world: Mat4::IDENTITY,
            bones: vec![Mat4::IDENTITY],
            size: 1.,
            head_model: None,
            ranged: Default::default(),
            generation: 1,
        };
        assert!(
            authored_stone_actor(actor_context(id), &accepted, &pose)
                .reaction
                .is_none(),
            "known intensity alone cannot invent native recipient predicates"
        );
        pose.authored_stone_ordinary = true;
        let actor = authored_stone_actor(actor_context(id), &accepted, &pose);
        assert_eq!(
            actor.reaction,
            Some(vm::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            }),
            "explicit independent-engine ordinary contract only"
        );
        for origin in [
            EffectBOrigin::AcceptedNativeField,
            EffectBOrigin::EngineAuthored,
        ] {
            let value = if origin == EffectBOrigin::EngineAuthored {
                3
            } else {
                1
            };
            accepted.presentations[0].as_mut().unwrap().effect_b =
                Some(EffectB::new(value, origin).unwrap());
            assert!(authored_stone_actor(actor_context(id), &accepted, &pose)
                .reaction
                .is_none());
        }
        accepted.presentations[0].as_mut().unwrap().effect_b =
            Some(EffectB::new(1, EffectBOrigin::EngineAuthored).unwrap());
        accepted.action = Spell::Cure as u16;
        assert!(authored_stone_actor(actor_context(id), &accepted, &pose)
            .reaction
            .is_none());
        accepted.action = Spell::Stone as u16;
        pose.id = ActorId::Npc(202);
        assert!(
            authored_stone_actor(actor_context(pose.id), &accepted, &pose)
                .reaction
                .is_none(),
            "later target selection cannot borrow the accepted recipient contract"
        );
    }

    #[test]
    fn ordinary_action_accepted_result_effect_b_full_field_target_and_provenance_reach_vm() {
        use world_core::battle::{EffectB, EffectBOrigin, ResultPresentation, ResultTarget};
        let mut terrain = engine::mesh::MeshData::new();
        terrain.push_triangle(
            [-30., 0., -30.],
            [30., 0., 30.],
            [30., 0., -30.],
            [0., 1., 0.],
            [0.2; 3],
        );
        terrain.push_triangle(
            [-30., 0., -30.],
            [-30., 0., 30.],
            [30., 0., 30.],
            [0., 1., 0.],
            [0.2; 3],
        );
        let host = crate::play::PlayState::build_authority(&terrain).unwrap();
        let state = host.state();
        let mut feed = world_core::battle::Feed::default();
        let kind = |target| Kind::Hit {
            opponent: world_core::practice::Opponent::Area(target),
            outgoing: true,
            amount: 20,
            source: Source::Real(Spell::Stone),
            braced: false,
        };
        let meta = |target, value, origin| ResultPresentation {
            target: ResultTarget::Npc(target),
            effect_b: Some(EffectB::new(value, origin).unwrap()),
        };
        feed.push_result(
            20,
            kind(101),
            meta(101, 5, EffectBOrigin::AcceptedNativeField),
        );
        feed.push_result(20, kind(202), meta(202, 3, EffectBOrigin::EngineAuthored));
        feed.push_result(20, kind(101), meta(101, 0, EffectBOrigin::EngineAuthored));
        let actions = collect(state, feed.entries().iter().copied());
        assert_eq!(actions.len(), 1);
        let accepted = &actions[0];
        assert_eq!(
            accepted.targets,
            [ActorId::Npc(101), ActorId::Npc(202)],
            "accepted recipients, not later UI selection"
        );
        assert_eq!(accepted.variables[0][&0x2c], vm::Value::Unsigned(5));
        assert_eq!(accepted.variables[1][&0x2c], vm::Value::Unsigned(3));
        assert_eq!(accepted.variables[0][&0x28], vm::Value::Unsigned(0));
        assert_eq!(accepted.variables[0][&0x2d], vm::Value::Unsigned(20));
        assert_eq!(
            accepted.presentations[1]
                .unwrap()
                .effect_b
                .unwrap()
                .origin(),
            EffectBOrigin::EngineAuthored
        );
        let instruction = vm::Instruction {
            opcode: 0x25,
            delay: 0,
            duration: 27,
            args: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
            link: None,
            issue: None,
        };
        let program = vm::ProgramSet {
            entry: 0,
            installed_content: 1,
            programs: vec![vm::Program {
                name: *b"test",
                resource: 0,
                commands: vec![instruction],
            }],
        };
        for (i, scale) in [(0, 0.2f32), (1, 0.8f32)] {
            let actor = vm::Actor {
                entity: match accepted.targets[i] {
                    ActorId::Npc(id) => id,
                    _ => unreachable!(),
                },
                reaction: Some(vm::ReactionActor {
                    state_backed: true,
                    suppressed: false,
                    excluded: false,
                    alternate: false,
                }),
                ..Default::default()
            };
            let out = program.evaluate(
                &vm::Context {
                    targets: vec![vm::Target {
                        actor,
                        variables: accepted.variables[i].clone(),
                    }],
                    ..Default::default()
                },
                100,
            );
            assert_eq!(
                f32::from_bits(out.reactions[0].resolve(None).unwrap().unwrap().fields[0]),
                scale
            );
        }
        let mut zero = feed.entries()[0];
        zero.presentation = Some(meta(101, 0, EffectBOrigin::AcceptedNativeField));
        assert_eq!(
            accepted_variables(&zero)[&0x2c],
            vm::Value::Unsigned(0),
            "same amount/reaction can retain suppressing zero"
        );
        zero.presentation = None;
        assert!(
            !accepted_variables(&zero).contains_key(&0x2c),
            "old/unknown receipts do not invent intensity"
        );
    }
    #[test]
    fn ordinary_action_results_preserve_full_target_census_and_deduplicate_hits() {
        let action = Accepted {
            category: 4,
            action: 1,
            source: ActorId::Player,
            targets: vec![ActorId::Player],
            variables: vec![BTreeMap::new()],
            presentations: vec![None],
            tick: 20,
        };
        let mut party = action.clone();
        party.targets = vec![ActorId::Companion(Member::SanDoriaHealer), ActorId::Player];
        let mut later = action.clone();
        later.tick = 21;
        let mut enemy = action.clone();
        enemy.source = ActorId::Npc(0x010aa001);
        let grouped = coalesce([action, party, later, enemy]);
        assert_eq!(
            grouped.len(),
            3,
            "new source and result tick are distinct accepted actions"
        );
        assert_eq!(
            grouped[0].targets,
            [ActorId::Player, ActorId::Companion(Member::SanDoriaHealer)],
            "AoE retains the complete deduplicated target census"
        );
    }
    pub(super) fn hold_fixture() -> (Owned, Vec<ActorPose>, Accepted) {
        let entry = asset_cache::action_effects::Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key: Key {
                category: 4,
                action: 1,
                race: 1,
            },
            animation: 1,
            slot: 2801,
            source: 1,
            window: 1800,
            tracks: Vec::new(),
            particles: Default::default(),
            points: Vec::new(),
            program: Some(vm::ProgramSet {
                entry: 0,
                installed_content: 1,
                programs: vec![vm::Program {
                    name: *b"main",
                    resource: 0,
                    commands: vec![vm::Instruction {
                        opcode: 0x20,
                        delay: 10,
                        duration: 2,
                        args: vec![0],
                        link: None,
                        issue: None,
                    }],
                }],
            }),
        };
        let owned = Owned {
            fire_tick: None,
            fire_published: BTreeMap::new(),
            fire_colors: Default::default(),
            transfers: Default::default(),
            held: Vec::new(),
            abilities: Vec::new(),
            fire_normal_visible: false,
            other: None,
            cache: std::sync::Arc::new(Cache {
                entries: vec![entry],
            }),
            root_points: Vec::new(),
            running: Vec::new(),
            seen: None,
            last_tick: None,
            scene: None,
            lives: Vec::new(),
            hold_book: Default::default(),
            next_instance: 1,
            voices: Default::default(),
            reaction_requests: Vec::new(),
            haptic_requests: Vec::new(),
        };
        let pose = |id, generation| ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: None,
            ranged: Default::default(),
            id,
            generation,
            race: 1,
            world: Mat4::IDENTITY,
            bones: vec![Mat4::IDENTITY],
            size: 1.,
        };
        let poses = vec![pose(ActorId::Player, 1), pose(ActorId::Npc(0x01000001), 7)];
        let accepted = Accepted {
            category: 4,
            action: 1,
            source: ActorId::Player,
            targets: vec![poses[1].id],
            variables: vec![BTreeMap::new()],
            presentations: vec![None],
            tick: 100,
        };
        (owned, poses, accepted)
    }
    #[test]
    fn ordinary_action_hold_bridge_stacks_and_reconstructs_without_redraw_increment() {
        let (mut owned, poses, accepted) = hold_fixture();
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        owned.rebuild_holds(100);
        assert_eq!(owned.hold_count(poses[1].id, 7), 1);
        owned.rebuild_holds(100);
        assert_eq!(
            owned.hold_count(poses[1].id, 7),
            1,
            "paused repaint cannot increment again"
        );
        let mut second = accepted;
        second.tick = 101;
        owned.add(second, &poses);
        owned.rebuild_holds(102);
        assert_eq!(
            owned.hold_count(poses[1].id, 7),
            2,
            "first hold is alive at exact zero, second overlaps"
        );
        owned.rebuild_holds(103);
        assert_eq!(owned.hold_count(poses[1].id, 7), 1);
        owned.rebuild_holds(104);
        assert_eq!(owned.hold_count(poses[1].id, 7), 0);
        // Cold rebuild from the same retained producer facts yields the same
        // count; it does not require a mutable countdown hidden in the renderer.
        owned.rebuild_holds(102);
        assert_eq!(owned.hold_count(poses[1].id, 7), 2);
    }
    #[test]
    fn ordinary_action_hold_bridge_rejects_hidden_reused_actor_and_retired_source() {
        let (mut owned, poses, accepted) = hold_fixture();
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        let old = owned.actor_context(poses[1].id).state.unwrap();
        owned.reconcile_lives(&poses[..1]);
        owned.reconcile_lives(&poses);
        assert_ne!(
            old,
            owned.actor_context(poses[1].id).state.unwrap(),
            "same renderer id after retirement is a new actor-state lifetime"
        );
        owned.rebuild_holds(101);
        assert_eq!(
            owned.hold_count(poses[1].id, 7),
            0,
            "old captured handle cannot hold the new actor"
        );
        let command = &mut std::sync::Arc::make_mut(&mut owned.cache).entries[0]
            .program
            .as_mut()
            .unwrap()
            .programs[0]
            .commands[0];
        command.duration = 30;
        command.delay = 40;
        let mut newer = accepted;
        newer.tick = 101;
        owned.add(newer, &poses);
        owned.rebuild_holds(110);
        assert_eq!(
            owned.hold_count(poses[1].id, 7),
            1,
            "old owner's teardown cannot release the new lifetime contribution"
        );
        let mut replaced = poses.clone();
        replaced[0].generation = 2;
        owned.reconcile_lives(&replaced);
        owned.retire_running(110);
        owned.rebuild_holds(110);
        assert_eq!(owned.hold_count(poses[1].id, 7), 0);
        assert!(
            owned.running.is_empty(),
            "source replacement retires its complete owned graph"
        );
    }
    #[test]
    fn ordinary_action_sound_anchors_preserve_swapped_roles_and_nearest_retained_target() {
        let (_, mut poses, mut accepted) = hold_fixture();
        poses[0].world = Mat4::from_translation(Vec3::X * 10.);
        poses[1].world = Mat4::from_translation(Vec3::X * 30.);
        let source = poses[0].clone();
        let mut sound = vm::Sound {
            at: 2,
            wave: 3037,
            swapped: true,
            target: 0,
            anchor: vm::SoundAnchor::SchedulerSource,
        };
        accepted.targets = vec![poses[1].id, poses[0].id];
        assert_eq!(
            sound_position(&sound, &accepted, &source, &poses),
            Some(Vec3::X * 30.)
        );
        sound.anchor = vm::SoundAnchor::SchedulerTarget;
        assert_eq!(
            sound_position(&sound, &accepted, &source, &poses),
            Some(Vec3::X * 10.)
        );
        sound.anchor = vm::SoundAnchor::NearestRetainedTarget;
        assert_eq!(
            sound_position(&sound, &accepted, &source, &poses),
            Some(Vec3::X * 10.)
        );
        poses[0].world = Mat4::from_translation(Vec3::X * 100.);
        assert_eq!(
            sound_position(&sound, &accepted, &source, &poses),
            Some(Vec3::X * 30.)
        );
    }
    #[test]
    fn ordinary_action_owned_pcm_paid_cure_route() {
        if std::env::var("FFXI_OWNED_PCM_PROOF").is_err() {
            return;
        }
        use engine::mesh::{MeshData, MeshVertex};
        use world_core::authority::{Command, Request};
        use world_core::jobs::{Career, Job, SpellId};
        assert_eq!(
            std::env::var("FFXI_AUDIO_DEVICE").unwrap(),
            "null",
            "proof must never use physical audio"
        );
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|p| MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let mut host = crate::play::PlayState::build_authority(&terrain).unwrap();
        let mut checkpoint = host.checkpoint();
        checkpoint.career = Career::start_real_cast(Job::WhiteMage).unwrap();
        checkpoint
            .career
            .learn(
                SpellId::new(1).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        let caps = world_core::authority::checkpoint_resource_caps(&checkpoint);
        checkpoint.magic.mana = caps.mp;
        checkpoint.health.hp = caps.hp / 2;
        host.restore(checkpoint).unwrap();
        let mut owned = Owned::load().expect("v3 action cache required");
        let binding = owned
            .cache
            .entry(Key {
                category: 4,
                action: 1,
                race: 1,
            })
            .unwrap();
        assert!(!binding.sounds.is_empty(), "must rebake owned PCM cache");
        let pose = ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: Some(13),
            ranged: asset_cache::action_effects::RangedEquipment::Empty,
            id: ActorId::Player,
            race: 1,
            world: Mat4::from_translation(host.state().player.position),
            bones: vec![Mat4::IDENTITY; 256],
            size: 1.,
            generation: 1,
        };
        let poses = vec![pose];
        let eye = host.state().player.position + Vec3::new(0., 2., 5.);
        let gpu = renderer::Headless::new().unwrap();
        let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
        audio.active(true);
        let update = |owned: &mut Owned, state: &State, playing: bool| {
            owned
                .update(
                    &gpu.device,
                    &gpu.queue,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    state,
                    playing,
                    eye,
                    &poses,
                    Some(&audio),
                )
                .unwrap();
        };
        update(&mut owned, host.state(), true);
        let mana = host.state().magic.mana;
        let hp = host.state().health.hp;
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::CastReal(Spell::Cure)
            })
            .unwrap());
        assert_eq!(host.state().magic.mana, mana - Spell::Cure.definition().mp);
        for _ in 0..Spell::Cure.definition().casting_ticks + 20 {
            host.advance(1. / 60.).unwrap();
            update(&mut owned, host.state(), true);
        }
        assert!(host.state().health.hp > hp);
        let submissions = owned.voices.submitted();
        assert!(
            submissions > 0,
            "paid accepted Cure did not reach owned PCM backend"
        );
        audio.active(false);
        for _ in 0..8 {
            update(&mut owned, host.state(), true);
        }
        assert_eq!(
            owned.voices.submitted(),
            submissions,
            "paused redraw repeats no sound starts"
        );
        let mut cold = Owned::load().unwrap();
        update(&mut cold, host.state(), true);
        assert!(
            !cold.running.is_empty(),
            "persisted release must actually reconstruct"
        );
        assert_eq!(
            cold.voices.submitted(),
            0,
            "cold reconstruction must not replay past one-shots"
        );
        audio.active(true);
        update(&mut owned, host.state(), false);
        std::thread::sleep(std::time::Duration::from_millis(60));
        assert!(audio.available());
        println!(
            "PASS paid Cure authority receipt -> actual v3 owned PCM -> production Owned/Bgm/null voice backend; submissions={submissions}; pause duplicate-free; cold historical starts muted; teardown queued. Trusted WHM/learned/wounded setup, synthetic floor+identity pose fixture; no earned-campaign/native listening claim."
        );
    }
    fn cast_fixture() -> (Owned, Vec<ActorPose>, Accepted) {
        let (mut owned, poses, mut accepted) = hold_fixture();
        let entry = &mut std::sync::Arc::make_mut(&mut owned.cache).entries[0];
        entry.key.category = CAST_CATEGORY;
        entry.key.action = CastFamily::White as u16;
        entry.animation = 0;
        entry.slot = 7072;
        entry.window = 3600;
        entry.cast = Some(asset_cache::action_effects::CastHooks {
            stop: 1,
            release: 2,
        });
        let command = |opcode, delay, link| vm::Instruction {
            opcode,
            delay,
            duration: 1800,
            args: vec![u32::from_le_bytes(*b"gn20")],
            link: Some(link),
            issue: None,
        };
        entry.program = Some(vm::ProgramSet {
            entry: 0,
            installed_content: 1,
            programs: vec![
                vm::Program {
                    name: *b"cawh",
                    resource: 0,
                    commands: vec![command(2, 6, 0), command(2, 1800, 1)],
                },
                vm::Program {
                    name: *b"stwh",
                    resource: 1,
                    commands: vec![command(0x2d, 0, 0), command(0x1e, 0, 2)],
                },
                vm::Program {
                    name: *b"shwh",
                    resource: 0,
                    commands: vec![command(0x2d, 0, 0), command(2, 0, 3)],
                },
            ],
        });
        accepted.category = CAST_CATEGORY;
        accepted.action = 0;
        accepted.targets = vec![ActorId::Player];
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        owned.running[0].cast = Some(CastOwner {
            view: Casting {
                source: ActorId::Player,
                spell: 1,
                start: accepted.tick,
            },
            ended: false,
        });
        (owned, poses, accepted)
    }
    #[test]
    fn audio_reconciliation_keeps_pending_reactions_haptics_and_emitter_clock() {
        let (mut owned, _, _) = cast_fixture();
        let instance = owned.running[0].instance;
        let track = owned.running[0].tracks[0].audio_id;
        let tick = owned.running[0].tracks[0].simulation.tick();
        let reaction = vm::ReactionRequest {
            at: 2,
            recipient: 1,
            other: 0,
            recipient_life: None,
            other_life: None,
            actor: None,
            category: None,
            slot: 1,
            authored_duration: 3,
            fields: vec![4],
        };
        let feedback = px::HapticRequest {
            at: 5,
            particle: 8,
            descriptor: px::FeedbackDescriptor {
                curve: None,
                mode: 0,
                scale: 1.,
            },
            position: [0.; 3],
            actors: None,
            value: px::FeedbackValue {
                intensity: 7,
                camera_impulse: None,
            },
        };
        owned.reaction_requests.push((instance, reaction.clone()));
        owned.haptic_requests.push((instance, feedback));
        owned.voices.defer_finished(vec![(instance, track, 99)]);
        owned.refresh_audio_callbacks(None, Vec3::ZERO);
        assert_eq!(owned.running[0].tracks[0].simulation.tick(), tick);
        assert_eq!(owned.reaction_requests, vec![(instance, reaction)]);
        assert_eq!(owned.haptic_requests, vec![(instance, feedback)]);
        assert!(owned.voices.pending_callbacks().is_empty());
    }
    #[test]
    fn owned_white_cast_candidate_cues_match_live_context_and_reject_stale_pose() {
        if std::env::var_os("FFXI_ACTION_EFFECTS").is_none() {
            return;
        }
        let mut owned = Owned::load().expect("owned action effects cache");
        let (_, poses, _) = hold_fixture();
        owned.reconcile_lives(&poses);
        let start = 100;
        let (sounds, reactions) = owned.white_cast_candidate_cues(start, &poses).unwrap();
        let accepted = Accepted {
            category: CAST_CATEGORY,
            action: CastFamily::White as u16,
            source: ActorId::Player,
            targets: vec![ActorId::Player],
            variables: vec![BTreeMap::new()],
            presentations: vec![None],
            tick: start,
        };
        owned.add_mode(accepted, &poses, false);
        let running = owned.running.first().expect("selected White live program");
        assert_eq!(
            sounds,
            running.sounds.iter().map(|s| s.at).collect::<Vec<_>>()
        );
        assert_eq!(
            reactions,
            running.reactions.iter().map(|r| r.at).collect::<Vec<_>>()
        );
        let mut stale = poses.clone();
        stale[0].generation += 1;
        assert!(owned.white_cast_candidate_cues(start, &stale).is_err());
        let mut duplicate = poses.clone();
        duplicate.push(poses[0].clone());
        assert!(owned.white_cast_candidate_cues(start, &duplicate).is_err());
    }
    #[test]
    fn ordinary_action_cast_coverage_requires_actual_cast_and_finish_is_source_owned() {
        let (mut owned, poses, _) = cast_fixture();
        assert!(owned.covers_cast());
        owned.finish_cast(0, 4, false, &poses);
        let run = &owned.running[0];
        assert!(run.cast.as_ref().unwrap().ended);
        assert!(run.tracks.iter().all(|t| t.target == ActorId::Player));
        let commands = run.tracks[0].commands.as_ref().unwrap();
        assert!(commands.iter().all(|c| c.at <= 4));
        assert!(commands
            .iter()
            .any(|c| c.at == 4 && c.op == px::ActionOp::SoftStop(0)));
        assert!(
            !commands
                .iter()
                .any(|c| matches!(c.op, px::ActionOp::Launch { generator: 3, .. })),
            "existing result release must not duplicate sh hook"
        );
        assert!(!owned.covers_cast());
    }
    #[test]
    fn authored_weapon75_dispatch_is_same_tick_once_and_generation_bound() {
        let (mut owned, poses, _) = cast_fixture();
        let life = owned.running[0].source_life.unwrap();
        let request = |at, tag| vm::VisibilityRequest {
            at,
            source: life.entity,
            source_life: Some(life),
            tag,
            hide: true,
            status_filter: 1,
        };
        owned.running[0].visibility = vec![
            request(0, 0),
            request(0, 1),
            request(0, 2),
            request(1, 0),
            request(2, 0),
        ];
        // A pause does not call the consumer and does not advance its cursor.
        assert_eq!(owned.running[0].next_visibility, 0);
        let events = owned.take_authored_weapon_events(100);
        assert_eq!(
            events.iter().map(|e| e.request.tag).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(events.iter().all(|e| e.generation == poses[0].generation));
        assert!(
            owned.take_authored_weapon_events(100).is_empty(),
            "same-tick redraw must not redispatch"
        );
        // A skipped host tick is diagnosed and retired, never replayed using
        // a later status; the exact current tick still dispatches.
        let now = owned.take_authored_weapon_events(102);
        assert_eq!(now.len(), 1);
        assert_eq!(now[0].request.at, 2);
        let (mut stale, _, _) = cast_fixture();
        let life = stale.running[0].source_life.unwrap();
        stale.running[0].visibility = vec![vm::VisibilityRequest {
            at: 0,
            source: life.entity,
            source_life: Some(life),
            tag: 0,
            hide: true,
            status_filter: 1,
        }];
        stale.lives.clear();
        assert!(stale.take_authored_weapon_events(100).is_empty());
        let (mut cold, _, _) = cast_fixture();
        let life = cold.running[0].source_life.unwrap();
        cold.running[0].visibility_live = false;
        cold.running[0].visibility = vec![vm::VisibilityRequest {
            at: 0,
            source: life.entity,
            source_life: Some(life),
            tag: 0,
            hide: true,
            status_filter: 1,
        }];
        assert!(
            cold.take_authored_weapon_events(100).is_empty(),
            "reconstruction cannot replay past 75 writes"
        );
    }
    #[test]
    fn authored_weapon75_release_splices_and_interruption_discards_future_writes() {
        let (mut owned, poses, _) = cast_fixture();
        let event = vm::Instruction {
            opcode: 0x75,
            delay: 0,
            duration: 0,
            args: vec![1, 0],
            link: None,
            issue: None,
        };
        std::sync::Arc::make_mut(&mut owned.cache).entries[0]
            .program
            .as_mut()
            .unwrap()
            .programs[2]
            .commands
            .insert(0, event);
        owned.finish_cast(0, 4, true, &poses);
        let release = owned.take_authored_weapon_events(104);
        assert_eq!(release.len(), 1);
        assert_eq!(release[0].request.tag, 0);
        assert!(owned.take_authored_weapon_events(104).is_empty());
        let (mut canceled, _, _) = cast_fixture();
        let life = canceled.running[0].source_life.unwrap();
        canceled.running[0].visibility = vec![vm::VisibilityRequest {
            at: 4,
            source: life.entity,
            source_life: Some(life),
            tag: 0,
            hide: true,
            status_filter: 1,
        }];
        canceled.cancel_cast(0);
        assert!(canceled.take_authored_weapon_events(104).is_empty());
    }
    #[test]
    fn authored_weapon75_samples_status_at_each_actual_dispatch() {
        use asset_cache::action_effects::weapon_visibility::{Assembly, MeshId, MeshVisibility};
        let (mut owned, poses, _) = cast_fixture();
        let life = owned.running[0].source_life.unwrap();
        let req = |at| vm::VisibilityRequest {
            at,
            source: life.entity,
            source_life: Some(life),
            tag: 0,
            hide: true,
            status_filter: 1,
        };
        owned.running[0].visibility = vec![req(0), req(1)];
        let actor = holds::ActorHandle {
            entity: life.entity,
            generation: poses[0].generation,
        };
        let mut assembly = Assembly {
            actor,
            revision: 5,
            meshes: vec![MeshVisibility {
                id: MeshId {
                    resource: 9,
                    mesh: 0,
                    tag: *b"wep0",
                },
                hidden: false,
            }],
        };
        let idle = owned.take_authored_weapon_events(100);
        assert_eq!(
            assembly.apply(idle[0].request, Some(0), actor, 5).unwrap(),
            0
        );
        assert!(!assembly.meshes[0].hidden);
        assert!(owned.take_authored_weapon_events(100).is_empty());
        let engaged = owned.take_authored_weapon_events(101);
        assert_eq!(
            assembly
                .apply(engaged[0].request, Some(1), actor, 5)
                .unwrap(),
            1
        );
        assert!(assembly.meshes[0].hidden);
        // Another status change alone cannot invent a show operation.
        assert!(owned.take_authored_weapon_events(102).is_empty());
        assert!(assembly.meshes[0].hidden);
    }
    #[test]
    fn ordinary_action_cast_interrupt_hard_cancels_future_staggers_without_release() {
        let (mut owned, _, _) = cast_fixture();
        owned.cancel_cast(0);
        assert!(owned.running[0].cast.as_ref().unwrap().ended);
        assert!(owned.running[0]
            .tracks
            .iter()
            .all(|t| t.commands.as_ref().unwrap().is_empty() && t.schedule.is_empty()));
        assert!(!owned.covers_cast());
    }
    #[test]
    fn ordinary_action_cast_two_owners_keep_separate_finish_and_reconstruction_seed() {
        let (mut owned, poses, mut accepted) = cast_fixture();
        let pose = poses[1].clone();
        accepted.source = pose.id;
        accepted.targets = vec![pose.id];
        accepted.tick += 1;
        owned.add_mode(accepted.clone(), &poses, true);
        owned.running[1].cast = Some(CastOwner {
            view: Casting {
                source: pose.id,
                spell: 1,
                start: accepted.tick,
            },
            ended: false,
        });
        let second = owned.running[1].instance;
        owned.finish_cast(0, 30, true, &poses);
        assert!(owned.running[0].tracks[0]
            .commands
            .as_ref()
            .unwrap()
            .iter()
            .any(|c| c.at == 30 && matches!(c.op, px::ActionOp::Launch { generator: 3, .. })));
        assert!(!owned.running[1].cast.as_ref().unwrap().ended);
        assert_eq!(owned.running[1].instance, second);
        assert!(owned.running[1].tracks[0].mute_initial_audio);
        assert!(owned.running[1].tracks[0]
            .commands
            .as_ref()
            .unwrap()
            .iter()
            .any(|c| c.at == 6));
    }
    /// A song is followed by its ticks left: one cast from the first sight
    /// of it to its end, completed when it goes near its end.
    #[test]
    fn a_cast_outside_the_spell_book_is_followed_to_its_end() {
        use world_core::{
            authority::OtherMagic,
            pets::{Recipient, Target},
        };
        let song = |left| {
            Some(OtherMagic {
                spell: 394,
                left,
                target: Target::Friendly(Recipient::Player),
            })
        };
        let (seen, done) = OtherCast::follow(None, song(240), 100);
        assert_eq!((seen.unwrap().view.start, done), (100, None));
        // Fast Cast may take more than one tick off at once.
        let (seen, done) = OtherCast::follow(seen, song(3), 180);
        assert_eq!((seen.unwrap().view.start, done), (100, None));
        let (next, done) = OtherCast::follow(seen, None, 183);
        assert_eq!((next, done.unwrap().view.spell), (None, 394));
        assert_eq!(done.unwrap().target, ActorId::Player);
        // Interrupted halfway: nothing was completed.
        let (half, _) = OtherCast::follow(None, song(120), 10);
        assert_eq!(OtherCast::follow(half, None, 11), (None, None));
        // The same song again is a cast of its own.
        let (again, done) = OtherCast::follow(seen, song(240), 190);
        assert_eq!(again.unwrap().view.start, 190);
        assert!(done.is_some());
    }
    /// Spells find the effect they name, not the one of their own id.
    #[test]
    fn a_spell_finds_its_effect_by_the_effects_number() {
        let (mut owned, _, _) = hold_fixture();
        let entries = &mut std::sync::Arc::make_mut(&mut owned.cache).entries;
        let model = entries.remove(0);
        *entries = [125, 127]
            .map(|action| {
                let mut e = model.clone();
                (e.animation, e.slot) = (action, 2800 + u32::from(action));
                e.key = Key {
                    category: SPELL_CATEGORY,
                    action,
                    race: 1,
                };
                e
            })
            .to_vec();
        let find = |action, race| {
            let accepted = Accepted {
                category: SPELL_CATEGORY,
                action,
                source: ActorId::Player,
                targets: Vec::new(),
                variables: Vec::new(),
                presentations: Vec::new(),
                tick: 0,
            };
            owned.entry_of(&accepted, race)
        };
        // Protectra's effect is 127, where Protectra III has its id.
        assert_eq!(find(125, 1), Some(1));
        assert_eq!(find(125, 8), Some(1), "one copy serves every race");
        assert_eq!(find(127, 1), None);
        assert_eq!(find(287, 1), None, "Klimaform has no effect");
    }
    /// An effect every race shares is kept once: any body finds race 1's
    /// entry and plays its own race's clips; a weapon skill's never is.
    #[test]
    fn an_effect_kept_once_serves_every_race() {
        let (mut owned, _, _) = hold_fixture();
        let entries = &mut std::sync::Arc::make_mut(&mut owned.cache).entries;
        let model = entries.remove(0);
        *entries = [(3, 33227), (6, 4412), (14, 58041)]
            .map(|(category, base)| {
                let mut e = model.clone();
                (e.animation, e.slot) = (7, base + 7);
                e.key = Key {
                    category,
                    action: 7,
                    race: 1,
                };
                e
            })
            .to_vec();
        let find = |owned: &Owned, category, race| {
            let accepted = Accepted {
                category,
                action: 7,
                source: ActorId::Player,
                targets: Vec::new(),
                variables: Vec::new(),
                presentations: Vec::new(),
                tick: 0,
            };
            owned.entry_of(&accepted, race)
        };
        assert_eq!(find(&owned, 3, 1), Some(0));
        assert_eq!(find(&owned, 3, 8), None);
        assert_eq!(find(&owned, 6, 8), Some(1));
        assert_eq!(find(&owned, 14, 0), Some(2));
        assert_eq!(find(&owned, 14, 8), Some(2));
        assert_eq!(owned.cache.entries[2].motion_file(8), 60345 + 7);
        assert_eq!(owned.cache.entries[1].motion_file(8), 4412 + 7);
    }
    /// An alter ego's weapon skill is the player's: Ayame's Tachi: Enpi is
    /// the great katana bank, never the monster file of that number; its
    /// Provoke and its abilities show too.
    #[test]
    fn a_companions_weapon_skill_and_provoke_are_a_players() {
        use world_core::{party::Member, party_battle::Event};
        let who = Member::SanDoriaGuardian;
        assert_eq!(
            companion_key(Event::WeaponSkill(who, 144, 30)),
            Some((3, 144, who, true))
        );
        assert_eq!(companion_key(Event::Provoke(who)), Some((6, 35, who, true)));
        assert_eq!(
            companion_key(Event::Ability(
                who,
                world_core::job_abilities::Ability::Berserk
            )),
            Some((6, 31, who, false))
        );
        assert_eq!(companion_key(Event::WeaponSkill(who, 0, 30)), None);
        let skills = &world_core::lsb_battle::tables().mob_skills;
        let mut players = 0;
        for id in world_core::trust::trusts().iter().flat_map(|t| &t.skills) {
            let Some(row) = skills.get(id) else {
                continue;
            };
            let (category, action) = tp_move_key(*id).unwrap();
            if *id >= 256 {
                assert_eq!((category, action), (11, row.animation));
                continue;
            }
            assert_eq!((category, action), (3, *id));
            // The bank baked under the id is the one the server names.
            if let Some(ws) = world_core::retail_weapon_skills::rows()
                .iter()
                .find(|r| r.id.id() == *id)
            {
                assert_eq!(ws.animation, row.animation, "{id}");
                players += 1;
            }
        }
        assert!(players > 40, "{players}");
    }
    /// Every weapon skill and job ability of the built caches runs its whole
    /// length on live-like bodies without an error, and draws something:
    /// `FFXI_ACTION_EFFECTS` and `FFXI_ARMORY_TEST_REGISTRY` the built caches.
    #[test]
    fn owned_player_actions_all_draw() {
        if std::env::var_os("FFXI_ACTION_EFFECTS").is_none() {
            return;
        }
        let Some(registry) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry =
            asset_cache::avatar::Registry::read(std::path::Path::new(&registry)).unwrap();
        let character = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap();
        let idle = character
            .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
            .unwrap();
        let bones = character.original_bone_frames(&idle, None, None).unwrap();
        let ground = engine::mesh::MeshData {
            vertices: [[-30., -30.], [30., -30.], [30., 30.], [-30., 30.]]
                .into_iter()
                .map(|[x, z]| engine::mesh::MeshVertex::new([x, 0., z], [0., 1., 0.], [0.12; 3]))
                .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let mut host = crate::play::PlayState::build_authority(&ground).unwrap();
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let at = host.state().player.position;
        let eye = at + Vec3::new(4.2, 2.6, 3.4);
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
            * Mat4::look_at_rh(eye, at + Vec3::Y, Vec3::Y);
        let mut owned = Owned::load().unwrap();
        let pose = |id, race, world| ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: Some(1),
            ranged: asset_cache::action_effects::RangedEquipment::Empty,
            id,
            race,
            world,
            bones: bones.clone(),
            size: 1.,
            generation: 1,
        };
        let foe = ActorId::Npc(7);
        let poses = [
            pose(ActorId::Player, 1, Mat4::from_translation(at)),
            pose(foe, 0, Mat4::from_translation(at + Vec3::Z * 2.5)),
        ];
        let keys: Vec<(Key, u16)> = owned
            .cache
            .entries
            .iter()
            .filter(|e| matches!(e.key.category, 3 | 6 | 14 | 15) && e.key.race == 1)
            .map(|e| (e.key, e.window))
            .collect();
        let mut wrong = Vec::new();
        for (key, window) in keys {
            owned.running.clear();
            let mut shown = 0;
            for age in 0..window.min(600) {
                if age == 1 {
                    let accepted = Accepted {
                        category: key.category,
                        action: key.action,
                        source: ActorId::Player,
                        targets: vec![foe],
                        variables: vec![Default::default()],
                        presentations: vec![None],
                        tick: host.state().clock.ticks(),
                    };
                    owned.add(accepted, &poses);
                }
                let view = super::super::particle_view(vp, eye, 0.5, host.state().clock.ticks());
                match owned.update_with_view(
                    &gpu.device,
                    &gpu.queue,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    host.state(),
                    true,
                    eye,
                    view,
                    &mut Vec::new(),
                    &poses,
                    None,
                ) {
                    Ok(drawn) => shown = shown.max(drawn.len()),
                    Err(error) => {
                        wrong.push(format!("{key:?} at {age}: {error}"));
                        break;
                    }
                }
                host.advance(1. / 60.).unwrap();
            }
            // A failed Steal or Mug has a motion and no effect; a Swipe or
            // Lunge with bare hands has no weapon trail, and its burst waits
            // for the rune's element, which the engine does not hand over.
            let fail = |name| {
                let row = world_core::ability_effects::by_name(name).unwrap();
                row.bindings()[1].1
            };
            let silent = match key.category {
                3 => [fail("Steal"), fail("Mug")].contains(&key.action),
                category => (category, key.action) == (15, 6),
            };
            if shown == 0 && !silent {
                wrong.push(format!("{key:?}: nothing drawn"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    /// Pictures of weapon skills on an owned body, for a person to look at:
    /// `FFXI_SKILL_CAPTURE` a new folder, `FFXI_SKILL_CAPTURE_IDS` the skill
    /// ids (comma-separated; `6:35` for a job ability), `FFXI_ACTION_EFFECTS`, `FFXI_ACTION_MOTIONS`
    /// and `FFXI_ARMORY_TEST_REGISTRY` the built caches.
    #[test]
    fn owned_weapon_skill_pictures() {
        let Some(out) = std::env::var_os("FFXI_SKILL_CAPTURE") else {
            return;
        };
        use engine::mesh::{MeshData, MeshVertex};
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir(&out).expect("a new folder");
        let path = |name: &str| std::path::PathBuf::from(std::env::var_os(name).expect(name));
        let registry =
            asset_cache::avatar::Registry::read(&path("FFXI_ARMORY_TEST_REGISTRY")).unwrap();
        let motions = asset_cache::action_motions::read(&path("FFXI_ACTION_MOTIONS")).unwrap();
        let clips = motions
            .race(formats::pc_tables::LookRace::HumeMale)
            .unwrap();
        let character = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap();
        let idle = character
            .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
            .unwrap();
        let ground = MeshData {
            vertices: [[-30., -30.], [30., -30.], [30., 30.], [-30., 30.]]
                .into_iter()
                .map(|[x, z]| MeshVertex::new([x, 0., z], [0., 1., 0.], [0.12; 3]))
                .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let mut host = crate::play::PlayState::build_authority(&ground).unwrap();
        let at = host.state().player.position;
        let eye = at + Vec3::new(4.2, 2.6, 3.4);
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
            * Mat4::look_at_rh(eye, at + Vec3::Y, Vec3::Y);
        let gpu = renderer::Headless::new().unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut floor = MeshRenderer::new(&gpu.device, format);
        floor.upload(&gpu.device, &gpu.queue, &ground);
        let mut body = MeshRenderer::new(&gpu.device, format);
        let mesh = character.mesh_from_local(&idle, None).unwrap();
        body.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        body.attach_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &character.surface().unwrap(),
        )
        .unwrap();
        body.set_model(Mat4::from_translation(at));
        let mut owned = Owned::load().unwrap();
        let pose = |id, world, bones| ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: Some(1),
            ranged: asset_cache::action_effects::RangedEquipment::Empty,
            id,
            race: 1,
            world,
            bones,
            size: character.original_parameters().unwrap().0,
            generation: 1,
        };
        let foe = ActorId::Npc(7);
        let still = character.original_bone_frames(&idle, None, None).unwrap();
        for id in std::env::var("FFXI_SKILL_CAPTURE_IDS").unwrap().split(',') {
            // `6:35` is Provoke's own category and client id.
            let (category, action) = id.split_once(':').unwrap_or(("3", id));
            let category: u8 = category.parse().unwrap();
            let action: u16 = action.parse().unwrap();
            let start = host.state().clock.ticks();
            let mut shown = 0;
            owned.running.clear();
            for age in 0..=150u16 {
                let (mut local, file) = (
                    idle.clone(),
                    owned
                        .cache
                        .entry(Key {
                            category,
                            action,
                            race: 1,
                        })
                        .unwrap()
                        .slot,
                );
                let playing = owned.running.last().and_then(|r| {
                    let due = r.motions.iter().rev();
                    due.clone()
                        .find(|m| m.actor == actor_context(ActorId::Player).entity && m.at <= age)
                        .copied()
                });
                if let Some(m) = playing.filter(|m| age < m.at + m.duration) {
                    // The first weapon class whose bank holds the clip.
                    let parts = (0..=127)
                        .find_map(|class| {
                            let lookup = asset_cache::action_motions::Lookup {
                                file,
                                engaged_class: Some(class),
                                shield: false,
                            };
                            clips.parts(lookup, m.family())
                        })
                        .expect("skill clip");
                    let fraction = f32::from(age - m.at) / f32::from(m.duration);
                    let state = asset_cache::character::Locomotion::Idle;
                    local = character
                        .sample_action_motion(&idle, state, parts, fraction)
                        .unwrap();
                }
                let poses = [
                    pose(
                        ActorId::Player,
                        Mat4::from_translation(at),
                        character.original_bone_frames(&local, None, None).unwrap(),
                    ),
                    pose(
                        foe,
                        Mat4::from_translation(at + Vec3::Z * 2.5)
                            * Mat4::from_rotation_y(std::f32::consts::PI),
                        still.clone(),
                    ),
                ];
                let mesh = character.mesh_from_local(&local, None).unwrap();
                body.update_dynamic(&gpu.queue, &mesh).unwrap();
                let mut effects = owned
                    .update_with_view(
                        &gpu.device,
                        &gpu.queue,
                        format,
                        host.state(),
                        true,
                        eye,
                        super::super::particle_view(vp, eye, 0.5, host.state().clock.ticks()),
                        &mut Vec::new(),
                        &poses,
                        None,
                    )
                    .unwrap();
                shown = shown.max(effects.len());
                if age % 10 == 0 {
                    let mut actors = vec![&mut body];
                    actors.append(&mut effects);
                    floor
                        .render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (640, 360),
                            &mut actors,
                            None,
                        )
                        .write_png(&out.join(format!("{action:03}-{age:03}.png")))
                        .unwrap();
                }
                if age == 0 {
                    owned.running.clear();
                    let accepted = Accepted {
                        category,
                        action,
                        source: ActorId::Player,
                        targets: vec![foe],
                        variables: vec![Default::default()],
                        presentations: vec![None],
                        tick: start,
                    };
                    owned.add(accepted, &poses);
                    let run = owned.running.last().expect("a running skill");
                    println!(
                        "{action}: {} trails, {} clips",
                        run.trails.len(),
                        run.motions.len()
                    );
                }
                host.advance(1. / 60.).unwrap();
            }
            assert!(shown > 0, "{action} drew nothing");
        }
    }
    #[test]
    fn ordinary_action_owned_cast_gpu_null_capture() {
        let Some(output) = std::env::var_os("FFXI_OWNED_CAST_CAPTURE") else {
            return;
        };
        use engine::mesh::{MeshData, MeshVertex};
        use world_core::authority::{Command, Request};
        use world_core::jobs::{Career, Job, SpellId};
        assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
        let out = std::path::PathBuf::from(output);
        assert!(!out.exists(), "exclusive capture output required");
        std::fs::create_dir(&out).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(
            &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned registry required"),
        ))
        .unwrap();
        let character = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .expect("owned HumeM presentation required");
        let local = character
            .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
            .unwrap();
        let bones = character.original_bone_frames(&local, None, None).unwrap();
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|p| MeshVertex::new(p, [0., 1., 0.], [0.16; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let mut host = crate::play::PlayState::build_authority(&terrain).unwrap();
        let mut cp = host.checkpoint();
        cp.career = Career::start_real_cast(Job::WhiteMage).unwrap();
        cp.career
            .learn(
                SpellId::new(1).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        let caps = world_core::authority::checkpoint_resource_caps(&cp);
        cp.magic.mana = caps.mp;
        cp.health.hp = caps.hp / 2;
        host.restore(cp).unwrap();
        let at = host.state().player.position;
        let eye = at + Vec3::new(0., 2.8, 6.);
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
            * Mat4::look_at_rh(eye, at + Vec3::Y, Vec3::Y);
        let poses = vec![ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: Some(13),
            ranged: asset_cache::action_effects::RangedEquipment::Empty,
            id: ActorId::Player,
            race: 1,
            world: Mat4::from_translation(at),
            bones,
            size: character.original_parameters().unwrap().0,
            generation: 1,
        }];
        let gpu = renderer::Headless::new().unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut floor = MeshRenderer::new(&gpu.device, format);
        floor.upload(&gpu.device, &gpu.queue, &terrain);
        let mut body = MeshRenderer::new(&gpu.device, format);
        body.upload_dynamic(
            &gpu.device,
            &gpu.queue,
            &character.mesh_from_local(&local, None).unwrap(),
        );
        body.attach_surface(
            &gpu.device,
            &gpu.queue,
            &character.mesh_from_local(&local, None).unwrap(),
            &character.surface().unwrap(),
        )
        .unwrap();
        body.set_model(poses[0].world);
        let base = floor.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (960, 540),
            &mut [&mut body],
            None,
        );
        base.write_png(&out.join("base.png")).unwrap();
        let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
        audio.active(true);
        let mut owned = Owned::load().unwrap();
        assert!(
            owned
                .cache
                .entry(Key {
                    category: CAST_CATEGORY,
                    action: 0,
                    race: 1
                })
                .is_some(),
            "actual v4 White cast binding required"
        );
        let mut capture = |owned: &mut Owned, state: &State| {
            let mut actors = vec![&mut body];
            actors.extend(
                owned
                    .update(
                        &gpu.device,
                        &gpu.queue,
                        format,
                        state,
                        true,
                        eye,
                        &poses,
                        Some(&audio),
                    )
                    .unwrap(),
            );
            floor.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (960, 540),
                &mut actors,
                None,
            )
        };
        capture(&mut owned, host.state());
        let before_mp = host.state().magic.mana;
        let before_hp = host.state().health.hp;
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::CastReal(Spell::Cure)
            })
            .unwrap());
        assert_eq!(
            host.state().magic.mana,
            before_mp - Spell::Cure.definition().mp
        );
        let changed = |a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame| {
            (0..a.pixels.len().min(b.pixels.len()) / 4)
                .filter(|i| a.pixels[i * 4..i * 4 + 4] != b.pixels[i * 4..i * 4 + 4])
                .count()
        };
        let mut report=vec![format!("adapter={:?}",gpu.adapter_info),"Scope: actual baked v4 White cast resources, owned HumeM rig, production Owned/ParticlePool/Bgm/null backend, ordinary paid CastReal and Input interrupt. Trusted WHM/learn/wounded setup; fixed standing semantic poses. Exact equality here does not prove moving-bone history reconstruction or earned campaign/listening fidelity.".into()];
        std::fs::write(
            out.join("report.txt"),
            format!("INCOMPLETE\n{}", report.join("\n")),
        )
        .unwrap();
        let mut visible = 0;
        for age in 0..=45 {
            if age > 0 {
                host.advance(1. / 60.).unwrap();
            }
            let frame = capture(&mut owned, host.state());
            if [0, 3, 9, 45].contains(&age) {
                let pixels = changed(&base, &frame);
                visible = visible.max(pixels);
                report.push(format!(
                    "cast age={age} changed_pixels={pixels} voices_submitted={}",
                    owned.voices.submitted()
                ));
                frame
                    .write_png(&out.join(format!("cast-{age:03}.png")))
                    .unwrap();
            }
        }
        assert!(visible > 20, "owned cast-start pixels absent");
        assert!(owned.covers_cast());
        assert!(owned.voices.submitted() > 0, "cast-start PCM missing");
        let live = capture(&mut owned, host.state());
        let submitted = owned.voices.submitted();
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::TogglePause
            })
            .unwrap());
        assert!(host.state().paused);
        let paused_tick = host.state().clock.ticks();
        audio.active(false);
        for _ in 0..8 {
            host.advance(1. / 60.).unwrap();
            assert_eq!(host.state().clock.ticks(), paused_tick);
            let paused = capture(&mut owned, host.state());
            assert_eq!(live.pixels, paused.pixels);
        }
        assert_eq!(owned.voices.submitted(), submitted);
        let mut cold = Owned::load().unwrap();
        let restored = capture(&mut cold, host.state());
        assert!(cold.covers_cast());
        assert_eq!(cold.voices.submitted(), 0);
        assert_eq!(
            live.pixels, restored.pixels,
            "fixed-pose cold replay differs"
        );
        restored.write_png(&out.join("cast-045-cold.png")).unwrap();
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::TogglePause
            })
            .unwrap());
        assert!(!host.state().paused);
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::Input {
                    movement: glam::Vec2::X,
                    yaw: 0.
                }
            })
            .unwrap());
        assert_eq!(
            host.state().real_magic.event(),
            world_core::real_magic::Event::Interrupted
        );
        assert_eq!(host.state().health.hp, before_hp);
        assert_eq!(
            host.state().magic.mana,
            before_mp - Spell::Cure.definition().mp
        );
        audio.active(true);
        let interrupted = capture(&mut owned, host.state());
        assert_eq!(
            interrupted.pixels, base.pixels,
            "hard canceled cast must launch no release"
        );
        interrupted.write_png(&out.join("interrupted.png")).unwrap();
        assert!(!owned.covers_cast());
        assert!(owned
            .running
            .iter()
            .filter(|r| r.cast.is_some())
            .all(|r| r.tracks.iter().all(|t| t.simulation.live_particles() == 0)));
        for _ in 0..100 {
            if owned.voices.live_count() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            capture(&mut owned, host.state());
        }
        assert_eq!(
            owned.voices.live_count(),
            0,
            "matching cast voice must finish its stop envelope"
        );
        assert!(audio.available());
        let mut cold_interrupted = Owned::load().unwrap();
        let frame = capture(&mut cold_interrupted, host.state());
        assert_eq!(frame.pixels, base.pixels);
        assert_eq!(cold_interrupted.voices.submitted(), 0);
        report.push(format!("PASS cast-start actual_pixels={visible}; 8 paused frames exact; fixed-pose cold pixels exact with historical PCM suppressed; ordinary Input interruption retained payment, removed all cast particles, no release/heal and matching voice census became inactive (finite PCM/stop envelope; exact listening fidelity remains open)."));
        std::fs::write(out.join("report.txt"), report.join("\n")).unwrap();
        println!("{}", report.join("\n"));
    }
    #[test]
    fn ordinary_action_actor_invocation_requires_matching_body_and_known_equipment() {
        let (mut owned, mut poses, _) = cast_fixture();
        let entry = &mut std::sync::Arc::make_mut(&mut owned.cache).entries[0];
        entry.actor_resources = Some(asset_cache::action_effects::ActorResources {
            empty_ranged_class: 0,
            empty_ranged_slot: 9416,
            empty_ranged_source: 9,
            heads: (0..16).map(|i| (7080 + i, 9)).collect(),
        });
        poses[0].head_model = Some(7);
        poses[0].ranged = asset_cache::action_effects::RangedEquipment::Empty;
        let actor = owned.actor_context_for_asset(ActorId::Player, &owned.cache.entries[0], &poses);
        let invocation = actor.invocation.unwrap();
        assert_eq!(invocation.resources, [10, 1, u16::MAX]);
        assert_eq!(invocation.ranged_class, Some(0));
        poses[0].ranged = asset_cache::action_effects::RangedEquipment::Unknown;
        assert_eq!(
            owned
                .actor_context_for_asset(ActorId::Player, &owned.cache.entries[0], &poses)
                .invocation
                .unwrap()
                .ranged_class,
            None
        );
        poses[0].race = 2;
        assert!(owned
            .actor_context_for_asset(ActorId::Player, &owned.cache.entries[0], &poses)
            .invocation
            .is_none());
    }
    #[test]
    fn ordinary_action_slot5_events_are_sorted_by_birth_before_actor_service() {
        let (mut owned, mut poses, accepted) = hold_fixture();
        poses[1].reaction_state = Some(vm::ReactionActor {
            state_backed: true,
            suppressed: false,
            excluded: false,
            alternate: false,
        });
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        let mut later = accepted;
        later.tick += 1;
        owned.add(later, &poses);
        let recipient = owned.actor_context(poses[1].id);
        let other = owned.actor_context(ActorId::Player);
        let request = |at| vm::ReactionRequest {
            at,
            recipient: recipient.entity,
            other: other.entity,
            recipient_life: recipient.state,
            other_life: other.state,
            actor: Some(vm::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            }),
            category: Some(1),
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        owned.running[0].reactions = vec![request(37)];
        owned.running[1].reactions = vec![request(10)];
        let events = owned.take_native_reactions(200);
        assert_eq!(
            events.iter().map(|e| e.started).collect::<Vec<_>>(),
            [111, 137],
            "skipped render interval must not reverse overlapping starts from separate accepted actions"
        );
        assert!(owned.take_native_reactions(200).is_empty());
    }
    #[test]
    fn ordinary_action_authored_stone_dispatch_rechecks_live_contract_and_preserves_vetoes() {
        use world_core::battle::{EffectB, EffectBOrigin, ResultPresentation, ResultTarget};
        let (mut owned, mut poses, mut accepted) = hold_fixture();
        accepted.action = Spell::Stone as u16;
        accepted.presentations[0] = Some(ResultPresentation {
            target: ResultTarget::Npc(0x01000001),
            effect_b: Some(EffectB::new(1, EffectBOrigin::EngineAuthored).unwrap()),
        });
        std::sync::Arc::make_mut(&mut owned.cache).entries[0]
            .key
            .action = accepted.action;
        // The actual VM evaluates while the actor is outside the authored
        // ordinary contract (for example moving). It retains unknown predicates.
        let commands = &mut std::sync::Arc::make_mut(&mut owned.cache).entries[0]
            .program
            .as_mut()
            .unwrap()
            .programs[0]
            .commands;
        commands[0].delay = 37;
        commands.extend((0..6).map(|_| vm::Instruction {
            opcode: 0x25,
            delay: 30,
            duration: 27,
            args: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
            link: None,
            issue: None,
        }));
        accepted.variables[0].insert(0x2c, vm::Value::Unsigned(1));
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        assert_eq!(owned.running[0].reactions.len(), 6);
        assert!(owned.running[0].reactions.iter().all(|r| r.actor.is_none()));
        assert!(owned.take_native_reactions(accepted.tick + 37).is_empty());
        poses[1].authored_stone_ordinary = true;
        owned.reconcile_lives(&poses);
        assert_eq!(
            owned.take_native_reactions(accepted.tick + 67).len(),
            1,
            "live stationary recipient can become eligible after impact"
        );
        // Received predicates remain stronger than the authored fallback.
        poses[1].reaction_state = Some(vm::ReactionActor {
            state_backed: true,
            suppressed: true,
            excluded: false,
            alternate: false,
        });
        owned.reconcile_lives(&poses);
        assert!(owned.take_native_reactions(accepted.tick + 97).is_empty());
        poses[1].reaction_state = None;
        poses[1].reaction_control_holds = Some(1);
        owned.reconcile_lives(&poses);
        assert!(owned.take_native_reactions(accepted.tick + 127).is_empty());
        poses[1].reaction_control_holds = Some(0);
        poses[1].authored_stone_ordinary = false; // death or unsupported movement/model
        owned.reconcile_lives(&poses);
        assert!(owned.take_native_reactions(accepted.tick + 157).is_empty());
        poses[1].authored_stone_ordinary = true;
        poses[1].generation += 1;
        owned.reconcile_lives(&poses);
        assert!(
            owned.take_native_reactions(accepted.tick + 187).is_empty(),
            "a new allocation cannot inherit an old accepted result"
        );
    }
    #[test]
    fn delayed_reaction_uses_current_predicates_not_the_evaluation_snapshot() {
        let (mut owned, mut poses, mut accepted) = hold_fixture();
        let blocked = vm::ReactionActor {
            state_backed: true,
            suppressed: true,
            excluded: false,
            alternate: false,
        };
        let allowed = vm::ReactionActor {
            suppressed: false,
            ..blocked
        };
        poses[1].reaction_state = Some(blocked);
        accepted.variables[0].insert(0x2c, vm::Value::Unsigned(1));
        let wait = vm::Instruction {
            opcode: 0,
            delay: 37,
            duration: 0,
            args: vec![],
            link: None,
            issue: None,
        };
        let hit = vm::Instruction {
            opcode: 0x25,
            delay: 30,
            duration: 27,
            args: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
            link: None,
            issue: None,
        };
        let commands = &mut std::sync::Arc::make_mut(&mut owned.cache).entries[0]
            .program
            .as_mut()
            .unwrap()
            .programs[0]
            .commands;
        commands.clear();
        commands.push(wait);
        commands.push(hit.clone());
        commands.push(hit);
        owned.reconcile_lives(&poses);
        owned.add(accepted.clone(), &poses);
        assert_eq!(
            owned.running[0].reactions.len(),
            2,
            "a future request is retained despite the earlier veto"
        );
        assert!(owned.running[0].reactions[0].actor.unwrap().suppressed);
        poses[1].reaction_state = Some(allowed);
        owned.reconcile_lives(&poses);
        assert_eq!(owned.take_native_reactions(accepted.tick + 37).len(), 1);
        poses[1].reaction_state = Some(blocked);
        owned.reconcile_lives(&poses);
        assert!(owned.take_native_reactions(accepted.tick + 67).is_empty());
    }
    #[test]
    fn ordinary_action_mammet59_model_count_and_vm_count_veto_only_their_generation() {
        let (mut owned, mut poses, accepted) = hold_fixture();
        poses[1].reaction_control_holds = Some(1);
        poses[1].reaction_state = Some(vm::ReactionActor {
            state_backed: true,
            suppressed: false,
            excluded: false,
            alternate: false,
        });
        owned.reconcile_lives(&poses);
        owned.add(accepted, &poses);
        let recipient = owned.actor_context(poses[1].id);
        let other = owned.actor_context(ActorId::Player);
        // Explicit declared receipt/category and actor-predicate fixture. This
        // does not install an ordinary-host effectB or reaction-state policy.
        let request = |at| vm::ReactionRequest {
            at,
            recipient: recipient.entity,
            other: other.entity,
            recipient_life: recipient.state,
            other_life: other.state,
            actor: Some(vm::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            }),
            category: Some(1),
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        owned.running[0].reactions = vec![request(37), request(67), request(97), request(137)];
        let tick = owned.running[0].accepted.tick;
        owned
            .hold_book
            .reconcile_actors(owned.lives.iter().map(|l| l.handle));
        owned.hold_book.register_instance(77);
        let owner = holds::Owner {
            instance: 77,
            task: 0,
        };
        owned
            .hold_book
            .begin_control(owner, recipient.state.unwrap(), 500.);
        assert!(owned.take_native_reactions(tick + 37).is_empty());
        poses[1].reaction_control_holds = Some(0);
        owned.reconcile_lives(&poses);
        assert!(
            owned.take_native_reactions(tick + 67).is_empty(),
            "model59 completion cannot release an independent VM59 veto"
        );
        owned.hold_book.destroy_owner(owner);
        let ready = owned.take_native_reactions(tick + 97);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].generation, poses[1].generation);
        poses[1].generation += 1;
        owned.reconcile_lives(&poses);
        assert!(
            owned.take_native_reactions(tick + 137).is_empty(),
            "old model/VM actor handle cannot target a reused renderer entity"
        );
        assert_eq!(
            owned
                .lives
                .iter()
                .find(|l| l.id == poses[1].id)
                .unwrap()
                .external_control_holds,
            Some(0)
        );
    }
    #[test]
    fn ordinary_action_native_reaction_bridge_requires_facts_and_preserves_target_epoch() {
        let (mut owned, mut poses, accepted) = hold_fixture();
        owned.reconcile_lives(&poses);
        owned.add(accepted, &poses);
        let recipient = owned.actor_context(poses[1].id);
        let other = owned.actor_context(ActorId::Player);
        let request = vm::ReactionRequest {
            at: 37,
            recipient: recipient.entity,
            other: other.entity,
            recipient_life: recipient.state,
            other_life: other.state,
            actor: Some(vm::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            }),
            category: Some(1),
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        let tick = owned.running[0].accepted.tick;
        let mut unknown = request.clone();
        unknown.at = 36;
        let mut unknown_strength = request.clone();
        unknown_strength.category = None;
        owned.running[0].reactions = vec![unknown, unknown_strength, request.clone()];
        assert!(
            owned.take_native_reactions(tick + 36).is_empty(),
            "unknown current actor state must not synthesize a reaction"
        );
        poses[1].reaction_state = request.actor;
        owned.reconcile_lives(&poses);
        let events = owned.take_native_reactions(tick + 40);
        assert_eq!(
            events.len(),
            1,
            "missing facts must never synthesize a reaction"
        );
        assert_eq!(events[0].recipient, poses[1].id);
        assert_eq!(events[0].generation, poses[1].generation);
        assert_eq!(
            events[0].started,
            tick + 37,
            "late presentation keeps original phase"
        );
        assert_eq!(f32::from_bits(events[0].request.fields[0]), 0.2);
        assert!(owned.take_native_reactions(tick + 40).is_empty());
        let mut later = request;
        later.at = 67;
        owned.running[0].reactions.push(later);
        owned.reconcile_lives(&poses[..1]);
        owned.reconcile_lives(&poses);
        assert!(
            owned.take_native_reactions(tick + 67).is_empty(),
            "old target epoch cannot react on new actor allocation"
        );
    }
    #[test]
    fn ordinary_action_reaction_queue_deduplicates_cold_and_rejects_reused_target() {
        let (mut owned, poses, accepted) = hold_fixture();
        owned.reconcile_lives(&poses);
        owned.add(accepted, &poses);
        let recipient = owned.actor_context(poses[1].id);
        let other = owned.actor_context(ActorId::Player);
        let request = |at| vm::ReactionRequest {
            at,
            recipient: recipient.entity,
            other: other.entity,
            recipient_life: recipient.state,
            other_life: other.state,
            actor: None,
            category: Some(1),
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        owned.running[0].reactions = vec![request(37), request(67), request(138)];
        let mut out = Vec::new();
        advance_reactions(&mut owned.running[0], 37, &owned.lives, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.recipient, recipient.entity);
        out.clear();
        advance_reactions(&mut owned.running[0], 37, &owned.lives, &mut out);
        assert!(out.is_empty());
        owned.running[0].mute_initial_audio = true;
        advance_reactions(&mut owned.running[0], 67, &owned.lives, &mut out);
        assert!(out.is_empty());
        owned.running[0].mute_initial_audio = false;
        owned.reconcile_lives(&poses[..1]);
        owned.reconcile_lives(&poses);
        assert_ne!(owned.actor_context(poses[1].id).state, recipient.state);
        advance_reactions(&mut owned.running[0], 138, &owned.lives, &mut out);
        assert!(
            out.is_empty(),
            "stale target cannot redirect reaction onto replacement or player"
        );
    }
    #[test]
    fn fire_epoch_reset_waits_for_old_voice_backlog_before_retiring_current_holds() {
        if std::env::var_os("FFXI_FIRE_RESET_REGRESSION").is_none() {
            return;
        }
        assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
        let gpu = renderer::Headless::new().expect("reset regression requires GPU");
        let mut effects = crate::effects::Effects::new(
            &gpu.device,
            &gpu.queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
        audio.active(false);
        let pcm = formats::bgw::Music {
            rate: 48000,
            channels: 1,
            loop_start: Some(0),
            samples: vec![100; 4800],
        };
        let mut backlog = crate::effects::voices::Voices::default();
        assert!(backlog.start_nonspatial((99, 0, 1), Some(&pcm), Some(&audio)));
        let (mut current, poses, accepted) = hold_fixture();
        current.reconcile_lives(&poses);
        current.add(accepted.clone(), &poses);
        current.rebuild_holds(100);
        assert_eq!(current.hold_count(poses[1].id, 7), 1);
        effects.owned_actions = Some(current);
        effects.retiring_voices.push(backlog);
        assert_eq!(
            effects.reset_owned_for_restore(None),
            crate::effects::OwnedRestoreStatus::PendingAudioRetirement
        );
        assert!(effects.restore_reset_pending);
        assert_eq!(
            effects
                .owned_actions
                .as_ref()
                .unwrap()
                .hold_count(poses[1].id, 7),
            1,
            "the blocked current owner must not be falsely reported retired"
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while effects.poll_owned_restore(Some(&audio)) != crate::effects::OwnedRestoreStatus::Ready
        {
            assert!(
                std::time::Instant::now() < deadline,
                "null stop FIFO failed to retire"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let fresh = effects.owned_actions.as_ref().unwrap();
        assert!(fresh.running.is_empty());
        assert!(fresh.lives.is_empty());
        assert_eq!(fresh.hold_count(poses[1].id, 7), 0);
        assert!(!effects.restore_reset_pending);
        // Install a new real scheduler owner after the reset barrier. Repeated
        // polling must not clear the new lifetime as though it were the old one.
        let (mut replacement, poses, accepted) = hold_fixture();
        replacement.reconcile_lives(&poses);
        replacement.add(accepted, &poses);
        replacement.rebuild_holds(100);
        effects.owned_actions = Some(replacement);
        for _ in 0..3 {
            assert_eq!(
                effects.poll_owned_restore(Some(&audio)),
                crate::effects::OwnedRestoreStatus::Ready
            );
            assert_eq!(
                effects
                    .owned_actions
                    .as_ref()
                    .unwrap()
                    .hold_count(poses[1].id, 7),
                1
            );
            assert_eq!(effects.owned_actions.as_ref().unwrap().running.len(), 1);
        }
    }
}
