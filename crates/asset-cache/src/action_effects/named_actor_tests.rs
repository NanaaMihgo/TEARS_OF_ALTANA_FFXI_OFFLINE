//! Event 2C actor-owned named programs evaluated by the action scheduler with
//! no retained action context (SPEC-event-openings-mixed-closure, Yagudo damg).
use super::scheduler::{Actor, Context, Invocation, OperationKind, Target};
use crate::original_emote_particle::ActionOp;
use std::io::Read;

fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn load(root: &std::path::Path, id: usize) -> Vec<u8> {
    let tables = formats::ftable::FileTables::open(root).unwrap();
    let mut bytes = Vec::new();
    std::fs::File::open(root.join(tables.resolve(id).unwrap().relative_path()))
        .unwrap()
        .take(16 << 20)
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn self_context(set: &super::scheduler::ProgramSet, entity: u32, seed: u64) -> Context {
    let actor = Actor {
        entity,
        // The actor's own model resources (resolver files0/1); the resident
        // system bank is always admitted.
        invocation: Some(Invocation {
            resources: vec![0, 1],
            ranged_class: None,
            selection_suppressed: None,
        }),
        ..Default::default()
    };
    assert!(set.programs.len() < 256);
    Context {
        source: actor.clone(),
        targets: vec![Target {
            actor,
            variables: Default::default(),
        }],
        retained: false,
        enabled_content: 1,
        seed,
        ..Default::default()
    }
}

#[test]
fn owned_yagudo_damg_context_absent_graph_matches_clean_spec() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let model = load(root, 1906);
    let system = load(root, 0);
    assert_eq!(
        hex(crate::external_decode::sha256(&model)),
        "cf4f3b4d2f882c1e123a1998c5f04cb29eb37e8ae2aa4f9c535d42228e73dfae"
    );
    assert_eq!(
        hex(crate::external_decode::sha256(&system)),
        "f10cf89153e653e1b6f324d980649ebd5a40d99004e20c7887b135e33402b952"
    );
    let (set, particles, _) =
        crate::original_emote::resolve_action_program(&model, Some(system), &model, *b"damg")
            .unwrap();
    let names: Vec<_> = set.programs.iter().map(|p| p.name).collect();
    assert_eq!(names, [*b"damg", *b"chit", *b"hit2", *b"sdam", *b"vdam"]);
    let generators: Vec<_> = particles.generators().iter().map(|g| g.name()).collect();
    assert_eq!(generators, [*b"g021", *b"g020", *b"g023", *b"g022"]);
    let mut voices = std::collections::BTreeMap::<Option<u32>, u32>::new();
    for seed in 0..70 {
        let out = set.evaluate_operations(&self_context(&set, 0x0109_8019, seed), 3600);
        // chit (shit) and sdam at the start, never a same-named TYPE7 resource.
        let mut fixed: Vec<_> = out
            .sounds
            .iter()
            .filter(|s| s.wave < 214000)
            .map(|s| (s.at, s.wave))
            .collect();
        fixed.sort();
        assert_eq!(fixed, [(0, 6002), (0, 6059)]);
        // vdam: at most one of dam1..4, at the opener time, never the
        // alternatives' delays added.
        let chosen: Vec<_> = out.sounds.iter().filter(|s| s.wave >= 214000).collect();
        assert!(chosen.len() <= 1);
        assert!(chosen
            .iter()
            .all(|s| s.at == 2 && (214007..=214010).contains(&s.wave)));
        *voices.entry(chosen.first().map(|s| s.wave)).or_default() += 1;
        // hit2: mode0 frozen target proxy, four generators, restore at 20.
        let launches: Vec<_> = out
            .tracks
            .iter()
            .flat_map(|t| t.commands.iter())
            .filter_map(|c| match c.op {
                ActionOp::Launch {
                    generator,
                    duration,
                } => Some((c.at, generators[generator as usize], duration)),
                _ => None,
            })
            .collect();
        assert_eq!(
            launches,
            [
                (0, *b"g021", 10),
                (0, *b"g020", 0),
                (1, *b"g023", 0),
                (10, *b"g022", 10)
            ]
        );
        let captures: Vec<_> = out
            .operations
            .iter()
            .filter_map(|o| match o.kind {
                OperationKind::Captured { source, follow, .. } => Some((o.at, source, follow)),
                _ => None,
            })
            .collect();
        assert_eq!(captures, [(0, false, false)], "16 is a mode0 target proxy");
        assert!(out
            .operations
            .iter()
            .any(|o| o.at == 20 && o.kind == OperationKind::RestoredTarget));
        // 21: one context-absent reaction request, category1, native fields.
        assert_eq!(out.reactions.len(), 1);
        let reaction = &out.reactions[0];
        assert_eq!((reaction.at, reaction.category), (0, Some(1)));
        assert_eq!(
            reaction.fields[..5]
                .iter()
                .map(|f| f32::from_bits(*f))
                .enumerate()
                .filter(|(i, _)| *i != 2)
                .map(|(_, v)| v)
                .collect::<Vec<_>>(),
            [1., 1., 1., 24.]
        );
        // The parent ends at tick2; hit2's tail is independent of it.
        assert!(out
            .operations
            .iter()
            .any(|o| o.at == 2 && o.task == 0 && o.kind == OperationKind::End));
    }
    assert_eq!(
        voices.len(),
        5,
        "silent alternatives and all four voices occur: {voices:?}"
    );
    println!("PASS owned damg context-absent graph; vdam choices over 70 seeds {voices:?}");
}

#[test]
fn owned_shadow_init_context_absent_graph_matches_clean_spec() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let model = load(root, 2090);
    assert_eq!(
        hex(crate::external_decode::sha256(&model)),
        "d558c0d6d4ff4fe9b47c830f7f7c7b7c4d7a550e676bb6e6547e025732d4c9e9"
    );
    let (set, _, _) = crate::original_emote::resolve_action_program(
        &model,
        Some(load(root, 0)),
        &model,
        *b"init",
    )
    .unwrap();
    let names: Vec<_> = set.programs.iter().map(|p| p.name).collect();
    assert_eq!(names, [*b"init", *b"mag1", *b"ken1"]);
    let out = set.evaluate_operations(&self_context(&set, 0x0109_8021, 0), 3600);
    // No body, sound or ordinary generator launch in this exact closure.
    assert!(out.sounds.is_empty() && out.reactions.is_empty());
    assert!(!out
        .tracks
        .iter()
        .flat_map(|t| t.commands.iter())
        .any(|c| matches!(c.op, ActionOp::Launch { .. })));
    // 2E/2F: two distinct source counters with D40 at tick0.
    let counters: Vec<_> = out
        .counters
        .iter()
        .map(|c| (c.at, c.actor, c.counter, c.remaining))
        .collect();
    assert_eq!(
        counters,
        [(0, 0x0109_8021, 0, 40.), (0, 0x0109_8021, 1, 40.)]
    );
    // 79 at tick40 selects the "btl " family; no clip is installed.
    assert_eq!(out.families.len(), 1);
    assert_eq!((out.families[0].at, out.families[0].family), (40, *b"btl "));
    // ken1's two 3F transitions at local tick4 (init tick24).
    let transitions: Vec<_> = out
        .transitions
        .iter()
        .map(|t| (t.at, t.from, t.to))
        .collect();
    assert_eq!(
        transitions,
        [(24, *b"fe00", *b"fe10"), (24, *b"fe01", *b"fe11")]
    );
    // init ends at 50; mag1 at 46 and ken1 at 64 are independent tails.
    let ends: Vec<_> = out
        .operations
        .iter()
        .filter(|o| o.kind == OperationKind::End)
        .map(|o| (o.task, o.at))
        .collect();
    assert!(ends.contains(&(0, 50)), "{ends:?}");
    assert!(ends.contains(&(1, 46)), "{ends:?}");
    assert!(ends.contains(&(2, 64)), "{ends:?}");
    assert!(!out
        .operations
        .iter()
        .any(|o| o.kind == OperationKind::Abort));
    println!(
        "PASS owned Shadow init graph: counters, btl selector, empty-registry 3F, tails 46/64"
    );
}

#[test]
fn owned_actor_entry_bakes_damg_voices_particles_and_roundtrips() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let (entry, skipped) =
        super::bake_actor(std::path::Path::new(&root), 606, &[*b"damg"]).unwrap();
    assert_eq!(entry.key.category, super::ACTOR_CATEGORY);
    assert_eq!((entry.key.action, entry.slot), (606, 1906));
    let waves: Vec<_> = entry.sounds.iter().map(|s| s.wave).collect();
    assert_eq!(
        waves,
        [6002, 6059, 214007, 214008, 214009, 214010],
        "{skipped:?}"
    );
    assert!(entry.sounds.iter().all(|s| !s.pcm.samples.is_empty()));
    let generators: Vec<_> = entry
        .particles
        .generators()
        .iter()
        .map(|g| g.name())
        .collect();
    assert_eq!(generators, [*b"g021", *b"g020", *b"g023", *b"g022"]);
    assert!(!entry.points.is_empty());
    let cache = super::Cache {
        entries: vec![entry],
    };
    cache.validate().unwrap();
    assert_eq!(
        super::Cache::decode(&cache.encode().unwrap()).unwrap(),
        cache
    );
    println!(
        "PASS owned actor entry: model606 damg, {} PCM waves, {} generators, {} semantic points",
        cache.entries[0].sounds.len(),
        generators.len(),
        cache.entries[0].points.len()
    );
}
