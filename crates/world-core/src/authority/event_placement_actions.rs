//! `Command::EndEvent`: the authority's own event-end placement
//! (`crate::event_placement`, SPEC-event-host-state §2.4-2.6).
use super::*;
use crate::event_placement::{self as ep, Outcome, Refusal};

impl Authority {
    /// The presented event `zone`/`event` ended: run it here and place the
    /// player at its kept end pose, or keep the pre-event pose. Always
    /// leaves a fresh [`State::event_placement`] report.
    pub(super) fn end_event(&mut self, zone: u16, event: u16) -> bool {
        let before = (self.state.player.position, self.state.player.heading);
        let serial = self
            .state
            .event_placement
            .map_or(1, |r| r.serial.wrapping_add(1));
        let (mode, outcome, npcs_committed) = self.place_event_end(zone, event, before);
        self.state.event_placement = Some(ep::Report {
            serial,
            zone,
            event,
            mode,
            before,
            outcome,
            npcs_committed,
        });
        true
    }

    /// The server's parameters for `zone`/`event` when the server started
    /// it: the pending mission cue, the area's opening, or a development
    /// event the trusted host configured. `None`: not started here.
    fn started_event_params(&self, zone: u16, event: u16) -> Option<([i32; 8], bool)> {
        let binding = self.state.area.as_ref()?.binding();
        if binding.area_ordinal != zone {
            return None;
        }
        if let Some(cue) = self
            .state
            .mission_pending
            .filter(|c| c.zone == zone && c.event == event)
        {
            return Some((cue.params, false));
        }
        if crate::opening::event_for(binding.scene, binding.area_ordinal)
            .is_some_and(|o| o.event == event)
        {
            return Some((
                crate::opening::params(
                    self.state
                        .career
                        .main()
                        .unwrap_or(crate::jobs::Job::Warrior),
                ),
                true,
            ));
        }
        self.event_service
            .as_ref()?
            .development_params(zone, event)
            .map(|p| (p, false))
    }

    fn place_event_end(
        &mut self,
        zone: u16,
        event: u16,
        before: (Vec3, f32),
    ) -> (u16, Outcome, u16) {
        let refused = |why| (0, Outcome::Refused(why), 0);
        let Some((params, opening)) = self.started_event_params(zone, event) else {
            return refused(Refusal::NotStarted);
        };
        let Some(service) = self.event_service.clone() else {
            return refused(Refusal::NoService);
        };
        let run = ep::Run {
            zone,
            event,
            params,
            opening,
            player: before,
            npcs: self
                .state
                .npcs
                .iter()
                .map(|n| (n.id, n.name.clone(), n.position))
                .collect(),
        };
        let collision = self.state.collision.clone();
        let end = match service.run(&run, &collision) {
            Ok(end) if end.finished => end,
            Ok(_) => return refused(Refusal::RunFailed),
            Err(_) => return refused(Refusal::RunFailed),
        };
        // NPC participants commit their event positions whatever the bits
        // (§2.5), onto the server's transient NPC positions.
        let mut committed = 0u16;
        for npc in &end.npcs {
            let Some(position) = ep::ground_npc(&collision, npc) else {
                continue;
            };
            if let Some(n) = self.state.npcs.iter_mut().find(|n| n.id == npc.id) {
                if n.position.distance_squared(position) > 1e-8 {
                    n.position = position;
                    committed = committed.saturating_add(1);
                }
            }
        }
        let outcome = match end.player {
            None if end.in_other_area => Outcome::Refused(Refusal::OtherArea),
            None => Outcome::Returned,
            Some((_, heading)) if !heading.is_finite() => Outcome::Refused(Refusal::Invalid),
            Some((position, heading)) => match ep::ground_kept(&collision, position, end.mode) {
                Err(why) => Outcome::Refused(why),
                Ok((grounded, snapped)) => {
                    let heading = ep::wrap_heading(heading);
                    match self.state.supported_destination(grounded, true) {
                        Err(error) if error.contains("safe grounded") => {
                            Outcome::Refused(Refusal::Unsafe)
                        }
                        Err(_) => Outcome::Refused(Refusal::Blocked),
                        Ok(_) => match self.relocate_to(grounded, heading, true) {
                            Ok(()) => Outcome::Placed {
                                position: self.state.player.position,
                                heading: self.state.player.heading,
                                snapped,
                            },
                            Err(_) => Outcome::Refused(Refusal::Blocked),
                        },
                    }
                }
            },
        };
        (end.mode, outcome, committed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_placement::{End, NpcEnd, Run, Service};
    use std::sync::{Arc, Mutex};

    const NPC: u32 = 0x010e_6010;

    /// A trusted runner that ends every event with a fixed result and
    /// records the runs it was given.
    struct Fixed {
        end: End,
        runs: Mutex<Vec<Run>>,
        development: Option<(u16, u16)>,
    }
    impl Service for Fixed {
        fn run(&self, run: &Run, _: &CollisionWorld) -> Result<End, String> {
            self.runs.lock().unwrap().push(run.clone());
            Ok(self.end.clone())
        }
        fn development_params(&self, zone: u16, event: u16) -> Option<[i32; 8]> {
            (self.development == Some((zone, event))).then_some([7; 8])
        }
    }

    fn end(player: Option<(Vec3, f32)>, mode: u16) -> End {
        End {
            finished: true,
            mode,
            player,
            grounded: false,
            in_other_area: false,
            npcs: vec![NpcEnd {
                id: NPC,
                position: Vec3::new(6., 0.2, 6.),
                hidden: false,
                floating: false,
            }],
        }
    }

    /// Southern San d'Oria (230) on a flat floor at height 0 with a wall
    /// block at x 20..22 and one interactable NPC.
    fn sandoria() -> Authority {
        sandoria_on(Vec::new())
    }

    /// [`sandoria`] with `extra` triangles over the floor.
    fn sandoria_on(extra: Vec<[[f32; 3]; 3]>) -> Authority {
        let scene = crate::campaign::SOUTHERN_SAN_DORIA;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: 230,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![crate::area::Actor {
                    id: NPC,
                    source_row: 16,
                    name: "Guard".into(),
                    home: Vec3::new(8., 0., 8.),
                    radius: 0.3,
                    height: 1.8,
                    role: crate::area::Role::Interactable,
                }],
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new(
                [
                    [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                    [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
                ]
                .into_iter()
                .chain(extra),
            ),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    fn with(end: End) -> (Authority, Arc<Fixed>) {
        let service = Arc::new(Fixed {
            end,
            runs: Mutex::new(Vec::new()),
            development: Some((230, 17)),
        });
        (sandoria().with_event_service(service.clone()), service)
    }

    fn send(host: &mut Authority, command: Command) {
        let sequence = host.next_sequence;
        host.request(Request { sequence, command }).unwrap();
    }

    #[test]
    fn end_event_command_round_trips_on_the_wire() {
        let request = Request {
            sequence: 9,
            command: Command::EndEvent {
                zone: 230,
                event: 503,
            },
        };
        let bytes = request.encode().unwrap();
        assert_eq!(bytes[9], 127);
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        let mut extra = bytes;
        extra[24] = 1;
        assert!(Request::decode(&extra).is_err());
    }

    #[test]
    fn kept_pose_moves_the_authority_player_from_its_own_run() {
        let kept = Vec3::new(12., 0.3, -4.);
        let (mut host, service) = with(end(Some((kept, 1.25)), 0x2013));
        let before = host.state.player.position;
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        let report = host.state.event_placement.unwrap();
        assert_eq!(
            report.outcome,
            Outcome::Placed {
                position: Vec3::new(12., 0., -4.),
                heading: 1.25,
                snapped: false,
            }
        );
        assert_eq!(report.before.0, before);
        assert_eq!(host.state.player.position, Vec3::new(12., 0., -4.));
        assert_eq!(host.state.player.heading, 1.25);
        // The run started from the authority's own pre-event pose with the
        // server's opening parameters.
        let runs = service.runs.lock().unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].player.0, before);
        assert_eq!(
            runs[0].params,
            crate::opening::params(crate::jobs::Job::Warrior)
        );
        // The NPC participant's end position is committed, grounded.
        assert_eq!(report.npcs_committed, 1);
        let npc = host.state.npcs.iter().find(|n| n.id == NPC).unwrap();
        assert_eq!(npc.position, Vec3::new(6., 0., 6.));
    }

    #[test]
    fn kept_pose_at_a_stair_foot_is_placed_beside_an_outward_leaning_riser() {
        // Heavens Tower 242/153 and seven other Star Sibyl scenes end at the
        // foot of the Vestal Chamber stair, 0.115 from a 0.25 m riser whose
        // bottom edge leans 0.5 mm outward. The body sphere touches that
        // step edge, which is no obstruction: the pose is placed exactly.
        let (bottom, top, high) = (20.1255, 20.125, 0.25);
        let stair = vec![
            [[10., 0., bottom], [14., high, top], [14., 0., bottom]],
            [[10., 0., bottom], [10., high, top], [14., high, top]],
            [[10., high, top], [14., high, 22.], [14., high, top]],
            [[10., high, top], [10., high, 22.], [14., high, 22.]],
        ];
        let kept = Vec3::new(12., 0., 20.01);
        let service = Arc::new(Fixed {
            end: end(Some((kept, 3.077)), 0x2003),
            runs: Mutex::new(Vec::new()),
            development: None,
        });
        let mut host = sandoria_on(stair).with_event_service(service);
        // The strict body stands there too now: the riser has walkable
        // ground on top within a step, so it touches the front of a step
        // (`CollisionWorld::step_contact`), not a wall.
        assert!(host.state.collision.can_stand(kept, 0.3));
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        let report = host.state.event_placement.unwrap();
        assert_eq!(
            report.outcome,
            Outcome::Placed {
                position: kept,
                heading: 3.077,
                snapped: false,
            }
        );
        assert_eq!(host.state.player.position, kept);
        // The ordinary same-area relocation keeps its strict body test.
        let mut other = sandoria_on(vec![
            [[10., 0., bottom], [14., high, top], [14., 0., bottom]],
            [[10., 0., bottom], [10., high, top], [14., high, top]],
        ]);
        assert!(other.relocate_within_area(kept, 0.).is_err());
    }

    #[test]
    fn without_a_keep_bit_the_player_stays_at_the_pre_event_pose() {
        let (mut host, _) = with(end(None, 0x2012));
        let before = (host.state.player.position, host.state.player.heading);
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        let report = host.state.event_placement.unwrap();
        assert_eq!(report.outcome, Outcome::Returned);
        assert_eq!(report.after(), before);
        assert_eq!(
            (host.state.player.position, host.state.player.heading),
            before
        );
    }

    #[test]
    fn invalid_kept_poses_are_refused_and_keep_the_pre_event_pose() {
        for (pose, mode, why) in [
            // 30 above the floor without the ground-snap bit.
            ((Vec3::new(5., 30., 5.), 0.), 0x2013, Refusal::NoGround),
            // Off the walkable ground altogether.
            ((Vec3::new(500., 0., 5.), 0.), 0x2013, Refusal::NoGround),
            // Inside the interactable NPC's body.
            ((Vec3::new(8., 0., 8.), 0.), 0x2013, Refusal::Blocked),
            ((Vec3::new(f32::NAN, 0., 5.), 0.), 0x2013, Refusal::Invalid),
            (
                (Vec3::new(5., 0., 5.), f32::INFINITY),
                0x2013,
                Refusal::Invalid,
            ),
        ] {
            let mut e = end(Some(pose), mode);
            e.npcs.clear();
            let (mut host, _) = with(e);
            let before = (host.state.player.position, host.state.player.heading);
            send(
                &mut host,
                Command::EndEvent {
                    zone: 230,
                    event: 503,
                },
            );
            let report = host.state.event_placement.unwrap();
            assert_eq!(report.outcome, Outcome::Refused(why), "{pose:?}");
            assert_eq!(report.after(), before);
            assert_eq!(
                (host.state.player.position, host.state.player.heading),
                before
            );
        }
    }

    #[test]
    fn ground_snap_bit_grounds_the_kept_pose_within_fifty() {
        let (mut host, _) = with(end(Some((Vec3::new(5., 30., 5.), 0.)), 0x8013));
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        assert_eq!(
            host.state.event_placement.unwrap().outcome,
            Outcome::Placed {
                position: Vec3::new(5., 0., 5.),
                heading: 0.,
                snapped: true,
            }
        );
    }

    #[test]
    fn only_events_the_server_started_are_placed() {
        let kept = Vec3::new(12., 0., -4.);
        // Another zone, an event no rule starts, and an absent runner.
        for (zone, event) in [(231, 503), (230, 99)] {
            let (mut host, service) = with(end(Some((kept, 0.)), 0x2013));
            let before = host.state.player.position;
            send(&mut host, Command::EndEvent { zone, event });
            let report = host.state.event_placement.unwrap();
            assert_eq!(report.outcome, Outcome::Refused(Refusal::NotStarted));
            assert_eq!(host.state.player.position, before);
            assert!(service.runs.lock().unwrap().is_empty());
        }
        let mut bare = sandoria();
        send(
            &mut bare,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        assert_eq!(
            bare.state.event_placement.unwrap().outcome,
            Outcome::Refused(Refusal::NoService)
        );
        // A development event the trusted host configured runs with its
        // parameters; a pending mission cue runs with the cue's.
        let (mut host, service) = with(end(Some((kept, 0.)), 0x2013));
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 17,
            },
        );
        assert!(matches!(
            host.state.event_placement.unwrap().outcome,
            Outcome::Placed { .. }
        ));
        assert_eq!(service.runs.lock().unwrap()[0].params, [7; 8]);
        let (mut host, service) = with(end(Some((kept, 0.)), 0x2013));
        let cue = crate::nation_events::Cue {
            nation: crate::other_nations::Nation::Bastok,
            rank: 1,
            step: 0,
            advances: true,
            zone: 230,
            event: 600,
            params: [3; 8],
            outcome: crate::nation_events::Outcome::Always,
        };
        host.state.mission_pending = Some(cue);
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 600,
            },
        );
        assert_eq!(service.runs.lock().unwrap()[0].params, [3; 8]);
        // Each report is fresh.
        let first = host.state.event_placement.unwrap().serial;
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 600,
            },
        );
        assert_eq!(host.state.event_placement.unwrap().serial, first + 1);
    }

    #[test]
    fn a_run_that_does_not_finish_or_ends_elsewhere_keeps_the_pre_event_pose() {
        let mut unfinished = end(Some((Vec3::new(12., 0., -4.), 0.)), 0x2013);
        unfinished.finished = false;
        let mut away = end(None, 0x2013);
        away.in_other_area = true;
        for (e, why) in [(unfinished, Refusal::RunFailed), (away, Refusal::OtherArea)] {
            let (mut host, _) = with(e);
            let before = host.state.player.position;
            send(
                &mut host,
                Command::EndEvent {
                    zone: 230,
                    event: 503,
                },
            );
            assert_eq!(
                host.state.event_placement.unwrap().outcome,
                Outcome::Refused(why)
            );
            assert_eq!(host.state.player.position, before);
        }
    }

    #[test]
    fn the_placed_pose_survives_checkpoint_and_restore_exactly() {
        let (mut host, _) = with(end(Some((Vec3::new(12.25, 0.1, -4.5), 2.5)), 0x2013));
        send(
            &mut host,
            Command::EndEvent {
                zone: 230,
                event: 503,
            },
        );
        let placed = (host.state.player.position, host.state.player.heading);
        let checkpoint = host.checkpoint();
        let mut other = sandoria();
        other.restore(checkpoint).unwrap();
        assert_eq!(
            (other.state.player.position, other.state.player.heading),
            placed
        );
        assert_eq!(placed, (Vec3::new(12.25, 0., -4.5), 2.5));
    }
}
