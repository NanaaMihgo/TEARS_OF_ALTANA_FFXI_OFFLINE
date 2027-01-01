//! Field melee battle presentation (re704, SPEC-battle-fx): hit sparks and
//! sounds, miss/evade voices and death cries from each actor's own owned
//! battle routines (`FFXI_BATTLE_EFFECTS`, `action_effects::battle`).
//!
//! re721: a melee result carries the host's critical, guard, parry and
//! shield facts ([`world_core::battle::annotate`]): `dada` reads them as the
//! client's result variables (reaction 0x28 = 2 guard, 3 parry, 4 shield;
//! effect A 0x2B bit 2 = critical, `crtl`), so the target runs its own
//! `gurd` / `pary` / `gur1` and a critical plays the system `hi14` / `hi29`.
//! A creature's op 0x05 clips in those reactions (its `gud?`) are handed to
//! its body ([`BattleEffects::take_motions`]); a PC body's weapon-free
//! routines play its face's voices.
//!
//! Each accepted melee result of the host battle feed starts the attacker's
//! swing on the host clock. The scheduler hands every op 0x03 `dada` and op
//! 0x09 child off ([`vm::Context::swap_handoffs`]); this runtime starts it at
//! its dispatch tick from the running actor's own baked routine, as the
//! client looks a named scheduler up in that actor's resources. Particles,
//! positional voices and draws are the event actor runtime's. Presentation
//! only: nothing here reaches the host, saves or event outcomes, and old
//! feed entries are never replayed.
use super::event_actor::{EventActorEffects, EventActorPose};
use super::ActorPose;
use asset_cache::{
    action_effects::{
        battle::{self, Owner},
        scheduler as vm, Cache,
    },
    original_emote_particle as px,
};
use formats::pc_tables::LookRace;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use world_core::battle::{Entry, Kind, Source};

/// The player's presentation entity (the scheduler's "source is a PC" test
/// reads its high byte as zero, as the gameplay action runtime does).
pub(crate) const PLAYER: u32 = 0;
const MAX_PENDING: usize = 256;
const MAX_DEPTH: u8 = 6;
const MAX_TRACE: usize = 512;

/// Who an entity is drawn as, for picking its own routines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    /// A PC body with its drawn main weapon model (0 = bare hands) and its
    /// face model (re721: its weapon-free routines' voices).
    Pc(LookRace, u16, u16),
    /// An owned monster model.
    Creature(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    due: u64,
    actor: u32,
    other: u32,
    routine: usize,
    reaction: u32,
    amount: u16,
    /// re721: effect A bit 2 (a critical hit).
    critical: bool,
    /// re723: the added-effect value 0x2F (`atpr`) and the spikes/counter
    /// value 0x33 (`dam0`: 1..10 spikes `sb00`..`sb09`, 63 counter `cnt0`).
    added: u32,
    spikes: u32,
    depth: u8,
}
/// re723: the added-effect and spikes/counter values of a melee result's
/// joined facts ([`world_core::battle::annotate`]): a counter of a swing
/// that dealt nothing takes the spikes variable (63: `cnt0` in place of the
/// reaction, as the owned `dam0` presents a countered attack); a counter
/// after a landed swing (the engine's counter does not avoid the hit) keeps
/// the hit's reaction and is only logged. Otherwise the player's spikes (1,
/// 2, 5).
fn extras(annotation: world_core::battle::Annotation, amount: u16) -> (u32, u32) {
    let world_core::battle::Annotation::Melee(d) = annotation else {
        return (0, 0);
    };
    let added = d.added.map_or(0, |a| a.animation());
    let spikes = if d.counter.is_some() && amount == 0 {
        world_core::battle::COUNTER_VALUE
    } else {
        d.spikes
            .and_then(|(spell, _)| world_core::battle::spikes_value(spell))
            .unwrap_or(0)
    };
    (added, spikes)
}
/// re723: a field monster spell's presentation step: the caster's own cast
/// start (its looping `cabk` / `cawh`), its release (`shbk` / `shwh`) or an
/// interruption (the loop ends).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CastStep {
    Start {
        caster: u32,
        target: u32,
        black: bool,
    },
    Release {
        caster: u32,
        target: u32,
        black: bool,
    },
    Interrupted {
        caster: u32,
    },
    /// re830: a monster readies a TP move (its own `cate`: the readying
    /// glow and `ma0?`), until the move lands or is interrupted.
    Readies {
        caster: u32,
        target: u32,
    },
    ReadyEnds {
        caster: u32,
        /// The move landed (not interrupted).
        landed: bool,
    },
}
pub(crate) fn cast_step(entry: &Entry) -> Option<CastStep> {
    use world_core::battle::{MonsterSpellEvent as Ev, SpellTarget};
    let black = |spell: world_core::spellbook::Spell| {
        asset_cache::action_effects::CastFamily::spell(spell as u16)
            == Some(asset_cache::action_effects::CastFamily::Black)
    };
    match entry.kind {
        Kind::MonsterSpell {
            opponent,
            spell,
            event,
        } => {
            let caster = opponent.npc_id();
            let on = |t: SpellTarget| match t {
                SpellTarget::Player => PLAYER,
                _ => caster,
            };
            Some(match event {
                Ev::Casting(t) => CastStep::Start {
                    caster,
                    target: on(t),
                    black: black(spell),
                },
                Ev::Interrupted => CastStep::Interrupted { caster },
                Ev::Resisted(t) | Ev::Enfeebled { target: t, .. } => CastStep::Release {
                    caster,
                    target: on(t),
                    black: black(spell),
                },
                Ev::Healed(_) | Ev::Damaged(..) => CastStep::Release {
                    caster,
                    target: caster,
                    black: black(spell),
                },
            })
        }
        Kind::Hit {
            opponent: opponent @ world_core::practice::Opponent::Area(_),
            outgoing: false,
            source: Source::Real(spell),
            ..
        } => Some(CastStep::Release {
            caster: opponent.npc_id(),
            target: PLAYER,
            black: black(spell),
        }),
        // re830: the readying window (LandSandBoat's category 7 `cate`).
        Kind::MonsterReadies { opponent, .. } => Some(CastStep::Readies {
            caster: opponent.npc_id(),
            target: PLAYER,
        }),
        Kind::MonsterSkillInterrupted { opponent, .. } => Some(CastStep::ReadyEnds {
            caster: opponent.npc_id(),
            landed: false,
        }),
        Kind::MonsterSkill { opponent, .. }
        | Kind::Hit {
            opponent,
            outgoing: false,
            source: Source::MonsterSkill(_),
            ..
        } => Some(CastStep::ReadyEnds {
            caster: opponent.npc_id(),
            landed: true,
        }),
        _ => None,
    }
}
/// re721: the result variables `dada` reads (SPEC-battle-fx §3).
pub(crate) const REACTION_GUARD: u32 = 2;
pub(crate) const REACTION_PARRY: u32 = 3;
pub(crate) const REACTION_SHIELD: u32 = 4;
/// Effect A (0x2B): the bit `crtl` tests.
pub(crate) const EFFECT_CRITICAL: u32 = 2;
/// One accepted melee result: (attacker, target, reaction, amount,
/// critical).
type Melee = (u32, u32, u32, u16, bool);
fn melee(entry: &Entry, annotation: world_core::battle::Annotation) -> Option<Melee> {
    match entry.kind {
        Kind::Hit {
            opponent,
            outgoing,
            amount,
            source: Source::Strike,
            ..
        } => {
            let npc = opponent.npc_id();
            let (attacker, target) = if outgoing {
                (PLAYER, npc)
            } else {
                (npc, PLAYER)
            };
            let detail = match annotation {
                world_core::battle::Annotation::Melee(d) => d,
                _ => Default::default(),
            };
            use world_core::melee_skills::Skill;
            // A zero-amount melee result is the host's miss (message 15):
            // the evade reaction 1. Every landed hit is reaction 0; re721:
            // a guard, parry or shield block is the defender's reaction.
            let reaction = match detail.defense {
                Some(Skill::Guard) => REACTION_GUARD,
                Some(Skill::Parry) => REACTION_PARRY,
                Some(Skill::Shield) => REACTION_SHIELD,
                _ => u32::from(amount == 0),
            };
            Some((attacker, target, reaction, amount, detail.critical))
        }
        // The player's pet and the monster it fights.
        Kind::PetHit {
            pet: world_core::pets::Recipient::PlayerPet { .. },
            target: world_core::pets::Target::Enemy(npc),
            amount,
            outgoing,
        } => {
            let pet = crate::pet_body::entity(0);
            let (attacker, target) = if outgoing { (pet, npc) } else { (npc, pet) };
            Some((attacker, target, u32::from(amount == 0), amount, false))
        }
        _ => None,
    }
}
/// re708: one accepted player ranged result (attacker, target, reaction,
/// amount): the finish's `ls##` runs the system `ldad` on the shooter.
fn ranged(entry: &Entry) -> Option<Melee> {
    match entry.kind {
        Kind::Hit {
            opponent,
            outgoing: true,
            amount,
            source: Source::Ranged,
            ..
        } => Some((
            PLAYER,
            opponent.npc_id(),
            u32::from(amount == 0),
            amount,
            false,
        )),
        _ => None,
    }
}
/// The first owner of `routine` for an entity drawn as `body`.
#[cfg(test)]
pub(crate) fn owner(body: Body, routine: usize) -> Owner {
    owners(body, routine)[0]
}
/// The owners to look `routine` up in, in order: re721: a PC body's
/// weapon-free routines are its face's voiced ones first, then re704's
/// voiceless ones (a cache without voices).
fn owners(body: Body, routine: usize) -> [Owner; 2] {
    match body {
        _ if battle::system(routine) => [Owner::System; 2],
        Body::Creature(model) => [Owner::Creature(model); 2],
        Body::Pc(race, weapon, _)
            if battle::SWING.contains(&routine)
                || routine == battle::HIT
                || routine == battle::COUNTER =>
        {
            [Owner::Pc(race, weapon); 2]
        }
        Body::Pc(race, _, face) => [
            Owner::Pc(race, battle::voiced(face).unwrap_or(battle::ANY_WEAPON)),
            Owner::Pc(race, battle::ANY_WEAPON),
        ],
    }
}

/// The scheduler context of a melee routine run: its actor and other actor
/// with the result variables `dada` reads (SPEC-battle-fx §3).
fn melee_context(p: &Pending, seed: u64) -> vm::Context {
    let actor = |entity| vm::Actor {
        entity,
        predicates: battle::predicates(),
        reaction: Some(field_reaction()),
        invocation: Some(vm::Invocation {
            resources: battle::INVOCATION.to_vec(),
            ranged_class: None,
            selection_suppressed: None,
        }),
        ..Default::default()
    };
    vm::Context {
        source: actor(p.actor),
        targets: vec![vm::Target {
            actor: actor(p.other),
            variables: [
                (0x28, vm::Value::Unsigned(p.reaction)),
                (0x2d, vm::Value::Unsigned(u32::from(p.amount))),
                (
                    0x2b,
                    vm::Value::Unsigned(if p.critical { EFFECT_CRITICAL } else { 0 }),
                ),
                // re723: `atpr`'s added effect and `dam0`'s spikes /
                // counter.
                (0x2f, vm::Value::Unsigned(p.added)),
                (0x33, vm::Value::Unsigned(p.spikes)),
            ]
            .into_iter()
            .collect(),
        }],
        enabled_content: 1,
        swap_handoffs: true,
        skip_unpresented_2c: true,
        seed,
        ..Default::default()
    }
}

/// Merge battle caches: every entry by key, the first of a key winning.
fn merge(caches: Vec<Cache>) -> Result<Cache, String> {
    if caches.is_empty() || caches.len() > 8 {
        return Err("Battle effects need one to eight caches".into());
    }
    let count = caches.len();
    let mut entries: Vec<_> = caches.into_iter().flat_map(|c| c.entries).collect();
    // Stable: the earlier cache's entry stays first among equal keys.
    entries.sort_by_key(|e| e.key);
    entries.dedup_by_key(|e| e.key);
    // Each cache was validated as read (at most `MAX_ENTRIES`); re721: the
    // merged set (the melee cache, its defense/voice and ranged
    // supplements) is bounded by their count, not by one cache's bound.
    if entries.len() > count * asset_cache::action_effects::MAX_ENTRIES
        || entries.windows(2).any(|p| p[0].key >= p[1].key)
    {
        return Err("Duplicate or excessive merged battle bindings".into());
    }
    Ok(Cache { entries })
}

pub(crate) struct BattleEffects {
    runtime: EventActorEffects,
    seen: Option<Option<u64>>,
    scene: Option<u64>,
    pending: Vec<Pending>,
    started: usize,
    unbaked: usize,
    /// The totals last logged.
    logged: [usize; 4],
    /// Bounded proof trace: one line per started routine with its waves.
    trace: Vec<String>,
    /// re708: `damg` flinch requests (op 0x21) awaiting their dispatch
    /// tick, with the recipient's and the other actor's entities.
    reactions: Vec<(u64, vm::ReactionRequest)>,
    /// Flinches handed to bodies, and ones the recipient did not take.
    flinches: [usize; 2],
    /// re721: a creature's op 0x05 clips in its evade / defensive
    /// reactions, due at their dispatch tick.
    motions: Vec<Motion>,
    /// Readied TP moves resolved: the monster, whether the move landed, and
    /// the host tick.
    resolved: Vec<(u32, bool, u64)>,
    /// The player's latest swing round as its body presents it. A two-hand
    /// round's results take their hand's swing; every player melee result
    /// lands when its hand's blow does (`crate::result_hold`).
    player_round: Option<crate::result_hold::PlayerRound>,
    /// Each creature model's swing contact (its `ati0` result hand-off).
    creature_contacts: std::collections::HashMap<u16, Option<f32>>,
    /// Each creature model's effect points ([`BattleEffects::place_points`]).
    creature_points: std::collections::HashMap<u16, Option<std::sync::Arc<Vec<px::Point>>>>,
    /// The last body's swing contacts ([`BattleEffects::swing_contacts`]).
    contacts: Option<(Body, [Option<f32>; 3])>,
}
/// re721: one due op 0x05 body clip of a creature's battle reaction: its
/// entity, its owned model (the clip is the model file's) and the request.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Motion {
    pub entity: u32,
    pub model: u16,
    pub started: u64,
    pub request: vm::MotionRequest,
    /// The readying pose of a TP move (`cate`).
    pub ready: bool,
}
/// The owned file of monster model `model` (its clips' key in the monster
/// skill motion cache, re721).
pub(crate) fn model_file(model: u16) -> u32 {
    formats::ftable::model_slot(model)
}
/// The creature reactions whose op 0x05 clips are played (re721), and
/// re723's cast starts and releases (`ma0?`, `ma1?`, `ma2?`); re830: the
/// TP-move readying `cate` (its `cast`'s `ma0?`).
pub(crate) const MOTION_ROUTINES: [usize; 9] = [
    battle::EVADE,
    battle::GUARD,
    battle::PARRY,
    battle::SHIELD,
    battle::CAST_BLACK,
    battle::CAST_WHITE,
    battle::RELEASE_BLACK,
    battle::RELEASE_WHITE,
    battle::READY,
];
/// One due battle flinch for a body: its entity, the resolved request and
/// the host tick it started at.
pub(crate) struct Flinch {
    pub entity: u32,
    pub request: vm::ResolvedReaction,
    pub started: u64,
}
/// The reaction predicates of a field battle actor (engine policy, re708):
/// not state-backed (the host has no native status code or effectB, so the
/// flinch plays at full strength), never suppressed, excluded or alternate.
fn field_reaction() -> vm::ReactionActor {
    vm::ReactionActor {
        state_backed: false,
        suppressed: false,
        excluded: false,
        alternate: false,
    }
}
impl BattleEffects {
    /// `None` without the variable; an unreadable cache is reported and the
    /// field stays without battle effects.
    pub(crate) fn from_environment() -> Option<Self> {
        let paths = std::env::var_os("FFXI_BATTLE_EFFECTS")?;
        // re708: the variable may list several caches (the re704 melee
        // cache and a supplement); they are merged, the first entry of a
        // key winning.
        let paths: Vec<_> = std::env::split_paths(&paths).collect();
        let merged = paths
            .iter()
            .map(|p| Cache::read(p))
            .collect::<Result<Vec<_>, _>>()
            .and_then(merge);
        match merged.and_then(Self::new) {
            Ok(fx) => {
                log::info!(
                    "owned battle effects loaded ({} routines)",
                    fx.runtime.cache().entries.len()
                );
                Some(fx)
            }
            Err(error) => {
                log::warn!("owned battle effects unavailable ({error}); no battle effects");
                None
            }
        }
    }
    /// `--check-event-inputs`: read and merge the `FFXI_BATTLE_EFFECTS` list
    /// exactly as play does and build the runtime from it: (caches, entries
    /// read, merged routines). Play reports a failure and goes on without
    /// battle effects; the check does not.
    pub(crate) fn check(paths: &std::ffi::OsStr) -> Result<(usize, usize, usize), String> {
        let mut caches = Vec::new();
        for p in std::env::split_paths(paths) {
            caches.push(Cache::read(&p).map_err(|e| format!("{}: {e}", p.display()))?);
        }
        let (count, read) = (
            caches.len(),
            caches.iter().map(|c| c.entries.len()).sum::<usize>(),
        );
        let fx = Self::new(merge(caches)?)?;
        Ok((count, read, fx.runtime.cache().entries.len()))
    }
    pub(crate) fn new(cache: Cache) -> Result<Self, String> {
        Ok(Self {
            runtime: EventActorEffects::battle(cache)?,
            seen: None,
            scene: None,
            pending: Vec::new(),
            started: 0,
            unbaked: 0,
            logged: [0; 4],
            trace: Vec::new(),
            reactions: Vec::new(),
            flinches: [0; 2],
            resolved: Vec::new(),
            motions: Vec::new(),
            player_round: None,
            creature_contacts: Default::default(),
            creature_points: Default::default(),
            contacts: None,
        })
    }
    /// The player's swing round in progress, if any (its start tick and
    /// hands); the latest one is kept for results observed after it ends.
    pub(crate) fn set_player_round(&mut self, round: Option<crate::result_hold::PlayerRound>) {
        if round.is_some() {
            self.player_round = round;
        }
    }
    /// The routine tick of the contact of each of `body`'s swing routines
    /// (`ati0..2`): when its result routine is handed off, as the client
    /// lands a swing at `dada`. `None` for a routine the body lacks.
    pub(crate) fn swing_contacts(&mut self, body: Body) -> [Option<f32>; 3] {
        if let Some((cached, contacts)) = self.contacts {
            if cached == body {
                return contacts;
            }
        }
        let contacts = self.contacts_of(body);
        self.contacts = Some((body, contacts));
        contacts
    }
    /// The swing contact of a creature model's first swing (`ati0`), the
    /// clip its body plays for a melee swing; cached per model.
    pub(crate) fn creature_contact(&mut self, model: u16) -> Option<f32> {
        if let Some(contact) = self.creature_contacts.get(&model) {
            return *contact;
        }
        let contact = self.contacts_of(Body::Creature(model))[0];
        if self.creature_contacts.len() < MAX_PENDING {
            self.creature_contacts.insert(model, contact);
        }
        contact
    }
    fn contacts_of(&self, body: Body) -> [Option<f32>; 3] {
        battle::SWING.map(|routine| {
            let (_, key) = self.key(body, routine)?;
            let set = self.runtime.cache().entry(key)?.program.clone()?;
            let context = melee_context(
                &Pending {
                    due: 0,
                    actor: PLAYER,
                    other: PLAYER + 1,
                    routine,
                    reaction: 0,
                    amount: 0,
                    critical: false,
                    added: 0,
                    spikes: 0,
                    depth: 0,
                },
                0,
            );
            let evaluation = set.evaluate_operations(&context, 3600);
            evaluation
                .handoffs
                .iter()
                .find(|h| h.name == battle::ROUTINES[battle::RESULT])
                .map(|h| f32::from(h.at))
        })
    }
    /// Routines started, starts with no baked routine or drawn body, and
    /// voices played / due with no stream or PCM.
    fn totals(&self) -> [usize; 4] {
        let (played, unplayed) = self.runtime.voices();
        [self.started, self.unbaked, played, unplayed]
    }
    fn has(&self, body: Body, routine: usize) -> bool {
        self.key(body, routine).is_some()
    }
    /// The baked key of `body`'s `routine` (its first owner the cache has).
    fn key(&self, body: Body, routine: usize) -> Option<(Owner, asset_cache::action_effects::Key)> {
        owners(body, routine).into_iter().find_map(|o| {
            battle::key(o, routine)
                .ok()
                .filter(|key| self.runtime.cache().entry(*key).is_some())
                .map(|key| (o, key))
        })
    }
    /// Queue the presentations of feed entries new since the last call. The
    /// first call, a feed that went backwards and a scene change re-base
    /// silently; nothing old is replayed.
    pub(crate) fn observe(
        &mut self,
        entries: &std::collections::VecDeque<Entry>,
        scene: Option<u64>,
        bodies: &dyn Fn(u32) -> Option<Body>,
        audio: Option<&crate::music::Bgm>,
    ) {
        let last = entries.back().map(|e| e.sequence);
        if scene != self.scene {
            self.scene = scene;
            self.pending.clear();
            self.reactions.clear();
            self.motions.clear();
            self.resolved.clear();
            self.runtime.clear(audio);
            self.seen = None;
        }
        let Some(since) = self.seen.replace(last) else {
            return;
        };
        if since.is_some_and(|s| last < Some(s)) {
            self.pending.clear();
            self.reactions.clear();
            self.motions.clear();
            self.resolved.clear();
            return;
        }
        if scene.is_none() {
            return;
        }
        // re721: each melee hit's critical / defense facts.
        let annotations = world_core::battle::annotate(entries.iter());
        for (entry, annotation) in entries
            .iter()
            .zip(annotations)
            .filter(|(e, _)| since.is_none_or(|s| e.sequence > s))
        {
            // re723: a field monster's cast start, release or interruption.
            if let Some(step) = cast_step(entry) {
                self.cast(entry.tick, step, bodies);
            }
            let amount = match entry.kind {
                Kind::Hit { amount, .. } => amount,
                _ => 0,
            };
            let (added, spikes) = extras(annotation, amount);
            if let Some((attacker, target, reaction, amount, critical)) = melee(entry, annotation) {
                // The server's result animation picks one of the swings; the
                // host has none, so successive results take turns among the
                // swings the attacker owns (engine policy).
                let swings: Vec<usize> = bodies(attacker)
                    .map(|b| {
                        battle::SWING
                            .into_iter()
                            .filter(|r| self.has(b, *r))
                            .collect()
                    })
                    .unwrap_or_default();
                // ENGINE-AUTHORED: a hand of the player's two-hand round
                // takes the swing its body plays for that hand
                // (crate::fist_pair), so its sound and spark match the fist.
                let hand = (attacker == PLAYER)
                    .then(|| crate::result_hold::round_hand(self.player_round, entry.tick))
                    .flatten()
                    .filter(|_| self.player_round.is_some_and(|r| r.hands >= 2));
                let turn = match hand {
                    Some(hand) => usize::from(crate::fist_pair::ROUTINES[hand]),
                    None => entry.sequence as usize,
                };
                // Every melee result lands when the attacker's blow does, as
                // its number and log line are shown (crate::result_hold).
                let due = if attacker == PLAYER {
                    crate::result_hold::player_hit_tick(self.player_round, entry.tick)
                } else {
                    let contact = match bodies(attacker) {
                        Some(Body::Creature(model)) => self.creature_contact(model),
                        _ => None,
                    };
                    crate::result_hold::monster_hit_tick(contact, entry.tick)
                };
                let routine = swings
                    .get(turn % swings.len().max(1))
                    .copied()
                    .unwrap_or(battle::SWING[0]);
                self.queue(Pending {
                    due,
                    actor: attacker,
                    other: target,
                    routine,
                    reaction,
                    amount,
                    critical,
                    added,
                    spikes,
                    depth: 0,
                });
            }
            // re708: a ranged result starts the system `ldad` on the
            // shooter at the host's result tick (engine policy: the host
            // has no earlier release); it hands the target `ldam` / `sway`.
            if let Some((attacker, target, reaction, amount, critical)) = ranged(entry) {
                self.queue(Pending {
                    due: entry.tick,
                    actor: attacker,
                    other: target,
                    routine: battle::RANGED_RESULT,
                    reaction,
                    amount,
                    critical,
                    added: 0,
                    spikes: 0,
                    depth: 0,
                });
            }
            // A defeated monster (Won) or the downed player (Lost) runs its
            // own `dead` after the last hit queued on it.
            let dying = match entry.kind {
                Kind::Won { opponent, .. } => Some((opponent.npc_id(), PLAYER)),
                Kind::Lost(opponent) => Some((PLAYER, opponent.npc_id())),
                _ => None,
            };
            if let Some((npc, other)) = dying {
                // The death follows the last hit queued on it.
                let after = self
                    .pending
                    .iter()
                    .filter(|p| p.other == npc || p.actor == npc)
                    .map(|p| p.due)
                    .max()
                    .map_or(entry.tick, |d| d.max(entry.tick));
                self.queue(Pending {
                    due: after,
                    actor: npc,
                    other,
                    routine: battle::DEATH,
                    reaction: 0,
                    amount: 0,
                    critical: false,
                    added: 0,
                    spikes: 0,
                    depth: MAX_DEPTH,
                });
            }
        }
    }
    /// re723: queue a field caster's cast start or release on its own body
    /// (a creature with the routine baked), ending its running cast glow at
    /// a release or an interruption.
    fn cast(&mut self, tick: u64, step: CastStep, bodies: &dyn Fn(u32) -> Option<Body>) {
        let (caster, target, routine) = match step {
            CastStep::Start {
                caster,
                target,
                black,
            } => (
                caster,
                target,
                Some(if black {
                    battle::CAST_BLACK
                } else {
                    battle::CAST_WHITE
                }),
            ),
            CastStep::Release {
                caster,
                target,
                black,
            } => (
                caster,
                target,
                Some(if black {
                    battle::RELEASE_BLACK
                } else {
                    battle::RELEASE_WHITE
                }),
            ),
            CastStep::Interrupted { caster } => (caster, caster, None),
            CastStep::Readies { caster, target } => (caster, target, Some(battle::READY)),
            CastStep::ReadyEnds { caster, landed } => {
                // One move on several recipients resolves once.
                if self.resolved.len() < MAX_PENDING
                    && !self
                        .resolved
                        .iter()
                        .any(|(c, _, t)| (*c, *t) == (caster, tick))
                {
                    self.resolved.push((caster, landed, tick));
                }
                // A readying pose still waiting to start never starts.
                self.motions.retain(|m| m.entity != caster || !m.ready);
                // re830: the readying glow ends when the move lands.
                if let Some(body) = bodies(caster) {
                    let keys: Vec<_> = self
                        .key(body, battle::READY)
                        .map(|(_, k)| k)
                        .into_iter()
                        .collect();
                    let stopped = self.runtime.stop_runs(caster, &keys);
                    if stopped > 0 && self.trace.len() < MAX_TRACE {
                        self.trace.push(format!(
                            "tick {tick} readying on {caster:#x} ends ({stopped} glow runs stopped)"
                        ));
                        log::info!("battle fx {}", self.trace.last().unwrap());
                    }
                }
                self.pending
                    .retain(|p| p.actor != caster || p.routine != battle::READY);
                return;
            }
        };
        if matches!(step, CastStep::Readies { .. }) {
            if self.trace.len() < MAX_TRACE {
                self.trace
                    .push(format!("tick {tick} {caster:#x} readies a TP move (cate)"));
                log::info!("battle fx {}", self.trace.last().unwrap());
            }
        } else if !matches!(step, CastStep::Start { .. }) {
            if let Some(body) = bodies(caster) {
                let keys: Vec<_> = [battle::CAST_BLACK, battle::CAST_WHITE]
                    .into_iter()
                    .filter_map(|r| self.key(body, r).map(|(_, k)| k))
                    .collect();
                let stopped = self.runtime.stop_runs(caster, &keys);
                if self.trace.len() < MAX_TRACE {
                    self.trace.push(format!(
                        "tick {tick} cast on {caster:#x} ends ({stopped} glow runs stopped)"
                    ));
                    log::info!("battle fx {}", self.trace.last().unwrap());
                }
            }
            // A cast glow still waiting to start never starts.
            self.pending.retain(|p| {
                p.actor != caster || ![battle::CAST_BLACK, battle::CAST_WHITE].contains(&p.routine)
            });
        }
        if let Some(routine) = routine {
            self.queue(Pending {
                due: tick,
                actor: caster,
                other: target,
                routine,
                reaction: 0,
                amount: 0,
                critical: false,
                added: 0,
                spikes: 0,
                depth: MAX_DEPTH,
            });
        }
    }
    fn queue(&mut self, pending: Pending) {
        if self.pending.len() < MAX_PENDING {
            self.pending.push(pending);
        }
    }
    /// The effect points of `body`, baked with its melee routines.
    fn body_points(&self, body: Body) -> Option<Vec<px::Point>> {
        [battle::DAMAGE, battle::HIT, battle::DEATH, battle::EVADE]
            .into_iter()
            .chain(battle::SWING)
            .filter_map(|r| self.key(body, r))
            .find_map(|(_, k)| self.runtime.cache().entry(k))
            .map(|e| e.points.clone())
    }
    /// Give each pose of a monster, a pet or an alter ego standing on a
    /// creature's rig its model's own effect points, so a spell cast on it
    /// lands on its body as a blow does, not on the ground it stands on.
    /// `model` is the creature model of a pose, if it has one.
    pub(crate) fn place_points(
        &mut self,
        poses: &mut [ActorPose],
        model: &dyn Fn(&ActorPose) -> Option<u16>,
    ) {
        for pose in poses {
            if pose.race != 0 || pose.semantics.is_some() || pose.bones.is_empty() {
                continue;
            }
            let Some(model) = model(pose) else {
                continue;
            };
            if !self.creature_points.contains_key(&model) {
                let points = self
                    .body_points(Body::Creature(model))
                    .map(std::sync::Arc::new);
                self.creature_points.insert(model, points);
            }
            pose.body_points = self.creature_points[&model].clone();
        }
    }
    /// The semantic points placing `entity`'s endpoint: its own bound rig,
    /// else its body's baked table; `None` with no bone frames (root table).
    fn points(&self, body: Option<Body>, pose: &ActorPose) -> (Option<Vec<px::Point>>, bool) {
        if pose.bones.is_empty() {
            return (Some(px::Point::root_table()), true);
        }
        if let Some(binding) = pose.semantics.as_ref().filter(|b| b.rig.is_valid()) {
            return (Some(binding.points.to_vec()), false);
        }
        let table = body.and_then(|b| self.body_points(b));
        (Some(table.unwrap_or_else(px::Point::root_table)), false)
    }
    /// Start every due routine at `now` and hand its children off.
    fn start_due(
        &mut self,
        now: u64,
        poses: &[(u32, ActorPose)],
        bodies: &dyn Fn(u32) -> Option<Body>,
    ) {
        let mut guard = 0;
        while let Some(n) = self.pending.iter().position(|p| p.due <= now) {
            guard += 1;
            if guard > MAX_PENDING {
                break;
            }
            let p = self.pending.swap_remove(n);
            let (Some(body), Some(pose), Some(other)) = (
                bodies(p.actor),
                poses.iter().find(|(e, _)| *e == p.actor).map(|(_, a)| a),
                poses.iter().find(|(e, _)| *e == p.other).map(|(_, a)| a),
            ) else {
                self.unbaked += 1;
                continue;
            };
            let Some((routine_owner, key)) = self.key(body, p.routine) else {
                self.unbaked += 1;
                continue;
            };
            let Some(set) = self
                .runtime
                .cache()
                .entry(key)
                .and_then(|e| e.program.clone())
            else {
                self.unbaked += 1;
                continue;
            };
            let seed = (u64::from(p.actor) << 32) ^ p.due ^ ((p.routine as u64) << 56);
            let context = melee_context(&p, seed);
            let evaluation = set.evaluate_operations(&context, 3600);
            // The host's result tick is when its damage number and the
            // engine's swing motion land. The client starts the swing when
            // the action arrives and lands it at `dada`; the host has no
            // earlier action, so a swing is started that much in the past
            // (engine policy) and its already due sounds play at once.
            let lead = if battle::SWING.contains(&p.routine) {
                evaluation
                    .handoffs
                    .iter()
                    .find(|h| h.name == battle::ROUTINES[battle::RESULT])
                    .map_or(0, |h| u64::from(h.at).min(p.due))
            } else {
                0
            };
            let start = p.due - lead;
            for handoff in &evaluation.handoffs {
                let Some(routine) = battle::routine(handoff.name) else {
                    continue;
                };
                let (actor, other) = if handoff.swapped {
                    (p.other, p.actor)
                } else {
                    (p.actor, p.other)
                };
                if p.depth < MAX_DEPTH {
                    self.queue(Pending {
                        due: start + u64::from(handoff.at),
                        actor,
                        other,
                        routine,
                        reaction: p.reaction,
                        amount: p.amount,
                        critical: p.critical,
                        added: p.added,
                        spikes: p.spikes,
                        depth: p.depth + 1,
                    });
                }
            }
            // re708: the routine's own flinch (op 0x21 in `damg`) is
            // played on the recipient's body at its dispatch tick.
            for request in &evaluation.reactions {
                if self.reactions.len() < MAX_PENDING {
                    self.reactions
                        .push((start + u64::from(request.at), request.clone()));
                }
            }
            // re721: a creature's own reaction clips (its `gud?`).
            if let (Body::Creature(model), true) = (body, MOTION_ROUTINES.contains(&p.routine)) {
                for request in &evaluation.motions {
                    if self.motions.len() < MAX_PENDING {
                        self.motions.push(Motion {
                            entity: p.actor,
                            model,
                            started: start + u64::from(request.at),
                            request: *request,
                            ready: p.routine == battle::READY,
                        });
                    }
                }
            }
            if self.trace.len() < MAX_TRACE {
                self.trace.push(format!(
                    "tick {} {} on {:#x} -> {:#x} ({:?}) reaction {}{}{}{} waves {:?} launches {} clips {}",
                    p.due,
                    String::from_utf8_lossy(&battle::ROUTINES[p.routine]),
                    p.actor,
                    p.other,
                    routine_owner,
                    p.reaction,
                    if p.critical { " critical" } else { "" },
                    if p.added > 0 {
                        format!(" added {}", p.added)
                    } else {
                        String::new()
                    },
                    match p.spikes {
                        0 => String::new(),
                        world_core::battle::COUNTER_VALUE => " counter".to_string(),
                        n => format!(" spikes {n}"),
                    },
                    evaluation
                        .sounds
                        .iter()
                        .map(|s| (s.at, s.wave))
                        .collect::<Vec<_>>(),
                    evaluation
                        .tracks
                        .iter()
                        .flat_map(|t| t.commands.iter())
                        .filter(|c| matches!(c.op, px::ActionOp::Launch { .. }))
                        .count(),
                    evaluation
                        .motions
                        .iter()
                        .map(|m| String::from_utf8_lossy(&m.tag).into_owned())
                        .collect::<Vec<_>>()
                        .join(","),
                ));
                log::info!("battle fx {}", self.trace.last().unwrap());
            }
            if evaluation.sounds.is_empty() && evaluation.tracks.is_empty() {
                continue;
            }
            let (a, a_root) = self.points(Some(body), pose);
            let (b, b_root) = self.points(bodies(p.other), other);
            match self.runtime.start_between(
                key,
                &set,
                &evaluation,
                [p.actor, p.other],
                [a, b],
                [a_root, b_root],
                start as f32,
                seed,
            ) {
                Ok(true) => self.started += 1,
                Ok(false) => {}
                Err(error) => log::debug!("battle fx start refused: {error}"),
            }
        }
    }
    /// re708: the flinches due by `now`, resolved for their recipients.
    /// `front` gives the recipient's facing dot toward the other actor (the
    /// automatic front/back choice); a request it cannot place, or one the
    /// field predicates veto, is dropped and counted.
    pub(crate) fn take_flinches(
        &mut self,
        now: u64,
        front: &dyn Fn(u32, u32) -> Option<f32>,
    ) -> Vec<Flinch> {
        let mut out = Vec::new();
        let mut kept = Vec::new();
        for (due, request) in self.reactions.drain(..) {
            if due > now {
                kept.push((due, request));
                continue;
            }
            match request.resolve(front(request.recipient, request.other)) {
                Ok(Some(resolved)) => out.push(Flinch {
                    entity: request.recipient,
                    request: resolved,
                    started: due,
                }),
                Ok(None) => {}
                Err(error) => {
                    self.flinches[1] += 1;
                    log::debug!("battle flinch unresolved: {error}");
                }
            }
        }
        self.reactions = kept;
        out.sort_by_key(|f| f.started);
        out
    }
    /// re721: the creature reaction clips due by `now` (oldest first).
    pub(crate) fn take_motions(&mut self, now: u64) -> Vec<Motion> {
        let (mut due, kept): (Vec<_>, Vec<_>) =
            self.motions.drain(..).partition(|m| m.started <= now);
        self.motions = kept;
        due.sort_by_key(|m| m.started);
        due
    }
    /// The readied TP moves resolved since the last call: the monster,
    /// whether the move landed, and the host tick.
    pub(crate) fn take_resolved(&mut self) -> Vec<(u32, bool, u64)> {
        std::mem::take(&mut self.resolved)
    }
    /// re721: a reaction clip a creature played, for the proof trace.
    pub(crate) fn record_motion(&mut self, motion: &Motion, result: &Result<bool, String>) {
        if self.trace.len() < MAX_TRACE {
            self.trace.push(format!(
                "reaction clip {} on {:#x} at tick {}: {:?}",
                String::from_utf8_lossy(&motion.request.tag),
                motion.entity,
                motion.started,
                result
            ));
            log::info!("battle fx {}", self.trace.last().unwrap());
        }
    }
    /// Count a flinch a body took (`true`) or refused.
    pub(crate) fn record_flinch(&mut self, taken: bool) {
        self.flinches[usize::from(!taken)] += 1;
        if self.trace.len() < MAX_TRACE {
            self.trace.push(format!(
                "flinches applied {} not applied {}",
                self.flinches[0], self.flinches[1]
            ));
            log::info!("battle fx {}", self.trace.last().unwrap());
        }
    }
    /// The point lights of the battle routines' light particles, in engine
    /// world space, for dynamic lighting (as of the last update).
    pub(crate) fn point_lights(&self, out: &mut viewer::particle_lights::ParticleLights) {
        self.runtime.point_lights(out);
    }

    /// The day fraction and host tick the next update's particles read.
    pub(crate) fn set_day(&mut self, day_phase: f32, tick: u64) {
        self.runtime.set_frame(day_phase, tick, Some(PLAYER));
    }
    /// Advance to the host tick `now` against the drawn poses, play due
    /// voices and return the draws. `active` false (paused, hidden, frozen)
    /// starts nothing new and draws nothing.
    #[allow(clippy::too_many_arguments)] // One frame's full presentation.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        now: u64,
        active: bool,
        view: (Mat4, Vec3),
        poses: &[(u32, ActorPose)],
        bodies: &dyn Fn(u32) -> Option<Body>,
        light: &px::event_mmb::Light,
        audio: Option<&crate::music::Bgm>,
        flashes: &mut Vec<px::weather::ScreenFlash>,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        if !active {
            self.runtime.service_audio(view.1, audio);
            return Ok(Vec::new());
        }
        self.start_due(now, poses, bodies);
        let drawn: Vec<EventActorPose> = poses
            .iter()
            .map(|(entity, p)| EventActorPose {
                entity: *entity,
                world: p.world,
                bones: p.bones.clone(),
                size: p.size,
            })
            .collect();
        self.runtime.service(now as f32, &drawn, Some(view))?;
        flashes.extend(self.runtime.screen_flashes());
        self.runtime.service_audio(view.1, audio);
        let totals = self.totals();
        if totals != self.logged {
            self.logged = totals;
            log::info!(
                "battle fx totals: started {} unpresented {} voices played {} not played {}",
                totals[0],
                totals[1],
                totals[2],
                totals[3]
            );
        }
        self.runtime.renderers(device, queue, format, view.1, light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::practice::Opponent;
    fn entry(sequence: u64, kind: Kind) -> Entry {
        Entry {
            sequence,
            tick: sequence * 10,
            kind,
            presentation: None,
        }
    }
    fn hit(outgoing: bool, amount: u16) -> Kind {
        Kind::Hit {
            opponent: Opponent::Rival,
            outgoing,
            amount,
            source: Source::Strike,
            braced: false,
        }
    }
    #[test]
    fn melee_results_pick_attacker_target_and_reaction() {
        let npc = Opponent::Rival.npc_id();
        let none = world_core::battle::Annotation::None;
        assert_eq!(
            melee(&entry(1, hit(true, 12)), none),
            Some((PLAYER, npc, 0, 12, false))
        );
        assert_eq!(
            melee(&entry(2, hit(true, 0)), none),
            Some((PLAYER, npc, 1, 0, false))
        );
        assert_eq!(
            melee(&entry(3, hit(false, 5)), none),
            Some((npc, PLAYER, 0, 5, false))
        );
        // re721: the joined facts become the result variables.
        use world_core::battle::{Annotation, MeleeDetail};
        use world_core::melee_skills::Skill;
        let with = |critical, defense| {
            Annotation::Melee(MeleeDetail {
                critical,
                defense,
                ..Default::default()
            })
        };
        assert_eq!(
            melee(&entry(4, hit(true, 30)), with(true, None)),
            Some((PLAYER, npc, 0, 30, true))
        );
        assert_eq!(
            melee(&entry(5, hit(true, 0)), with(false, Some(Skill::Parry))),
            Some((PLAYER, npc, REACTION_PARRY, 0, false))
        );
        assert_eq!(
            melee(&entry(6, hit(false, 3)), with(false, Some(Skill::Guard))),
            Some((npc, PLAYER, REACTION_GUARD, 3, false))
        );
        assert_eq!(
            melee(&entry(7, hit(false, 4)), with(true, Some(Skill::Shield))),
            Some((npc, PLAYER, REACTION_SHIELD, 4, true))
        );
        let spell = Kind::Hit {
            opponent: Opponent::Rival,
            outgoing: true,
            amount: 9,
            source: Source::Ranged,
            braced: false,
        };
        assert_eq!(melee(&entry(4, spell), none), None);
    }
    #[test]
    fn ranged_results_start_the_shooters_ranged_result() {
        let npc = Opponent::Rival.npc_id();
        let shot = |amount| Kind::Hit {
            opponent: Opponent::Rival,
            outgoing: true,
            amount,
            source: Source::Ranged,
            braced: false,
        };
        assert_eq!(ranged(&entry(1, shot(9))), Some((PLAYER, npc, 0, 9, false)));
        assert_eq!(ranged(&entry(2, shot(0))), Some((PLAYER, npc, 1, 0, false)));
        assert_eq!(ranged(&entry(3, hit(true, 4))), None);
        assert_eq!(
            owner(Body::Creature(9), battle::RANGED_RESULT),
            Owner::System
        );
        assert_eq!(
            owner(Body::Creature(9), battle::RANGED_DAMAGE),
            Owner::Creature(9)
        );
        let mut fx = BattleEffects::new(Cache::default()).unwrap();
        let bodies = |_: u32| Some(Body::Creature(268));
        let mut feed: std::collections::VecDeque<_> = [entry(1, hit(true, 3))].into();
        fx.observe(&feed, Some(1), &bodies, None);
        feed.push_back(entry(2, shot(7)));
        fx.observe(&feed, Some(1), &bodies, None);
        assert_eq!(fx.pending.len(), 1);
        assert_eq!(
            (
                fx.pending[0].actor,
                fx.pending[0].routine,
                fx.pending[0].due
            ),
            (PLAYER, battle::RANGED_RESULT, 20)
        );
    }
    /// re708: a `damg` flinch request is due at its dispatch tick, resolved
    /// with the field predicates (full strength) and the recipient's facing:
    /// front faces `dfi?`, back `dbi?`; one with no facing is dropped.
    #[test]
    fn flinches_resolve_by_facing_at_their_tick() {
        let mut fx = BattleEffects::new(Cache::default()).unwrap();
        let request = |recipient, at| vm::ReactionRequest {
            at,
            recipient,
            other: PLAYER,
            recipient_life: None,
            other_life: None,
            actor: Some(field_reaction()),
            category: None,
            slot: 5,
            authored_duration: 0,
            // Amplitude 1, rate 1, loops 2, blend in 1, blend out 24, auto.
            fields: vec![0x3f80_0000, 0x3f80_0000, 2, 0x3f80_0000, 0x41c0_0000, 0, 0],
        };
        fx.reactions = vec![
            (12, request(7, 2)),
            (12, request(8, 2)),
            (30, request(9, 2)),
        ];
        let front = |recipient: u32, _| match recipient {
            7 => Some(0.8),
            8 => Some(-0.5),
            _ => None,
        };
        let due = fx.take_flinches(12, &front);
        assert_eq!(due.len(), 2);
        assert_eq!((due[0].entity, due[0].started), (7, 12));
        assert_eq!(due[0].request.family, *b"dfi?");
        assert_eq!(due[1].request.family, *b"dbi?");
        assert_eq!(f32::from_bits(due[0].request.fields[0]), 1.);
        assert_eq!(fx.reactions.len(), 1);
        assert!(fx.take_flinches(40, &front).is_empty());
        assert_eq!(fx.flinches, [0, 1]);
        assert!(fx.reactions.is_empty());
    }
    #[test]
    fn caches_merge_by_key_the_first_winning() {
        assert!(merge(Vec::new()).is_err());
        let merged = merge(vec![Cache::default(), Cache::default()]).unwrap();
        assert!(merged.entries.is_empty());
    }
    /// re765 (owned caches): `FFXI_BATTLE_EFFECTS_TEST` lists a package's
    /// battle caches and the `species` supplement last; the merge loads and
    /// every LandSandBoat species model owns its swing, reaction, hit and
    /// death routines.
    #[test]
    fn a_two_hand_round_result_takes_its_hands_swing() {
        use crate::result_hold::{player_hit_tick, round_hand, PlayerRound};
        let round = Some(PlayerRound {
            start: 100,
            hands: 2,
            landings: [
                Some(crate::fist_pair::FIRST_CONTACT),
                Some(crate::fist_pair::SECOND_CONTACT),
            ],
        });
        assert_eq!(round_hand(round, 115), Some(0));
        assert_eq!(round_hand(round, 114), Some(0));
        assert_eq!(round_hand(round, 121), Some(1));
        assert_eq!(round_hand(round, 122), Some(1));
        assert_eq!(round_hand(round, 99), None);
        assert_eq!(round_hand(round, 130), None);
        assert_eq!(round_hand(None, 115), None);
        // A one-hand round's impact is its only hand.
        let one = round.map(|r| PlayerRound { hands: 1, ..r });
        assert_eq!(round_hand(one, 115), Some(0));
        assert_eq!(round_hand(one, 121), None);
        // The routine each hand plays is the body's swing for that hand.
        assert_eq!(crate::fist_pair::ROUTINES.map(usize::from), [0, 1]);
        // Each hand's spark lands with its presented fist (tester: the
        // punches were too fast); other results land at once.
        let start = 100;
        assert_eq!(
            player_hit_tick(round, 115) - start,
            crate::fist_pair::FIRST_CONTACT as u64
        );
        assert_eq!(
            player_hit_tick(round, 121) - start,
            crate::fist_pair::SECOND_CONTACT as u64
        );
        assert_eq!(player_hit_tick(round, 130), 130);
        assert_eq!(player_hit_tick(None, 115), 115);
    }
    /// Owned caches (`FFXI_BATTLE_EFFECTS_TEST`): every PC body's bare-handed
    /// first swing routine hands its result off, so a two-hand round can
    /// time that swing's contact; a routine the body lacks has none.
    #[test]
    fn owned_pc_swing_routines_have_contacts() {
        let Some(paths) = std::env::var_os("FFXI_BATTLE_EFFECTS_TEST") else {
            return;
        };
        let caches = std::env::split_paths(&paths)
            .map(|p| Cache::read(&p))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let mut fx = BattleEffects::new(merge(caches).unwrap()).unwrap();
        for race in LookRace::ALL {
            let body = Body::Pc(race, 0, 0);
            let contacts = fx.swing_contacts(body);
            assert!(contacts[0].is_some_and(|c| c > 0.), "{race:?} {contacts:?}");
            for (routine, contact) in battle::SWING.into_iter().zip(contacts) {
                assert_eq!(
                    fx.has(body, routine),
                    contact.is_some(),
                    "{race:?} {routine}"
                );
            }
            // Cached for the same body.
            assert_eq!(fx.swing_contacts(body), contacts);
        }
    }
    /// Owned caches (`FFXI_BATTLE_EFFECTS_TEST`): a spell on a monster lands
    /// on its own body. Every creature model with a hit routine has a full
    /// point table, and the chest point of nearly all of them sits on a bone
    /// of the body, not on the root on the ground.
    #[test]
    fn owned_monster_poses_take_their_models_points() {
        let Some(paths) = std::env::var_os("FFXI_BATTLE_EFFECTS_TEST") else {
            return;
        };
        let caches = std::env::split_paths(&paths)
            .map(|p| Cache::read(&p))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let mut fx = BattleEffects::new(merge(caches).unwrap()).unwrap();
        let models: std::collections::BTreeSet<u16> = fx
            .runtime
            .cache()
            .entries
            .iter()
            .filter_map(|e| match battle::decode(e.key) {
                Some((Owner::Creature(m), r)) if r == battle::DAMAGE => Some(m),
                _ => None,
            })
            .collect();
        assert!(!models.is_empty());
        let mut poses = vec![ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: None,
            ranged: Default::default(),
            id: crate::effects::ActorId::Npc(1),
            race: 0,
            world: Mat4::IDENTITY,
            bones: vec![Mat4::IDENTITY],
            size: 1.,
            generation: 1,
        }];
        let mut grounded = 0;
        for model in &models {
            poses[0].body_points = None;
            fx.place_points(&mut poses, &|_| Some(*model));
            let points = poses[0].body_points.as_ref().expect("points of the model");
            assert_eq!(points.len(), 128, "{model}");
            grounded += usize::from(points.iter().all(|p| p.bone() == 0));
        }
        assert!(
            grounded * 50 < models.len(),
            "{grounded} of {} models have only their root",
            models.len()
        );
    }
    #[test]
    fn owned_species_supplement_joins_the_battle_caches() {
        let Some(paths) = std::env::var_os("FFXI_BATTLE_EFFECTS_TEST") else {
            return;
        };
        let caches = std::env::split_paths(&paths)
            .map(|p| Cache::read(&p))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let merged = merge(caches).unwrap();
        let count = merged.entries.len();
        let fx = BattleEffects::new(merged).unwrap();
        assert_eq!(fx.runtime.cache().entries.len(), count);
        let models = asset_cache::monster_models::species_models().unwrap();
        // re778: the later-range models (from 1500) read their routines from
        // their later-range bodies and those from 2047 have wide keys: a
        // species supplement baked by re778's baker holds them all. An older
        // (re767) supplement holds none of them.
        let later = models.iter().any(|m| *m >= formats::ftable::LATER_MODELS)
            && fx.runtime.cache().entries.iter().any(|e| {
                battle::key(Owner::Creature(2049), battle::DAMAGE).is_ok_and(|k| e.key == k)
            });
        assert!(!models.is_empty());
        for model in models {
            if model >= formats::ftable::LATER_MODELS && !later {
                continue;
            }
            for routine in [battle::SWING[0], battle::DAMAGE, battle::HIT, battle::DEATH] {
                let key = battle::key(Owner::Creature(model), routine).unwrap();
                assert!(
                    fx.runtime.cache().entries.iter().any(|e| e.key == key),
                    "{model} {routine}"
                );
            }
        }
    }
    /// re723: a melee result's added effect and spikes/counter values, and a
    /// field monster spell's cast steps.
    #[test]
    fn added_effects_spikes_counters_and_monster_casts_become_presentation() {
        use world_core::battle::{AddedKind, Annotation, MeleeDetail, MonsterSpellEvent as Ev};
        use world_core::spellbook::Spell;
        let detail = |d: MeleeDetail| Annotation::Melee(d);
        let enfire = AddedKind::Damage {
            spell: Spell::Enfire,
            amount: 4,
        };
        assert_eq!(
            extras(
                detail(MeleeDetail {
                    added: Some(enfire),
                    ..Default::default()
                }),
                9
            ),
            (1, 0)
        );
        let shock = MeleeDetail {
            spikes: Some((Spell::ShockSpikes, 3)),
            ..Default::default()
        };
        assert_eq!(extras(detail(shock), 5), (0, 5));
        // A counter of a swing that dealt nothing replaces the reaction; a
        // landed swing keeps its own.
        let counter = MeleeDetail {
            counter: Some((6, false)),
            ..shock
        };
        assert_eq!(extras(detail(counter), 0), (0, 63));
        assert_eq!(extras(detail(counter), 4), (0, 5));
        assert_eq!(extras(Annotation::None, 4), (0, 0));
        let o = world_core::practice::Opponent::Area(0x0106_4007);
        let npc = o.npc_id();
        let step = |kind| cast_step(&entry(1, kind));
        assert_eq!(
            step(Kind::MonsterSpell {
                opponent: o,
                spell: Spell::Stone,
                event: Ev::Casting(world_core::battle::SpellTarget::Player),
            }),
            Some(CastStep::Start {
                caster: npc,
                target: PLAYER,
                black: true
            })
        );
        assert_eq!(
            step(Kind::Hit {
                opponent: o,
                outgoing: false,
                amount: 9,
                source: Source::Real(Spell::Stone),
                braced: false,
            }),
            Some(CastStep::Release {
                caster: npc,
                target: PLAYER,
                black: true
            })
        );
        assert_eq!(
            step(Kind::MonsterSpell {
                opponent: o,
                spell: Spell::Cure,
                event: Ev::Healed(5),
            }),
            Some(CastStep::Release {
                caster: npc,
                target: npc,
                black: false
            })
        );
        assert_eq!(
            step(Kind::MonsterSpell {
                opponent: o,
                spell: Spell::Cure,
                event: Ev::Interrupted,
            }),
            Some(CastStep::Interrupted { caster: npc })
        );
        assert_eq!(step(hit(false, 3)), None);
    }
    #[test]
    fn routines_belong_to_their_owners() {
        let pc = Body::Pc(LookRace::Galka, 12, 5);
        assert_eq!(owner(pc, battle::SWING[1]), Owner::Pc(LookRace::Galka, 12));
        assert_eq!(owner(pc, battle::HIT), Owner::Pc(LookRace::Galka, 12));
        assert_eq!(
            owner(pc, battle::DAMAGE),
            Owner::Pc(LookRace::Galka, battle::voiced(5).unwrap())
        );
        // re721: a voiced routine falls back to re704's voiceless one.
        assert_eq!(
            owners(pc, battle::EVADE)[1],
            Owner::Pc(LookRace::Galka, battle::ANY_WEAPON)
        );
        assert_eq!(owner(pc, battle::PARRY), owner(pc, battle::DAMAGE));
        assert_eq!(owner(Body::Creature(9), battle::GUARD), Owner::Creature(9));
        assert_eq!(owner(pc, battle::RESULT), Owner::System);
        assert_eq!(owner(Body::Creature(9), battle::DEATH), Owner::Creature(9));
        assert_eq!(owner(Body::Creature(9), battle::RESULT), Owner::System);
    }
    #[test]
    fn old_entries_never_replay_and_new_ones_queue_once() {
        let mut fx = BattleEffects::new(Cache::default()).unwrap();
        let bodies = |e: u32| {
            Some(if e == PLAYER {
                Body::Pc(LookRace::HumeMale, 0, 0)
            } else {
                Body::Creature(268)
            })
        };
        let mut feed: std::collections::VecDeque<_> = [entry(1, hit(true, 3))].into();
        fx.observe(&feed, Some(1), &bodies, None);
        assert!(fx.pending.is_empty(), "the first observation re-bases");
        feed.push_back(entry(2, hit(false, 4)));
        feed.push_back(entry(
            3,
            Kind::Won {
                opponent: Opponent::Rival,
                xp: 1,
                job: None,
                chain: 0,
            },
        ));
        fx.observe(&feed, Some(1), &bodies, None);
        assert_eq!(fx.pending.len(), 2);
        let death = fx
            .pending
            .iter()
            .find(|p| p.routine == battle::DEATH)
            .unwrap();
        assert_eq!((death.actor, death.due), (Opponent::Rival.npc_id(), 30));
        fx.observe(&feed, Some(1), &bodies, None);
        assert_eq!(fx.pending.len(), 2, "nothing is queued twice");
        fx.pending.clear();
        feed.push_back(entry(4, Kind::Lost(Opponent::Rival)));
        fx.observe(&feed, Some(1), &bodies, None);
        let downed = fx.pending.last().unwrap();
        assert_eq!((downed.actor, downed.routine), (PLAYER, battle::DEATH));
        feed.pop_back();
        // A scene change drops everything and re-bases.
        fx.observe(&feed, Some(2), &bodies, None);
        assert!(fx.pending.is_empty());
        feed.push_back(entry(4, hit(true, 0)));
        fx.observe(&feed, Some(2), &bodies, None);
        assert_eq!(fx.pending.len(), 1);
        assert_eq!(fx.pending[0].reaction, 1);
        // Without a scene (paused, event) nothing new is queued.
        feed.push_back(entry(5, hit(true, 2)));
        fx.observe(&feed, None, &bodies, None);
        assert!(fx.pending.is_empty());
    }
}
