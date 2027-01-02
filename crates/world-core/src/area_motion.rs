//! Authored collision-grounded pursuit and home return for actual-ID encounters.
//! Engagement is explicit; names never imply aggression or retail creature AI.
#[cfg(test)]
mod room_tests;

use crate::{
    area::{Actor, Definition, Role},
    area_combat::Population,
    collision::{BodyObstacle, CollisionWorld, Player},
    navigation::Navigator,
    practice::{Opponent, Outcome, Round},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
/// The frozen inline extent (the first [`crate::area::LEGACY_ACTORS`] poses).
pub const RECORD_SIZE: usize = 16 + crate::area::LEGACY_ACTORS * 32;
/// re772: the poses beyond the inline ones, carried by the actor extension
/// record (`crate::actor_extension`) of save155.
pub const OVERFLOW_SIZE: usize = (crate::area::EXTENSION_ACTORS - crate::area::LEGACY_ACTORS) * 32;
/// Field spawn revision 28: the poses beyond [`crate::area::EXTENSION_ACTORS`]
/// (the second actor extension record, AXT2, of save167).
pub const OVERFLOW2_SIZE: usize = (crate::area::MAX_ACTORS - crate::area::EXTENSION_ACTORS) * 32;
pub const SPEED: f32 = 2.8;
/// The stop distance of a monster without a size of its own
/// (`crate::monster_size::stop_distance`); a pursuer stops at its own.
#[cfg(test)]
const STOP: f32 = crate::monster_size::DEFAULT_STOP;
/// How much farther than its stop distance a standing pursuer lets its
/// target get before it moves again (LandSandBoat: a monster moves once its
/// target leaves melee range and closes to melee range less its default
/// target-distance offset, 0.4). So a monster that has reached the player
/// stands its ground while the player shuffles inside its reach.
const RESUME: f32 = crate::monster_size::STOP_OFFSET;
/// ENGINE-AUTHORED: a pursuer runs its current leg and re-aims at its
/// target each time it has run this far (0.4 s at [`SPEED`], the cadence of
/// a monster's AI tick), instead of mirroring every step the target takes.
/// The cadence is read from the pose's saved distance walked, so it adds no
/// saved state.
const REPATH_METRES: f32 = SPEED * 0.9;
/// How far monster `id` runs between two re-aims (0.55 to 0.9 s): each has
/// its own, so a pack does not turn as one.
fn repath_metres(id: u32) -> f32 {
    REPATH_METRES * (11. + (id.wrapping_mul(13) % 8) as f32) / 18.
}
/// ENGINE-AUTHORED (tester report, 0.142.0-rc14: monsters mirrored the
/// player exactly): a standing pursuer looks where its target is only every
/// so often (0.4 to 0.8 s, its own for each monster). At a look it sets off
/// after a target that left its reach, or begins to turn to one that moved
/// round it. Timed by the saved world clock, so it adds no saved state.
fn look_ticks(id: u32) -> u64 {
    24 + u64::from(id.wrapping_mul(17) % 25)
}
/// Ticks since monster `id` last looked, at world tick `now`.
fn since_look(id: u32, now: u64) -> u64 {
    now.wrapping_add(u64::from(id) * 7) % look_ticks(id)
}
/// A standing pursuer may set off this long after a look: long enough that
/// one held up by a body still finds its way round (`hesitation`).
const START_TICKS: u64 = 8;
/// A standing pursuer turns this long after a look, this much a tick (a
/// quarter turn at most).
const TURN_TICKS: u64 = 15;
const TURN_RATE: f32 = std::f32::consts::TAU / 60.;
/// The heading of a standing pursuer whose target lies `to` from it.
fn stand(id: u32, now: Option<u64>, heading: f32, to: Vec2) -> f32 {
    use std::f32::consts::{PI, TAU};
    if to.length_squared() <= 1e-8 {
        return heading;
    }
    let bearing = to.x.atan2(to.y);
    let left = (bearing - heading + PI).rem_euclid(TAU) - PI;
    match now {
        Some(now) if since_look(id, now) >= TURN_TICKS => heading,
        Some(_) if left.abs() > TURN_RATE => heading + TURN_RATE.copysign(left),
        _ => bearing,
    }
}
/// ENGINE-AUTHORED: a pursuer re-aims at once when its target has moved more
/// than 80 degrees off the line it is running (cosine of the angle): it has
/// run past it.
const REAIM_COS: f32 = 0.17;
const RETURN_EPS: f32 = 0.001;
/// ENGINE-AUTHORED: how long a field monster may take to walk home from a
/// fight (60 Hz ticks); then it is set down there. A chase can end where no
/// walk leads back.
const RETURN_LIMIT: u16 = 60 * 60;
type TargetParticipants<'a> = (
    &'a [Option<Round>],
    &'a [u32],
    crate::battle_group::Group,
    &'a [u32],
    &'a [(u32, Vec3)],
);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum Phase {
    #[default]
    Ready = 0,
    Engaged = 1,
    Returning = 2,
    Defeated = 3,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub id: u32,
    pub phase: Phase,
    pub position: Vec3,
    pub heading: f32,
    pub walked: f32,
    pub moved: bool,
    /// Persist through terminal return/defeat after the group has retired.
    pub(crate) room_policy: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    enabled: bool,
    count: usize,
    poses: [Pose; crate::area::MAX_ACTORS],
    /// The AMO1 rules identity the record was read with (`None`: the
    /// current one). Only `crate::tactical::as_read` writes it back; it is
    /// not part of the state.
    read_identity: Option<u64>,
}
impl PartialEq for Motion {
    fn eq(&self, other: &Self) -> bool {
        (self.enabled, self.count, self.poses) == (other.enabled, other.count, other.poses)
    }
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            enabled: false,
            count: 0,
            poses: [Pose::default(); crate::area::MAX_ACTORS],
            read_identity: None,
        }
    }
}
impl Motion {
    /// Trusted legacy import starts at the old stationary homes, preserving the round/timers.
    pub fn from_population(
        area: &Definition,
        population: &Population,
        round: Option<Round>,
    ) -> Self {
        let mut value = Self {
            enabled: true,
            ..Self::default()
        };
        for actor in area.actors().iter().filter(|a| a.role == Role::Hostile) {
            let active = round.filter(|r| r.opponent == Opponent::Area(actor.id));
            let phase = if active.is_some_and(|r| r.active()) {
                Phase::Engaged
            } else if population.available(actor.id) {
                Phase::Ready
            } else if active.is_some_and(|r| matches!(r.outcome, Outcome::Stopped | Outcome::Lost))
            {
                Phase::Returning
            } else {
                Phase::Defeated
            };
            value.poses[value.count] = Pose {
                id: actor.id,
                position: actor.home,
                phase,
                ..Pose::default()
            };
            value.count += 1;
        }
        value.poses[..value.count].sort_by_key(|p| p.id);
        value
    }
    /// Preserve existing poses verbatim; added enemies start ready at home.
    /// The caller must validate the resulting scene against live obstacles.
    pub fn extend(
        self,
        before: &Definition,
        after: &Definition,
        population: &Population,
        round: Option<Round>,
    ) -> Result<Self, String> {
        self.extend_participants(before, after, population, round, &[])
    }
    /// re774: [`Self::extend`] for a fight with parked bodies beside the
    /// focus `round` (the ordinary roster's `others`): their engaged poses
    /// are kept like the focus's.
    pub fn extend_participants(
        self,
        before: &Definition,
        after: &Definition,
        population: &Population,
        round: Option<Round>,
        others: &[Option<Round>],
    ) -> Result<Self, String> {
        let rounds: Vec<Option<Round>> = std::iter::once(round)
            .chain(others.iter().copied())
            .collect();
        before.validate_extension(after)?;
        population.validate_definition(before, round)?;
        for r in others {
            population.validate(before.identity(), *r)?;
        }
        self.validate_participants(before.identity(), population, &rounds)?;
        if !self.enabled {
            return Err("Population extension needs saved actor poses.".into());
        }
        let next_population = population.extend(before, after, round)?;
        let mut next = Self::from_population(after, &next_population, round);
        for pose in &self.poses[..self.count] {
            let index = next.poses[..next.count]
                .binary_search_by_key(&pose.id, |p| p.id)
                .map_err(|_| "Population extension removed an actor pose.")?;
            next.poses[index] = *pose;
        }
        next.validate_participants(after.identity(), &next_population, &rounds)?;
        Ok(next)
    }
    /// re807: the inverse of [`Self::extend_participants`] for a quest
    /// monster an event called up: `before`'s poses are kept verbatim, the
    /// actors only `after` holds are dropped (`population` is `before`'s,
    /// already retracted).
    pub fn retract(
        self,
        after: &Definition,
        before: &Definition,
        population: &Population,
        round: Option<Round>,
    ) -> Result<Self, String> {
        before.validate_extension(after)?;
        if !self.enabled {
            return Ok(self);
        }
        let mut next = Self::from_population(before, population, round);
        for pose in &mut next.poses[..next.count] {
            *pose = *self.poses[..self.count]
                .iter()
                .find(|p| p.id == pose.id)
                .ok_or("Population retraction lost an actor pose.")?;
        }
        Ok(next)
    }
    /// [`Population::rebase`] for the poses: every kept actor keeps its pose
    /// exactly, a left-out one's is dropped (`population` is `after`'s,
    /// already rebased). An actor of `relocated` (its home moved in the
    /// rebuilt area) starts at its new home instead, in the phase its
    /// population state gives it. The caller validates the scene afterwards.
    pub fn rebase(
        self,
        after: &Definition,
        population: &Population,
        round: Option<Round>,
        relocated: &[u32],
    ) -> Result<Self, String> {
        if !self.enabled {
            return Ok(self);
        }
        let mut next = Self::from_population(after, population, round);
        for pose in &mut next.poses[..next.count] {
            if relocated.contains(&pose.id) {
                if self.pose(pose.id).is_none() {
                    return Err("A rebuilt population cannot add an actor pose.".into());
                }
                continue;
            }
            *pose = *self.poses[..self.count]
                .iter()
                .find(|p| p.id == pose.id)
                .ok_or("A rebuilt population cannot add an actor pose.")?;
        }
        Ok(next)
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn pose(&self, id: u32) -> Option<Pose> {
        self.poses[..self.count]
            .iter()
            .find(|p| p.id == id)
            .copied()
    }
    pub(crate) fn admit_room(
        &mut self,
        formation: &crate::battle_group::Formation,
        area: &Definition,
    ) -> Result<(), String> {
        if formation.room_policy == 0 {
            return Ok(());
        }
        let room = crate::battle_group::room::Room::load(formation.room_policy, area)?;
        for id in &formation.members {
            let pose = self.poses[..self.count]
                .iter_mut()
                .find(|p| p.id == *id)
                .ok_or("Room admission lacks actor motion")?;
            if !crate::battle_group::room::Room::member(*id) || !room.contains(pose.position) {
                return Err("Room admission actor is outside its domain".into());
            }
            pose.room_policy = formation.room_policy;
        }
        Ok(())
    }
    pub fn returning(&self, id: u32) -> bool {
        self.pose(id).is_some_and(|p| p.phase == Phase::Returning)
    }
    /// An engaged body whose fight never began for it goes back to standing
    /// ready where it is.
    pub(crate) fn stand_down(&mut self, id: u32) {
        let count = self.count;
        if let Some(p) = self.poses[..count]
            .iter_mut()
            .find(|p| p.id == id && p.phase == Phase::Engaged)
        {
            p.phase = Phase::Ready;
            p.room_policy = 0;
            p.moved = false;
        }
    }
    pub fn at_home(&self, actor: &Actor) -> bool {
        self.pose(actor.id).is_none_or(|p| {
            p.position.xz().distance_squared(actor.home.xz()) <= RETURN_EPS.powi(2)
                && (p.position.y - actor.home.y).abs() <= 0.02
        })
    }
    pub fn bodies(&self, area: &Definition) -> Vec<BodyObstacle> {
        self.bodies_filtered(area, |_| true)
    }
    /// The bodies the player cannot walk through: people and things. As in
    /// the original, a monster stops nobody.
    pub fn solid_to_player(
        &self,
        area: &Definition,
        visible: impl Fn(u32) -> bool,
    ) -> Vec<BodyObstacle> {
        self.bodies_filtered(area, |id| {
            area.actor(id)
                .is_some_and(|a| a.role != crate::area::Role::Hostile)
                && visible(id)
        })
    }
    pub fn bodies_filtered(
        &self,
        area: &Definition,
        visible: impl Fn(u32) -> bool,
    ) -> Vec<BodyObstacle> {
        area.actors()
            .iter()
            .filter_map(|a| {
                if !visible(a.id) {
                    return None;
                }
                let pose = self.pose(a.id);
                if pose.is_some_and(|p| p.phase == Phase::Defeated) {
                    return None;
                }
                Some(BodyObstacle {
                    feet: pose.map_or_else(|| area.standing(a), |p| p.position),
                    radius: a.radius,
                    height: a.height,
                })
            })
            .collect()
    }
    pub fn validate(
        &self,
        identity: u64,
        population: &Population,
        round: Option<Round>,
    ) -> Result<(), String> {
        self.validate_participants(identity, population, &[round])
    }
    pub fn validate_participants(
        &self,
        identity: u64,
        population: &Population,
        rounds: &[Option<Round>],
    ) -> Result<(), String> {
        self.validate_participants_with_suppressed(identity, population, rounds, &[])
    }
    /// Suppressed IDs must come from authenticated actual PET leases. They own
    /// their bodies elsewhere; an engaged source pose is retained without a
    /// second native round. The ordinary wrappers remain strict.
    pub fn validate_participants_with_suppressed(
        &self,
        identity: u64,
        population: &Population,
        rounds: &[Option<Round>],
        suppressed: &[u32],
    ) -> Result<(), String> {
        if suppressed.iter().enumerate().any(|(index, id)| {
            !population.available(*id)
                || suppressed[..index].contains(id)
                || rounds
                    .iter()
                    .flatten()
                    .any(|round| round.opponent.npc_id() == *id)
        }) {
            return Err("Suppressed motion source lacks its exclusive available lease body".into());
        }
        if !self.enabled {
            return if *self == Self::default() {
                Ok(())
            } else {
                Err("Noncanonical disabled area motion".into())
            };
        }
        population.validate(identity, None)?;
        for r in rounds.iter().flatten() {
            population.validate(identity, Some(*r))?;
        }
        if identity == 0
            || !population.enabled()
            || self.count > crate::area::MAX_ACTORS
            || self.poses[self.count..]
                .iter()
                .any(|p| *p != Pose::default())
            || self.poses[..self.count]
                .windows(2)
                .any(|p| p[0].id >= p[1].id)
            || population
                .ids()
                .ne(self.poses[..self.count].iter().map(|p| p.id))
        {
            return Err("Area motion/population identity mismatch".into());
        }
        for pose in &self.poses[..self.count] {
            if !pose.position.is_finite()
                || pose.position.abs().max_element() > 1_000_000.
                || !pose.heading.is_finite()
                || !pose.walked.is_finite()
                || pose.walked < 0.
                || pose.room_policy > crate::battle_group::room::SAINTLY
                || pose.phase == Phase::Ready && pose.room_policy != 0
            {
                return Err("Invalid area actor pose".into());
            }
            let timer = population.remaining(pose.id).unwrap();
            let round = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent == Opponent::Area(pose.id));
            let engaged = round.is_some_and(|r| r.active())
                || suppressed.contains(&pose.id) && pose.phase == Phase::Engaged;
            if (pose.moved && matches!(pose.phase, Phase::Ready | Phase::Defeated))
                || (pose.phase == Phase::Engaged) != engaged
                || match pose.phase {
                    Phase::Ready | Phase::Engaged => timer != 0,
                    Phase::Returning => timer == 0 || timer > crate::area_combat::RECOVERY,
                    Phase::Defeated => timer == 0,
                }
            {
                return Err("Area motion phase/round/recovery mismatch".into());
            }
            if let Some(r) = round {
                if (r.outcome == Outcome::Won && pose.phase != Phase::Defeated)
                    || (matches!(r.outcome, Outcome::Stopped | Outcome::Lost)
                        && pose.phase != Phase::Returning)
                {
                    return Err("Area motion outcome mismatch".into());
                }
            }
        }
        Ok(())
    }
    pub fn validate_scene(
        &self,
        area: &Definition,
        population: &Population,
        round: Option<Round>,
        world: &CollisionWorld,
        player: Vec3,
    ) -> Result<(), String> {
        self.validate_scene_participants(area, population, &[round], world, player)
    }
    pub fn validate_scene_participants(
        &self,
        area: &Definition,
        population: &Population,
        rounds: &[Option<Round>],
        world: &CollisionWorld,
        player: Vec3,
    ) -> Result<(), String> {
        self.validate_scene_group(
            area,
            population,
            rounds,
            world,
            player,
            crate::battle_group::Group::default(),
        )
    }
    pub fn validate_scene_group(
        &self,
        area: &Definition,
        population: &Population,
        rounds: &[Option<Round>],
        world: &CollisionWorld,
        player: Vec3,
        group: crate::battle_group::Group,
    ) -> Result<(), String> {
        self.validate_scene_group_with_suppressed(
            area,
            population,
            rounds,
            world,
            player,
            group,
            &[],
        )
    }
    /// Ground, home bounds and codec phases stay exact; only the native body
    /// collision for an authenticated leased source is suppressed.
    #[allow(clippy::too_many_arguments)]
    pub fn validate_scene_group_with_suppressed(
        &self,
        area: &Definition,
        population: &Population,
        rounds: &[Option<Round>],
        world: &CollisionWorld,
        player: Vec3,
        group: crate::battle_group::Group,
        suppressed: &[u32],
    ) -> Result<(), String> {
        self.validate_scene_group_with_primary_and_suppressed(
            area,
            population,
            rounds,
            world,
            player,
            group,
            rounds.first().copied().flatten(),
            suppressed,
        )
    }
    /// The complete participant projection may start with an ordinary player
    /// focus. Its authenticated logical formation primary controls hiding only;
    /// every actual participant still undergoes phase/population validation.
    #[allow(clippy::too_many_arguments)]
    pub fn validate_scene_group_with_primary_and_suppressed(
        &self,
        area: &Definition,
        population: &Population,
        rounds: &[Option<Round>],
        world: &CollisionWorld,
        player: Vec3,
        group: crate::battle_group::Group,
        logical_primary: Option<Round>,
        suppressed: &[u32],
    ) -> Result<(), String> {
        let mut hidden = group.hidden_actors(logical_primary, area.binding().scene);
        hidden.extend_from_slice(suppressed);
        population.validate_definition(area, None)?;
        self.validate_participants_with_suppressed(
            area.identity(),
            population,
            rounds,
            suppressed,
        )?;
        if !self.enabled {
            return Err("Missing area motion".into());
        }
        for pose in &self.poses[..self.count] {
            let actor = area.actor(pose.id).ok_or("Area motion actor missing")?;
            let room = if pose.room_policy == 0 {
                None
            } else {
                if !crate::battle_group::room::Room::member(pose.id) {
                    return Err("Room motion policy has a foreign actor".into());
                }
                Some(crate::battle_group::room::Room::load(
                    pose.room_policy,
                    area,
                )?)
            };
            if pose.phase == Phase::Engaged
                && pose.room_policy != group.room_policy(pose.id, area.binding().scene)
            {
                return Err("Engaged room motion differs from authenticated formation".into());
            }
            let stairs = room.is_some()
                || group.movement_radius(pose.id, area.binding().scene)
                    > crate::area_combat::HOME_RANGE;
            let contained = room.map_or_else(
                || {
                    pose.position.xz().distance_squared(actor.home.xz())
                        <= group.movement_radius(pose.id, area.binding().scene).powi(2)
                        // A chase takes a field monster anywhere.
                        || group.chases_freely(pose.id, area.binding().scene)
                },
                |r| r.contains(pose.position),
            );
            if !contained
                || (pose.phase == Phase::Ready
                    && !self.at_home(actor)
                    // re749: a ready monster may stand where it roamed.
                    && pose.position.xz().distance(actor.home.xz()) > ROAM_LEASH + 0.01)
                // `Definition::validate_scene` has checked every home by the
                // standing rule, which looks at other points than the walking
                // one: a sound home must not close its area, whether its
                // monster is up or a notorious one waits its turn.
                // It pursues in its walking girth and roams in its full one:
                // each may stand where the other would not.
                || !self.at_home(actor)
                    && ![Girth::walking(actor), Girth::of(actor)]
                        .into_iter()
                        .any(|g| supported(world, g, pose.position, walk_step(actor, stairs)))
            {
                return Err(format!(
                    "Area actor pose outside supported home bounds: {} {:#x} at {:.2} (home {:.2})",
                    actor.name, actor.id, pose.position, actor.home
                ));
            }
            if pose.phase != Phase::Defeated && !hidden.contains(&pose.id) {
                let body = BodyObstacle {
                    feet: pose.position,
                    radius: actor.radius,
                    height: actor.height,
                };
                // Nobody stands inside a person; a monster stops nobody.
                if actor.role != crate::area::Role::Hostile && body.blocks(player) {
                    return Err("Area actor overlaps player".into());
                }
                for other in area.actors().iter().filter(|a| {
                    // A record may predate a person's retail spot.
                    a.id != actor.id && !hidden.contains(&a.id) && !area.moved(a.id)
                }) {
                    // Two monsters in one place harm nobody: no reason to
                    // refuse a save ([`Self::untangled`] parts them).
                    if [actor.role, other.role] == [crate::area::Role::Hostile; 2] {
                        continue;
                    }
                    if self
                        .pose(other.id)
                        .is_some_and(|p| p.phase == Phase::Defeated)
                    {
                        continue;
                    }
                    let feet = self.pose(other.id).map_or(other.home, |p| p.position);
                    if overlaps(
                        body,
                        BodyObstacle {
                            feet,
                            radius: other.radius,
                            height: other.height,
                        },
                    ) {
                        return Err("Area actor bodies overlap".into());
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn prepare_trial_actor(&mut self, actor: &Actor) -> Result<(), String> {
        let pose = self.poses[..self.count]
            .iter_mut()
            .find(|p| p.id == actor.id)
            .ok_or("Missing trial actor pose")?;
        *pose = Pose {
            id: actor.id,
            position: actor.home,
            ..Default::default()
        };
        Ok(())
    }
    pub(crate) fn place_reinforcement(&mut self, id: u32, position: Vec3) -> Result<(), String> {
        let pose = self.poses[..self.count]
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("Missing reinforcement pose")?;
        pose.position = position;
        pose.heading = std::f32::consts::PI;
        pose.walked = 0.;
        pose.phase = Phase::Engaged;
        pose.moved = false;
        Ok(())
    }
    /// A body standing ready (back from its fall or its fight, not fighting)
    /// is set at `position`: a risen monster stands where it fell
    /// (`crate::monster_reraise`). `false` when no such body is ready.
    pub(crate) fn place_ready(&mut self, id: u32, position: Vec3) -> bool {
        let Some(pose) = self.poses[..self.count]
            .iter_mut()
            .find(|p| p.id == id && p.phase == Phase::Ready)
        else {
            return false;
        };
        pose.position = position;
        pose.moved = false;
        true
    }
    /// A ready body walks to `position` facing `heading` (a monster going
    /// for an escort or ally, `crate::escort`): its phase stays Ready.
    /// `false` when no such body is ready.
    pub(crate) fn walk_ready(&mut self, id: u32, position: Vec3, heading: f32) -> bool {
        let Some(pose) = self.poses[..self.count]
            .iter_mut()
            .find(|p| p.id == id && p.phase == Phase::Ready)
        else {
            return false;
        };
        pose.moved = pose.position != position;
        pose.position = position;
        pose.heading = heading;
        true
    }
    pub(crate) fn resolve(
        &mut self,
        area: Option<&Definition>,
        population: &Population,
        round: Option<Round>,
    ) {
        self.resolve_participants(area, population, &[round]);
    }
    /// Portable departure settlement for already resolved terminal bodies. No
    /// placement or home coordinate is guessed without an area definition.
    pub(crate) fn settle_terminal_participants(
        &mut self,
        population: &Population,
        rounds: &[Option<Round>],
    ) -> Result<(), String> {
        let mut next = *self;
        for round in rounds.iter().flatten() {
            if round.active() {
                return Err("Departure retained an active native body".into());
            }
            let id = round.opponent.npc_id();
            let remaining = population
                .remaining(id)
                .ok_or("Departed body lacks population")?;
            let pose = next.poses[..next.count]
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or("Departed body lacks its actual motion pose")?;
            pose.phase = match round.outcome {
                Outcome::Won if remaining > 0 => Phase::Defeated,
                Outcome::Lost | Outcome::Stopped
                    if (1..=crate::area_combat::RECOVERY).contains(&remaining) =>
                {
                    Phase::Returning
                }
                _ => return Err("Departed body lacks terminal population settlement".into()),
            };
            pose.moved = false;
        }
        *self = next;
        Ok(())
    }
    pub(crate) fn resolve_participants(
        &mut self,
        area: Option<&Definition>,
        population: &Population,
        rounds: &[Option<Round>],
    ) {
        let Some(area) = area.filter(|_| self.enabled) else {
            return;
        };
        for pose in &mut self.poses[..self.count] {
            if let Some(r) = rounds
                .iter()
                .flatten()
                .find(|r| r.opponent == Opponent::Area(pose.id))
            {
                pose.phase = match r.outcome {
                    Outcome::Active => Phase::Engaged,
                    Outcome::Won => Phase::Defeated,
                    Outcome::Stopped | Outcome::Lost => Phase::Returning,
                };
            }
            if matches!(pose.phase, Phase::Ready | Phase::Defeated) {
                pose.moved = false;
            }
            if population.available(pose.id) && pose.phase != Phase::Engaged {
                if pose.phase == Phase::Defeated {
                    pose.position = area.actor(pose.id).unwrap().home;
                    pose.heading = 0.;
                }
                pose.phase = Phase::Ready;
                pose.room_policy = 0;
                pose.moved = false;
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn tick(
        &mut self,
        area: &Definition,
        population: &Population,
        round: Option<Round>,
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
    ) {
        self.tick_participants(area, population, &[round], world, player, navigation);
    }
    #[cfg(test)]
    pub(crate) fn tick_participants(
        &mut self,
        area: &Definition,
        population: &Population,
        rounds: &[Option<Round>],
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
    ) {
        self.tick_visible_participants(
            area,
            population,
            (rounds, &[], Default::default(), &[]),
            world,
            player,
            navigation,
        );
    }
    #[cfg(test)]
    pub(crate) fn tick_visible_participants(
        &mut self,
        area: &Definition,
        population: &Population,
        participants: (&[Option<Round>], &[u32], crate::battle_group::Group, &[u32]),
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
    ) {
        self.tick_visible_participants_near_doors(
            area,
            population,
            participants,
            world,
            player,
            navigation,
            &[],
        );
    }
    /// [`Self::tick_visible_participants`] beside the zone's closed field
    /// doors (re744): they block every moving actor.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_visible_participants_near_doors(
        &mut self,
        area: &Definition,
        population: &Population,
        participants: (&[Option<Round>], &[u32], crate::battle_group::Group, &[u32]),
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
        doors: &[crate::field_doors::Door],
    ) {
        let (rounds, hidden, group, casting) = participants;
        self.tick_visible_targets_near_doors(
            area,
            population,
            (rounds, hidden, group, casting, &[]),
            world,
            player,
            navigation,
            doors,
        );
    }
    /// Host-derived actual victims, keyed by enemy identity. Legacy callers
    /// retain their exact player destination and obstacle order through the wrapper.
    #[cfg(test)]
    pub(crate) fn tick_visible_targets(
        &mut self,
        area: &Definition,
        population: &Population,
        participants: TargetParticipants<'_>,
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
    ) {
        self.tick_visible_targets_near_doors(
            area,
            population,
            participants,
            world,
            player,
            navigation,
            &[],
        );
    }
    /// [`Self::tick_visible_targets`] beside the zone's closed field doors
    /// (re744): each actor meets the closed doors near it as bodies (a door
    /// it already stands in does not trap it) and may not end a step in one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_visible_targets_near_doors(
        &mut self,
        area: &Definition,
        population: &Population,
        participants: TargetParticipants<'_>,
        world: &CollisionWorld,
        player: Vec3,
        navigation: &mut BTreeMap<u32, Navigator>,
        doors: &[crate::field_doors::Door],
    ) {
        let (rounds, hidden, group, casting, targets) = participants;
        self.resolve_participants(Some(area), population, rounds);
        // Whether each pose was running on the tick before: a pursuer that
        // was running carries on its leg and closes to its stop distance; one
        // that stood waits until its target leaves its reach.
        let was_moving = self.poses[..self.count]
            .iter()
            .map(|p| p.moved)
            .collect::<Vec<_>>();
        for pose in &mut self.poses[..self.count] {
            pose.moved = false;
        }
        // What the monsters may still search this tick, for all of them.
        let mut work = crate::navigation::DETOUR_WORK;
        for (index, was_moving) in was_moving.into_iter().enumerate() {
            let pose = self.poses[index];
            if hidden.contains(&pose.id) && pose.phase != Phase::Returning {
                continue;
            }
            if pose.phase == Phase::Engaged
                && (casting.contains(&pose.id) || group.controls.movement(pose.id) == 0)
            {
                continue;
            }
            let actor = area.actor(pose.id).unwrap();
            let room = (pose.room_policy != 0).then(|| {
                crate::battle_group::room::Room::load(pose.room_policy, area)
                    .expect("validated room motion")
            });
            if let Some(navigator) = navigation.get_mut(&pose.id) {
                navigator.set_room(room);
            }
            let stairs = room.is_some()
                || group.movement_radius(pose.id, area.binding().scene)
                    > crate::area_combat::HOME_RANGE;
            let (target, stop) = match pose.phase {
                Phase::Engaged => (
                    targets
                        .iter()
                        .find(|(id, _)| *id == pose.id)
                        .map_or(player, |(_, point)| *point),
                    // Its own size sets where it stops (its melee reach
                    // less LandSandBoat's offset), never inside the bodies.
                    crate::monster_size::stop_distance(pose.id).max(actor.radius + 0.3 + 0.05),
                ),
                Phase::Returning => (actor.home, RETURN_EPS * 0.5),
                _ => continue,
            };
            let field = room.is_none() && group.chases_freely(pose.id, area.binding().scene);
            let astray = |p: Vec3| {
                field && p.xz().distance(actor.home.xz()) > crate::area_combat::HOME_RANGE
            };
            if let Some(navigator) = navigation.get_mut(&pose.id) {
                navigator.returning = if pose.phase == Phase::Returning {
                    navigator.returning.saturating_add(1)
                } else {
                    0
                };
                // A field monster far from home that nobody is near, or
                // that has not found its way back in time, is set down
                // there (once nothing stands in the place).
                let unwatched = astray(pose.position)
                    && [pose.position, actor.home]
                        .iter()
                        .all(|p| p.distance(player) > crate::battle_group::CHASE_RANGE);
                if field
                    && pose.phase == Phase::Returning
                    && (unwatched || navigator.returning > RETURN_LIMIT)
                {
                    let body = BodyObstacle {
                        feet: actor.home,
                        radius: actor.radius,
                        height: actor.height,
                    };
                    let clear = !body.blocks(player)
                        && !self
                            .bodies_filtered(area, |id| id != pose.id && !hidden.contains(&id))
                            .iter()
                            .any(|b| overlaps(body, *b));
                    if clear {
                        self.poses[index].position = actor.home;
                        continue;
                    }
                }
            }
            let delta = (target - pose.position).xz();
            let engaged = pose.phase == Phase::Engaged;
            let reach = if engaged && !was_moving {
                stop + RESUME
            } else {
                stop
            };
            // One on the top of a cliff over its target is not at it.
            let level = !(field && engaged)
                || (target.y - pose.position.y).abs() <= crate::aggro::MELEE_REACH;
            if delta.length() <= reach
                && level
                && world
                    .segment_hit(pose.position + Vec3::Y, target + Vec3::Y)
                    .is_none()
            {
                // A pursuer in reach turns to face its target.
                if engaged {
                    let now = navigation.get_mut(&pose.id).and_then(|n| {
                        // Nothing holds it up any more.
                        n.arrives();
                        n.clock
                    });
                    self.poses[index].heading = stand(pose.id, now, pose.heading, delta);
                }
                continue;
            }
            // One that stood sets off at its next look (one on its way round
            // an obstacle keeps going).
            if engaged && !was_moving {
                if let Some(now) = navigation
                    .get(&pose.id)
                    .filter(|n| n.stalled < hesitation(pose.id))
                    .and_then(|n| n.clock)
                    .filter(|now| since_look(pose.id, *now) >= START_TICKS)
                {
                    self.poses[index].heading = stand(pose.id, Some(now), pose.heading, delta);
                    if let Some(n) = navigation.get_mut(&pose.id).filter(|n| n.lost > 0) {
                        n.gets_nowhere(pose.position);
                    }
                    continue;
                }
            }
            let mut obstacles = self.bodies_filtered(area, |id| !hidden.contains(&id));
            // Remove self by exact identity/pose; definitions disallow coincident bodies.
            obstacles.retain(|b| b.feet != pose.position);
            // The player and the companions are no obstacle: monsters and people
            // on the player's side pass through each other, as in the original.
            for door in doors.iter().filter(|d| {
                d.centre.xz().distance(pose.position.xz()) < 12.
                    && !d.touches_body(pose.position, 0.)
            }) {
                obstacles.extend(door.obstacles());
            }
            let speed = if pose.phase == Phase::Engaged {
                SPEED * f32::from(group.controls.movement(pose.id)) / 100.
            } else {
                SPEED
            };
            // Near enough, with a wall in between: it goes on, so that it is
            // held up there and looks for the way round.
            let behind = level && delta.length() <= stop;
            let step = if behind {
                delta.length().min(speed / 60.)
            } else {
                (delta.length() - stop).clamp(0., speed / 60.)
            };
            // A running pursuer keeps to its leg until the next re-aim.
            let leg = Vec2::new(pose.heading.sin(), pose.heading.cos());
            let aim = if engaged
                && was_moving
                && pose.walked.rem_euclid(repath_metres(pose.id)) >= speed / 60. * 1.5
                && leg.dot(delta.normalize_or_zero()) >= REAIM_COS
            {
                leg * delta.length()
            } else if engaged && room.is_none() {
                weave(pose.id, pose.walked, delta)
            } else {
                delta
            };
            let mut moving = Player {
                position: pose.position,
                heading: pose.heading,
                distance_walked: pose.walked,
                motion: Default::default(),
            };
            moving.tick_grounded_with_clearance(
                world,
                Vec2::new(aim.x, -aim.y),
                0.,
                step / 4.,
                &obstacles,
                if stairs { 0.6 } else { 0.5 },
            );
            let unseen = world
                .segment_hit(pose.position + Vec3::Y * 0.7, target + Vec3::Y * 0.7)
                .is_some();
            let blocked = moving.position.distance_squared(pose.position) < step.powi(2) * 0.5;
            // Past its home's route graph a field monster goes by detours.
            let astray = astray(pose.position) || astray(target);
            let obstructed = if (engaged || astray) && room.is_none() {
                // A field monster runs at its target and into what stands in
                // the way; it looks for a way round only after it has been
                // held up for a moment, and keeps to it until the target is
                // in plain sight ([`hesitation`]).
                navigation.get_mut(&pose.id).is_some_and(|n| {
                    // Sliding along a slope it may not stand on is no way
                    // forward either: the last step was refused.
                    let blocked = blocked || n.held > 0;
                    let routing = n.stalled >= hesitation(pose.id);
                    n.stalled = match (blocked, routing, unseen) {
                        (_, true, true) => n.stalled,
                        (true, ..) => n.stalled.saturating_add(1),
                        _ => 0,
                    };
                    n.stalled >= hesitation(pose.id)
                })
            } else {
                unseen
                    || blocked
                    || room.is_some_and(|r| !r.contains_segment(pose.position, moving.position))
            };
            if obstructed {
                if let Some(waypoint) = navigation.get_mut(&pose.id).and_then(|n| {
                    if !astray {
                        return n.waypoint(pose.position, target);
                    }
                    let near: Vec<_> = obstacles
                        .iter()
                        .filter(|b| b.feet.xz().distance(pose.position.xz()) < 12.)
                        .copied()
                        .collect();
                    n.detour_waypoint(pose.position, target, &near, &mut work)
                }) {
                    moving = Player {
                        position: pose.position,
                        heading: pose.heading,
                        distance_walked: pose.walked,
                        motion: Default::default(),
                    };
                    let delta = (waypoint - pose.position).xz();
                    moving.tick_grounded_with_clearance(
                        world,
                        Vec2::new(delta.x, -delta.y),
                        0.,
                        (speed / 60.).min(delta.length()) / 4.,
                        &obstacles,
                        if stairs { 0.6 } else { 0.5 },
                    );
                }
            }
            let body = BodyObstacle {
                feet: moving.position,
                radius: actor.radius,
                height: actor.height,
            };
            if room.map_or_else(
                || {
                    field
                        || moving.position.xz().distance_squared(actor.home.xz())
                            <= group.movement_radius(pose.id, area.binding().scene).powi(2)
                },
                |r| r.contains_segment(pose.position, moving.position),
            ) && supported(
                world,
                Girth::walking(actor),
                moving.position,
                walk_step(actor, stairs),
            ) && !obstacles.iter().any(|b| overlaps(body, *b))
                && swept_clear(
                    world,
                    Girth::walking(actor),
                    pose.position,
                    moving.position,
                    walk_step(actor, stairs),
                )
            {
                self.poses[index].moved = pose.position.distance_squared(moving.position) > 1e-10;
                self.poses[index].position = moving.position;
                self.poses[index].heading = moving.heading;
                self.poses[index].walked = moving.distance_walked;
            }
            let (held, lost) = navigation.get_mut(&pose.id).map_or((0, 0), |n| {
                n.held = if self.poses[index].moved {
                    0
                } else {
                    n.held.saturating_add(1)
                };
                if engaged {
                    n.gets_nowhere(self.poses[index].position);
                } else {
                    n.lost = 0;
                }
                (n.held, n.lost)
            });
            let edge = lost >= LEAP_AFTER && (lost - LEAP_AFTER).is_multiple_of(LEAP_TICKS);
            if (held >= HELD_TICKS || edge) && field && engaged && room.is_none() {
                let from = pose.position;
                // Over the edge to a target on another level, or else over
                // what holds it here.
                let way = edge
                    .then(|| leap(world, actor, from, target, &obstacles))
                    .flatten()
                    .or_else(|| {
                        (held >= HELD_TICKS)
                            .then(|| clamber(world, actor, from, target, stop, &obstacles))
                            .flatten()
                    });
                if let Some(at) = way {
                    self.poses[index].moved = true;
                    self.poses[index].walked += at.xz().distance(pose.position.xz());
                    self.poses[index].position = at;
                    if let Some(n) = navigation.get_mut(&pose.id) {
                        n.held = 0;
                    }
                }
            }
        }
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.enabled {
            return bytes;
        }
        let extended = self.poses[..self.count].iter().any(|p| p.room_policy != 0);
        bytes[..4].copy_from_slice(if extended { b"AMO2" } else { b"AMO1" });
        bytes[4..6].copy_from_slice(&(self.count as u16).to_le_bytes());
        bytes[8..16].copy_from_slice(
            &(if extended {
                room_identity()
            } else {
                match self.read_identity {
                    Some(read) if crate::tactical::writing_as_read() => read,
                    _ => identity(),
                }
            })
            .to_le_bytes(),
        );
        for (p, row) in self.poses[..self.count]
            .iter()
            .zip(bytes[16..].as_chunks_mut::<32>().0)
        {
            encode_pose(p, row);
        }
        bytes
    }
    /// re772: whether these poses need the actor extension record.
    pub fn extended(&self) -> bool {
        self.count > crate::area::LEGACY_ACTORS
    }
    /// re772: the poses beyond the inline record (all zero unless
    /// [`Self::extended`]).
    pub fn encode_overflow(&self) -> [u8; OVERFLOW_SIZE] {
        let mut bytes = [0; OVERFLOW_SIZE];
        self.encode_rows(crate::area::LEGACY_ACTORS, &mut bytes);
        bytes
    }
    /// Revision 28: whether these poses need the second actor extension
    /// record (more poses than AXT1 reaches).
    pub fn extended2(&self) -> bool {
        self.count > crate::area::EXTENSION_ACTORS
    }
    /// Revision 28: the poses beyond AXT1 (all zero unless
    /// [`Self::extended2`]).
    pub fn encode_overflow2(&self) -> [u8; OVERFLOW2_SIZE] {
        let mut bytes = [0; OVERFLOW2_SIZE];
        self.encode_rows(crate::area::EXTENSION_ACTORS, &mut bytes);
        bytes
    }
    fn encode_rows(&self, from: usize, bytes: &mut [u8]) {
        if self.enabled {
            let poses = self.poses[..self.count].iter().skip(from);
            for (p, row) in poses.zip(bytes.as_chunks_mut::<32>().0) {
                encode_pose(p, row);
            }
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_extended(bytes, None)
    }
    /// re772: the inline record and, above the inline bound, its overflow
    /// poses (from the actor extension record); an overflow given for a
    /// smaller record must be all zero. Revision 28: the overflow is AXT1's
    /// poses, or AXT1's and then AXT2's.
    pub fn decode_extended(bytes: &[u8], overflow: Option<&[u8]>) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE
            || overflow.is_some_and(|o| {
                o.len() != OVERFLOW_SIZE && o.len() != OVERFLOW_SIZE + OVERFLOW2_SIZE
            })
        {
            return Err("Invalid area motion extent".into());
        }
        let overflow_used = overflow.is_some_and(|o| o.iter().any(|b| *b != 0));
        if bytes == [0; RECORD_SIZE] {
            if overflow_used {
                return Err("Area motion overflow without poses".into());
            }
            return Ok(Self::default());
        }
        let count = u16::from_le_bytes(bytes[4..6].try_into().unwrap()) as usize;
        if count > crate::area::LEGACY_ACTORS && overflow.is_none() {
            return Err("These area poses need their actor extension record (save155)".into());
        }
        if count <= crate::area::LEGACY_ACTORS && overflow_used {
            return Err("Area motion overflow beyond its count".into());
        }
        if count > crate::area::EXTENSION_ACTORS
            && overflow.is_none_or(|o| o.len() != OVERFLOW_SIZE + OVERFLOW2_SIZE)
        {
            return Err(
                "These area poses need their second actor extension record (save167)".into(),
            );
        }
        let extended = &bytes[..4] == b"AMO2";
        let rules = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        if (!extended && &bytes[..4] != b"AMO1")
            || bytes[6..8] != [0; 2]
            || if extended {
                rules != room_identity()
            } else {
                rules != identity() && rules != v1_identity()
            }
            || count > crate::area::MAX_ACTORS
        {
            return Err("Invalid area motion header".into());
        }
        let inline = count.min(crate::area::LEGACY_ACTORS);
        let spill = count - inline;
        if bytes[16 + inline * 32..].iter().any(|b| *b != 0)
            || overflow.is_some_and(|o| o[spill * 32..].iter().any(|b| *b != 0))
        {
            return Err("Nonzero area motion padding".into());
        }
        let mut value = Self {
            enabled: true,
            count,
            read_identity: (!extended && rules != identity()).then_some(rules),
            ..Self::default()
        };
        let rows = bytes[16..]
            .as_chunks::<32>()
            .0
            .iter()
            .chain(overflow.map_or(&[][..], |o| o.as_chunks::<32>().0));
        for (p, row) in value.poses.iter_mut().zip(rows) {
            if row[6] > 1 || row[7] != 0 || !extended && row[28..] != [0; 4] {
                return Err("Invalid area motion reserved bytes".into());
            }
            let f = |at| f32::from_le_bytes(row[at..at + 4].try_into().unwrap());
            *p = Pose {
                id: u32::from_le_bytes(row[..4].try_into().unwrap()),
                phase: match u16::from_le_bytes(row[4..6].try_into().unwrap()) {
                    0 => Phase::Ready,
                    1 => Phase::Engaged,
                    2 => Phase::Returning,
                    3 => Phase::Defeated,
                    _ => return Err("Unknown area motion phase".into()),
                },
                position: Vec3::new(f(8), f(12), f(16)),
                heading: f(20),
                walked: f(24),
                moved: row[6] == 1,
                room_policy: u32::from_le_bytes(row[28..32].try_into().unwrap()),
            };
        }
        if extended && !value.poses[..count].iter().any(|p| p.room_policy != 0)
            || value.poses[count..].iter().any(|p| *p != Pose::default())
            || value.poses[..count].windows(2).any(|p| p[0].id >= p[1].id)
            || value.poses[..count].iter().any(|p| {
                p.id <= 3
                    || !p.position.is_finite()
                    || !p.heading.is_finite()
                    || !p.walked.is_finite()
                    || p.walked < 0.
                    || p.room_policy > crate::battle_group::room::SAINTLY
                    || p.phase == Phase::Ready && p.room_policy != 0
            })
        {
            return Err("Noncanonical area motion rows".into());
        }
        Ok(value)
    }
}
/// One saved pose row (32 bytes), inline or in the overflow.
fn encode_pose(p: &Pose, row: &mut [u8; 32]) {
    row[..4].copy_from_slice(&p.id.to_le_bytes());
    row[4..6].copy_from_slice(&(p.phase as u16).to_le_bytes());
    row[6] = u8::from(p.moved);
    row[28..32].copy_from_slice(&p.room_policy.to_le_bytes());
    for (v, at) in [
        p.position.x,
        p.position.y,
        p.position.z,
        p.heading,
        p.walked,
    ]
    .into_iter()
    .zip([8, 12, 16, 20, 24])
    {
        row[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
}
/// re749: how far a ready field monster roams from its home (engine
/// policy; inside the 16 m home range and every formation radius). From
/// re764 a LandSandBoat field spawn's own leash (`field_spawns::roam`) is
/// at most this, so the saved-pose and engagement rules keep using it.
pub const ROAM_LEASH: f32 = 10.;
/// re772: the reach within which a roaming step tests other bodies (well
/// beyond the largest two radii, 2 m each, plus a step).
const ROAM_NEAR: f32 = 8.;
/// re749: roaming pace, a walk (the pursuit run is [`SPEED`]).
pub const ROAM_SPEED: f32 = 1.4;
/// re749: the idle pause between roaming legs, in 60 Hz ticks.
const ROAM_PAUSE: (u32, u32) = (300, 900);

/// re749: the roaming leg of one ready monster (session only, never saved).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Walk {
    goal: Option<Vec3>,
    pause: u32,
    seed: u64,
    moving: bool,
    stalled: u8,
}

/// re749: session roaming of ready area hostiles. A ready monster walks
/// between points within [`ROAM_LEASH`] of its home at [`ROAM_SPEED`], with
/// idle pauses between legs, on the same grounded body rules as pursuit.
/// Its pose keeps phase Ready (so engagement, linking, respawn and recovery
/// are unchanged); a checkpoint settles roaming monsters back at home where
/// home is clear ([`Motion::settled`]). The legs themselves are never saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roam {
    enabled: bool,
    still: std::collections::BTreeSet<u32>,
    walks: BTreeMap<u32, Walk>,
    /// Hostiles whose bodies never walk (worms and other rigs whose move is
    /// their idle): they hold their ground when engaged as well.
    rooted: std::collections::BTreeSet<u32>,
}
impl Roam {
    /// Mark `ids` as rooted (session configuration, never saved).
    pub fn root(&mut self, ids: impl IntoIterator<Item = u32>) {
        self.rooted = ids.into_iter().collect();
    }
    /// Whether this hostile never leaves its spot, engaged or not.
    pub fn rooted(&self, id: u32) -> bool {
        self.rooted.contains(&id)
    }
    /// Turn roaming on; `still` lists hostiles that never roam (stationary
    /// rigs such as worms, scripted formation members).
    pub fn enable(&mut self, still: impl IntoIterator<Item = u32>) {
        self.enabled = true;
        self.still = still.into_iter().collect();
        self.walks.clear();
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    /// Whether this monster stepped on its roaming leg this tick.
    pub fn moving(&self, id: u32) -> bool {
        self.walks.get(&id).is_some_and(|w| w.moving)
    }
    pub fn clear(&mut self) {
        self.walks.clear();
    }
}
fn next_random(seed: &mut u64) -> u64 {
    // xorshift64*: deterministic per actor, session presentation only.
    *seed ^= *seed >> 12;
    *seed ^= *seed << 25;
    *seed ^= *seed >> 27;
    seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
}
fn unit(seed: &mut u64) -> f32 {
    (next_random(seed) >> 40) as f32 / (1u64 << 24) as f32
}
fn pause(seed: &mut u64, range: (u32, u32)) -> u32 {
    range.0 + (unit(seed) * range.1.saturating_sub(range.0) as f32) as u32
}
impl Motion {
    /// re749: one roaming tick for every ready, visible, unhidden hostile.
    /// Engaged, returning and defeated actors are untouched (their leg is
    /// dropped, so a respawned or recovered monster starts a fresh pause).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_roam(
        &mut self,
        roam: &mut Roam,
        area: &Definition,
        population: &Population,
        hidden: &[u32],
        group: crate::battle_group::Group,
        world: &CollisionWorld,
        doors: &[crate::field_doors::Door],
    ) {
        if !roam.enabled || !self.enabled {
            return;
        }
        let scene = area.binding().scene;
        // re772: the bodies are gathered once per tick, in area order with
        // the same filter as `bodies_filtered`, and a roamer's body is
        // updated in place when it steps (so later roamers see it moved,
        // as before). Each roamer tests only the bodies within
        // `ROAM_NEAR` of it: every body test (`blocks`, `overlaps`) is
        // within the two radii (at most 4 m) of a step of a few
        // centimetres, so the outcome is that of testing them all, at a
        // cost linear in the population instead of quadratic per roamer.
        let mut bodies: Vec<(u32, BodyObstacle)> = area
            .actors()
            .iter()
            .filter(|a| !hidden.contains(&a.id))
            .filter_map(|a| {
                let pose = self.pose(a.id);
                if pose.is_some_and(|p| p.phase == Phase::Defeated) {
                    return None;
                }
                Some((
                    a.id,
                    BodyObstacle {
                        feet: pose.map_or_else(|| area.standing(a), |p| p.position),
                        radius: a.radius,
                        height: a.height,
                    },
                ))
            })
            .collect();
        let slot: std::collections::HashMap<u32, usize> = bodies
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, i))
            .collect();
        for index in 0..self.count {
            let pose = self.poses[index];
            // re764: a LandSandBoat field spawn roams as its template does
            // (a disc inside its roam region, its roam cool); others keep
            // the engine's walk.
            let spec =
                crate::field_spawns::roam(pose.id).unwrap_or(crate::field_spawns::RoamSpec {
                    leash: ROAM_LEASH,
                    centre: Vec2::ZERO,
                    pause: ROAM_PAUSE,
                });
            let eligible = pose.phase == Phase::Ready
                && pose.room_policy == 0
                && spec.leash > 0.
                && population.available(pose.id)
                && !hidden.contains(&pose.id)
                && !roam.still.contains(&pose.id)
                && group.movement_radius(pose.id, scene) >= ROAM_LEASH;
            if !eligible {
                roam.walks.remove(&pose.id);
                continue;
            }
            let Some(actor) = area.actor(pose.id) else {
                continue;
            };
            let walk = roam.walks.entry(pose.id).or_insert_with(|| {
                let mut seed = u64::from(pose.id).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
                let first = (unit(&mut seed) * spec.pause.1 as f32) as u32;
                Walk {
                    pause: first,
                    seed,
                    ..Walk::default()
                }
            });
            walk.moving = false;
            if walk.pause > 0 {
                walk.pause -= 1;
                continue;
            }
            let goal = match walk.goal {
                Some(goal) => goal,
                None => {
                    // A point within the leash, on ground near the home's
                    // floor (never a floor above or below it).
                    let angle = unit(&mut walk.seed) * std::f32::consts::TAU;
                    let reach = spec.leash * unit(&mut walk.seed).sqrt();
                    let xz =
                        actor.home.xz() + spec.centre + Vec2::new(angle.sin(), angle.cos()) * reach;
                    match world
                        .ground(xz, actor.home.y + 2.)
                        .filter(|g| (g.height - actor.home.y).abs() <= 3.)
                    {
                        Some(g) => {
                            let goal = Vec3::new(xz.x, g.height, xz.y);
                            walk.goal = Some(goal);
                            goal
                        }
                        None => {
                            walk.pause = pause(&mut walk.seed, spec.pause) / 4;
                            continue;
                        }
                    }
                }
            };
            let delta = (goal - pose.position).xz();
            if delta.length() <= 0.25 {
                walk.goal = None;
                walk.pause = pause(&mut walk.seed, spec.pause);
                continue;
            }
            let mut obstacles: Vec<BodyObstacle> = bodies
                .iter()
                .map(|(_, b)| *b)
                .filter(|b| {
                    b.feet != pose.position
                        && b.feet.xz().distance_squared(pose.position.xz()) < ROAM_NEAR * ROAM_NEAR
                })
                .collect();
            for door in doors.iter().filter(|d| {
                d.centre.xz().distance(pose.position.xz()) < 12.
                    && !d.touches_body(pose.position, 0.)
            }) {
                obstacles.extend(door.obstacles());
            }
            let step = delta.length().min(ROAM_SPEED / 60.);
            let mut moving = Player {
                position: pose.position,
                heading: pose.heading,
                distance_walked: pose.walked,
                motion: Default::default(),
            };
            moving.tick_grounded_with_clearance(
                world,
                Vec2::new(delta.x, -delta.y),
                0.,
                step / 4.,
                &obstacles,
                0.5,
            );
            let body = BodyObstacle {
                feet: moving.position,
                radius: actor.radius,
                height: actor.height,
            };
            let advanced = moving.position.distance_squared(pose.position) >= (step * 0.5).powi(2);
            if advanced
                && moving.position.xz().distance(actor.home.xz()) <= ROAM_LEASH
                && supported(
                    world,
                    Girth::of(actor),
                    moving.position,
                    walk_step(actor, false),
                )
                && !obstacles.iter().any(|b| overlaps(body, *b))
                && swept_clear(
                    world,
                    Girth::of(actor),
                    pose.position,
                    moving.position,
                    walk_step(actor, false),
                )
            {
                let p = &mut self.poses[index];
                p.position = moving.position;
                p.heading = moving.heading;
                p.walked = moving.distance_walked;
                if let Some(&i) = slot.get(&pose.id) {
                    bodies[i].1.feet = moving.position;
                }
                walk.moving = true;
                walk.stalled = 0;
            } else {
                // Blocked (a wall, a ledge, a body): end this leg and rest.
                walk.stalled = walk.stalled.saturating_add(1);
                walk.goal = None;
                walk.pause = pause(&mut walk.seed, spec.pause) / 3;
            }
        }
    }
    /// re749: the checkpoint copy, with every roaming ready monster settled
    /// back at home where its home body is clear of the player and of every
    /// body that is not settling (so saves keep the historical "ready at
    /// home" form wherever they can; a ready pose left within the leash
    /// stays valid).
    pub fn settled(&self, area: Option<&Definition>, player: Vec3) -> Self {
        let Some(area) = area.filter(|_| self.enabled) else {
            return *self;
        };
        let mut next = *self;
        let body = |actor: &Actor, feet: Vec3| BodyObstacle {
            feet,
            radius: actor.radius,
            height: actor.height,
        };
        // Who stays where they are: everybody that is about something, and
        // a roaming monster whose home the player or somebody that stays
        // stands in, which may in turn keep another one from its home.
        let mut stay: Vec<(u32, BodyObstacle)> = Vec::new();
        let mut roaming: Vec<(u32, &Actor)> = Vec::new();
        for pose in &self.poses[..self.count] {
            let Some(actor) = area.actor(pose.id) else {
                continue;
            };
            match pose.phase {
                Phase::Ready if !self.at_home(actor) => roaming.push((pose.id, actor)),
                Phase::Ready | Phase::Defeated => {}
                _ => stay.push((pose.id, body(actor, pose.position))),
            }
        }
        loop {
            let before = roaming.len();
            roaming.retain(|(id, actor)| {
                let home = body(actor, actor.home);
                let free = !home.blocks(player) && !stay.iter().any(|(_, b)| overlaps(home, *b));
                if !free {
                    let at = self.pose(*id).map_or(actor.home, |p| p.position);
                    stay.push((*id, body(actor, at)));
                }
                free
            });
            if roaming.len() == before {
                break;
            }
        }
        for (id, actor) in roaming {
            if let Some(pose) = next.poses[..next.count].iter_mut().find(|p| p.id == id) {
                pose.position = actor.home;
                pose.heading = 0.;
            }
        }
        next
    }
    /// A record in which a roaming monster stands in another one (saves of
    /// builds before 0.142.0-rc30 may hold that): the roaming one is at its
    /// home.
    pub fn untangled(&self, area: Option<&Definition>) -> Self {
        let Some(area) = area.filter(|_| self.enabled) else {
            return *self;
        };
        let mut next = *self;
        for i in 0..next.count {
            let pose = next.poses[i];
            let Some(actor) = area.actor(pose.id) else {
                continue;
            };
            if pose.phase != Phase::Ready || next.at_home(actor) {
                continue;
            }
            let body = BodyObstacle {
                feet: pose.position,
                radius: actor.radius,
                height: actor.height,
            };
            let tangled = next.poses[..next.count].iter().any(|o| {
                o.id != pose.id
                    && o.phase != Phase::Defeated
                    && area.actor(o.id).is_some_and(|a| {
                        overlaps(
                            body,
                            BodyObstacle {
                                feet: o.position,
                                radius: a.radius,
                                height: a.height,
                            },
                        )
                    })
            });
            if tangled {
                next.poses[i].position = actor.home;
                next.poses[i].heading = 0.;
            }
        }
        next
    }
}
fn overlaps(a: BodyObstacle, b: BodyObstacle) -> bool {
    a.feet.y < b.feet.y + b.height
        && b.feet.y < a.feet.y + a.height
        && a.feet.xz().distance_squared(b.feet.xz()) < (a.radius + b.radius).powi(2)
}
/// re749: whether a ready body of this size stands at `feet` by the motion
/// rules (offline placement tools use it to choose field spawn points).
pub fn stands(world: &CollisionWorld, radius: f32, height: f32, feet: Vec3) -> bool {
    let actor = Actor {
        id: 4,
        source_row: 1,
        name: String::new(),
        home: feet,
        radius,
        height,
        role: Role::Hostile,
    };
    supported(world, Girth::of(&actor), feet, STAND_STEP)
}
/// How level the ground under a placed body must be.
const STAND_STEP: f32 = 0.1;
/// The room a body needs between walls and over the ground.
#[derive(Clone, Copy)]
struct Girth {
    radius: f32,
    height: f32,
}
impl Girth {
    fn of(a: &Actor) -> Self {
        Self {
            radius: a.radius,
            height: a.height,
        }
    }
    /// ENGINE-AUTHORED: a monster gets through wherever the player does. The
    /// original moves every monster, whatever its size, along one navigation
    /// mesh; with its full width a sheep stood still on slopes and between
    /// rocks the player runs over.
    fn walking(a: &Actor) -> Self {
        Self {
            radius: a.radius.min(0.3),
            height: a.height.min(1.8),
        }
    }
}
/// How far the ground at a walking body's edge may lie above or below its
/// feet. ENGINE-AUTHORED: a room's or a long pursuit's bodies climb stairs;
/// a field monster keeps its feet on any slope up to about 42 degrees (it
/// used to need [`STAND_STEP`], so it stopped at the top of a hill).
fn walk_step(a: &Actor, stairs: bool) -> f32 {
    if stairs {
        0.6
    } else {
        (a.radius * 0.9).max(0.6)
    }
}
/// Where the lowest ball of the body's clearance stands above its feet: clear
/// of what it steps over, but never so high that the ball reaches over the
/// body's own head (a short monster fits under what is above it).
fn lowest(a: Girth, step: f32) -> f32 {
    (a.radius + step + 0.01).min(a.height - a.radius)
}
fn supported(world: &CollisionWorld, a: Girth, feet: Vec3, step: f32) -> bool {
    world
        .ground(feet.xz(), feet.y + 0.05)
        .is_some_and(|g| (g.height - feet.y).abs() <= 0.02)
        && [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .into_iter()
            .all(|d| {
                world
                    .ground((feet + d * a.radius).xz(), feet.y + step)
                    .is_some_and(|g| (g.height - feet.y).abs() <= step)
            })
        && world
            .swept_sphere_hit(
                feet + Vec3::Y * lowest(a, step),
                feet + Vec3::Y * (a.height - a.radius),
                a.radius,
            )
            .is_none()
}
fn swept_clear(world: &CollisionWorld, a: Girth, from: Vec3, to: Vec3, step: f32) -> bool {
    [lowest(a, step), (a.height + 0.11) / 2., a.height - a.radius]
        .into_iter()
        .all(|y| {
            world
                .swept_sphere_hit(from + Vec3::Y * y, to + Vec3::Y * y, a.radius)
                .is_none()
        })
}
/// ENGINE-AUTHORED: how many ticks a pursuer stands held up before it climbs.
const HELD_TICKS: u16 = 75;
/// ENGINE-AUTHORED: the nearest place towards `target` where a monster that
/// found no way at all can stand again: over the rock or ledge that holds it,
/// up or down no more than its own height and a half, and never through a
/// wall (the way there is open above what it climbs).
fn clamber(
    world: &CollisionWorld,
    a: &Actor,
    from: Vec3,
    target: Vec3,
    stop: f32,
    obstacles: &[BodyObstacle],
) -> Option<Vec3> {
    let rise = climbs(a);
    let reach = ((target - from).xz().length() - stop).min(3.);
    over(
        world,
        a,
        from,
        target,
        reach,
        (rise, rise),
        obstacles,
        |_| true,
    )
}
/// What a body climbs, up or down: its own height and a half.
fn climbs(a: &Actor) -> f32 {
    (a.height * 1.5).clamp(1., 2.5)
}
/// ENGINE-AUTHORED: how many ticks a pursuer gets nowhere before it looks for
/// a way over an edge: longer than the search for a way round takes.
const LEAP_AFTER: u16 = 120;
/// ENGINE-AUTHORED: how often it looks again.
const LEAP_TICKS: u16 = 15;
/// ENGINE-AUTHORED: how far out from an edge a pursuer comes down.
const LEAP: f32 = 8.;
/// ENGINE-AUTHORED: where a pursuer that no climb brings on comes to stand
/// after going over the edge that holds it: down to the level of its target,
/// however deep that is (the original's server lets its monsters fall), or,
/// for one that floats or flies ([`floats`]), up to it as well.
fn leap(
    world: &CollisionWorld,
    a: &Actor,
    from: Vec3,
    target: Vec3,
    obstacles: &[BodyObstacle],
) -> Option<Vec3> {
    let climb = climbs(a);
    let apart = target.y - from.y;
    let up = if floats(a.id) {
        climb.max(apart + climb)
    } else {
        climb
    };
    let down = climb.max(climb - apart);
    if apart.abs() <= climb || (apart > 0. && up <= climb) {
        return None;
    }
    let reach = (target - from).xz().length().clamp(3., LEAP);
    over(world, a, from, target, reach, (up, down), obstacles, |at| {
        (target.y - at.y).abs() < apart.abs() - 0.5
    })
}
/// Whether monster `id` hovers or flies: by its family in LandSandBoat's
/// tables. The list is ENGINE-AUTHORED.
fn floats(id: u32) -> bool {
    const FAMILIES: [&str; 32] = [
        "ahriman",
        "amphiptere",
        "bat",
        "bee",
        "bird",
        "bomb",
        "bztavian",
        "chigoe",
        "cluster",
        "colibri",
        "corpselight",
        "corse",
        "elemental",
        "evil_weapon",
        "flock_bat",
        "fly",
        "gear",
        "ghost",
        "ghrah",
        "gnat",
        "greater_bird",
        "harpeia",
        "hecteyes",
        "hippogryph",
        "imp",
        "magic_pot",
        "pixie",
        "puk",
        "seether",
        "twitherym",
        "wamoura",
        "wyvern",
    ];
    let Ok(tables) = crate::lsb_mobs::tables() else {
        return false;
    };
    tables
        .spawn(id)
        .and_then(|s| tables.pool(s))
        .is_some_and(|p| FAMILIES.contains(&p.family.as_str()))
}
/// ENGINE-AUTHORED: how long a pursuer that can come no nearer keeps at it: a
/// little over the time after which one that senses nobody gives up
/// (`authority::aggro_actions`).
const GIVE_UP_TICKS: u16 = 31 * 60;
/// Whether a pursuer with this navigator, `apart` metres from its target,
/// has found no way to it for so long that it gives up and goes home.
pub(crate) fn gives_up(navigator: &Navigator, apart: f32) -> bool {
    navigator.lost >= GIVE_UP_TICKS && apart > crate::aggro::MELEE_REACH
}
/// The nearest place within `reach` metres towards `target` where the body
/// can stand, at most `rise.0` above and `rise.1` below, the air to it open,
/// that `helps`.
#[allow(clippy::too_many_arguments)]
fn over(
    world: &CollisionWorld,
    a: &Actor,
    from: Vec3,
    target: Vec3,
    reach: f32,
    (rise, drop): (f32, f32),
    obstacles: &[BodyObstacle],
    helps: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let ahead = (target - from).xz().normalize_or_zero();
    [0., 0.5, -0.5, 1., -1.].into_iter().find_map(|turn| {
        let ahead = Vec2::from_angle(turn).rotate(ahead);
        (1..=(reach / 0.25) as u32).find_map(|i| {
            let flat = from.xz() + ahead * (i as f32 * 0.25);
            let ground = world.ground(flat, from.y + rise)?.height;
            let feet = Vec3::new(flat.x, ground, flat.y);
            let body = BodyObstacle {
                feet,
                radius: a.radius,
                height: a.height,
            };
            let over = from.y.max(ground) + 0.7;
            let open = |p: Vec3, q: Vec3| world.segment_hit(p, q).is_none();
            let (above, beyond) = (
                Vec3::new(from.x, over, from.z),
                Vec3::new(flat.x, over, flat.y),
            );
            // A door, or a body, on the way is not climbed over.
            let passed = (1..i).any(|j| {
                let at = from.xz() + ahead * (j as f32 * 0.25);
                let feet = Vec3::new(at.x, from.y, at.y);
                let body = BodyObstacle {
                    feet,
                    radius: 0.05,
                    height: a.height,
                };
                obstacles.iter().any(|b| overlaps(body, *b))
            });
            (!passed
                && helps(feet)
                && ground - from.y <= rise
                && from.y - ground <= drop
                && flat.distance(from.xz()) >= 0.5
                && supported(world, Girth::walking(a), feet, walk_step(a, false))
                && !obstacles.iter().any(|b| overlaps(body, *b))
                && open(from + Vec3::Y * 0.7, above)
                && open(above, beyond)
                && open(beyond, feet + Vec3::Y * 0.7))
            .then_some(feet)
        })
    })
}
/// ENGINE-AUTHORED: how many ticks a field monster pushes against what holds
/// it up before it looks for a way round (0.3 to 0.8 s, its own).
fn hesitation(id: u32) -> u16 {
    18 + (id.wrapping_mul(7) % 31) as u16
}
/// ENGINE-AUTHORED: a field monster's run is not a ruled line: far from its
/// target it strays up to about 12 degrees to either side, straightening as
/// it closes in. It depends only on the monster and the distance it has
/// walked, so a restored run goes on the same way.
fn weave(id: u32, walked: f32, delta: Vec2) -> Vec2 {
    let share = ((delta.length() - 3.) / 6.).clamp(0., 1.);
    let phase = (id % 64) as f32 * 0.7;
    Vec2::from_angle(0.21 * share * (walked * 0.35 + phase).sin()).rotate(delta)
}
fn room_identity() -> u64 {
    crate::area::fingerprint(b"own-area-motion-v2:AMO1-exact:room-policy-u32:saintly1:union-member-home16:y-home-band2:segment-interval:clearance0.6:durable-return-defeat:ready-clears")
}
/// The AMO1 rules: a pursuer stops at its body-size melee reach less 0.4
/// (`crate::monster_size`).
pub fn identity() -> u64 {
    crate::area::fingerprint(b"own-area-motion-v2:explicit-engagement:no-aggro:grounded-collision:bounded-navigator17x17:2.8mps:stop-body-reach-less0.4:home16:return-stop0.0005:home-xz-eps0.001:y0.02:return-no-teleport:recovery-waits-home:respawn-occupied-home-deferred:exact-pose-walked:no-drops")
}
/// Saves written while every pursuer stopped at 1.7; their poses read
/// unchanged and the next write carries [`identity`].
fn v1_identity() -> u64 {
    crate::area::fingerprint(b"own-area-motion-v1:explicit-engagement:no-aggro:grounded-collision:bounded-navigator17x17:2.8mps:stop1.7:home16:return-stop0.0005:home-xz-eps0.001:y0.02:return-no-teleport:recovery-waits-home:respawn-occupied-home-deferred:exact-pose-walked:no-drops")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_motion_uses_parked_reinforcement_root_without_hiding_its_actual_body() {
        use crate::{
            ambient_combat::Roster,
            battle_group::{self, Group},
            jobs::{Career, Job},
            native_owners::{Body, Context, Owners, View},
            poison::Poison,
        };
        // Actual Fei'Yin formation/native definitions; its registered spawns
        // are all scripted. A real ordinary outsider from another area supplies
        // an explicitly analytical motion fixture, never co-location/admission
        // proof. Actual same-area mixed Context validation is covered by the
        // native_owners actual_loaded_mixed_context test (formation15).
        let career =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let f = battle_group::builtin()
            .unwrap()
            .current(crate::nation_mission::feiyin::FORMATION)
            .unwrap();
        let outsider = include_str!("../content/campaign/enemies.txt")
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "spawn" || words.next()?.parse::<u16>().ok()? == f.area {
                    return None;
                }
                u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
            })
            .find(|id| !battle_group::scripted_actor(*id).unwrap())
            .expect("The catalog contains an ordinary native outside Fei'Yin");
        assert!(!battle_group::scripted_actor(outsider).unwrap());
        let mut ids = f.members.clone();
        ids.push(outsider);
        let area = Definition::new_with_spawn(
            crate::area::Binding {
                scene: f.scene,
                area_ordinal: f.area,
                entity_slot: 6926,
                entity_source: 1,
                area_source: 2,
            },
            ids.iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id: *id,
                    source_row: i as u32 + 1,
                    name: format!("Defined native {id:08x}"),
                    home: Vec3::new(i as f32 * 3. - 12., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::new(20., 0., 20.),
        )
        .unwrap();
        let world = CollisionWorld::new([
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ]);
        let hp = crate::resources::caps(career).hp;
        let round = |id| Round::for_career(Opponent::Area(id), hp, career).unwrap();
        let population = Population::new(&area);
        let mut primary = Some(round(f.members[0]));
        let mut group = Group::begin(f, primary.unwrap(), career).unwrap();
        let first = f.reinforcements.as_ref().unwrap().actors[0];
        for _ in 0..900 {
            assert!(!group.tick_deadline());
        }
        assert!(group
            .pending_reinforcements(primary, &population)
            .contains(&first));
        group
            .add_reinforcement(first, primary.unwrap(), career)
            .unwrap();
        let mut poison = Poison::default();
        assert!(group.switch(primary.as_mut().unwrap(), &mut poison, first));
        let mut ambient = Roster::default();
        let mut owners = Owners::default();
        let binding = (f.scene, area.identity());
        owners
            .insert(
                Body {
                    round: round(outsider),
                    poison: Poison::default(),
                },
                binding,
                View {
                    primary,
                    poison,
                    group: &group,
                    ambient: &ambient,
                },
            )
            .unwrap();
        assert!(owners
            .focus(
                &mut primary,
                &mut poison,
                &mut group,
                &mut ambient,
                outsider,
                binding,
            )
            .unwrap());
        let view = View {
            primary,
            poison,
            group: &group,
            ambient: &ambient,
        };
        let context_error = owners
            .validate(Context {
                view,
                career,
                area: &area,
                population,
                hp,
                hp_cap: hp,
                study: Default::default(),
                lease_actors: [None; 2],
            })
            .unwrap_err();
        assert!(context_error.contains("Missing enemy definition for area206"));
        let logical = owners.formation_primary(primary, &group).unwrap();
        group
            .validate(logical, career, f.scene, area.identity(), &population)
            .unwrap();
        assert_eq!(logical.unwrap().opponent.npc_id(), first);
        assert_eq!(primary.unwrap().opponent.npc_id(), outsider);
        let rounds: Vec<_> = owners
            .project(view)
            .unwrap()
            .into_iter()
            .map(|body| Some(body.body.round))
            .collect();
        let mut motion = Motion::from_population(&area, &population, primary);
        motion.resolve_participants(Some(&area), &population, &rounds);
        let bytes = motion.encode();
        let validate = |projection: &[Option<Round>], player| {
            motion.validate_scene_group_with_primary_and_suppressed(
                &area,
                &population,
                projection,
                &world,
                player,
                group,
                logical,
                &[],
            )
        };
        validate(&rounds, Vec3::new(20., 0., 20.)).unwrap();
        // The former first-projection convention hides the promoted
        // reinforcement when an outsider is first; the explicit root must
        // find that same real, engaged native body. The player may stand in
        // it either way: a monster stops nobody.
        let root_position = motion.pose(first).unwrap().position;
        motion
            .validate_scene_group_with_suppressed(
                &area,
                &population,
                &rounds,
                &world,
                root_position,
                group,
                &[],
            )
            .unwrap();
        validate(&rounds, root_position).unwrap();
        for missing in [first, outsider] {
            let incomplete: Vec<_> = rounds
                .iter()
                .copied()
                .filter(|r| r.is_none_or(|r| r.opponent.npc_id() != missing))
                .collect();
            assert!(validate(&incomplete, Vec3::new(20., 0., 20.)).is_err());
        }
        assert_eq!(motion.encode(), bytes);
    }

    #[test]
    fn explicit_motion_primary_preserves_legacy_success_refusal_and_bytes_exactly() {
        let (area, world, rounds) = eab1_motion_fixture();
        let population = Population::new(&area);
        let mut motion = Motion::from_population(&area, &population, rounds[0]);
        motion.resolve_participants(Some(&area), &population, &rounds);
        let bytes = motion.encode();
        let retained = [rounds[1]];
        let cases = [
            (&rounds[..], &[][..], Vec3::new(20., 0., 20.)),
            (&rounds[..], &[][..], area.actor(17).unwrap().home),
            (&retained[..], &[17][..], Vec3::new(20., 0., 20.)),
            (&retained[..], &[17, 17][..], Vec3::new(20., 0., 20.)),
            (&retained[..], &[18][..], Vec3::new(20., 0., 20.)),
            (&retained[..], &[][..], Vec3::new(20., 0., 20.)),
        ];
        for (projection, suppressed, player) in cases {
            let old = motion.validate_scene_group_with_suppressed(
                &area,
                &population,
                projection,
                &world,
                player,
                Default::default(),
                suppressed,
            );
            let explicit = motion.validate_scene_group_with_primary_and_suppressed(
                &area,
                &population,
                projection,
                &world,
                player,
                Default::default(),
                projection.first().copied().flatten(),
                suppressed,
            );
            assert_eq!(old, explicit);
            assert_eq!(motion.encode(), bytes);
        }
        assert_eq!(Motion::decode(&bytes).unwrap(), motion);
    }

    fn eab1_motion_fixture() -> (
        Definition,
        std::sync::Arc<CollisionWorld>,
        [Option<Round>; 2],
    ) {
        let before = area();
        let actors = [(17, -4.), (18, 4.)].map(|(id, z)| Actor {
            id,
            source_row: id,
            name: format!("Enemy {id}"),
            home: Vec3::new(-4., 0., z),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        });
        let area = Definition::new(before.binding(), actors.to_vec()).unwrap();
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let rounds = [17, 18].map(|id| Some(Round::for_opponent(Opponent::Area(id), 100)));
        (area, world, rounds)
    }
    #[test]
    fn ambient_leased_motion_keeps_exact_phase_pose_bytes_and_rejects_unauthenticated_aliases() {
        let (area, world, rounds) = eab1_motion_fixture();
        let population = Population::new(&area);
        let mut motion = Motion::from_population(&area, &population, rounds[0]);
        motion.resolve_participants(Some(&area), &population, &rounds);
        let bytes = motion.encode();
        let retained = [rounds[1]];
        assert!(motion
            .validate_participants(area.identity(), &population, &retained)
            .is_err());
        motion
            .validate_participants_with_suppressed(area.identity(), &population, &retained, &[17])
            .unwrap();
        motion
            .validate_scene_group_with_suppressed(
                &area,
                &population,
                &retained,
                &world,
                Vec3::new(20., 0., 20.),
                Default::default(),
                &[17],
            )
            .unwrap();
        assert_eq!(motion.encode(), bytes);
        for suppressed in [&[17, 17][..], &[999][..], &[18][..]] {
            assert!(motion
                .validate_participants_with_suppressed(
                    area.identity(),
                    &population,
                    &retained,
                    suppressed
                )
                .is_err());
        }
        let mut recovering = population;
        let mut ended = rounds[0].unwrap();
        ended.finish(Outcome::Stopped);
        recovering.resolve(Some(ended));
        assert!(motion
            .validate_participants_with_suppressed(area.identity(), &recovering, &retained, &[17])
            .is_err());
        let mut unsupported = motion;
        unsupported.poses[0].position.y += 10.;
        assert!(unsupported
            .validate_scene_group_with_suppressed(
                &area,
                &population,
                &retained,
                &world,
                Vec3::new(20., 0., 20.),
                Default::default(),
                &[17]
            )
            .is_err());
        let mut outside_home = motion;
        outside_home.poses[0].position.x -= 100.;
        assert!(outside_home
            .validate_scene_group_with_suppressed(
                &area,
                &population,
                &retained,
                &world,
                Vec3::new(20., 0., 20.),
                Default::default(),
                &[17]
            )
            .is_err());
        let mut alias = motion;
        alias.poses[0].position = alias.poses[1].position;
        alias
            .validate_scene_group_with_suppressed(
                &area,
                &population,
                &retained,
                &world,
                Vec3::new(20., 0., 20.),
                Default::default(),
                &[17],
            )
            .unwrap();
    }
    #[test]
    fn eab1_enemy_motion_uses_each_actual_victim_and_returns_to_own_home() {
        let (area, world, mut rounds) = eab1_motion_fixture();
        let mut population = Population::new(&area);
        let mut motion = Motion::from_population(&area, &population, rounds[0]);
        let mut navigation = navigators(world.clone(), &area);
        let player = Vec3::new(20., 0., 20.);
        let targets = [(17, Vec3::new(4., 0., -4.)), (18, Vec3::new(-12., 0., 4.))];
        for _ in 0..180 {
            motion.tick_visible_targets(
                &area,
                &population,
                (&rounds, &[], Default::default(), &[], &targets),
                &world,
                player,
                &mut navigation,
            );
            motion
                .validate_scene_participants(&area, &population, &rounds, &world, player)
                .unwrap();
        }
        // Each closes on its own victim (to its stop distance, 2.1 for a
        // monster without a size of its own).
        assert!(motion.pose(17).unwrap().position.x > 1.5);
        assert!(motion.pose(18).unwrap().position.x < -9.5);
        // The frozen navigator may take one full fallback step near its stop
        // radius. Require the existing one-tick band, not an exact endpoint.
        for (id, target) in targets {
            let pose = motion.pose(id).unwrap();
            assert!(
                (STOP - SPEED / 60. - 0.001..=STOP + 0.001)
                    .contains(&pose.position.distance(target)),
                "enemy {id}: pose={:?} target={target:?} distance={}",
                pose.position,
                pose.position.distance(target)
            );
            // A pursuit weaves a little, so it need not end on the very line.
            assert!((pose.position.z - area.actor(id).unwrap().home.z).abs() < 0.6);
        }
        let other = motion.pose(18).unwrap();
        rounds[0].as_mut().unwrap().finish(Outcome::Stopped);
        population.resolve(rounds[0]);
        for _ in 0..600 {
            let held = [rounds[1]];
            population.tick_with_participants(
                &mut rounds[0],
                Some(&area),
                player,
                Some(&motion),
                &held,
            );
            motion.tick_visible_targets(
                &area,
                &population,
                (&rounds, &[], Default::default(), &[], &targets),
                &world,
                player,
                &mut navigation,
            );
            if population.available(17) {
                break;
            }
            assert!(motion.pose(17).unwrap().phase == Phase::Returning);
        }
        assert!(population.available(17));
        assert!(motion.at_home(area.actor(17).unwrap()));
        assert_eq!(motion.pose(17).unwrap().phase, Phase::Ready);
        assert_eq!(motion.pose(18).unwrap().position, other.position);
        assert_eq!(motion.pose(18).unwrap().phase, Phase::Engaged);
    }
    #[test]
    fn eab1_enemy_motion_empty_or_player_targets_keep_legacy_bytes() {
        let (area, world, mut rounds) = eab1_motion_fixture();
        let mut population = Population::new(&area);
        let mut legacy = Motion::from_population(&area, &population, rounds[0]);
        let mut empty = legacy;
        let mut explicit = legacy;
        let mut legacy_nav = navigators(world.clone(), &area);
        let mut empty_nav = navigators(world.clone(), &area);
        let mut explicit_nav = navigators(world.clone(), &area);
        let player = Vec3::new(4., 0., 0.);
        let targets = [(17, player), (18, player), (999, Vec3::X * -25.)];
        for tick in 0..240 {
            if tick == 120 {
                rounds[0].as_mut().unwrap().finish(Outcome::Stopped);
                population.resolve(rounds[0]);
            }
            let hidden: &[u32] = if tick % 40 < 10 { &[18] } else { &[] };
            let casting: &[u32] = if tick % 30 < 5 { &[17] } else { &[] };
            legacy.tick_visible_participants(
                &area,
                &population,
                (&rounds, hidden, Default::default(), casting),
                &world,
                player,
                &mut legacy_nav,
            );
            empty.tick_visible_targets(
                &area,
                &population,
                (&rounds, hidden, Default::default(), casting, &[]),
                &world,
                player,
                &mut empty_nav,
            );
            explicit.tick_visible_targets(
                &area,
                &population,
                (&rounds, hidden, Default::default(), casting, &targets),
                &world,
                player,
                &mut explicit_nav,
            );
            assert_eq!(
                legacy.encode(),
                empty.encode(),
                "empty override tick {tick}"
            );
            assert_eq!(
                legacy.encode(),
                explicit.encode(),
                "explicit player tick {tick}"
            );
        }
    }
    #[test]
    fn a_pursuing_monster_walks_through_the_player() {
        let area = area();
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let population = Population::new(&area);
        let round = Some(Round::for_opponent(Opponent::Area(17), 100));
        let mut motion = Motion::from_population(&area, &population, round);
        let mut navigation = navigators(world.clone(), &area);
        let player = Vec3::ZERO;
        let target = Vec3::X * 4.;
        let mut met = false;
        for _ in 0..240 {
            motion.tick_visible_targets(
                &area,
                &population,
                (&[round], &[], Default::default(), &[], &[(17, target)]),
                &world,
                player,
                &mut navigation,
            );
            let pose = motion.pose(17).unwrap();
            met |= pose.position.distance(player) < 0.6;
            motion
                .validate_scene(&area, &population, round, &world, player)
                .unwrap();
        }
        assert!(met, "straight to its target, through the player");
        assert!(motion.pose(17).unwrap().walked > 0.);
    }
    /// re744: a closed field door between a pursuing enemy and the player
    /// stops the enemy at its face (nothing opens it for the enemy); with
    /// the door open (absent from the closed list) it reaches the player.
    #[test]
    fn a_closed_field_door_stops_pursuit_and_an_open_one_does_not() {
        let area = area();
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let population = Population::new(&area);
        let round = Some(Round::for_opponent(Opponent::Area(17), 100));
        let player = Vec3::X * 4.;
        // A doorway across the path at x = 0, running along z.
        let door = crate::field_doors::Door {
            id: 0x0106e0aa,
            name: "Brass Door".into(),
            tag: *b"_470",
            centre: Vec3::new(0., 1.5, 0.),
            extent: Vec3::new(40., 3., 0.2),
            yaw: std::f32::consts::FRAC_PI_2,
            locked: true,
            opens: Vec::new(),
        };
        let run = |doors: &[crate::field_doors::Door]| {
            let mut motion = Motion::from_population(&area, &population, round);
            let mut navigation = navigators(world.clone(), &area);
            for _ in 0..600 {
                motion.tick_visible_targets_near_doors(
                    &area,
                    &population,
                    (&[round], &[], Default::default(), &[], &[]),
                    &world,
                    player,
                    &mut navigation,
                    doors,
                );
            }
            motion.pose(17).unwrap().position
        };
        let blocked = run(std::slice::from_ref(&door));
        assert!(blocked.x < -0.2 && blocked.x > -1., "{blocked:?}");
        let open = run(&[]);
        assert!(open.distance(player) <= STOP + 0.01, "{open:?}");
    }
    /// A save sends roaming monsters home, but not into one that stays, nor
    /// one into another that could not go; and a save in which two stand in
    /// one place (earlier builds wrote those) loads, with the roaming one at
    /// its home.
    #[test]
    fn a_save_never_puts_one_monster_into_another() {
        let one = area();
        let actor = |id: u32, x: f32| Actor {
            id,
            source_row: id,
            name: format!("Bat {id}"),
            home: Vec3::new(x, one.actor(17).unwrap().home.y, 0.),
            ..one.actor(17).unwrap().clone()
        };
        let area = Definition::new_with_spawn(
            one.binding(),
            vec![actor(17, 0.), actor(18, 3.), actor(19, 6.)],
            Vec3::new(20., 0., 20.),
        )
        .unwrap();
        let world = CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let player = Vec3::new(20., 0., 20.);
        let population = Population::new(&area);
        let mut motion = Motion::from_population(&area, &population, None);
        let home = |id: u32| area.actor(id).unwrap().home;
        // 17 goes home and is standing where 18 lives; 18 has roamed to
        // where 19 lives; 19 is out too.
        let put = |m: &mut Motion, id: u32, phase: Phase, at: Vec3| {
            let pose = m.poses.iter_mut().find(|p| p.id == id).unwrap();
            (pose.phase, pose.position, pose.moved) = (phase, at, phase != Phase::Ready);
        };
        put(&mut motion, 17, Phase::Returning, home(18));
        put(&mut motion, 18, Phase::Ready, home(19));
        put(&mut motion, 19, Phase::Ready, home(19) + Vec3::Z * 3.);
        let saved = motion.settled(Some(&area), player);
        let at = |m: &Motion, id: u32| m.pose(id).unwrap().position;
        assert_eq!(at(&saved, 18), home(19), "its home is taken");
        assert_eq!(at(&saved, 19), home(19) + Vec3::Z * 3., "and so is this");
        assert_eq!(saved.untangled(Some(&area)), saved, "nothing to part");
        // With nobody in the way they all go home.
        put(&mut motion, 17, Phase::Ready, home(17));
        let saved = motion.settled(Some(&area), player);
        assert_eq!((at(&saved, 18), at(&saved, 19)), (home(18), home(19)));
        // An earlier build's save: 18 roamed to where 19 is at home.
        put(&mut motion, 19, Phase::Ready, home(19));
        motion
            .validate_scene(&area, &population, None, &world, player)
            .unwrap();
        let parted = motion.untangled(Some(&area));
        assert_eq!((at(&parted, 18), at(&parted, 19)), (home(18), home(19)));
        parted
            .validate_scene(&area, &population, None, &world, player)
            .unwrap();
    }
    /// rc19 testers' report: the Gusgen Mines were "unavailable". A home the
    /// standing rule takes (feet within 0.1 of the floor) and the walking
    /// rule does not (0.02) keeps its area open, up or not.
    #[test]
    fn a_sound_home_never_closes_its_area() {
        let area = area();
        let y = area.actor(17).unwrap().home.y - 0.06;
        let world = CollisionWorld::new([
            [[-40., y, -40.], [40., y, 40.], [40., y, -40.]],
            [[-40., y, -40.], [-40., y, 40.], [40., y, 40.]],
        ]);
        area.validate_scene(area.binding().scene, &world).unwrap();
        let population = Population::new(&area);
        let player = Vec3::new(20., 0., 20.);
        let mut motion = Motion::from_population(&area, &population, None);
        motion
            .validate_scene(&area, &population, None, &world, player)
            .unwrap();
        // Away from home the walking rule holds, and names the monster.
        let pose = motion.poses.iter_mut().find(|p| p.id == 17).unwrap();
        pose.position.x += 2.;
        let told = motion
            .validate_scene(&area, &population, None, &world, player)
            .unwrap_err();
        assert!(told.contains(&area.actor(17).unwrap().name), "{told}");
    }
    /// A save holds a monster where it roamed. It roams in its full girth, so
    /// a crack its walking girth would not stand by must not refuse the save.
    #[test]
    fn a_save_loads_with_a_monster_where_its_full_girth_roamed() {
        let mut actors = area().actors().to_vec();
        let wide = actors.iter_mut().find(|a| a.id == 17).unwrap();
        wide.radius = 1.;
        wide.height = 2.5;
        let at = wide.home + Vec3::X * 4.;
        let (wide, area) = (
            wide.clone(),
            Definition::new(area().binding(), actors).unwrap(),
        );
        // Floor on both sides of a crack 0.3 from where it stands.
        let floor = |x0: f32, x1: f32| {
            [
                [[x0, 0., -40.], [x1, 0., 40.], [x1, 0., -40.]],
                [[x0, 0., -40.], [x0, 0., 40.], [x1, 0., 40.]],
            ]
        };
        let world =
            CollisionWorld::new([floor(-40., at.x + 0.25), floor(at.x + 0.35, 40.)].concat());
        let step = walk_step(&wide, false);
        assert!(supported(&world, Girth::of(&wide), at, step));
        assert!(!supported(&world, Girth::walking(&wide), at, step));
        let population = Population::new(&area);
        let mut motion = Motion::from_population(&area, &population, None);
        let pose = motion.poses.iter_mut().find(|p| p.id == 17).unwrap();
        pose.position = at;
        motion
            .validate_scene(&area, &population, None, &world, Vec3::new(20., 0., 20.))
            .unwrap();
    }
    #[test]
    fn ready_monsters_roam_their_leash_with_pauses_and_settle_home_in_saves() {
        let area = area();
        let world = CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let population = Population::new(&area);
        let player = Vec3::new(20., 0., 20.);
        let home = area.actor(17).unwrap().home;
        let mut motion = Motion::from_population(&area, &population, None);
        let mut roam = Roam::default();
        // Disabled: nothing moves.
        motion.tick_roam(
            &mut roam,
            &area,
            &population,
            &[],
            Default::default(),
            &world,
            &[],
        );
        assert_eq!(motion.pose(17).unwrap().position, home);
        roam.enable([]);
        let (mut walked, mut paused, mut farthest) = (0, 0, 0f32);
        for _ in 0..60 * 120 {
            motion.tick_roam(
                &mut roam,
                &area,
                &population,
                &[],
                Default::default(),
                &world,
                &[],
            );
            let pose = motion.pose(17).unwrap();
            assert_eq!(pose.phase, Phase::Ready);
            assert!(!pose.moved, "a roaming pose stays a canonical ready pose");
            farthest = farthest.max(pose.position.xz().distance(home.xz()));
            if roam.moving(17) {
                walked += 1;
            } else {
                paused += 1;
            }
            motion
                .validate_scene(&area, &population, None, &world, player)
                .unwrap();
        }
        assert!(walked > 600 && paused > 600, "{walked} {paused}");
        assert!(farthest > 2. && farthest <= ROAM_LEASH + 1e-3, "{farthest}");
        // The pace is a walk.
        let before = motion.pose(17).unwrap().walked;
        let mut steps = 0;
        while steps < 60 {
            motion.tick_roam(
                &mut roam,
                &area,
                &population,
                &[],
                Default::default(),
                &world,
                &[],
            );
            if roam.moving(17) {
                steps += 1;
            }
        }
        let pace = motion.pose(17).unwrap().walked - before;
        assert!(pace <= ROAM_SPEED + 0.05, "{pace}");
        // A checkpoint settles it at home; a stationary actor never roams.
        let settled = motion.settled(Some(&area), player);
        assert!(settled.at_home(area.actor(17).unwrap()));
        let mut still = Roam::default();
        still.enable([17]);
        let mut fixed = Motion::from_population(&area, &population, None);
        for _ in 0..1200 {
            fixed.tick_roam(
                &mut still,
                &area,
                &population,
                &[],
                Default::default(),
                &world,
                &[],
            );
        }
        assert_eq!(fixed.pose(17).unwrap().position, home);
        // Engagement begins where it roamed; pursuit then runs from there.
        let roamed = motion.pose(17).unwrap().position;
        let round = Some(Round::for_opponent(Opponent::Area(17), 100));
        motion.resolve(Some(&area), &population, round);
        assert_eq!(motion.pose(17).unwrap().phase, Phase::Engaged);
        assert_eq!(motion.pose(17).unwrap().position, roamed);
        motion.tick_roam(
            &mut roam,
            &area,
            &population,
            &[],
            Default::default(),
            &world,
            &[],
        );
        assert_eq!(motion.pose(17).unwrap().position, roamed);
        assert!(!roam.moving(17));
    }
    fn area() -> Definition {
        Definition::new(
            crate::area::Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 17,
                source_row: 1,
                name: "Fixture".into(),
                home: Vec3::NEG_X * 4.,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap()
    }
    fn navigators(
        world: std::sync::Arc<CollisionWorld>,
        area: &Definition,
    ) -> BTreeMap<u32, Navigator> {
        area.actors()
            .iter()
            .map(|a| (a.id, Navigator::new(world.clone(), a.home, vec![])))
            .collect()
    }
    #[test]
    fn pursuit_detours_returns_without_teleport_and_rebuilt_navigation_matches_exactly() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            [[0., 0., -3.], [0., 3., -3.], [0., 3., 3.]],
            [[0., 0., -3.], [0., 3., 3.], [0., 0., 3.]],
        ]));
        let area = area();
        let mut population = Population::new(&area);
        let mut round = Some(Round::for_opponent(Opponent::Area(17), 100));
        let mut motion = Motion::from_population(&area, &population, round);
        let mut navigation = navigators(world.clone(), &area);
        let player = Vec3::X * 4.;
        let mut detour = false;
        for tick in 0..900 {
            let before = motion.pose(17).unwrap();
            let mut copied = Motion::decode(&motion.encode()).unwrap();
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            if tick % 120 == 0 {
                copied.tick(
                    &area,
                    &population,
                    round,
                    &world,
                    player,
                    &mut navigators(world.clone(), &area),
                );
                assert_eq!(copied, motion);
            }
            let pose = motion.pose(17).unwrap();
            assert!(pose.position.distance(before.position) <= SPEED / 60. + 0.00001);
            motion
                .validate_scene(&area, &population, round, &world, player)
                .unwrap();
            detour |= pose.position.z.abs() > 3.3;
            if pose.position.distance(player) <= STOP + 0.001 {
                break;
            }
        }
        assert!(detour);
        assert!(motion.pose(17).unwrap().position.distance(player) <= STOP + 0.001);
        round.as_mut().unwrap().finish(Outcome::Stopped);
        population.resolve(round);
        motion.resolve(Some(&area), &population, round);
        let player = Vec3::X * 20.;
        let mut waited = false;
        for _ in 0..1000 {
            population.tick_with_motion(&mut round, Some(&area), player, Some(&motion));
            waited |=
                population.remaining(17) == Some(1) && !motion.at_home(area.actor(17).unwrap());
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            motion
                .validate_scene(&area, &population, round, &world, player)
                .unwrap();
            if population.available(17) {
                break;
            }
        }
        assert!(waited);
        assert!(population.available(17));
        assert!(motion.at_home(area.actor(17).unwrap()));
        assert_eq!(motion.pose(17).unwrap().phase, Phase::Ready);
        assert!(motion.pose(17).unwrap().walked > 16.);
    }
    /// A pursuer with only the corner of a wall, or a buttress, between it and
    /// its target comes round: it stood there for ever, near enough and out of
    /// sight.
    #[test]
    fn a_pursuer_comes_round_a_thin_wall_right_at_its_target() {
        let wall = vec![
            [[0., 0., -3.], [0., 3., -3.], [0., 3., 1.]],
            [[0., 0., -3.], [0., 3., 1.], [0., 0., 1.]],
        ];
        // Steeper than anyone stands on, and wider at its foot.
        let (foot, top) = (0.5, 3.);
        let buttress = vec![
            [[-foot, 0., -3.], [0., top, -3.], [0., top, 1.]],
            [[-foot, 0., -3.], [0., top, 1.], [-foot, 0., 1.]],
            [[foot, 0., -3.], [0., top, 1.], [0., top, -3.]],
            [[foot, 0., -3.], [foot, 0., 1.], [0., top, 1.]],
            [[-foot, 0., 1.], [0., top, 1.], [foot, 0., 1.]],
        ];
        for between in [wall, buttress] {
            let mut triangles = vec![
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ];
            triangles.extend(between);
            let world = std::sync::Arc::new(CollisionWorld::new(triangles));
            let area = area();
            let population = Population::new(&area);
            let round = Some(Round::for_opponent(Opponent::Area(17), 100));
            let mut motion = Motion::from_population(&area, &population, round);
            let mut navigation = navigators(world.clone(), &area);
            let player = Vec3::new(0.85, 0., 0.2);
            let at = motion.poses.iter().position(|p| p.id == 17).unwrap();
            motion.poses[at].position = Vec3::new(-0.85, 0., 0.);
            let clear = |p: Vec3| world.segment_hit(p + Vec3::Y, player + Vec3::Y).is_none();
            assert!(!clear(motion.poses[at].position));
            assert!(motion.poses[at].position.distance(player) < STOP);
            for _ in 0..600 {
                motion.tick(&area, &population, round, &world, player, &mut navigation);
            }
            let pose = motion.pose(17).unwrap();
            assert!(clear(pose.position), "{pose:?}");
            assert!(pose.position.distance(player) <= STOP + 0.001, "{pose:?}");
        }
    }
    /// Tester: enemies followed too closely. A pursuer stops at its own
    /// melee reach less 0.4: a big monster farther out than a small one.
    #[test]
    fn a_pursuer_stops_at_a_distance_its_body_size_sets() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let lsb = crate::lsb_mobs::tables().unwrap();
        let sized: Vec<(u32, f32)> = crate::field_spawns::table()
            .unwrap()
            .iter()
            .filter_map(|s| {
                let pool = lsb.pool(lsb.spawn(s.lsb?)?)?.pool;
                crate::monster_size::pool_body(pool).map(|b| (s.id, b))
            })
            .filter(|(_, b)| *b <= 4.)
            .collect();
        let small = sized.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let big = sized.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let stopped = |id: u32| {
            let area = Definition::new(
                area().binding(),
                vec![Actor {
                    id,
                    home: Vec3::NEG_X * 10.,
                    ..area().actor(17).unwrap().clone()
                }],
            )
            .unwrap();
            let population = Population::new(&area);
            let round = Some(Round::for_opponent(Opponent::Area(id), 100));
            let mut motion = Motion::from_population(&area, &population, round);
            let mut navigation = navigators(world.clone(), &area);
            let player = Vec3::X * 2.;
            for _ in 0..600 {
                motion.tick(&area, &population, round, &world, player, &mut navigation);
            }
            motion.pose(id).unwrap().position.distance(player)
        };
        let (near, far) = (stopped(small), stopped(big));
        for (id, at) in [(small, near), (big, far)] {
            let stop = crate::monster_size::stop_distance(id);
            assert!(
                (stop - SPEED / 60. - 0.001..=stop + 0.001).contains(&at),
                "{id:#x} stopped at {at}, its stop is {stop}"
            );
            assert!(at < crate::monster_size::melee_reach(id));
        }
        assert!(far > near + 1., "{near} {far}");
    }
    #[test]
    fn a_record_from_before_body_size_stops_reads_and_upgrades() {
        let area = area();
        let population = Population::new(&area);
        let motion = Motion::from_population(&area, &population, None);
        let current = motion.encode();
        assert_eq!(current[8..16], identity().to_le_bytes());
        let mut old = current;
        old[8..16].copy_from_slice(&v1_identity().to_le_bytes());
        let read = Motion::decode(&old).unwrap();
        assert_eq!(read, motion);
        // Checked as read, the earlier record is canonical in its own bytes;
        // any other write carries the current rules.
        assert_eq!(crate::tactical::as_read(|| read.encode()), old);
        assert_eq!(read.encode(), current);
        assert_eq!(crate::tactical::as_read(|| motion.encode()), current);
        let mut unknown = current;
        unknown[8] ^= 1;
        assert!(Motion::decode(&unknown).is_err());
        assert_ne!(identity(), v1_identity());
    }
    /// Tester report 0.142.0-rc14: in a session a standing pursuer does
    /// not mirror its target. It sets off only at a look, turns late and at
    /// a limited rate, and two monsters do not do so together.
    #[test]
    fn a_standing_pursuer_acts_only_at_its_looks() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let area = area();
        let population = Population::new(&area);
        let round = Some(Round::for_opponent(Opponent::Area(17), 100));
        let mut motion = Motion::from_population(&area, &population, round);
        let mut navigation = navigators(world.clone(), &area);
        let home = area.actor(17).unwrap().home;
        let mut now = 0u64;
        let mut tick = |motion: &mut Motion, player: Vec3| {
            navigation.get_mut(&17).unwrap().clock = Some(now);
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            now += 1;
            since_look(17, now - 1)
        };
        // Beside it: it comes to face the target, never by a jump.
        let near = home + Vec3::X * (STOP + RESUME - 0.05);
        let mut heading = motion.pose(17).unwrap().heading;
        for _ in 0..300 {
            let since = tick(&mut motion, near);
            let next = motion.pose(17).unwrap().heading;
            let turned = (next - heading).abs();
            let turned = turned.min(std::f32::consts::TAU - turned);
            assert!(turned <= TURN_RATE + 1e-4, "jumped {turned}");
            assert!(turned < 1e-6 || since < TURN_TICKS);
            heading = next;
        }
        let bearing = std::f32::consts::FRAC_PI_2;
        assert!((heading.rem_euclid(std::f32::consts::TAU) - bearing).abs() < 1e-3);
        // Out of reach: it sets off at a look, then runs without a break.
        while tick(&mut motion, near) != START_TICKS {}
        let far = home + Vec3::X * 12.;
        let mut waited = 0;
        loop {
            let since = tick(&mut motion, far);
            if motion.pose(17).unwrap().moved {
                assert_eq!(since, 0);
                break;
            }
            waited += 1;
        }
        assert!((14..=40).contains(&waited), "{waited}");
        for _ in 0..30 {
            tick(&mut motion, far);
            assert!(motion.pose(17).unwrap().moved);
        }
        assert_ne!(look_ticks(17), look_ticks(18));
    }
    /// Tester: pursuers followed too perfectly and too closely. A pursuer
    /// now holds while its target stays within its reach, faces it, runs
    /// legs that it re-aims on a cadence (or when the target swings well
    /// off its line), and every step of that survives a save exactly.
    #[test]
    fn pursuit_holds_in_reach_faces_and_reaims_on_a_cadence() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]));
        let area = area();
        let population = Population::new(&area);
        let round = Some(Round::for_opponent(Opponent::Area(17), 100));
        let mut motion = Motion::from_population(&area, &population, round);
        let mut navigation = navigators(world.clone(), &area);
        let home = area.actor(17).unwrap().home;
        // Standing, with the target inside its reach (beyond the stop
        // distance): it does not step, but turns to face the target.
        let near = home + Vec3::new(0., 0., STOP + RESUME - 0.05);
        motion.tick(&area, &population, round, &world, near, &mut navigation);
        let pose = motion.pose(17).unwrap();
        assert_eq!(pose.position, home);
        assert!(!pose.moved);
        assert!(pose.heading.abs() < 1e-5, "{}", pose.heading);
        // Out of reach: it runs, and keeps its leg when the target moves a
        // little off the line, until its next re-aim.
        let mut player = home + Vec3::X * 12.;
        for _ in 0..10 {
            motion.tick(&area, &population, round, &world, player, &mut navigation);
        }
        assert!(motion.pose(17).unwrap().moved);
        let leg = motion.pose(17).unwrap().heading;
        player += Vec3::Z * 2.;
        let mut kept = 0;
        for _ in 0..120 {
            let mut copied = Motion::decode(&motion.encode()).unwrap();
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            copied.tick(
                &area,
                &population,
                round,
                &world,
                player,
                &mut navigators(world.clone(), &area),
            );
            assert_eq!(copied, motion);
            if motion.pose(17).unwrap().heading != leg {
                break;
            }
            kept += 1;
        }
        assert!(kept > 0, "re-aimed at once");
        assert!(
            (kept as f32) < REPATH_METRES / (SPEED / 60.) + 2.,
            "kept its leg {kept} ticks"
        );
        // A target swinging far off the line is re-aimed at at once.
        let leg = motion.pose(17).unwrap().heading;
        let at = motion.pose(17).unwrap().position;
        let side = Vec3::new(leg.cos(), 0., -leg.sin()) * 6.;
        motion.tick(
            &area,
            &population,
            round,
            &world,
            at + side,
            &mut navigation,
        );
        assert!((motion.pose(17).unwrap().heading - leg).abs() > 0.5);
        // It closes to its stop distance, then holds while the target
        // shuffles inside its reach.
        for _ in 0..600 {
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            if !motion.pose(17).unwrap().moved {
                break;
            }
        }
        let held = motion.pose(17).unwrap();
        assert!(held.position.distance(player) <= STOP + 0.01);
        let away = (player - held.position).normalize();
        for shuffle in [0.2, 0.35, 0.1] {
            let shuffled = player + away * shuffle;
            motion.tick(&area, &population, round, &world, shuffled, &mut navigation);
            assert_eq!(motion.pose(17).unwrap().position, held.position);
        }
        // Beyond its reach it moves again.
        motion.tick(
            &area,
            &population,
            round,
            &world,
            player + away * (RESUME + 0.2),
            &mut navigation,
        );
        assert!(motion.pose(17).unwrap().moved);
    }
    #[test]
    fn sloped_home_recovery_uses_a_reachable_grounded_return_threshold() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-30., -1.5, -30.], [30., 1.5, 30.], [30., -1.5, -30.]],
            [[-30., -1.5, -30.], [-30., 1.5, 30.], [30., 1.5, 30.]],
        ]));
        let mut actors = area().actors().to_vec();
        actors[0].home = Vec3::new(-4., -0.2, -4.);
        let area = Definition::new(area().binding(), actors).unwrap();
        let mut population = Population::new(&area);
        let mut round = Some(Round::for_opponent(Opponent::Area(17), 100));
        round.as_mut().unwrap().finish(Outcome::Stopped);
        population.resolve(round);
        let mut motion = Motion::from_population(&area, &population, round);
        motion.poses[0].position = Vec3::new(-4., 0.2, 4.);
        let player = Vec3::new(20., 1., 20.);
        let mut navigation = navigators(world.clone(), &area);
        for _ in 0..400 {
            population.tick_with_motion(&mut round, Some(&area), player, Some(&motion));
            motion.tick(&area, &population, round, &world, player, &mut navigation);
            motion
                .validate_scene(&area, &population, round, &world, player)
                .unwrap();
            if population.available(17) {
                break;
            }
        }
        assert!(
            population.available(17),
            "return stalled at {:?}, distance {}",
            motion.pose(17),
            motion
                .pose(17)
                .unwrap()
                .position
                .distance(area.actor(17).unwrap().home)
        );
        assert!(motion.at_home(area.actor(17).unwrap()));
        assert_eq!(motion.pose(17).unwrap().phase, Phase::Ready);
    }
    /// A pursuer held up by a ledge climbs it; a wall, or a cliff, it does not.
    #[test]
    fn a_held_up_pursuer_climbs_a_ledge_and_no_wall() {
        let ledge = |y: f32, wall: bool| {
            let mut t = vec![
                [[-30., 0., -30.], [2., 0., 30.], [2., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [2., 0., 30.]],
                [[2., y, -30.], [30., y, 30.], [30., y, -30.]],
                [[2., y, -30.], [2., y, 30.], [30., y, 30.]],
                [[2., 0., -30.], [2., y, 30.], [2., y, -30.]],
                [[2., 0., -30.], [2., 0., 30.], [2., y, 30.]],
            ];
            if wall {
                t.push([[2., 0., -30.], [2., 9., 30.], [2., 9., -30.]]);
                t.push([[2., 0., -30.], [2., 0., 30.], [2., 9., 30.]]);
            }
            CollisionWorld::new(t)
        };
        let sheep = Actor {
            radius: 0.8,
            height: 1.6,
            ..area().actor(17).unwrap().clone()
        };
        let climb = |world: &CollisionWorld, y: f32| {
            let from = Vec3::new(1.2, 0., 0.);
            clamber(world, &sheep, from, Vec3::new(8., y, 0.), 1.5, &[])
        };
        let up = climb(&ledge(1.2, false), 1.2).unwrap();
        assert!(up.x > 2. && up.x < 4.3 && (up.y - 1.2).abs() < 0.01, "{up}");
        // Along the wall at most, and in the end nowhere.
        for world in [ledge(1.2, true), ledge(4., false)] {
            let mut from = Vec3::new(1.2, 0., 0.);
            let target = Vec3::new(8., world.ground(Vec2::X * 8., 9.).unwrap().height, 0.);
            let mut steps = 0;
            while let Some(at) = clamber(&world, &sheep, from, target, 1.5, &[]) {
                assert!(at.x < 2., "{at}");
                from = at;
                steps += 1;
                assert!(steps < 5);
            }
        }
    }
    /// A pursuer at the top of a cliff goes over it to a target below; one
    /// at the foot comes up only if it floats.
    #[test]
    fn a_held_up_pursuer_goes_over_a_cliff_and_a_floating_one_up_it() {
        let (top, foot) = (12., 0.);
        let world = CollisionWorld::new([
            [[-30., top, -30.], [2., top, 30.], [2., top, -30.]],
            [[-30., top, -30.], [-30., top, 30.], [2., top, 30.]],
            [[2., foot, -30.], [30., foot, 30.], [30., foot, -30.]],
            [[2., foot, -30.], [2., foot, 30.], [30., foot, 30.]],
            [[2., foot, -30.], [2., top, 30.], [2., top, -30.]],
            [[2., foot, -30.], [2., foot, 30.], [2., top, 30.]],
        ]);
        let tables = crate::lsb_mobs::tables().unwrap();
        let id = |floating: bool| {
            tables
                .spawns
                .iter()
                .find(|s| {
                    tables
                        .pool(s)
                        .is_some_and(|p| p.family == if floating { "bomb" } else { "sheep" })
                })
                .unwrap()
                .id
        };
        let body = |floating| Actor {
            id: id(floating),
            radius: 0.8,
            height: 1.6,
            ..area().actor(17).unwrap().clone()
        };
        let (high, low) = (Vec3::new(1., top, 0.), Vec3::new(4., foot, 0.));
        for floating in [false, true] {
            let a = body(floating);
            assert_eq!(floats(a.id), floating);
            // Down, also to a target far out or right under the edge.
            for x in [2.9, 4., 14.] {
                let at = leap(&world, &a, high, Vec3::new(x, foot, 0.), &[]).unwrap();
                assert!(at.x > 2.2 && (at.y - foot).abs() < 0.01, "{at}");
            }
            let up = leap(&world, &a, low, high, &[]);
            assert_eq!(up.is_some(), floating);
            assert!(up.is_none_or(|at| at.x < 1.8 && (at.y - top).abs() < 0.01));
        }
        // Not into a pit deeper than the target stands.
        let a = body(false);
        assert_eq!(leap(&world, &a, high, Vec3::new(8., 6., 0.), &[]), None);
    }
    /// What hangs above a short monster's head does not take its footing,
    /// standing or walking; what it does not fit under still does.
    #[test]
    fn a_short_body_stands_under_what_clears_its_head() {
        let roof = |y: f32| {
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                [[-30., y, -30.], [30., y, -30.], [30., y, 30.]],
                [[-30., y, -30.], [30., y, 30.], [-30., y, 30.]],
            ])
        };
        let short = Actor {
            radius: 0.3,
            height: 1.,
            ..area().actor(17).unwrap().clone()
        };
        let step = walk_step(&short, false);
        let (from, to) = (Vec3::ZERO, Vec3::X * 0.1);
        assert!(supported(&roof(1.1), Girth::of(&short), from, step));
        assert!(swept_clear(&roof(1.1), Girth::of(&short), from, to, step));
        assert!(!supported(&roof(0.9), Girth::of(&short), from, step));
        assert!(!swept_clear(&roof(0.9), Girth::of(&short), from, to, step));
    }
    #[test]
    fn motion_codec_context_and_terrain_reject_forged_noncanonical_records() {
        let area = area();
        let population = Population::new(&area);
        let motion = Motion::from_population(&area, &population, None);
        let world = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        motion
            .validate_scene(&area, &population, None, &world, Vec3::X * 8.)
            .unwrap();
        assert!(motion.validate(0, &population, None).is_err());
        // The player may stand in a monster.
        motion
            .validate_scene(
                &area,
                &population,
                None,
                &world,
                area.actor(17).unwrap().home,
            )
            .unwrap();
        let bytes = motion.encode();
        assert_eq!(Motion::decode(&bytes).unwrap(), motion);
        for offset in [0, 6, 8, 22, 23, 44, 48, 59] {
            let mut bad = bytes;
            bad[offset] ^= 128;
            assert!(Motion::decode(&bad).is_err(), "offset {offset}");
        }
        for bad_pose in [
            Pose {
                id: 145,
                ..motion.poses[0]
            },
            Pose {
                phase: Phase::Engaged,
                ..motion.poses[0]
            },
            Pose {
                position: Vec3::Y,
                ..motion.poses[0]
            },
            Pose {
                position: Vec3::X * 30.,
                ..motion.poses[0]
            },
            Pose {
                moved: true,
                ..motion.poses[0]
            },
        ] {
            let mut bad = motion;
            bad.poses[0] = bad_pose;
            assert!(bad
                .validate_scene(&area, &population, None, &world, Vec3::X * 8.)
                .is_err());
        }
        assert!(Motion::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        let mut future = bytes;
        future[8] ^= 1;
        assert!(Motion::decode(&future).is_err());
    }
}
