//! Scheduler07/08 actor-local holds. They are owned timer children, separate
//! from state-busy/watchdog ownership and from actor-owned body controllers.
use super::*;
#[derive(Clone, Debug)]
pub(super) struct Hold {
    actor: Endpoint,
    remaining: f32,
}
impl Hold {
    pub(super) fn new(actor: Endpoint, duration: i16, scale: f32) -> Result<Self, String> {
        Ok(Self {
            actor,
            remaining: crate::action_effects::holds::duration(duration, scale)?,
        })
    }
    pub(super) fn advance(&mut self, delta: f32) {
        self.remaining -= delta;
    }
    pub(super) fn alive(&self) -> bool {
        self.remaining >= 0.
    }
}
impl Runtime {
    /// The host resolves actual actor/proxy identities. Missing endpoints do
    /// not acquire a hold. Removing a generation destroys its contributions
    /// without touching a replacement actor that reused the entity number.
    pub fn control_endpoints(
        &mut self,
        endpoints: impl IntoIterator<Item = (u32, Endpoint)>,
    ) -> Result<(), String> {
        let mut next = BTreeMap::new();
        for (id, actual) in endpoints {
            if id == 0
                || actual.entity == 0
                || actual.generation == 0
                || next.insert(id, actual).is_some()
            {
                return Err("Invalid actual control endpoint census".into());
            }
        }
        let live = next
            .values()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        for task in &mut self.tasks {
            task.controls.retain(|hold| live.contains(&hold.actor));
        }
        self.control_endpoints = next;
        Ok(())
    }
    /// Only this named manager's local-control contributions. Consumers add
    /// separate59/other-owner counts; this never overwrites a busy watchdog.
    pub fn control_count(&self, actor: Endpoint) -> u32 {
        self.tasks
            .iter()
            .flat_map(|task| &task.controls)
            .filter(|hold| hold.actor == actor)
            .count() as u32
    }
    pub fn suspend(
        &mut self,
        resource: &Resource,
        source: Endpoint,
        target: Endpoint,
        suspended: bool,
    ) {
        for task in &mut self.tasks {
            if task.program.resource == *resource && task.source == source && task.target == target
            {
                task.suspended = suspended;
            }
        }
    }
}
