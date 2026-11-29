//! Candidate-only immediate75 writes over explicit concrete mesh identities.
//! This does not infer native status, proxy ownership or initialize equipment.
use super::{holds::ActorHandle, scheduler::VisibilityRequest};
use std::collections::BTreeSet;

const MAX_MESHES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeshId {
    /// Exact caller-verified model resource identity, not an item category.
    pub resource: u64,
    pub mesh: u32,
    pub tag: [u8; 4],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshVisibility {
    pub id: MeshId,
    pub hidden: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assembly {
    pub actor: ActorHandle,
    /// Caller-verified identity for the currently loaded model assembly.
    pub revision: u64,
    pub meshes: Vec<MeshVisibility>,
}
impl Assembly {
    fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        if self.actor.generation == 0
            || self.revision == 0
            || self.meshes.len() > MAX_MESHES
            || self
                .meshes
                .iter()
                .any(|m| m.id.resource == 0 || !seen.insert((m.id.resource, m.id.mesh)))
        {
            return Err("invalid weapon visibility assembly".into());
        }
        Ok(())
    }
    /// Apply an immediate request only when caller supplies the actual native
    /// status and the exact current actor/assembly identity. Missing matching
    /// tags are a no-op; no timer, callback, or automatic reset is created.
    pub fn apply(
        &mut self,
        request: VisibilityRequest,
        native_status: Option<i32>,
        expected_actor: ActorHandle,
        expected_revision: u64,
    ) -> Result<usize, String> {
        self.validate()?;
        let status = native_status.ok_or("native actor status unavailable")?;
        if self.actor != expected_actor
            || self.revision != expected_revision
            || request.source != self.actor.entity
            || request.source_life != Some(self.actor)
            || request.tag > 2
        {
            return Err("weapon visibility actor or assembly mismatch".into());
        }
        if request.status_filter != 0 && status != 1 {
            return Ok(0);
        }
        let tag = [b'w', b'e', b'p', b'0' + request.tag];
        let mut changed = 0;
        for mesh in &mut self.meshes {
            if mesh.id.tag == tag {
                mesh.hidden = request.hide;
                changed += 1;
            }
        }
        Ok(changed)
    }
    /// Compare a retained snapshot to the caller's current concrete assembly.
    /// The returned candidate cannot mutate the current assembly or prove
    /// persisted actor-life continuity by itself.
    pub fn pending_restore(&self, current: &Self) -> Result<Pending, String> {
        self.validate()?;
        current.validate()?;
        if self.actor != current.actor
            || self.revision != current.revision
            || self.meshes.len() != current.meshes.len()
            || self
                .meshes
                .iter()
                .zip(&current.meshes)
                .any(|(a, b)| a.id != b.id)
        {
            return Err("weapon visibility restore identity mismatch".into());
        }
        Ok(Pending)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending;

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Assembly, VisibilityRequest) {
        let actor = ActorHandle {
            entity: 4,
            generation: 9,
        };
        let meshes = [*b"wep0", *b"wep0", *b"wep1", *b"wep2", *b"wep3"]
            .into_iter()
            .enumerate()
            .map(|(i, tag)| MeshVisibility {
                id: MeshId {
                    resource: 7,
                    mesh: i as u32,
                    tag,
                },
                hidden: false,
            })
            .collect();
        (
            Assembly {
                actor,
                revision: 5,
                meshes,
            },
            VisibilityRequest {
                at: 0,
                source: 4,
                source_life: Some(actor),
                tag: 0,
                hide: true,
                status_filter: 1,
            },
        )
    }
    #[test]
    fn immediate_writes_exact_tags_and_requires_current_source_status_and_assembly() {
        let (mut assembly, mut request) = fixture();
        let original = assembly.clone();
        assert!(assembly.apply(request, None, original.actor, 5).is_err());
        assert_eq!(assembly, original);
        assert_eq!(
            assembly.apply(request, Some(0), original.actor, 5).unwrap(),
            0
        );
        assert_eq!(
            assembly.apply(request, Some(1), original.actor, 5).unwrap(),
            2
        );
        assert!(assembly.meshes[0].hidden && assembly.meshes[1].hidden);
        assert!(!assembly.meshes[2].hidden);
        request.tag = 2;
        request.status_filter = 0;
        assert_eq!(
            assembly.apply(request, Some(0), original.actor, 5).unwrap(),
            1
        );
        assert!(assembly.meshes[3].hidden);
        assert!(
            !assembly.meshes[4].hidden,
            "a shield tagged wep3 is not wep1"
        );
        let saved = assembly.clone();
        assert!(assembly
            .apply(
                request,
                Some(1),
                ActorHandle {
                    generation: 10,
                    ..original.actor
                },
                5
            )
            .is_err());
        assert!(assembly.apply(request, Some(1), original.actor, 6).is_err());
        assert_eq!(assembly, saved);
        request.tag = 1;
        request.hide = false;
        request.status_filter = 0;
        assert_eq!(
            assembly.apply(request, Some(0), original.actor, 5).unwrap(),
            1
        );
        assert!(assembly.meshes[0].hidden && assembly.meshes[3].hidden);
    }
    #[test]
    fn snapshot_is_candidate_only_and_rejects_rebuilt_or_duplicate_meshes() {
        let (mut saved, _) = fixture();
        saved.meshes[0].hidden = true;
        let mut current = saved.clone();
        current.meshes[0].hidden = false;
        assert_eq!(saved.pending_restore(&current).unwrap(), Pending);
        assert!(!current.meshes[0].hidden);
        current.meshes[0].id.resource += 1;
        assert!(saved.pending_restore(&current).is_err());
        current = saved.clone();
        current.actor.generation += 1;
        assert!(saved.pending_restore(&current).is_err());
        current = saved.clone();
        current.meshes.push(current.meshes[0]);
        assert!(saved.pending_restore(&current).is_err());
    }
}
