//! Authority-side event-end placement (SPEC-event-host-state §2.4-2.6, §10).
//!
//! In the client, an event whose presentation-mode word carries bit 0x1 or
//! 0x4 leaves the player where the event put it: the event pose becomes the
//! real pose, and (bit 0x4) the position report tells the server. Bit 0x8000
//! puts every actor on the ground at the end (player characters within 50).
//!
//! The engine is the server, and its commands never carry client positions.
//! So when presentation reports that an event ended
//! (`Command::EndEvent`), the authority places the player itself:
//! - the event must be one the server started: the pending mission cue, the
//!   area's opening, or a development event the trusted host configured;
//! - the authority runs that event itself through its trusted [`Service`],
//!   from its own pre-event pose (play sends no movement while an event
//!   runs, so the authority's pose is the pre-event one) with the server's
//!   own parameters, over its own collision;
//! - the kept pose is grounded (within [`PC_GROUND_RANGE`] under 0x8000,
//!   within [`STAND_BAND`] otherwise) and must be standable, walkable and
//!   clear of interactable bodies, or it is refused and the player stays at
//!   the pre-event pose. Standable is `CollisionWorld::can_stand_at_event_end`:
//!   a near-vertical face no taller than a step does not hold the body off
//!   the pose, provided the player can walk out of it.
//!
//! The placed position is the authority's ordinary player position, so
//! Save/Continue persist it with no format change. NPC participants'
//! event poses are committed to the server's (transient) NPC positions when
//! they are visible and grounded; the server re-places NPCs from the area
//! definition whenever it loads the area, so they are never saved.
use crate::collision::CollisionWorld;
use glam::{Vec2, Vec3};

/// Op 0x38 bit 0x1: the player's event pose becomes its real pose.
pub const KEEP_PLAYER_POSE: u16 = 0x0001;
/// Op 0x38 bit 0x4: the player's real pose follows the event body.
pub const LIVE_PLAYER_POSITION: u16 = 0x0004;
/// Op 0x38 bit 0x8000: every actor is grounded at the end.
pub const END_GROUND_SNAP: u16 = 0x8000;
/// The client's bounded ground probe for player characters under 0x8000.
pub const PC_GROUND_RANGE: f32 = 50.;
/// Engine policy: without 0x8000 the kept pose must already stand on the
/// walkable ground (the authority's local-arrival height band).
pub const STAND_BAND: f32 = 1.;
/// Engine policy: an NPC participant's pose is committed only onto ground
/// this close below or above it (the client's NPC query is unbounded; the
/// server keeps its own position rather than drop an NPC through a floor).
pub const NPC_GROUND_BAND: f32 = 2.;

/// One event the authority runs itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Zone (area ordinal) and event id.
    pub zone: u16,
    pub event: u16,
    /// The server's event parameters.
    pub params: [i32; 8],
    /// The area's opening (its choices take the highlighted option; other
    /// events take the first option not yet picked, as the check route).
    pub opening: bool,
    /// The authority's pre-event player pose (world frame).
    pub player: (Vec3, f32),
    /// The server-placed NPCs (id, name, position).
    pub npcs: Vec<(u32, String, Vec3)>,
}

/// An NPC participant's end pose, as the run reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NpcEnd {
    pub id: u32,
    pub position: Vec3,
    pub hidden: bool,
    pub floating: bool,
}

/// What the authority's own run of an event ended with.
#[derive(Debug, Clone, PartialEq)]
pub struct End {
    /// The run reached the event's end.
    pub finished: bool,
    /// The combined mode word at teardown.
    pub mode: u16,
    /// Bits 0x1/0x4: the kept player pose (world frame), already grounded
    /// within 50 when `grounded`.
    pub player: Option<(Vec3, f32)>,
    pub grounded: bool,
    /// The pose was on another area's stage (ops 0x34/0x35): not kept.
    pub in_other_area: bool,
    pub npcs: Vec<NpcEnd>,
}

/// The trusted host's event runner: session configuration, never a command
/// or save field.
pub trait Service: Send + Sync {
    /// Run `run` to its end over `collision`.
    fn run(&self, run: &Run, collision: &CollisionWorld) -> Result<End, String>;
    /// Development routes (`--play-event`, `--verify-event`) start events no
    /// server rule names; the trusted host configures their parameters.
    fn development_params(&self, _zone: u16, _event: u16) -> Option<[i32; 8]> {
        None
    }
}

/// Why a kept pose was not applied. The player stays at its pre-event pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not an event the server started.
    NotStarted,
    /// The session has no event runner.
    NoService,
    /// The run failed or did not reach the end.
    RunFailed,
    /// The kept pose was on another area's stage.
    OtherArea,
    /// Not finite.
    Invalid,
    /// No walkable ground within the band below the pose.
    NoGround,
    /// The ground is not standable there, or an interactable body blocks it.
    Blocked,
    /// The character cannot be relocated now (dead, casting, airborne...).
    Unsafe,
}

/// The authority's placement at an event's end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// No keep bit: the player is back at (still at) its pre-event pose.
    Returned,
    /// The player now stands at the kept pose.
    Placed {
        position: Vec3,
        heading: f32,
        /// Grounded by bit 0x8000 (else by the authority's stand band).
        snapped: bool,
    },
    /// Refused; the player stays at its pre-event pose.
    Refused(Refusal),
}

/// The last event end the authority handled (transient, never saved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    /// Counts the reports, so a presenter sees each once.
    pub serial: u64,
    pub zone: u16,
    pub event: u16,
    /// The mode word at teardown (0 when the event did not run).
    pub mode: u16,
    /// The pre-event pose.
    pub before: (Vec3, f32),
    pub outcome: Outcome,
    /// NPC participants whose end positions were committed.
    pub npcs_committed: u16,
}

impl Report {
    /// The player's pose after the placement.
    pub fn after(&self) -> (Vec3, f32) {
        match self.outcome {
            Outcome::Placed {
                position, heading, ..
            } => (position, heading),
            _ => self.before,
        }
    }

    /// One line for reports.
    pub fn line(&self) -> String {
        let pose = |(p, h): (Vec3, f32)| format!("({:.3}, {:.3}, {:.3}) h {:.3}", p.x, p.y, p.z, h);
        let outcome = match self.outcome {
            Outcome::Returned => "returned (no keep bit)".to_string(),
            Outcome::Placed { snapped, .. } => format!(
                "placed ({})",
                if snapped {
                    "bit 8000 ground snap"
                } else {
                    "stand band"
                }
            ),
            Outcome::Refused(why) => format!("refused {why:?}; pre-event pose kept"),
        };
        format!(
            "{}/{} word {:#06x}: before {} after {}: {outcome}; {} NPC end positions committed",
            self.zone,
            self.event,
            self.mode,
            pose(self.before),
            pose(self.after()),
            self.npcs_committed
        )
    }
}

/// Wrap a heading to (-pi, pi].
pub fn wrap_heading(h: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut a = h % TAU;
    if a > PI {
        a -= TAU;
    }
    if a <= -PI {
        a += TAU;
    }
    a
}

/// The kept pose on the walkable ground, per the end word: under 0x8000 the
/// run grounded it within 50 already (and it is re-probed within 50 here);
/// otherwise the ground must lie within [`STAND_BAND`] below or above it.
pub fn ground_kept(
    collision: &CollisionWorld,
    position: Vec3,
    mode: u16,
) -> Result<(Vec3, bool), Refusal> {
    if !position.is_finite() {
        return Err(Refusal::Invalid);
    }
    let snap = mode & END_GROUND_SNAP != 0;
    let range = if snap { PC_GROUND_RANGE } else { STAND_BAND };
    let hit = collision
        .ground(Vec2::new(position.x, position.z), position.y + STAND_BAND)
        .filter(|g| (g.height - position.y).abs() <= range)
        .ok_or(Refusal::NoGround)?;
    let grounded = Vec3::new(position.x, hit.height, position.z);
    if !collision.can_stand_at_event_end(grounded) {
        return Err(Refusal::Blocked);
    }
    Ok((grounded, snap))
}

/// An NPC participant's committed position: on the ground within
/// [`NPC_GROUND_BAND`] (a floating NPC keeps its height), or `None`.
pub fn ground_npc(collision: &CollisionWorld, npc: &NpcEnd) -> Option<Vec3> {
    if npc.hidden || !npc.position.is_finite() {
        return None;
    }
    if npc.floating {
        return Some(npc.position);
    }
    collision
        .ground(
            Vec2::new(npc.position.x, npc.position.z),
            npc.position.y + NPC_GROUND_BAND,
        )
        .filter(|g| (g.height - npc.position.y).abs() <= NPC_GROUND_BAND)
        .map(|g| Vec3::new(npc.position.x, g.height, npc.position.z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(y: f32) -> CollisionWorld {
        CollisionWorld::new([
            [[-50., y, -50.], [50., y, 50.], [50., y, -50.]],
            [[-50., y, -50.], [-50., y, 50.], [50., y, 50.]],
        ])
    }

    #[test]
    fn kept_pose_grounds_within_fifty_only_under_bit_8000() {
        let world = floor(0.);
        let high = Vec3::new(3., 20., 4.);
        assert_eq!(
            ground_kept(&world, high, 0x2013 | END_GROUND_SNAP),
            Ok((Vec3::new(3., 0., 4.), true))
        );
        assert_eq!(ground_kept(&world, high, 0x2013), Err(Refusal::NoGround));
        assert_eq!(
            ground_kept(&world, Vec3::new(3., 0.4, 4.), 0x2013),
            Ok((Vec3::new(3., 0., 4.), false))
        );
        assert_eq!(
            ground_kept(&world, Vec3::new(3., 60., 4.), END_GROUND_SNAP),
            Err(Refusal::NoGround)
        );
        assert_eq!(
            ground_kept(&world, Vec3::new(80., 0., 4.), 0x2013),
            Err(Refusal::NoGround)
        );
        assert_eq!(
            ground_kept(&world, Vec3::new(f32::NAN, 0., 4.), 0x2013),
            Err(Refusal::Invalid)
        );
    }

    #[test]
    fn npc_commit_needs_a_visible_actor_on_near_ground() {
        let world = floor(0.);
        let npc = |position, hidden, floating| NpcEnd {
            id: 0x0100_0001,
            position,
            hidden,
            floating,
        };
        assert_eq!(
            ground_npc(&world, &npc(Vec3::new(1., 0.5, 1.), false, false)),
            Some(Vec3::new(1., 0., 1.))
        );
        assert_eq!(
            ground_npc(&world, &npc(Vec3::new(1., 0.5, 1.), true, false)),
            None
        );
        assert_eq!(
            ground_npc(&world, &npc(Vec3::new(1., 9., 1.), false, false)),
            None
        );
        assert_eq!(
            ground_npc(&world, &npc(Vec3::new(1., 9., 1.), false, true)),
            Some(Vec3::new(1., 9., 1.))
        );
    }

    #[test]
    fn report_line_names_both_poses_and_the_outcome() {
        let report = Report {
            serial: 1,
            zone: 230,
            event: 503,
            mode: 0x2003,
            before: (Vec3::new(1., 0., 2.), 0.5),
            outcome: Outcome::Placed {
                position: Vec3::new(4., 0., 5.),
                heading: 1.,
                snapped: false,
            },
            npcs_committed: 2,
        };
        assert_eq!(
            report.line(),
            "230/503 word 0x2003: before (1.000, 0.000, 2.000) h 0.500 after (4.000, 0.000, 5.000) h 1.000: placed (stand band); 2 NPC end positions committed"
        );
        assert!((wrap_heading(std::f32::consts::TAU + 0.5) - 0.5).abs() < 1e-5);
        assert!((wrap_heading(-4.) - (std::f32::consts::TAU - 4.)).abs() < 1e-5);
    }
}
