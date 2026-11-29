//! Task-owned presentation holds. These counters never mutate gameplay or
//! stop world movement/animation clocks. Actor generations prevent late release
//! against a new actor that reused an entity id.
use std::collections::{BTreeMap, BTreeSet};
pub const WATCHDOG: f32 = 1800.;
const MAX_HOLDS: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorHandle {
    pub entity: u32,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Owner {
    pub instance: u64,
    pub task: u16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Begin {
        actor: ActorHandle,
        remaining: f32,
    },
    ///59 acquires busy plus a separate actor-local reaction control hold.
    BeginControl {
        actor: ActorHandle,
        remaining: f32,
    },
    Suspend,
    Resume,
    Destroy,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: u32,
    pub owner: u16,
    pub kind: Kind,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub count: u32,
    pub control_count: u32,
    pub watchdog: f32,
}
#[derive(Clone, Debug)]
struct Hold {
    owner: Owner,
    actor: ActorHandle,
    remaining: f32,
    control: bool,
}
#[derive(Default)]
pub struct Book {
    actors: BTreeMap<ActorHandle, State>,
    instances: BTreeSet<u64>,
    suspended: BTreeMap<Owner, u16>,
    destroyed: BTreeSet<Owner>,
    tasks: Vec<Hold>,
}
pub fn duration(authored: i16, speed: f32) -> Result<f32, String> {
    if !speed.is_finite() || !(0. ..=16.).contains(&speed) {
        return Err("invalid scheduler hold speed".into());
    }
    Ok((f32::from(authored) * speed).trunc())
}
impl Book {
    pub fn register_instance(&mut self, instance: u64) {
        self.instances.insert(instance);
    }
    pub fn reconcile_actors(&mut self, actors: impl IntoIterator<Item = ActorHandle>) {
        let actors = actors.into_iter().collect::<BTreeSet<_>>();
        self.tasks.retain(|t| actors.contains(&t.actor));
        self.actors.retain(|actor, _| actors.contains(actor));
        for actor in actors {
            self.actors.entry(actor).or_default();
        }
    }
    pub fn state(&self, actor: ActorHandle) -> State {
        self.actors.get(&actor).copied().unwrap_or_default()
    }
    pub fn ready(&self, actor: ActorHandle, forced: bool) -> bool {
        forced || self.state(actor).count == 0
    }
    pub fn begin(&mut self, owner: Owner, actor: ActorHandle, remaining: f32) -> bool {
        self.begin_kind(owner, actor, remaining, false)
    }
    pub fn begin_control(&mut self, owner: Owner, actor: ActorHandle, remaining: f32) -> bool {
        self.begin_kind(owner, actor, remaining, true)
    }
    fn begin_kind(
        &mut self,
        owner: Owner,
        actor: ActorHandle,
        remaining: f32,
        control: bool,
    ) -> bool {
        if !self.instances.contains(&owner.instance)
            || self.destroyed.contains(&owner)
            || !remaining.is_finite()
            || self.tasks.len() >= MAX_HOLDS
        {
            return false;
        }
        let Some(state) = self.actors.get_mut(&actor) else {
            return false;
        };
        state.count = state.count.saturating_add(1);
        if control {
            state.control_count = state.control_count.saturating_add(1);
        }
        state.watchdog = WATCHDOG;
        self.tasks.push(Hold {
            owner,
            actor,
            remaining,
            control,
        });
        true
    }
    pub fn suspend(&mut self, owner: Owner) {
        if self.instances.contains(&owner.instance) && !self.destroyed.contains(&owner) {
            let n = self.suspended.entry(owner).or_default();
            *n = n.saturating_add(1);
        }
    }
    pub fn resume(&mut self, owner: Owner) {
        if let Some(n) = self.suspended.get_mut(&owner) {
            *n = n.saturating_sub(1);
        }
    }
    fn release(&mut self, actor: ActorHandle, control: bool) {
        if let Some(state) = self.actors.get_mut(&actor) {
            state.count = state.count.saturating_sub(1);
            if control {
                state.control_count = state.control_count.saturating_sub(1);
            }
            state.watchdog = WATCHDOG;
        }
    }
    pub fn destroy_owner(&mut self, owner: Owner) {
        if !self.instances.contains(&owner.instance) || !self.destroyed.insert(owner) {
            return;
        }
        let mut i = 0;
        while i < self.tasks.len() {
            if self.tasks[i].owner == owner {
                let task = self.tasks.remove(i);
                self.release(task.actor, task.control);
            } else {
                i += 1;
            }
        }
        self.suspended.remove(&owner);
    }
    pub fn forget_instance(&mut self, instance: u64) {
        let owners = self
            .tasks
            .iter()
            .filter(|t| t.owner.instance == instance)
            .map(|t| t.owner)
            .collect::<BTreeSet<_>>();
        for owner in owners {
            self.destroy_owner(owner);
        }
        self.instances.remove(&instance);
        self.suspended.retain(|o, _| o.instance != instance);
        self.destroyed.retain(|o| o.instance != instance);
    }
    /// Explicit update-count semantics: creation increments before any update.
    /// dt0 preserves nonnegative lifetimes. A host may perform the first
    /// positive update in the birth pass; no artificial D+1 is stored.
    pub fn advance(&mut self, dt: f32) -> Result<(), String> {
        if !dt.is_finite() || dt < 0. {
            return Err("invalid actor hold delta".into());
        }
        for state in self.actors.values_mut() {
            if state.count != 0 && state.watchdog != 0. {
                state.watchdog -= dt;
                if state.watchdog < 1. {
                    state.count = 0;
                    state.watchdog = 0.;
                }
            }
        }
        let mut i = 0;
        while i < self.tasks.len() {
            let task = &mut self.tasks[i];
            if self.suspended.get(&task.owner).copied().unwrap_or(0) == 0 {
                task.remaining -= dt;
            }
            if task.remaining < 0. {
                let actor = task.actor;
                let control = task.control;
                self.tasks.remove(i);
                self.release(actor, control);
            } else {
                i += 1;
            }
        }
        Ok(())
    }
    pub fn apply(&mut self, instance: u64, event: Event) {
        let owner = Owner {
            instance,
            task: event.owner,
        };
        match event.kind {
            Kind::Begin { actor, remaining } => {
                self.begin(owner, actor, remaining);
            }
            Kind::BeginControl { actor, remaining } => {
                self.begin_control(owner, actor, remaining);
            }
            Kind::Suspend => self.suspend(owner),
            Kind::Resume => self.resume(owner),
            Kind::Destroy => self.destroy_owner(owner),
        }
    }
    pub fn live_tasks(&self) -> usize {
        self.tasks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Book, ActorHandle, Owner) {
        let actor = ActorHandle {
            entity: 1,
            generation: 7,
        };
        let owner = Owner {
            instance: 1,
            task: 0,
        };
        let mut book = Book::default();
        book.register_instance(1);
        book.reconcile_actors([actor]);
        (book, actor, owner)
    }
    #[test]
    fn owned_action_holds59_keeps_control_separate_overlap_cancel_watchdog_and_generation() {
        let (mut b, a, o) = setup();
        let other = Owner { task: 1, ..o };
        assert!(b.begin(o, a, 20.));
        assert_eq!((b.state(a).count, b.state(a).control_count), (1, 0));
        assert!(b.begin_control(other, a, 2.));
        assert_eq!((b.state(a).count, b.state(a).control_count), (2, 1));
        b.advance(2.).unwrap();
        assert_eq!(b.state(a).control_count, 1, "strict zero remains alive");
        b.advance(0.).unwrap();
        assert_eq!(
            b.state(a).control_count,
            1,
            "pause cannot release or reacquire"
        );
        b.advance(1.).unwrap();
        assert_eq!((b.state(a).count, b.state(a).control_count), (1, 0));
        let third = Owner { task: 2, ..o };
        b.begin_control(third, a, 5000.);
        b.suspend(third);
        b.advance(WATCHDOG).unwrap();
        assert_eq!(
            b.state(a).count,
            0,
            "busy watchdog does not release actor-local59 ownership"
        );
        assert_eq!(b.state(a).control_count, 1);
        b.destroy_owner(third);
        b.destroy_owner(third);
        assert_eq!(b.state(a).control_count, 0, "destructor releases once");
        let newer = ActorHandle {
            generation: a.generation + 1,
            ..a
        };
        b.reconcile_actors([newer]);
        let fourth = Owner { task: 3, ..o };
        b.begin_control(fourth, newer, 50.);
        b.destroy_owner(other);
        assert_eq!(
            b.state(newer).control_count,
            1,
            "old actor task cannot release reused entity"
        );
        b.forget_instance(o.instance);
        assert_eq!(b.state(newer).control_count, 0);
    }
    #[test]
    fn owned_action_holds_strict_negative_duration_speed_and_pause() {
        let (mut b, a, o) = setup();
        assert!(b.begin(o, a, duration(2, 1.).unwrap()));
        assert_eq!(b.state(a).count, 1);
        b.advance(1.).unwrap();
        b.advance(1.).unwrap();
        assert_eq!(b.state(a).count, 1);
        b.advance(0.).unwrap();
        assert_eq!(b.state(a).count, 1);
        b.advance(1.).unwrap();
        assert_eq!(b.state(a).count, 0);
        assert!(b.begin(o, a, duration(0, 1.).unwrap()));
        b.advance(0.).unwrap();
        assert_eq!(b.state(a).count, 1);
        b.advance(0.01).unwrap();
        assert_eq!(b.state(a).count, 0);
        assert_eq!(duration(3, 1.5).unwrap(), 4.);
        assert!(b.begin(o, a, duration(3, 1.5).unwrap()));
        b.advance(4.).unwrap();
        assert_eq!(b.state(a).count, 1);
        b.advance(1.).unwrap();
        assert_eq!(b.state(a).count, 0);
    }
    #[test]
    fn owned_action_holds_owner_overlap_cancel_and_generation_reuse() {
        let (mut b, a, o) = setup();
        let other = Owner {
            instance: 1,
            task: 1,
        };
        b.begin(o, a, 20.);
        b.begin(other, a, 20.);
        assert_eq!(b.state(a).count, 2);
        b.destroy_owner(o);
        assert_eq!(b.state(a).count, 1);
        b.destroy_owner(o);
        assert_eq!(b.state(a).count, 1);
        let newer = ActorHandle { generation: 8, ..a };
        b.reconcile_actors([newer]);
        b.begin(other, newer, 20.);
        assert_eq!(b.state(newer).count, 1);
        assert!(!b.begin(other, a, 20.));
        b.destroy_owner(o);
        assert_eq!(b.state(newer).count, 1);
        b.destroy_owner(other);
        assert_eq!(b.state(newer).count, 0);
        assert!(!b.begin(o, newer, 20.), "retired owner cannot return");
        b.forget_instance(1);
        assert!(!b.begin(
            Owner {
                instance: 1,
                task: 2
            },
            newer,
            20.
        ));
    }
    #[test]
    fn owned_action_holds_nested_suspension_and_watchdog_do_not_retire_tasks() {
        let (mut b, a, o) = setup();
        b.begin(o, a, 5000.);
        b.suspend(o);
        b.suspend(o);
        b.advance(1800.).unwrap();
        assert_eq!(b.state(a).count, 0);
        assert_eq!(b.live_tasks(), 1);
        b.resume(o);
        b.advance(4000.).unwrap();
        assert_eq!(b.live_tasks(), 1);
        b.resume(o);
        b.advance(5001.).unwrap();
        assert_eq!(b.live_tasks(), 0);
        assert_eq!(b.state(a).count, 0);
        assert_eq!(b.state(a).watchdog, WATCHDOG);
    }
    #[test]
    fn owned_action_holds_readiness_does_not_pause_a_presentation_clock() {
        let (mut b, a, o) = setup();
        b.begin(o, a, 2.);
        let mut pose_clock = 0.;
        for _ in 0..2 {
            assert!(!b.ready(a, false));
            assert!(b.ready(a, true));
            pose_clock += 1.;
            b.advance(1.).unwrap();
        }
        assert_eq!(pose_clock, 2.);
        assert!(!b.ready(a, false));
        b.advance(1.).unwrap();
        assert!(b.ready(a, false));
    }
}
