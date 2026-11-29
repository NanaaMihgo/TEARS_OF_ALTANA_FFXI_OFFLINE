//! Independent ordinary actor-color drives used by Fire's scheduler2A.
//! These drives write packed bytes, not gameplay or particle opacity. Their
//! mode0/destructor-write0 contract comes from the clean Fire specification.
use super::holds::{ActorHandle, Owner};
use std::collections::{BTreeMap, BTreeSet};
pub mod checkpoint;

const MAX_ACTORS: usize = 1024;
const MAX_LOCKS: usize = 64;

#[derive(Clone, Debug)]
struct Actor {
    color: u32,
    /// None means the caller cannot establish the actor's lock context.
    locks: Option<BTreeSet<Owner>>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drive {
    origin: Owner,
    initial_color: u32,
    target_color: u32,
    initial_time: f32,
    remaining: f32,
    blocked: bool,
}

/// Only the proved ordinary mode0 is managed here. Other color modes remain
/// independent consumers; they must not be erased by replacing a Fire drive.
#[derive(Default)]
pub struct Book {
    actors: BTreeMap<ActorHandle, Actor>,
    drives: BTreeMap<ActorHandle, Drive>,
}
impl Book {
    pub fn actor_handles(&self) -> impl Iterator<Item = ActorHandle> + '_ {
        self.actors.keys().copied()
    }
    /// Rebind every retained actor to a freshly allocated local presentation
    /// life. Entity IDs and all colors, locks, owners and drive clocks remain
    /// unchanged. No mutation occurs unless the complete map is valid.
    pub fn rebind_actors(
        &mut self,
        mapping: &BTreeMap<ActorHandle, ActorHandle>,
    ) -> Result<(), &'static str> {
        if mapping.len() != self.actors.len()
            || self.actors.keys().any(|actor| !mapping.contains_key(actor))
        {
            return Err("incomplete color actor remap");
        }
        let mut destinations = BTreeSet::new();
        for (&old, &new) in mapping {
            if !self.actors.contains_key(&old)
                || old.entity != new.entity
                || new.generation == 0
                || old.generation == new.generation
                || !destinations.insert(new)
            {
                return Err("invalid or colliding color actor remap");
            }
        }
        if self.drives.keys().any(|actor| !mapping.contains_key(actor)) {
            return Err("color drive has no remapped actor");
        }
        let actors = std::mem::take(&mut self.actors)
            .into_iter()
            .map(|(old, value)| (mapping[&old], value))
            .collect();
        let drives = std::mem::take(&mut self.drives)
            .into_iter()
            .map(|(old, value)| (mapping[&old], value))
            .collect();
        self.actors = actors;
        self.drives = drives;
        Ok(())
    }
    /// Register one actual actor life with its published ordinary packed color.
    /// Re-registering a live handle never silently overwrites a running drive.
    pub fn register(&mut self, actor: ActorHandle, color: u32) -> Result<(), &'static str> {
        if actor.generation == 0 || self.actors.contains_key(&actor) {
            return Err("invalid or duplicate color actor life");
        }
        if self.actors.len() >= MAX_ACTORS {
            return Err("color actor bound exceeded");
        }
        self.actors.insert(actor, Actor { color, locks: None });
        Ok(())
    }

    /// Supply the known incompatible color-lock origins at constructor time.
    /// A same-origin lock does not block its own drive. Unknown is not clear.
    pub fn set_locks(
        &mut self,
        actor: ActorHandle,
        locks: Option<&[Owner]>,
    ) -> Result<(), &'static str> {
        if locks.is_some_and(|v| v.len() > MAX_LOCKS || v.iter().any(|o| o.instance == 0)) {
            return Err("invalid color lock census");
        }
        self.actors
            .get_mut(&actor)
            .ok_or("unknown color actor")?
            .locks = locks.map(|v| v.iter().copied().collect());
        Ok(())
    }

    /// Create the independent drive; construction itself never writes color.
    /// A prior Fire mode0 drive has no destructor write, so replacement captures
    /// its current published bytes. The blocked decision is retained at birth.
    pub fn begin(
        &mut self,
        origin: Owner,
        actor: ActorHandle,
        target_color: u32,
        authored_duration: i16,
        duration_multiplier: f32,
    ) -> Result<(), &'static str> {
        if origin.instance == 0
            || !duration_multiplier.is_finite()
            || !(0. ..=16.).contains(&duration_multiplier)
        {
            return Err("invalid color task origin or duration multiplier");
        }
        let state = self.actors.get(&actor).ok_or("unknown color actor")?;
        let locks = state.locks.as_ref().ok_or("unknown color lock context")?;
        let blocked = locks.iter().any(|lock| *lock != origin);
        let duration = (f32::from(authored_duration) * duration_multiplier).trunc();
        self.drives.insert(
            actor,
            Drive {
                origin,
                initial_color: state.color,
                target_color,
                initial_time: duration,
                remaining: duration,
                blocked,
            },
        );
        Ok(())
    }

    pub fn color(&self, actor: ActorHandle) -> Option<u32> {
        self.actors.get(&actor).map(|a| a.color)
    }

    pub fn active(&self, actor: ActorHandle) -> bool {
        self.drives.contains_key(&actor)
    }

    /// One eligible actor-task service. Zero delta is a paused redraw and does
    /// no work, including for a zero-duration or blocked newly created drive.
    /// Main-scheduler completion does not retire these independent tasks.
    pub fn advance(&mut self, delta: f32) -> Result<(), &'static str> {
        if !delta.is_finite() || delta < 0. {
            return Err("invalid actor color update delta");
        }
        if delta == 0. {
            return Ok(());
        }
        self.drives.retain(|actor, drive| {
            if drive.blocked {
                return false;
            }
            drive.remaining -= delta;
            let fraction = if drive.remaining > 0. {
                1. - drive.remaining / drive.initial_time
            } else {
                1.
            };
            if let Some(state) = self.actors.get_mut(actor) {
                state.color = interpolate(drive.initial_color, drive.target_color, fraction);
            }
            drive.remaining > 0.
        });
        Ok(())
    }

    /// Explicit cancellation of this action's drives leaves their last written
    /// colors. Fire's destructor-write0 does not invent a neutral reset.
    pub fn cancel_instance(&mut self, instance: u64) {
        self.drives
            .retain(|_, drive| drive.origin.instance != instance);
    }

    /// Retirement is generation-bound. A new actor with a reused entity ID
    /// cannot inherit the old actor's color, drive or lock set.
    pub fn retire_actor(&mut self, actor: ActorHandle) {
        self.drives.remove(&actor);
        self.actors.remove(&actor);
    }
}

fn interpolate(from: u32, to: u32, fraction: f32) -> u32 {
    let mut result = 0;
    for shift in [0, 8, 16, 24] {
        let a = ((from >> shift) & 255) as f32;
        let b = ((to >> shift) & 255) as f32;
        result |= ((a + (b - a) * fraction).trunc().clamp(0., 255.) as u32) << shift;
    }
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn actor_rebind_is_atomic_and_preserves_active_drive() {
        let mut book = ready();
        let second = ActorHandle {
            generation: 2,
            ..ACTOR
        };
        book.register(second, 0x8080_8080).unwrap();
        book.set_locks(second, Some(&[])).unwrap();
        book.begin(OWNER, ACTOR, 0x8000_80ff, 30, 1.).unwrap();
        book.advance(7.).unwrap();
        let before = checkpoint::encode(&book).unwrap();
        let a = ActorHandle {
            generation: 10,
            ..ACTOR
        };
        let b = ActorHandle {
            generation: 11,
            ..ACTOR
        };
        assert!(book
            .rebind_actors(&[(ACTOR, a)].into_iter().collect())
            .is_err());
        assert!(book
            .rebind_actors(&[(ACTOR, a), (second, a)].into_iter().collect())
            .is_err());
        assert!(book
            .rebind_actors(&[(ACTOR, ACTOR), (second, b)].into_iter().collect())
            .is_err());
        assert_eq!(checkpoint::encode(&book).unwrap(), before);
        let old_color = book.color(ACTOR);
        book.rebind_actors(&[(ACTOR, a), (second, b)].into_iter().collect())
            .unwrap();
        assert_eq!(book.color(ACTOR), None);
        assert_eq!(book.color(a), old_color);
        assert!(book.active(a));
        book.advance(1.).unwrap();
        assert_ne!(book.color(a), old_color);
    }
    use super::*;
    const ACTOR: ActorHandle = ActorHandle {
        entity: 77,
        generation: 1,
    };
    const OWNER: Owner = Owner {
        instance: 7,
        task: 0,
    };
    fn ready() -> Book {
        let mut book = Book::default();
        book.register(ACTOR, 0x8080_8080).unwrap();
        book.set_locks(ACTOR, Some(&[])).unwrap();
        book
    }

    #[test]
    fn fire_color_uses_packed_truncated_bytes_and_independent_update_lifetime() {
        let mut book = ready();
        book.begin(OWNER, ACTOR, 0x8000_80ff, 30, 1.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8080_8080));
        book.advance(0.).unwrap();
        assert!(book.active(ACTOR));
        for _ in 0..15 {
            book.advance(1.).unwrap();
        }
        assert_eq!(book.color(ACTOR), Some(0x8040_80bf));
        for _ in 0..15 {
            book.advance(1.).unwrap();
        }
        assert_eq!(book.color(ACTOR), Some(0x8000_80ff));
        assert!(!book.active(ACTOR));
        book.begin(OWNER, ACTOR, 0x8080_8080, 30, 1.).unwrap();
        book.advance(15.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8040_80bf));
        book.advance(15.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8080_8080));
    }

    #[test]
    fn fire_color_replacement_cancellation_and_locks_do_not_fabricate_resets() {
        let mut book = ready();
        book.begin(OWNER, ACTOR, 0x8000_80ff, 30, 1.).unwrap();
        book.advance(15.).unwrap();
        book.begin(OWNER, ACTOR, 0x8080_8080, 2, 1.).unwrap();
        book.advance(1.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8060_809f));
        book.cancel_instance(OWNER.instance);
        book.advance(100.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8060_809f));
        book.set_locks(ACTOR, Some(&[OWNER])).unwrap();
        book.begin(OWNER, ACTOR, 0x8000_80ff, 30, 1.).unwrap();
        let other = Owner { task: 1, ..OWNER };
        book.set_locks(ACTOR, Some(&[other])).unwrap();
        book.begin(OWNER, ACTOR, 0x8080_8080, 30, 1.).unwrap();
        // Blocking is decided at birth, even if the foreign lock then leaves.
        book.set_locks(ACTOR, Some(&[])).unwrap();
        book.advance(1.).unwrap();
        assert!(!book.active(ACTOR));
        assert_eq!(book.color(ACTOR), Some(0x8060_809f));
    }

    #[test]
    fn fire_color_requires_known_context_and_exact_actor_life() {
        let mut book = ready();
        book.begin(OWNER, ACTOR, 0x8000_80ff, 30, 1.).unwrap();
        book.set_locks(ACTOR, None).unwrap();
        assert!(book.begin(OWNER, ACTOR, 0, 1, 1.).is_err());
        assert!(book.advance(f32::NAN).is_err());
        assert_eq!(book.color(ACTOR), Some(0x8080_8080));
        book.advance(15.).unwrap();
        assert_eq!(book.color(ACTOR), Some(0x8040_80bf));
        let replacement = ActorHandle {
            generation: 2,
            ..ACTOR
        };
        book.register(replacement, 0x8080_8080).unwrap();
        book.retire_actor(ACTOR);
        assert!(!book.active(ACTOR));
        assert_eq!(book.color(ACTOR), None);
        assert_eq!(book.color(replacement), Some(0x8080_8080));
        assert!(book.begin(OWNER, ACTOR, 0, 1, 1.).is_err());
    }

    #[test]
    fn fire_color_zero_negative_and_scaled_duration_write_on_first_service() {
        for (duration, multiplier) in [(0, 1.), (-5, 1.), (1, 0.5)] {
            let mut book = ready();
            book.begin(OWNER, ACTOR, 0x8000_80ff, duration, multiplier)
                .unwrap();
            assert_eq!(book.color(ACTOR), Some(0x8080_8080));
            book.advance(0.).unwrap();
            assert_eq!(book.color(ACTOR), Some(0x8080_8080));
            book.advance(1.).unwrap();
            assert_eq!(book.color(ACTOR), Some(0x8000_80ff));
            assert!(!book.active(ACTOR));
        }
    }
}
