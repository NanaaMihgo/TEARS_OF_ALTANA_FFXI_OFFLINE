//! Engine bridge policy for finite cast owners. Native stop/release programs
//! retain their order and resources; cancellation-to-stop dispatch is authored.
use super::scheduler::{Evaluation, Track};
/// Stop future start/hold work at a host age, then append the evaluated native
/// finish hooks. Existing particles remain in the caller's simulation.
pub fn splice(
    tracks: &mut Vec<Track>,
    sounds: &mut Vec<super::scheduler::Sound>,
    finish: Evaluation,
    at: u16,
    window: u16,
) {
    for track in tracks.iter_mut() {
        track.commands.retain(|c| c.at < at);
        track.schedule.launches.retain(|c| c.at < at);
        track.schedule.stops.retain(|c| c.0 < at);
        track.schedule.handoffs.retain(|c| c.at < at);
    }
    sounds.retain(|s| s.at < at);
    for mut incoming in finish.tracks {
        let target = if let Some(index) = tracks
            .iter()
            .position(|t| t.swapped == incoming.swapped && t.target == incoming.target)
        {
            index
        } else {
            tracks.push(Track {
                swapped: incoming.swapped,
                target: incoming.target,
                schedule: Default::default(),
                commands: Vec::new(),
            });
            tracks.len() - 1
        };
        let track = &mut tracks[target];
        for mut command in incoming.commands.drain(..) {
            if let Some(tick) = command.at.checked_add(at).filter(|t| *t < window) {
                command.at = tick;
                track.commands.push(command);
            }
        }
        for mut launch in incoming.schedule.launches {
            if let Some(tick) = launch.at.checked_add(at).filter(|t| *t < window) {
                launch.at = tick;
                track.schedule.launches.push(launch);
            }
        }
        for (tick, generator) in incoming.schedule.stops {
            if let Some(tick) = tick.checked_add(at).filter(|t| *t < window) {
                track.schedule.stops.push((tick, generator));
            }
        }
        track.commands.sort_by_key(|c| c.at);
        track.schedule.launches.sort_by_key(|c| c.at);
        track.schedule.stops.sort_by_key(|c| c.0);
    }
    for mut sound in finish.sounds {
        if let Some(tick) = sound.at.checked_add(at).filter(|t| *t < window) {
            sound.at = tick;
            sounds.push(sound);
        }
    }
    sounds.sort_by_key(|s| s.at);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_emote_particle::{ActionCommand, ActionOp};
    fn track(commands: Vec<ActionCommand>) -> Track {
        Track {
            swapped: false,
            target: 0,
            schedule: Default::default(),
            commands,
        }
    }
    #[test]
    fn owned_action_cast_finish_truncates_future_staggers_and_keeps_equal_tick_stop_order() {
        let launch = |at, generator| ActionCommand {
            at,
            op: ActionOp::Launch {
                generator,
                duration: 1800,
            },
        };
        let mut tracks = vec![track(vec![launch(0, 0), launch(3, 1), launch(6, 2)])];
        let mut sounds = Vec::new();
        let finish = Evaluation {
            tracks: vec![track(vec![
                ActionCommand {
                    at: 0,
                    op: ActionOp::SoftStop(0),
                },
                ActionCommand {
                    at: 0,
                    op: ActionOp::HardStop(3),
                },
                launch(0, 4),
            ])],
            ..Default::default()
        };
        splice(&mut tracks, &mut sounds, finish, 4, 3600);
        assert_eq!(
            tracks[0].commands,
            vec![
                launch(0, 0),
                launch(3, 1),
                ActionCommand {
                    at: 4,
                    op: ActionOp::SoftStop(0)
                },
                ActionCommand {
                    at: 4,
                    op: ActionOp::HardStop(3)
                },
                launch(4, 4)
            ]
        );
    }
    #[test]
    fn owned_action_cast_late_completion_never_restarts_finite_hold_or_wraps_ticks() {
        let mut tracks = vec![track(Vec::new())];
        let mut sounds = Vec::new();
        let finish = Evaluation {
            tracks: vec![track(vec![ActionCommand {
                at: 110,
                op: ActionOp::SoftStop(0),
            }])],
            ..Default::default()
        };
        splice(&mut tracks, &mut sounds, finish, 3550, 3600);
        assert!(tracks[0].commands.is_empty());
    }
}
