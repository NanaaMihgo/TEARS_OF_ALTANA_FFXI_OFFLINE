//! Ordinary creature controller records. Production restoration stages a clone;
//! the aggregate package independently requires the paid action and actor life.
use super::*;
const MAGIC: &[u8; 8] = b"FNCPC001";
const SIZE: usize = 8 + 8 + 1 + 4 + 4 + 32 + 32;
impl Playback {
    /// Detached host-epoch reset. Static selected rigs and admitted bindings
    /// survive; controller clocks, holds and old allocation identities do not.
    pub(crate) fn stage_epoch_reset(&self) -> Result<Self, String> {
        let mut next = self.clone();
        match &mut next {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                *p = p.stage_epoch_reset()?;
            }
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => {}
            Self::Creature {
                motion,
                frame,
                generation,
                holds,
                mammet,
                reaction,
                fenrir,
                ..
            } => {
                *generation = crate::effects::allocate_actor_generation(&[*generation])?;
                *motion = Motion::Idle;
                *frame = 0.;
                *holds = 0;
                if let Some(reaction) = reaction {
                    *reaction = CreatureReaction::new(reaction.binding.clone(), *generation);
                }
                if let Some(fenrir) = fenrir {
                    fenrir.generation = *generation;
                    fenrir.age = None;
                }
                if let Some(mammet) = mammet {
                    mammet.policy = Default::default();
                    mammet.motion = asset_cache::mammet::Motion::Idle;
                    mammet.frame = 0.;
                }
            }
        }
        Ok(next)
    }
    pub(crate) fn capture_fire_controller(&self) -> Result<Vec<u8>, String> {
        if self
            .action_generation()
            .is_none_or(|generation| generation == 0)
        {
            return Err("invalid Fire creature allocation".into());
        }
        let (_, points) = self
            .creature_semantics()
            .ok_or("Fire creature semantics unavailable")?;
        self.fire_checkpoint(&points)
    }
    pub(crate) fn stage_fire_controller(
        &self,
        bytes: &[u8],
        tick: u64,
        scene: u64,
    ) -> Result<Self, String> {
        if self
            .action_generation()
            .is_none_or(|generation| generation == 0)
        {
            return Err("invalid Fire creature allocation".into());
        }
        let (_, points) = self
            .creature_semantics()
            .ok_or("Fire creature semantics unavailable")?;
        let mut next = self.clone();
        next.restore_fire_checkpoint(bytes, &points)?;
        next.set_action_scene(Some(scene));
        next.set_action_tick(tick);
        next.creature_bone_frames()
            .ok_or("Fire creature bones unavailable")?
            .map_err(|error| error.to_string())?;
        Ok(next)
    }
    pub(super) fn fire_checkpoint(
        &self,
        points: &[asset_cache::original_emote_particle::Point],
    ) -> Result<Vec<u8>, String> {
        let Self::Creature {
            rig,
            motion,
            frame,
            holds,
            mammet,
            reaction,
            fenrir,
            ..
        } = self
        else {
            return Err("not a creature".into());
        };
        if rig.bone_count() > 256
            || mammet.is_some()
            || fenrir.as_ref().is_some_and(|f| f.age.is_some())
            || reaction.as_ref().is_some_and(|r| !r.slot.is_empty())
        {
            return Err("unsupported creature overlay".into());
        }
        let period = rig.period(*motion).map_err(|e| e.to_string())?;
        if !frame.is_finite() || *frame < 0. || *frame > period {
            return Err("invalid creature frame".into());
        }
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(rig.identity()?.to_le_bytes());
        out.push(match motion {
            Motion::Idle => 0,
            Motion::Move => 1,
            Motion::Strike => 2,
            Motion::Downed => 3,
            Motion::Corpse => 4,
        });
        out.extend(frame.to_bits().to_le_bytes());
        out.extend(holds.to_le_bytes());
        out.extend(crate::avatar::fire_controller::semantic_digest(
            points,
            rig.bone_count(),
        )?);
        let digest = asset_cache::external_decode::sha256(&out);
        out.extend(digest);
        Ok(out)
    }
    pub(super) fn restore_fire_checkpoint(
        &mut self,
        bytes: &[u8],
        points: &[asset_cache::original_emote_particle::Point],
    ) -> Result<(), String> {
        if bytes.len() != SIZE
            || &bytes[..8] != MAGIC
            || asset_cache::external_decode::sha256(&bytes[..SIZE - 32]) != bytes[SIZE - 32..]
        {
            return Err("invalid creature controller record".into());
        }
        let id = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let motion = match bytes[16] {
            0 => Motion::Idle,
            1 => Motion::Move,
            2 => Motion::Strike,
            3 => Motion::Downed,
            4 => Motion::Corpse,
            _ => return Err("invalid creature motion".into()),
        };
        let frame = f32::from_bits(u32::from_le_bytes(bytes[17..21].try_into().unwrap()));
        let holds = u32::from_le_bytes(bytes[21..25].try_into().unwrap());
        let Self::Creature {
            rig,
            motion: current,
            frame: at,
            holds: current_holds,
            mammet,
            reaction,
            fenrir,
            ..
        } = self
        else {
            return Err("not a creature".into());
        };
        if rig.bone_count() > 256
            || rig.identity()? != id
            || bytes[25..57]
                != crate::avatar::fire_controller::semantic_digest(points, rig.bone_count())?
            || mammet.is_some()
            || fenrir.as_ref().is_some_and(|f| f.age.is_some())
            || reaction.as_ref().is_some_and(|r| !r.slot.is_empty())
        {
            return Err("creature rig or overlay mismatch".into());
        }
        let period = rig.period(motion).map_err(|e| e.to_string())?;
        if !frame.is_finite() || frame < 0. || frame > period {
            return Err("invalid creature frame".into());
        }
        rig.bone_frames(motion, frame).map_err(|e| e.to_string())?;
        *current = motion;
        *at = frame;
        *current_holds = holds;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};
    #[test]
    fn owned_yagudo_controller_roundtrip_matches_future_updates() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let rig = Arc::new(
            Creature::load_owned_candidate(Path::new(&root), Path::new("ROM/6/87.DAT")).unwrap(),
        );
        let table = asset_cache::creature_semantics::Sidecar::bake(
            &rig,
            &std::fs::read(Path::new(&root).join("ROM/6/87.DAT")).unwrap(),
        )
        .unwrap();
        let points = table.points_for(&rig).unwrap();
        let mut warm = Playback::creature(rig.clone());
        if let Playback::Creature { motion, frame, .. } = &mut warm {
            *motion = Motion::Move;
            *frame = 3.5;
        }
        let bytes = warm.fire_checkpoint(points).unwrap();
        let mut old_epoch = warm.clone();
        if let Playback::Creature { holds, .. } = &mut old_epoch {
            *holds = 7;
        }
        let mut replacement = old_epoch.stage_epoch_reset().unwrap();
        assert_ne!(
            replacement.action_generation(),
            old_epoch.action_generation()
        );
        let Playback::Creature {
            rig: selected,
            holds,
            frame,
            motion,
            reaction,
            ..
        } = &replacement
        else {
            unreachable!()
        };
        assert!(Arc::ptr_eq(selected, &rig));
        assert_eq!(*holds, 0);
        assert_eq!(*frame, 0.);
        assert_eq!(*motion, Motion::Idle);
        if let Some(reaction) = reaction {
            assert!(reaction.slot.is_empty());
            assert_eq!(
                reaction.slot.owner().generation,
                replacement.action_generation().unwrap()
            );
        }
        assert_eq!(
            replacement.creature_bone_frames().unwrap().unwrap(),
            Playback::creature(rig.clone())
                .creature_bone_frames()
                .unwrap()
                .unwrap()
        );
        let ordinary = replacement.fire_checkpoint(points).unwrap();
        assert!(replacement
            .restore_fire_checkpoint(b"corrupt", points)
            .is_err());
        assert_eq!(replacement.fire_checkpoint(points).unwrap(), ordinary);
        replacement.restore_fire_checkpoint(&bytes, points).unwrap();
        assert_eq!(replacement.fire_checkpoint(points).unwrap(), bytes);
        let Playback::Creature { holds, .. } = old_epoch else {
            unreachable!()
        };
        assert_eq!(
            holds, 7,
            "detached reset must leave the live old epoch intact"
        );
        let mut cold = Playback::creature(rig.clone());
        cold.restore_fire_checkpoint(&bytes, points).unwrap();
        assert_eq!(
            warm.creature_bone_frames().unwrap().unwrap(),
            cold.creature_bone_frames().unwrap().unwrap()
        );
        let mut terrain = engine::mesh::MeshData::new();
        terrain.push_triangle(
            [-20., 0., -20.],
            [20., 0., 20.],
            [20., 0., -20.],
            [0., 1., 0.],
            [1.; 3],
        );
        terrain.push_triangle(
            [-20., 0., -20.],
            [-20., 0., 20.],
            [20., 0., 20.],
            [0., 1., 0.],
            [1.; 3],
        );
        let state = PlayState::new(&terrain).unwrap();
        let id = state.npcs[1].id;
        for _ in 0..40 {
            warm.update(&state, id, true, 1. / 60.).unwrap();
            cold.update(&state, id, true, 1. / 60.).unwrap();
            assert_eq!(
                warm.fire_checkpoint(points).unwrap(),
                cold.fire_checkpoint(points).unwrap()
            );
            assert_eq!(
                warm.creature_bone_frames().unwrap().unwrap(),
                cold.creature_bone_frames().unwrap().unwrap()
            );
        }
        let before = cold.fire_checkpoint(points).unwrap();
        let mut damaged = bytes.clone();
        damaged[17] ^= 1;
        assert!(cold.restore_fire_checkpoint(&damaged, points).is_err());
        assert_eq!(cold.fire_checkpoint(points).unwrap(), before);
        let mut nonfinite = bytes.clone();
        nonfinite[17..21].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        let end = nonfinite.len() - 32;
        let digest = asset_cache::external_decode::sha256(&nonfinite[..end]);
        nonfinite[end..].copy_from_slice(&digest);
        assert!(cold.restore_fire_checkpoint(&nonfinite, points).is_err());
        assert_eq!(cold.fire_checkpoint(points).unwrap(), before);
        let other = Arc::new(
            Creature::load_owned_candidate(Path::new(&root), Path::new("ROM/6/92.DAT")).unwrap(),
        );
        let mut wrong = Playback::creature(other);
        assert!(wrong.restore_fire_checkpoint(&bytes, points).is_err());
    }
}
