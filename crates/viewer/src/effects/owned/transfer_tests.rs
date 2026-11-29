//! Gameplay routing of scheduler 3F transitions
//! (SPEC-action-3f-active-transfer) onto owned track simulations.
use super::*;

const FE00: u16 = 0;
const FE10: u16 = 1;
const SHARED: u16 = 2;

/// fe00 and fe10 take the clone branch; sh00 is shared non-attached FROM.
fn generator(g: u16) -> Option<([u8; 4], px::TransferBranch)> {
    match g {
        FE00 => Some((*b"fe00", px::TransferBranch::Clone)),
        FE10 => Some((*b"fe10", px::TransferBranch::Clone)),
        SHARED => Some((*b"sh00", px::TransferBranch::Shared)),
        _ => None,
    }
}

fn name(g: u16) -> [u8; 4] {
    generator(g).unwrap().0
}

fn track(swapped: bool, target: usize, launches: &[(u16, u16)]) -> vm::Track {
    vm::Track {
        swapped,
        target,
        schedule: Default::default(),
        commands: launches
            .iter()
            .map(|&(at, generator)| px::ActionCommand {
                at,
                op: px::ActionOp::Launch {
                    generator,
                    duration: 10,
                },
            })
            .collect(),
    }
}

fn transition(at: u16, from: u16, to: u16, linked: bool) -> vm::TransitionRequest {
    vm::TransitionRequest {
        at,
        owner: 0,
        source: 1,
        target: 2,
        from: name(from),
        to: name(to),
        swapped: false,
        track_target: 0,
        after: 1,
        generators: linked.then_some((from, to)),
    }
}

fn route(
    transitions: &[vm::TransitionRequest],
    tracks: &[vm::Track],
    owned: &[Option<usize>],
    earlier: impl Fn([u8; 4], bool) -> bool,
    offset: u16,
) -> (Vec<Vec<px::ActionTransfer>>, TransferCensus) {
    let count = owned.iter().flatten().count();
    route_transitions(
        transitions,
        tracks,
        owned,
        count,
        generator,
        earlier,
        // fe10 stands in for a TO needing an unimplemented inheritance op
        // only when entered from sh00.
        |from, to| (from == SHARED && to == FE00).then(|| "refused".to_string()),
        offset,
        100,
    )
}

#[test]
fn linked_3f_lands_on_the_caller_track_in_tick_order() {
    let tracks = [track(true, 0, &[]), track(false, 0, &[(2, FE00)])];
    let transitions = [
        transition(9, FE00, FE10, true),
        transition(4, FE00, FE10, true),
    ];
    let (routed, census) = route(&transitions, &tracks, &[Some(0), Some(1)], |_, _| false, 0);
    assert!(
        routed[0].is_empty(),
        "the swapped track holds no caller work"
    );
    let at: Vec<u16> = routed[1].iter().map(|t| t.at).collect();
    assert_eq!(at, [4, 9]);
    assert_eq!(
        routed[1][0],
        px::ActionTransfer {
            at: 4,
            after: 1,
            from: FE00,
            to: FE10,
        }
    );
    assert_eq!(
        census,
        TransferCensus {
            applied: 2,
            ..Default::default()
        }
    );
}

#[test]
fn unlinked_or_untracked_3f_is_counted_never_dropped() {
    let tracks = [track(false, 0, &[(2, FE00)])];
    // Unlinked, FROM launched at or before the 3F: active work missed.
    let (routed, census) = route(
        &[transition(2, FE00, FE10, false)],
        &tracks,
        &[Some(0)],
        |_, _| false,
        0,
    );
    assert!(routed[0].is_empty());
    assert_eq!(census.unsupported, 1);
    // Unlinked before FROM's launch, with no other run: a proven no-op.
    let (_, census) = route(
        &[transition(1, FE00, FE10, false)],
        &tracks,
        &[Some(0)],
        |_, _| false,
        0,
    );
    assert_eq!((census.empty, census.unsupported), (1, 0));
    // An earlier run by this source may hold FROM: not proven empty.
    let (_, census) = route(
        &[transition(1, FE00, FE10, false)],
        &tracks,
        &[Some(0)],
        |n, any| n == *b"fe00" && !any,
        0,
    );
    assert_eq!(census.unsupported, 1);
    // Linked, but no owned track simulates the caller's work (a Fire run,
    // or a target outside the accepted set).
    let (routed, census) = route(
        &[transition(5, FE00, FE10, true)],
        &tracks,
        &[None],
        |_, _| false,
        0,
    );
    assert!(routed.is_empty());
    assert_eq!((census.applied, census.unsupported), (0, 1));
    // A link outside the particle set is not presentable.
    let mut outside = transition(5, FE00, FE10, true);
    outside.generators = Some((FE00, 9));
    let (routed, census) = route(&[outside], &tracks, &[Some(0)], |_, _| false, 0);
    assert!(routed[0].is_empty());
    assert_eq!(census.unsupported, 1);
}

#[test]
fn work_another_simulation_may_hold_is_counted_partial() {
    // Clone FROM launched on the swapped track stays in its own selector
    // scope: not partial.
    let tracks = [
        track(false, 0, &[]),
        track(true, 0, &[(0, FE00), (0, SHARED)]),
    ];
    let (_, census) = route(
        &[transition(3, FE00, FE10, true)],
        &tracks,
        &[Some(0), Some(1)],
        |_, _| false,
        0,
    );
    assert_eq!((census.applied, census.partial), (1, 0));
    // Shared FROM launched on another track of this run: partial.
    let (routed, census) = route(
        &[transition(3, SHARED, FE10, true)],
        &tracks,
        &[Some(0), Some(1)],
        |_, _| false,
        0,
    );
    assert_eq!(routed[0].len(), 1);
    assert_eq!((census.applied, census.partial), (1, 1));
    // Clone FROM another live run by this source launched: partial.
    let (_, census) = route(
        &[transition(3, FE00, FE10, true)],
        &tracks,
        &[Some(0), Some(1)],
        |n, any| n == *b"fe00" && !any,
        0,
    );
    assert_eq!((census.applied, census.partial), (1, 1));
}

#[test]
fn a_transfer_the_simulation_would_refuse_is_counted_not_scheduled() {
    let tracks = [track(false, 0, &[(1, SHARED)])];
    // Active FROM: the refusal is counted, the gameplay runtime never fails.
    let (routed, census) = route(
        &[transition(2, SHARED, FE00, true)],
        &tracks,
        &[Some(0)],
        |_, _| false,
        0,
    );
    assert!(routed[0].is_empty());
    assert_eq!((census.applied, census.unsupported), (0, 1));
    // Before FROM's launch there is nothing to refuse: a no-op.
    let (routed, census) = route(
        &[transition(0, SHARED, FE00, true)],
        &tracks,
        &[Some(0)],
        |_, _| false,
        0,
    );
    assert!(routed[0].is_empty());
    assert_eq!((census.empty, census.unsupported), (1, 0));
}

#[test]
fn finish_offset_shifts_ticks_and_the_window_drops_late_3f() {
    let tracks = [track(false, 0, &[])];
    let (routed, census) = route(
        &[
            transition(3, FE00, FE10, true),
            transition(60, FE00, FE10, true),
        ],
        &tracks,
        &[Some(0)],
        |_, _| false,
        50,
    );
    assert_eq!(routed[0].len(), 1);
    assert_eq!(routed[0][0].at, 53);
    assert_eq!(census.applied, 1);
}

#[test]
fn gameplay_start_of_an_unlinked_3f_with_empty_registry_is_counted() {
    let (mut owned, poses, accepted) = tests::hold_fixture();
    let program = std::sync::Arc::make_mut(&mut owned.cache).entries[0]
        .program
        .as_mut()
        .unwrap();
    program.programs[0].commands = vec![vm::Instruction {
        opcode: 0x3f,
        delay: 0,
        duration: 0,
        args: vec![
            u32::from_le_bytes(*b"fe00"),
            0,
            u32::from_le_bytes(*b"fe10"),
            0,
            0,
        ],
        link: None,
        issue: None,
    }];
    owned.reconcile_lives(&poses);
    owned.add(accepted, &poses);
    assert_eq!(owned.running.len(), 1);
    assert!(owned.running[0]
        .tracks
        .iter()
        .all(|t| t.transfers.is_empty()));
    assert_eq!(
        owned.transfer_census(),
        TransferCensus {
            empty: 1,
            ..Default::default()
        }
    );
}
