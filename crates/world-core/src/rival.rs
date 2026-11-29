//! Own collision-grounded patrol/pursuit/return/respawn rules; no retail AI used.
use crate::{
    collision::{BodyObstacle, CollisionWorld, Player},
    practice::{Opponent, Outcome, Round},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
pub const ID: u32 = 3;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Phase {
    Patrol = 0,
    Engaged = 1,
    Returning = 2,
    Defeated = 3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub position: Vec3,
    pub heading: f32,
    pub walked: f32,
    pub phase: Phase,
    pub timer: u16,
    pub waypoint: u16,
}
impl Record {
    pub fn validate(self) -> Result<(), String> {
        if !self.position.is_finite()
            || !self.heading.is_finite()
            || !self.walked.is_finite()
            || self.walked < 0.
            || self.waypoint > 1
            || (self.phase == Phase::Defeated && !(1..=600).contains(&self.timer))
            || (self.phase != Phase::Defeated && self.timer != 0)
        {
            return Err("Invalid Rival pose/state/timer.".into());
        }
        Ok(())
    }
    pub fn validate_context(record: Option<Self>, round: Option<Round>) -> Result<(), String> {
        if let Some(r) = record {
            r.validate()?;
            if (r.phase == Phase::Engaged)
                != round.is_some_and(|b| b.active() && b.opponent == Opponent::Rival)
            {
                return Err("Rival engagement disagrees with combat.".into());
            }
        } else if round.is_some_and(|b| b.opponent == Opponent::Rival) {
            return Err("Rival combat has no actor record.".into());
        }
        Ok(())
    }
    pub fn encode(record: Option<Self>) -> [u8; 32] {
        let mut b = [0; 32];
        if let Some(r) = record {
            for (i, n) in [1, r.phase as u16, r.timer, r.waypoint]
                .into_iter()
                .enumerate()
            {
                b[i * 2..i * 2 + 2].copy_from_slice(&n.to_le_bytes());
            }
            for (i, f) in [
                r.position.x,
                r.position.y,
                r.position.z,
                r.heading,
                r.walked,
            ]
            .into_iter()
            .enumerate()
            {
                b[8 + i * 4..12 + i * 4].copy_from_slice(&f.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Option<Self>, String> {
        if b.len() != 32 {
            return Err("Invalid Rival record size.".into());
        }
        if b == [0; 32] {
            return Ok(None);
        }
        let n = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let f = |at| f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if n(0) != 1 || b[28..] != [0; 4] {
            return Err("Invalid Rival flags/reserved bytes.".into());
        }
        let r = Self {
            position: Vec3::new(f(8), f(12), f(16)),
            heading: f(20),
            walked: f(24),
            phase: match n(2) {
                0 => Phase::Patrol,
                1 => Phase::Engaged,
                2 => Phase::Returning,
                3 => Phase::Defeated,
                _ => return Err("Unknown Rival phase.".into()),
            },
            timer: n(4),
            waypoint: n(6),
        };
        r.validate()?;
        Ok(Some(r))
    }
    pub fn body(self) -> Option<BodyObstacle> {
        (self.phase != Phase::Defeated).then_some(BodyObstacle {
            feet: self.position,
            radius: 0.3,
            height: 1.8,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Rival {
    pub home: Vec3,
    pub record: Record,
    pub moving: bool,
}
impl Rival {
    pub fn new(home: Vec3) -> Self {
        Self {
            home,
            record: Record {
                position: home,
                heading: 0.,
                walked: 0.,
                phase: Phase::Patrol,
                timer: 0,
                waypoint: 0,
            },
            moving: false,
        }
    }
    pub fn disengage(&mut self) {
        if self.record.phase == Phase::Engaged {
            self.record.phase = Phase::Returning;
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        world: &CollisionWorld,
        player: Vec3,
        player_hp: u16,
        round: &mut Option<Round>,
        obstacles: &[BodyObstacle],
        navigation: Option<&mut crate::navigation::Navigator>,
    ) -> bool {
        self.tick_with_stealth(
            world, player, player_hp, round, obstacles, navigation, false, 5.,
        )
    }
    /// Hide/Radar: a hidden player is only acquired inside `detect_radius`.
    #[allow(clippy::too_many_arguments)]
    pub fn tick_with_stealth(
        &mut self,
        world: &CollisionWorld,
        player: Vec3,
        player_hp: u16,
        round: &mut Option<Round>,
        obstacles: &[BodyObstacle],
        navigation: Option<&mut crate::navigation::Navigator>,
        hidden: bool,
        detect_radius: f32,
    ) -> bool {
        self.moving = false;
        if self.record.phase == Phase::Defeated {
            if self.record.timer > 1 {
                self.record.timer -= 1;
            } else if !(BodyObstacle {
                feet: player,
                radius: 0.3,
                height: 1.8,
            })
            .blocks(self.home)
            {
                self.record = Self::new(self.home).record;
            }
            return false;
        }
        let clear = world
            .segment_hit(self.record.position + Vec3::Y, player + Vec3::Y)
            .is_none();
        let mut acquired = false;
        let acquire_radius = detect_radius.max(0.5);
        let _ = hidden;
        if self.record.phase == Phase::Patrol
            && player_hp > 0
            && !round.is_some_and(|r| r.active())
            && self.record.position.distance_squared(player) <= acquire_radius * acquire_radius
            && clear
        {
            self.record.phase = Phase::Engaged;
            *round = Some(Round::for_opponent(Opponent::Rival, player_hp));
            acquired = true;
        }
        if self.record.phase == Phase::Engaged
            && (player_hp == 0
                || player.xz().distance(self.home.xz()) > 16.
                || self.record.position.xz().distance(self.home.xz()) > 14.)
        {
            self.disengage();
            if let Some(r) = round
                .as_mut()
                .filter(|r| r.active() && r.opponent == Opponent::Rival)
            {
                r.finish(Outcome::Stopped);
                r.notice = "Rival disengaged and is returning home.";
            }
        }
        let (target, speed, stop) = match self.record.phase {
            Phase::Engaged => (player, 0.7, 1.7),
            Phase::Returning => (self.home, 0.7, 0.15),
            Phase::Patrol => (
                self.home + Vec3::X * if self.record.waypoint == 0 { 1.5 } else { -1.5 },
                0.35,
                0.15,
            ),
            Phase::Defeated => unreachable!(),
        };
        let delta = (target - self.record.position).xz();
        if delta.length() > stop {
            let mut actor = Player {
                position: self.record.position,
                heading: self.record.heading,
                distance_walked: self.record.walked,
                motion: Default::default(),
            };
            let before = actor.position;
            actor.tick_grounded_with_obstacles(
                world,
                Vec2::new(delta.x, -delta.y),
                0.,
                speed / 60.,
                obstacles,
            );
            let step = speed * 4. / 60.;
            let obstructed = world
                .segment_hit(before + Vec3::Y * 0.7, target + Vec3::Y * 0.7)
                .is_some()
                || actor.position.xz().distance_squared(before.xz()) < step * step * 0.5;
            if obstructed {
                if let Some(navigation) = navigation {
                    // Start routing from the authoritative pre-step pose; never teleport to a graph node.
                    if let Some(waypoint) = navigation.waypoint(before, target) {
                        actor = Player {
                            position: before,
                            heading: self.record.heading,
                            distance_walked: self.record.walked,
                            motion: Default::default(),
                        };
                        let delta = (waypoint - before).xz();
                        actor.tick_grounded_with_obstacles(
                            world,
                            Vec2::new(delta.x, -delta.y),
                            0.,
                            (speed / 60.).min(delta.length() / 4.),
                            obstacles,
                        );
                    }
                }
            }
            self.record.position = actor.position;
            self.record.heading = actor.heading;
            self.record.walked = actor.distance_walked;
            self.moving = before.distance_squared(actor.position) > 1e-10;
        } else if self.record.phase == Phase::Returning {
            self.record.phase = Phase::Patrol;
        } else if self.record.phase == Phase::Patrol {
            self.record.waypoint ^= 1;
        }
        acquired
    }
    pub fn resolve(&mut self, round: Option<Round>) {
        if self.record.phase == Phase::Engaged {
            match round
                .filter(|r| r.opponent == Opponent::Rival)
                .map(|r| r.outcome)
            {
                Some(Outcome::Won) => {
                    self.record.phase = Phase::Defeated;
                    self.record.timer = 600;
                    self.moving = false;
                }
                Some(Outcome::Active) => {}
                _ => self.disengage(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obstacle_pursuit_and_home_return_walk_detours_and_survive_fresh_routing() {
        let world = std::sync::Arc::new(CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
            [[0., 0., -3.], [0., 3., -3.], [0., 3., 3.]],
            [[0., 0., -3.], [0., 3., 3.], [0., 0., 3.]],
        ]));
        let home = Vec3::new(-4., 0., 0.);
        for phase in [Phase::Engaged, Phase::Returning] {
            let player = if phase == Phase::Engaged {
                Vec3::X * 4.
            } else {
                Vec3::NEG_X * 18.
            };
            let mut actor = Rival::new(home);
            actor.record.phase = phase;
            if phase == Phase::Returning {
                actor.record.position = Vec3::X * 4.;
            }
            let mut round =
                (phase == Phase::Engaged).then(|| Round::for_opponent(Opponent::Rival, 100));
            let mut nav = crate::navigation::Navigator::new(world.clone(), home, vec![]);
            let mut restored = None;
            let mut detour = false;
            let mut reached = false;
            for tick in 0..900 {
                if tick == 90 {
                    restored = Some((
                        actor,
                        round,
                        crate::navigation::Navigator::new(world.clone(), home, vec![]),
                    ));
                }
                let before = actor.record.position;
                actor.tick(&world, player, 100, &mut round, &[], Some(&mut nav));
                assert!(before.distance(actor.record.position) <= 2.8 / 60. + 0.001);
                assert!(world.can_stand(actor.record.position, 0.3));
                assert!(actor.record.position.xz().distance(home.xz()) <= 14.1);
                if let Some((other, other_round, other_nav)) = &mut restored {
                    other.tick(&world, player, 100, other_round, &[], Some(other_nav));
                    assert_eq!(other.record, actor.record);
                    assert_eq!(*other_round, round);
                }
                detour |= actor.record.position.z.abs() > 3.3;
                reached = if phase == Phase::Engaged {
                    actor.record.position.distance(player) <= 1.75
                } else {
                    actor.record.phase == Phase::Patrol
                        && actor.record.position.distance(home) <= 0.2
                };
                if reached {
                    break;
                }
            }
            assert!(detour);
            assert!(reached, "{phase:?} stalled at {:?}", actor.record.position);
        }
    }
    #[test]
    fn walls_block_aggro_and_defeated_respawn_waits_for_clear_home() {
        let world = CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[2., 0., -5.], [2., 3., 5.], [2., 0., 5.]],
            [[2., 0., -5.], [2., 3., -5.], [2., 3., 5.]],
        ]);
        let mut rival = Rival::new(Vec3::ZERO);
        let mut round = None;
        for _ in 0..90 {
            assert!(!rival.tick(&world, Vec3::X * 4., 100, &mut round, &[], None));
        }
        assert_eq!(rival.record.phase, Phase::Patrol);
        assert!(round.is_none());
        rival.record.phase = Phase::Defeated;
        rival.record.timer = 2;
        for _ in 0..10 {
            rival.tick(&world, Vec3::ZERO, 100, &mut round, &[], None);
        }
        assert_eq!(rival.record.timer, 1);
        assert_eq!(rival.record.phase, Phase::Defeated);
        rival.tick(&world, Vec3::X * 8., 100, &mut round, &[], None);
        assert_eq!(rival.record.phase, Phase::Patrol);
        assert_eq!(rival.record.position, rival.home);
        let mut bad = Record::encode(Some(rival.record));
        bad[28] = 1;
        assert!(Record::decode(&bad).is_err());
    }
    #[test]
    fn hidden_and_radar_shrink_the_acquire_radius() {
        let world = CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        // At 4.5m a normal hostile notices the player but Radar (4m) does not.
        let mut normal = Rival::new(Vec3::ZERO);
        let mut round = None;
        assert!(normal.tick_with_stealth(
            &world,
            Vec3::X * 4.5,
            100,
            &mut round,
            &[],
            None,
            false,
            5.
        ));
        assert_eq!(normal.record.phase, Phase::Engaged);
        let mut radar = Rival::new(Vec3::ZERO);
        let mut round = None;
        let acquired =
            radar.tick_with_stealth(&world, Vec3::X * 4.5, 100, &mut round, &[], None, false, 4.);
        assert!(!acquired);
        assert_eq!(radar.record.phase, Phase::Patrol);
        // Hidden at 1.5m stays unnoticed with the hidden+Radar radius; at 5m base
        // the same position would be acquired.
        let mut hidden = Rival::new(Vec3::ZERO);
        let mut round = None;
        assert!(!hidden.tick_with_stealth(
            &world,
            Vec3::X * 1.5,
            100,
            &mut round,
            &[],
            None,
            true,
            1.
        ));
        assert_eq!(hidden.record.phase, Phase::Patrol);
    }
}
