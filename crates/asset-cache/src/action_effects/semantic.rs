//! Capture semantic positions from one already-published actor-local pose.
//! The caller must establish the table's actual body provenance and provide
//! the same life, pose revision, root, orientation and native model scale.
use super::{holds::ActorHandle, proxy::Snapshot};
use crate::original_emote_particle::{Point, Pose};
use glam::{Quat, Vec3};

/// The complete cache identity used to establish the table/posed-rig join.
/// PC hierarchy digests must not be truncated into a creature cache token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigIdentity {
    Pc([u8; 32]),
    Creature(u64),
}
impl RigIdentity {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Pc(digest) => digest != [0; 32],
            Self::Creature(identity) => identity != 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub actor: ActorHandle,
    pub rig_identity: RigIdentity,
    pub pose_revision: u64,
    pub pose: Pose<'a>,
    pub orientation: Quat,
    /// Actual native model-axis scale; currently only uniform values admitted.
    pub model_scale: Vec3,
    /// Explicit proof that the unknown root-bound vertical parameter is zero.
    pub zero_vertical: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Capture {
    pub snapshot: Snapshot,
    pub rig_identity: RigIdentity,
    pub pose_revision: u64,
}

/// `points` must be the verified body's table, never a root fallback. A single
/// immutable palette supplies all 48 points; this does not advance animation.
pub fn capture(points: &[Point], context: Context<'_>) -> Result<Capture, &'static str> {
    if context.actor.generation == 0 || !context.rig_identity.is_valid() || !context.zero_vertical {
        return Err("missing life, rig or known-zero vertical context");
    }
    let s = context.model_scale;
    if !s.is_finite()
        || s.x <= 0.0
        || s.x != s.y
        || s.x != s.z
        || !context.orientation.is_finite()
        || (context.orientation.length_squared() - 1.0).abs() > 0.001
        || !context.pose.world.is_finite()
        || points.len() != 128
    {
        return Err("invalid semantic pose, scale or table");
    }
    let root = context.pose.world.transform_point3(Vec3::ZERO);
    let mut captured = [Vec3::ZERO; 48];
    for (i, out) in captured.iter_mut().enumerate() {
        let point = &points[i];
        if usize::from(point.index) != i
            || point
                .rotation
                .iter()
                .chain(point.offset.iter())
                .any(|v| !v.is_finite())
        {
            return Err("invalid semantic point");
        }
        let bone = context
            .pose
            .bones
            .get(usize::from(point.bone))
            .ok_or("semantic bone unavailable")?;
        if !bone.is_finite() {
            return Err("nonfinite semantic bone");
        }
        let offset = Vec3::from_array(point.offset);
        *out = if i == 2 {
            root + s * offset
        } else {
            context
                .pose
                .world
                .transform_point3(bone.transform_point3(offset))
        };
        if !out.is_finite() {
            return Err("nonfinite captured semantic point");
        }
    }
    Ok(Capture {
        snapshot: Snapshot {
            actor: context.actor,
            root,
            orientation: context.orientation,
            scale: s,
            points: captured,
        },
        rig_identity: context.rig_identity,
        pose_revision: context.pose_revision,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;
    #[test]
    fn semantic_indices_and_special_two_use_one_published_pose() {
        let mut points = Point::root_table();
        points[1].bone = 1;
        points[2].offset = [0., -2., 0.];
        let bones = [
            Mat4::from_translation(Vec3::new(4., 0., 0.)),
            Mat4::from_translation(Vec3::new(0., 3., 0.)),
        ];
        let pose = Pose {
            world: Mat4::from_translation(Vec3::new(10., 0., 0.)),
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let ctx = Context {
            actor: ActorHandle {
                entity: 1,
                generation: 7,
            },
            rig_identity: RigIdentity::Creature(42),
            pose_revision: 9,
            pose,
            orientation: Quat::IDENTITY,
            model_scale: Vec3::splat(2.),
            zero_vertical: true,
        };
        let result = capture(&points, ctx).unwrap();
        assert_eq!(result.snapshot.points[0], Vec3::new(14., 0., 0.));
        assert_eq!(result.snapshot.points[1], Vec3::new(10., 3., 0.));
        assert_eq!(result.snapshot.points[2], Vec3::new(10., -4., 0.));
        assert_eq!(result.pose_revision, 9);
        assert!(capture(
            &points,
            Context {
                zero_vertical: false,
                ..ctx
            }
        )
        .is_err());
        points[1].bone = 2;
        assert!(capture(&points, ctx).is_err());
        assert!(capture(&points[..47], ctx).is_err());
    }
}
