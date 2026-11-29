//! Bounded presentation-only attachment proxy model; not used by live rendering.
use super::holds::{ActorHandle, Owner};
use glam::{Quat, Vec3};
use std::collections::BTreeMap;

const MAX_PROXIES: usize = 1024;
const MAX_CLONES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    pub actor: ActorHandle,
    pub root: Vec3,
    pub orientation: Quat,
    pub scale: Vec3,
    /// Actual world-space semantic attachment points, not skeleton bones.
    pub points: [Vec3; 48],
}
impl Snapshot {
    fn valid(&self) -> bool {
        self.actor.generation != 0
            && self.root.is_finite()
            && self.orientation.is_finite()
            && self.scale.is_finite()
            && self.points.iter().all(|p| p.is_finite())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Actor(ActorHandle),
    Proxy(u64),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Frozen,
    FollowTranslation,
}
/// Endpoints detached by one actual actor lifetime retiring. The consumer
/// applies each user's normal detach behavior; this is not a command to stop
/// every particle or sibling scheduler in the surrounding action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detached {
    pub owners: Vec<Owner>,
    pub clones: Vec<u64>,
    pub proxies: Vec<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Proxy {
    snapshot: Snapshot,
    mode: Mode,
}
#[derive(Clone, Copy, Debug)]
struct CloneBinding {
    creator: Owner,
    /// Dedicated attachment-rebind affinity, distinct from emitter ownership.
    /// The inspected ordinary02 path leaves this absent.
    affinity: Option<Owner>,
    provider: Provider,
}
#[derive(Default)]
pub struct Book {
    owners: BTreeMap<Owner, Provider>,
    clones: BTreeMap<u64, CloneBinding>,
    proxies: BTreeMap<u64, Proxy>,
}
impl Book {
    pub fn bind(&mut self, owner: Owner, actor: ActorHandle) -> Result<(), &'static str> {
        self.bind_existing(owner, Provider::Actor(actor))
    }
    /// A newly launched child may inherit an existing raw attachment.
    pub fn bind_existing(&mut self, owner: Owner, provider: Provider) -> Result<(), &'static str> {
        let valid = match provider {
            Provider::Actor(actor) => actor.generation != 0,
            Provider::Proxy(id) => self.proxies.contains_key(&id),
        };
        if !valid || self.owners.contains_key(&owner) || self.owners.len() >= MAX_PROXIES {
            return Err("invalid or duplicate proxy owner");
        }
        self.owners.insert(owner, provider);
        Ok(())
    }
    /// Ordinary02 inherits the current endpoint but has no rebind affinity.
    pub fn add_clone(&mut self, owner: Owner, clone: u64) -> Result<(), &'static str> {
        self.add_clone_with_affinity(owner, clone, None)
    }
    /// Only an independently established producer may supply affinity. Creator
    /// identity alone is not evidence for that separate native field.
    pub fn add_clone_with_affinity(
        &mut self,
        owner: Owner,
        clone: u64,
        affinity: Option<Owner>,
    ) -> Result<(), &'static str> {
        let provider = *self.owners.get(&owner).ok_or("unknown proxy owner")?;
        if clone == 0
            || self.clones.contains_key(&clone)
            || self.clones.len() >= MAX_CLONES
            || affinity.is_some_and(|a| a.instance == 0)
        {
            return Err("invalid or duplicate generator clone");
        }
        self.clones.insert(
            clone,
            CloneBinding {
                creator: owner,
                affinity,
                provider,
            },
        );
        Ok(())
    }
    pub fn provider(&self, owner: Owner) -> Option<Provider> {
        self.owners.get(&owner).copied()
    }
    pub fn clone_provider(&self, clone: u64) -> Option<Provider> {
        self.clones.get(&clone).map(|v| v.provider)
    }
    pub fn snapshot(&self, proxy: u64) -> Option<Snapshot> {
        self.proxies.get(&proxy).map(|p| p.snapshot)
    }
    pub fn remove_clone(&mut self, clone: u64) {
        self.clones.remove(&clone);
    }
    /// Ordinary actor destruction invokes the proxy's endpoint-detach callback,
    /// destroying that proxy before any further root-follow query. Drain only
    /// users bound to this exact actor life, including users of its proxies.
    pub fn retire_actor(&mut self, actor: ActorHandle) -> Detached {
        let proxies = self
            .proxies
            .iter()
            .filter_map(|(id, proxy)| (proxy.snapshot.actor == actor).then_some(*id))
            .collect::<Vec<_>>();
        let affected = |provider: Provider| match provider {
            Provider::Actor(life) => life == actor,
            Provider::Proxy(id) => proxies.binary_search(&id).is_ok(),
        };
        let owners = self
            .owners
            .iter()
            .filter_map(|(owner, provider)| affected(*provider).then_some(*owner))
            .collect::<Vec<_>>();
        let clones = self
            .clones
            .iter()
            .filter_map(|(id, binding)| affected(binding.provider).then_some(*id))
            .collect::<Vec<_>>();
        for owner in &owners {
            self.owners.remove(owner);
        }
        for clone in &clones {
            self.clones.remove(clone);
        }
        for id in &proxies {
            self.proxies.remove(id);
        }
        Detached {
            owners,
            clones,
            proxies,
        }
    }
    /// Normal scheduler completion releases its endpoint without killing the
    /// independently retained generators it created.
    pub fn unbind(&mut self, owner: Owner) -> Result<(), &'static str> {
        self.owners.remove(&owner).ok_or("unknown proxy owner")?;
        Ok(())
    }
    /// Do not retire a proxy while any scheduler or generator still uses it.
    pub fn retire_proxy(&mut self, id: u64) -> Result<(), &'static str> {
        let provider = Provider::Proxy(id);
        if self.owners.values().any(|p| *p == provider)
            || self
                .clones
                .values()
                .any(|binding| binding.provider == provider)
        {
            return Err("proxy still referenced");
        }
        self.proxies.remove(&id).ok_or("unknown proxy")?;
        Ok(())
    }
    /// Capture at the supplied dispatch time; absent pose/life makes no change.
    pub fn capture(
        &mut self,
        owner: Owner,
        id: u64,
        snapshot: Option<Snapshot>,
        mode: Mode,
    ) -> Result<(), &'static str> {
        let old = *self.owners.get(&owner).ok_or("unknown proxy owner")?;
        let snapshot = snapshot.ok_or("semantic actor pose unavailable")?;
        let actual = match old {
            Provider::Actor(actor) => actor,
            Provider::Proxy(id) => {
                self.proxies
                    .get(&id)
                    .ok_or("missing prior proxy")?
                    .snapshot
                    .actor
            }
        };
        if !snapshot.valid()
            || snapshot.actor != actual
            || id == 0
            || self.proxies.contains_key(&id)
            || self.proxies.len() >= MAX_PROXIES
        {
            return Err("invalid proxy pose, lifetime or identity");
        }
        let next = Provider::Proxy(id);
        self.proxies.insert(id, Proxy { snapshot, mode });
        self.owners.insert(owner, next);
        for binding in self.clones.values_mut() {
            if binding.affinity == Some(owner) && binding.provider == old {
                binding.provider = next;
            }
        }
        Ok(())
    }
    /// Refresh root translation only; generation mismatch never binds reuse.
    pub fn update_root(
        &mut self,
        id: u64,
        actor: ActorHandle,
        root: Vec3,
    ) -> Result<(), &'static str> {
        let proxy = self.proxies.get_mut(&id).ok_or("unknown proxy")?;
        if proxy.snapshot.actor != actor || !root.is_finite() {
            return Err("proxy actor lifetime or root mismatch");
        }
        if proxy.mode == Mode::FollowTranslation {
            let delta = root - proxy.snapshot.root;
            if !delta.is_finite()
                || proxy
                    .snapshot
                    .points
                    .iter()
                    .any(|p| !(*p + delta).is_finite())
            {
                return Err("proxy translation overflow");
            }
            proxy.snapshot.root = root;
            for point in &mut proxy.snapshot.points {
                *point += delta;
            }
        }
        Ok(())
    }
    /// Restore only attachment members with explicit matching affinity.
    pub fn restore(&mut self, owner: Owner) -> Result<(), &'static str> {
        let old = *self.owners.get(&owner).ok_or("unknown proxy owner")?;
        let Provider::Proxy(id) = old else {
            return Ok(());
        };
        let actor = self
            .proxies
            .get(&id)
            .ok_or("missing prior proxy")?
            .snapshot
            .actor;
        let next = Provider::Actor(actor);
        self.owners.insert(owner, next);
        for binding in self.clones.values_mut() {
            if binding.affinity == Some(owner) && binding.provider == old {
                binding.provider = next;
            }
        }
        Ok(())
    }
    pub fn clone_creator(&self, clone: u64) -> Option<Owner> {
        self.clones.get(&clone).map(|binding| binding.creator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn actor(generation: u64) -> ActorHandle {
        ActorHandle {
            entity: 91,
            generation,
        }
    }
    fn owner(task: u16) -> Owner {
        Owner { instance: 7, task }
    }
    fn pose() -> Snapshot {
        Snapshot {
            actor: actor(2),
            root: Vec3::new(10., 0., 0.),
            orientation: Quat::from_rotation_y(0.3),
            scale: Vec3::new(1., 2., 3.),
            points: [Vec3::new(11., 2., 3.); 48],
        }
    }
    #[test]
    fn root_follow_preserves_captured_points_orientation_and_life() {
        let mut book = Book::default();
        book.bind(owner(1), actor(2)).unwrap();
        book.capture(owner(1), 1, Some(pose()), Mode::FollowTranslation)
            .unwrap();
        assert!(book
            .update_root(1, actor(3), Vec3::new(14., 0., 0.))
            .is_err());
        assert_eq!(book.snapshot(1), Some(pose()));
        book.update_root(1, actor(2), Vec3::new(14., 0., 0.))
            .unwrap();
        let moved = book.snapshot(1).unwrap();
        assert_eq!(moved.points, [Vec3::new(15., 2., 3.); 48]);
        assert_eq!(moved.orientation, pose().orientation);
        assert_eq!(moved.scale, pose().scale);
        book.bind(owner(2), actor(2)).unwrap();
        book.capture(owner(2), 2, Some(pose()), Mode::Frozen)
            .unwrap();
        book.update_root(2, actor(2), Vec3::new(14., 0., 0.))
            .unwrap();
        assert_eq!(book.snapshot(2), Some(pose()));
    }
    #[test]
    fn rebind_and_restore_require_explicit_affinity_and_attachment_membership() {
        let mut book = Book::default();
        for task in [1, 2] {
            book.bind(owner(task), actor(2)).unwrap();
            book.add_clone_with_affinity(owner(task), u64::from(task), Some(owner(task)))
                .unwrap();
        }
        assert!(book
            .capture(owner(1), 11, None, Mode::FollowTranslation)
            .is_err());
        assert_eq!(book.clone_provider(1), Some(Provider::Actor(actor(2))));
        book.capture(owner(1), 11, Some(pose()), Mode::FollowTranslation)
            .unwrap();
        book.bind_existing(owner(3), Provider::Proxy(11)).unwrap();
        book.add_clone(owner(3), 4).unwrap();
        assert_eq!(book.clone_provider(1), Some(Provider::Proxy(11)));
        assert_eq!(book.clone_provider(2), Some(Provider::Actor(actor(2))));
        book.add_clone_with_affinity(owner(1), 3, Some(owner(1)))
            .unwrap();
        assert_eq!(book.clone_provider(3), Some(Provider::Proxy(11)));
        book.restore(owner(1)).unwrap();
        assert_eq!(book.clone_provider(1), Some(Provider::Actor(actor(2))));
        assert_eq!(book.clone_provider(3), Some(Provider::Actor(actor(2))));
        assert_eq!(book.clone_provider(2), Some(Provider::Actor(actor(2))));
        book.restore(owner(1)).unwrap();
        assert_eq!(book.clone_provider(4), Some(Provider::Proxy(11)));
        assert!(book.retire_proxy(11).is_err());
        book.remove_clone(4);
        book.unbind(owner(3)).unwrap();
        book.retire_proxy(11).unwrap();
    }

    #[test]
    fn fire_ordinary_generator_keeps_captured_proxy_after_restore_and_task_end() {
        let mut book = Book::default();
        book.bind(owner(1), actor(2)).unwrap();
        book.capture(owner(1), 11, Some(pose()), Mode::FollowTranslation)
            .unwrap();
        book.add_clone(owner(1), 1).unwrap();
        book.add_clone_with_affinity(owner(1), 2, Some(owner(1)))
            .unwrap();
        book.add_clone_with_affinity(owner(1), 3, Some(owner(2)))
            .unwrap();
        book.restore(owner(1)).unwrap();
        assert_eq!(book.provider(owner(1)), Some(Provider::Actor(actor(2))));
        assert_eq!(book.clone_provider(1), Some(Provider::Proxy(11)));
        assert_eq!(book.clone_provider(2), Some(Provider::Actor(actor(2))));
        assert_eq!(book.clone_provider(3), Some(Provider::Proxy(11)));
        book.add_clone(owner(1), 4).unwrap();
        assert_eq!(book.clone_provider(4), Some(Provider::Actor(actor(2))));
        book.unbind(owner(1)).unwrap();
        assert_eq!(book.clone_creator(1), Some(owner(1)));
        assert!(book.retire_proxy(11).is_err());
        book.update_root(11, actor(2), Vec3::new(14., 0., 0.))
            .unwrap();
        assert_eq!(book.snapshot(11).unwrap().points[1], Vec3::new(15., 2., 3.));
        let detached = book.retire_actor(actor(2));
        assert!(detached.owners.is_empty());
        assert_eq!(detached.clones, vec![1, 2, 3, 4]);
        assert_eq!(detached.proxies, vec![11]);
    }
    #[test]
    fn actor_retirement_drains_only_its_exact_life_before_proxy_follow() {
        let mut book = Book::default();
        book.bind(owner(1), actor(2)).unwrap();
        book.add_clone(owner(1), 1).unwrap();
        book.capture(owner(1), 11, Some(pose()), Mode::FollowTranslation)
            .unwrap();
        book.bind_existing(owner(2), Provider::Proxy(11)).unwrap();
        book.add_clone(owner(2), 2).unwrap();
        book.bind(owner(3), actor(2)).unwrap();
        book.add_clone(owner(3), 3).unwrap();
        // Same entity ID in a different life must remain independent.
        book.bind(owner(4), actor(3)).unwrap();
        book.add_clone(owner(4), 4).unwrap();
        let detached = book.retire_actor(actor(2));
        assert_eq!(detached.owners, vec![owner(1), owner(2), owner(3)]);
        assert_eq!(detached.clones, vec![1, 2, 3]);
        assert_eq!(detached.proxies, vec![11]);
        assert_eq!(book.snapshot(11), None);
        assert!(book.update_root(11, actor(2), Vec3::ZERO).is_err());
        assert_eq!(book.clone_provider(4), Some(Provider::Actor(actor(3))));
        assert_eq!(book.provider(owner(4)), Some(Provider::Actor(actor(3))));
        assert_eq!(book.retire_actor(actor(2)), Detached::default());
        assert!(book.bind_existing(owner(5), Provider::Proxy(11)).is_err());
    }
}
