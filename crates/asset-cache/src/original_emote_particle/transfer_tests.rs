//! Scheduler 3F active generator transfer (SPEC-action-3f-active-transfer).
use super::*;

const FE00: u16 = 0;
const FE10: u16 = 1;
const DEATH: u16 = 2;
const FE10_START: [f32; 3] = [-0.1116, -0.2, 0.3193];

fn op(code: u8, args: &[u32]) -> Op {
    Op {
        code,
        reg: 0,
        args: args.to_vec(),
    }
}

fn visual() -> Visual {
    let quad = [
        ([0., 0., 0.], 0x8080_8080, [0., 0.], 0),
        ([1., 0., 0.], 0x8080_8080, [1., 0.], 0),
        ([0., 1., 0.], 0x8080_8080, [0., 1.], 0),
    ]
    .to_vec();
    let (layer, frames) = visual_layer(
        &Geometry {
            frames: vec![quad],
            images: vec![white()],
        },
        false,
    )
    .unwrap();
    Visual {
        name: *b"test",
        kind: VisualKind::Mesh,
        frames,
        layer: crate::held::Held::new(layer),
        targets: Vec::new(),
        mmb_sections: Vec::new(),
    }
}

fn generator(
    name: &[u8; 4],
    interval: i16,
    flags: u32,
    life: i16,
    position: [f32; 3],
) -> Generator {
    let point = Point {
        index: 0,
        bone: 0,
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    Generator {
        name: *name,
        // Anchor mode 1: attached to the caller's source actor.
        anchor: 1,
        caster: point,
        target: point,
        interval: [interval, 0],
        flags,
        scale_factors: [0.; 2],
        create: Create {
            flags: 0x0100_0000,
            position,
            kind: 0x0b,
            life,
            life_random: 0,
        },
        visual: Some(0),
        wave: None,
        ops: [vec![op(0x11, &[0x3ff])], Vec::new(), Vec::new(), Vec::new()],
    }
}

/// ken1's fe00 -> fe10 shape: fe00 single persistent (0x400, life 204) at
/// local (1, 2, 3) with a death burst; fe10 interval 79, life 50, count 0.
fn fixture() -> Particles {
    let mut fe00 = generator(b"fe00", 203, GEN_KEEP_ONE, 204, [1., 2., 3.]);
    fe00.ops[Section::Init as usize] = vec![op(0x09, &[0.5f32.to_bits(), 0, 0])];
    fe00.ops[Section::Death as usize] = vec![op(0x01, &[0, u32::from(DEATH) + 1])];
    let mut fe10 = generator(b"fe10", 79, 0, 50, FE10_START);
    fe10.ops[Section::Init as usize] = vec![op(0x30, &[0.25f32.to_bits()])];
    Particles {
        visuals: vec![visual()],
        curves: Vec::new(),
        generators: vec![fe00, fe10, generator(b"dth0", 0, 0, 10, [0.; 3])],
    }
}

fn pose() -> Pose<'static> {
    Pose {
        world: Mat4::from_translation(Vec3::new(10., 0., 0.)),
        bones: &[],
        size: 1.,
        light: None,
        ground: None,
    }
}

fn launch(generator: u16) -> ActionCommand {
    ActionCommand {
        at: 0,
        op: ActionOp::Launch {
            generator,
            duration: 100,
        },
    }
}

fn advance(
    sim: &mut Simulation,
    set: &Particles,
    commands: &[ActionCommand],
    transfers: &[ActionTransfer],
    tick: u32,
) -> Result<(), String> {
    let p = pose();
    sim.advance_event_actions_between_points(set, commands, transfers, tick, &p, &p, &[], &[], None)
}

fn world(sim: &Simulation, p: &Particle) -> Vec3 {
    sim.instance_frame(p).transform_point3(p.position)
}

fn of(sim: &Simulation, generator: u16) -> Vec<&Particle> {
    sim.particles
        .iter()
        .filter(|p| p.generator == usize::from(generator))
        .collect()
}

#[test]
fn transfer_fixture_bears_one_fe10_at_its_own_start_in_the_clone_frame() {
    let set = fixture();
    let commands = [launch(FE00)];
    let transfers = [ActionTransfer {
        at: 4,
        after: 0,
        from: FE00,
        to: FE10,
    }];
    let mut sim = Simulation::new(7);
    advance(&mut sim, &set, &commands, &transfers, 4).unwrap();
    let old = of(&sim, FE00);
    assert_eq!(old.len(), 1);
    assert!((world(&sim, old[0]) - Vec3::new(11., 2., 3.)).length() < 1e-5);
    advance(&mut sim, &set, &commands, &transfers, 5).unwrap();
    // Exactly one fe10 particle; fe00 and its death burst are gone.
    assert_eq!(sim.particles.len(), 1);
    let p = &sim.particles[0];
    assert_eq!(p.generator, usize::from(FE10));
    assert_eq!(p.total, 50.);
    assert_eq!(p.position, Vec3::from(FE10_START));
    let expected = Vec3::new(10. - 0.1116, -0.2, 0.3193);
    assert!((world(&sim, p) - expected).length() < 1e-5);
    assert!((world(&sim, p) - Vec3::new(11., 2., 3.)).length() > 1.);
    // Not inherited without op 47: fe00's rotation stays behind.
    assert_eq!(p.rotation, Vec3::ZERO);
    assert!(of(&sim, DEATH).is_empty());
    assert!(sim
        .instances
        .iter()
        .flatten()
        .all(|i| i.generator == usize::from(FE10)));
    // The replacement is pending-stop and retires with its last particle.
    let replacement = sim.instances.iter().flatten().next().unwrap();
    assert!(replacement.stopped);
    advance(&mut sim, &set, &commands, &transfers, 5 + 50).unwrap();
    assert!(sim.is_idle());
    assert_eq!(sim.next_id, 2, "no emission from the stopped replacement");
}

#[test]
fn transfer_outcome_and_interval_override_bear_one_per_element() {
    let set = fixture();
    let mut sim = Simulation::new(3);
    advance(&mut sim, &set, &[launch(FE00)], &[], 2).unwrap();
    let p = pose();
    let outcome = sim
        .transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!(outcome.branch, TransferBranch::Clone);
    assert_eq!((outcome.matched, outcome.transferred), (1, 1));
    let slot = outcome.replacement.unwrap();
    let r = sim.instances[slot].as_ref().unwrap();
    // Accumulator 0 -> -1 -> -1 + 1 + trunc(1 + 1) = 2; elapsed is delta.
    assert_eq!((r.countdown, r.elapsed, r.emitted), (2., 1., 1));
    // The sort key is the parent's transient state, not TO's own 0x30.
    assert_eq!(of(&sim, FE10)[0].sort, 0.);
}

#[test]
fn transfer_with_empty_registry_is_a_no_op() {
    let set = fixture();
    let mut sim = Simulation::new(1);
    let p = pose();
    let outcome = sim
        .transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!(
        outcome,
        TransferOutcome {
            branch: TransferBranch::Clone,
            matched: 0,
            transferred: 0,
            replacement: None,
        }
    );
    assert!(sim.is_idle());
    assert_eq!(sim.next_id, 0);
}

#[test]
fn zero_particle_matched_clone_keeps_an_active_to_emitter() {
    let mut set = fixture();
    set.generators[usize::from(FE10)].interval = [4, 0];
    let mut sim = Simulation::new(1);
    advance(&mut sim, &set, &[launch(FE00)], &[], 1).unwrap();
    // A matched FROM clone that owns no particle element.
    sim.particles.clear();
    sim.instances.iter_mut().flatten().for_each(|i| i.live = 0);
    let p = pose();
    let outcome = sim
        .transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!((outcome.matched, outcome.transferred), (1, 0));
    let slot = outcome.replacement.unwrap();
    assert!(!sim.instances[slot].as_ref().unwrap().stopped);
    advance(&mut sim, &set, &[], &[], 12).unwrap();
    let live = of(&sim, FE10).len();
    assert!(live >= 2, "an active fe10 emitter: {live}");
    let instances = sim.instances.iter().flatten().collect::<Vec<_>>();
    assert_eq!(instances.len(), 1, "the old clone is released");
    assert!(!instances[0].stopped);
    assert_eq!(instances[0].generator, usize::from(FE10));
}

#[test]
fn later_stops_naming_to_select_the_replacement() {
    let set = fixture();
    let mut sim = Simulation::new(5);
    advance(&mut sim, &set, &[launch(FE00)], &[], 2).unwrap();
    let p = pose();
    sim.transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!(sim.cleanup_generator(usize::from(FE00), true), 0);
    assert_eq!(sim.live_particles(), 1);
    assert_eq!(sim.cleanup_generator(usize::from(FE10), true), 1);
    assert_eq!(sim.live_particles(), 0);
    assert!(sim.is_idle());
}

#[test]
fn transfer_refuses_unimplemented_inheritance_before_changing_anything() {
    let mut set = fixture();
    set.generators[usize::from(FE10)].ops[Section::Init as usize].push(op(0x45, &[]));
    let mut sim = Simulation::new(5);
    advance(&mut sim, &set, &[launch(FE00)], &[], 2).unwrap();
    let p = pose();
    let error = sim
        .transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap_err();
    assert!(error.contains("op45") && error.contains("fe10"), "{error}");
    assert_eq!(of(&sim, FE00).len(), 1);
    assert!(of(&sim, FE10).is_empty());
    // The refusal reaches the host through the advance.
    let transfers = [ActionTransfer {
        at: 2,
        after: 1,
        from: FE00,
        to: FE10,
    }];
    let mut sim = Simulation::new(5);
    assert!(advance(&mut sim, &set, &[launch(FE00)], &transfers, 3)
        .unwrap_err()
        .contains("op45"));
    assert!(transfer_inheritance_refusal(&fixture().generators[1]).is_none());
}

#[test]
fn transfer_op47_copies_the_parent_rotation() {
    let mut set = fixture();
    set.generators[usize::from(FE10)].ops[Section::Init as usize].push(op(0x47, &[]));
    assert!(transfer_inheritance_refusal(&set.generators[1]).is_none());
    let mut sim = Simulation::new(5);
    advance(&mut sim, &set, &[launch(FE00)], &[], 2).unwrap();
    let p = pose();
    sim.transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!(of(&sim, FE10)[0].rotation, Vec3::new(0.5, 0., 0.));
}

#[test]
fn shared_from_keeps_its_emitter_and_newest_elements_go_first() {
    let mut set = fixture();
    // Non-attached single-persistent FROM: the shared branch.
    set.generators[usize::from(FE00)].anchor = 0;
    let mut sim = Simulation::new(5);
    advance(&mut sim, &set, &[launch(FE00)], &[], 2).unwrap();
    let p = pose();
    let outcome = sim
        .transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    assert_eq!(outcome.branch, TransferBranch::Shared);
    assert_eq!(outcome.transferred, 1);
    assert!(sim
        .instances
        .iter()
        .flatten()
        .any(|i| i.generator == usize::from(FE00) && !i.stopped));
    advance(&mut sim, &set, &[launch(FE00)], &[], 3).unwrap();
    assert_eq!((of(&sim, FE00).len(), of(&sim, FE10).len()), (1, 1));

    // A many-element clone FROM: one replacement per element, newest first.
    let mut set = fixture();
    let fe00 = &mut set.generators[usize::from(FE00)];
    fe00.flags = 0;
    fe00.interval = [0, 0];
    let mut sim = Simulation::new(5);
    advance(&mut sim, &set, &[launch(FE00)], &[], 3).unwrap();
    let old: Vec<u32> = of(&sim, FE00).iter().map(|p| p.id).collect();
    assert_eq!(old.len(), 3);
    for (n, id) in old.iter().enumerate() {
        sim.particles.iter_mut().find(|p| p.id == *id).unwrap().sort = n as f32;
    }
    sim.transfer_generator(&set, usize::from(FE00), usize::from(FE10), &p)
        .unwrap();
    let sorts: Vec<f32> = of(&sim, FE10).iter().map(|p| p.sort).collect();
    assert_eq!(sorts, [2., 1., 0.]);
}

#[test]
fn gameplay_advance_applies_linked_transfers_like_the_event_advance() {
    let set = fixture();
    let commands = [launch(FE00)];
    let transfers = [ActionTransfer {
        at: 4,
        after: 0,
        from: FE00,
        to: FE10,
    }];
    let p = pose();
    let mut gameplay = Simulation::new(7);
    gameplay
        .advance_actions_with_transfers_between_points(
            &set,
            &commands,
            &transfers,
            5,
            &p,
            &p,
            &[],
            &[],
        )
        .unwrap();
    let mut event = Simulation::new(7);
    advance(&mut event, &set, &commands, &transfers, 5).unwrap();
    assert_eq!(gameplay.particles.len(), 1);
    assert_eq!(gameplay.particles[0].generator, usize::from(FE10));
    assert_eq!(gameplay.particles[0].position, event.particles[0].position);
    assert!(of(&gameplay, FE00).is_empty() && of(&gameplay, DEATH).is_empty());
    // Without transfers the gameplay advance keeps FROM's work untouched.
    let mut plain = Simulation::new(7);
    plain
        .advance_actions_between_points(&set, &commands, 5, &p, &p, &[], &[])
        .unwrap();
    assert_eq!(of(&plain, FE00).len(), 1);
    assert!(of(&plain, FE10).is_empty());
    // A transfer naming a generator outside the set refuses the stream.
    let outside = [ActionTransfer {
        at: 1,
        after: 0,
        from: FE00,
        to: 9,
    }];
    assert!(Simulation::new(7)
        .advance_actions_with_transfers_between_points(
            &set,
            &commands,
            &outside,
            2,
            &p,
            &p,
            &[],
            &[]
        )
        .is_err());
}
