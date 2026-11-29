//! The area routine `skai` (file 292) and its seven encoded-MMB scenery
//! generators (SPEC-event-area-mmb-scenery): the packaged runtime resolves the
//! routine without install access (no MMB calibration) and must produce the
//! baked program set exactly, so the event actor host presents the entry.
use crate::original_emote_particle::VisualKind;
use std::io::Read;

fn load(root: &std::path::Path, id: usize) -> Vec<u8> {
    let tables = formats::ftable::FileTables::open(root).unwrap();
    let mut bytes = Vec::new();
    std::fs::File::open(root.join(tables.resolve(id).unwrap().relative_path()))
        .unwrap()
        .take(32 << 20)
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

/// The Taru-male PC routines of 238/181, 238/752, 238/758 (`wof2`, `won2`,
/// `dol0`, `dol1` in bank 32754) and 238/801 (`sit0` in 19776) have no linked
/// launch, wave, stop or 3F: the bake gives them no entry and the packaged
/// runtime's resolution of each is the same no-presentation set, so the event
/// host counts their starts as no-ops rather than unbaked.
#[test]
fn owned_presentationless_pc_routines_resolve_to_no_entry_in_bake_and_runtime() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let race = formats::pc_tables::LookRace::ALL
        .into_iter()
        .find(|r| *r as u8 == 5)
        .unwrap();
    let movement = load(root, 19776);
    for (file, name) in [
        (32754u16, *b"wof2"),
        (32754, *b"won2"),
        (32754, *b"dol0"),
        (32754, *b"dol1"),
        (19776, *b"sit0"),
    ] {
        let error = super::bake_event_bank(root, file, race, 19776, name).unwrap_err();
        assert!(error.starts_with(super::NO_PRESENTATION), "{error}");
        let (set, _, _) = crate::original_emote::resolve_event_action_program(
            &load(root, usize::from(file)),
            Some(load(root, 0)),
            &movement,
            name,
        )
        .unwrap();
        assert!(
            !set.presents_effects(),
            "{}",
            String::from_utf8_lossy(&name)
        );
    }
    // A routine that presents (ohh0's wave) still bakes.
    let (entry, _) = super::bake_event_bank(root, 32753, race, 19776, *b"ohh0").unwrap();
    assert!(entry.program.unwrap().presents_effects());
}
#[test]
fn owned_skai_decoder_free_runtime_resolution_equals_baked_program_set() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let race = formats::pc_tables::LookRace::ALL
        .into_iter()
        .find(|r| *r as u8 == 6)
        .unwrap();
    let (entry, skipped) = super::bake_event_bank(root, 292, race, 19776, *b"skai").unwrap();
    assert!(
        skipped.iter().all(|s| !s.reason.contains("MMB")),
        "{skipped:?}"
    );
    let baked = entry.particles.generators();
    assert_eq!(baked.len(), 7);
    // Packaged play: area bytes and the resident bank, no ROM/0/75 or 126.
    let (set, runtime, _) = crate::original_emote::resolve_event_action_program(
        &load(root, 292),
        Some(load(root, 0)),
        &load(root, 19776),
        *b"skai",
    )
    .unwrap();
    assert_eq!(entry.program.as_ref(), Some(&set));
    let launches: Vec<_> = set
        .programs
        .iter()
        .flat_map(|p| &p.commands)
        .filter(|i| i.opcode == 2)
        .map(|i| i.link)
        .collect();
    assert_eq!(launches.len(), 7);
    assert!(launches.iter().all(|l| l.is_some()));
    assert_eq!(runtime.generators().len(), baked.len());
    for (a, b) in runtime.generators().iter().zip(baked) {
        assert_eq!(a.name(), b.name());
        assert_eq!(a.create(), b.create());
        assert_eq!(a.visual(), b.visual());
        let (va, vb) = (
            &runtime.visuals()[a.visual().unwrap()],
            &entry.particles.visuals()[b.visual().unwrap()],
        );
        assert_eq!(va.kind(), VisualKind::MmbUnbaked);
        assert_eq!(vb.kind(), VisualKind::MmbTextured);
        assert_eq!(va.name(), vb.name());
    }
    // A reservation never reaches a cache; the baked entry encodes.
    assert!(crate::bundle::encode_action_particles(&runtime, &[]).is_err());
    assert!(crate::bundle::encode_action_particles(&entry.particles, &[]).is_ok());
    // Lit scenery keeps its authored unit normals (SPEC §1.2).
    for visual in entry.particles.visuals() {
        for v in &visual.layer().mesh.vertices {
            let n = glam::Vec3::from(v.normal).length();
            assert!((n - 1.).abs() < 1e-3, "{n}");
        }
    }
    // mtp3 keeps its two textured sections.
    let mtp3 = entry
        .particles
        .visuals()
        .iter()
        .find(|v| v.name() == *b"mtp3")
        .unwrap();
    assert_eq!(mtp3.mmb_sections().len(), 2);
}
/// Op 0x7D player banks (SPEC-event-player-bank-7d): `main` of file W + 5112
/// plays its sound (`5042`, or `5043` for the 5129 family) through op 60 and
/// launches screen-overlay generators with
/// no actor anchor. The bake and the decoder-free runtime resolution give the
/// same program set, and that set and its particles do not depend on the
/// race: only the semantic points (the race's MOVE skeleton) differ, so each
/// race keys its own entry.
#[test]
fn owned_player_bank_main_is_race_independent_and_links_its_60_wave() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let race = |n: u8| {
        formats::pc_tables::LookRace::ALL
            .into_iter()
            .find(|r| *r as u8 == n)
            .unwrap()
    };
    for (file, sound) in [(5114u16, *b"5042"), (5129, *b"5043")] {
        let (hume, _) = super::bake_event_bank(root, file, race(1), 7072, *b"main").unwrap();
        let (taru, _) = super::bake_event_bank(root, file, race(6), 19776, *b"main").unwrap();
        let program = hume.program.as_ref().unwrap();
        assert_eq!(hume.program, taru.program);
        assert_eq!(hume.particles, taru.particles);
        assert_eq!(hume.sounds, taru.sounds);
        assert_ne!(hume.points, taru.points);
        let (set, _, _) = crate::original_emote::resolve_event_action_program(
            &load(root, usize::from(file)),
            Some(load(root, 0)),
            &load(root, 7072),
            *b"main",
        )
        .unwrap();
        assert_eq!(program, &set);
        let sounds: Vec<_> = set
            .programs
            .iter()
            .flat_map(|p| &p.commands)
            .filter(|i| i.opcode == 0x60)
            .collect();
        assert_eq!(sounds.len(), 1);
        assert_eq!(sounds[0].args[0], u32::from_le_bytes(sound));
        let wave = sounds[0].link.expect("60 links its type-0x3D wave");
        assert_eq!(
            hume.sounds.iter().map(|s| s.wave).collect::<Vec<_>>(),
            [wave]
        );
        assert!(hume
            .particles
            .generators()
            .iter()
            .all(|g| g.anchor_type() == 0 && g.create().flags() & 0xc == 0xc));
    }
}
/// Op 0x73 magic action visuals (SPEC-event-action-visual): `main` of file
/// 2800 + id, the gameplay magic base (categories 4 and 8). The certified
/// starts (238/181 magic 3, file 2803; 152/44 magic 252, file 3052) bake as
/// event-bank entries keyed (file, the performer's race) with that race's
/// MOVE points, and the decoder-free runtime resolution of the same file
/// gives the baked program set and particles. The set does not depend on
/// the race; the particles' generators carry their caster and target points
/// resolved on the race's skeleton, and the entry's points are that race's.
#[test]
fn owned_magic_action_visual_main_bakes_per_race_and_equals_runtime_resolution() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let race = |n: u8| {
        formats::pc_tables::LookRace::ALL
            .into_iter()
            .find(|r| *r as u8 == n)
            .unwrap()
    };
    for id in [3u16, 252] {
        let file = formats::event::action_visual_file(1, i32::from(id)).unwrap();
        assert_eq!(
            super::resource_slot(4, id, race(1), true).unwrap(),
            file,
            "the event magic base is the gameplay one"
        );
        let file = u16::try_from(file).unwrap();
        let (taru, _) = super::bake_event_bank(root, file, race(5), 19776, *b"main").unwrap();
        let (hume, _) = super::bake_event_bank(root, file, race(1), 7072, *b"main").unwrap();
        assert_eq!(taru.key.category, super::EVENT_BANK_CATEGORY);
        assert_eq!((taru.key.action, taru.key.race), (file, 5));
        assert_eq!(taru.program, hume.program);
        assert_eq!(taru.particles.visuals(), hume.particles.visuals());
        assert_eq!(
            taru.particles.generators().len(),
            hume.particles.generators().len()
        );
        assert_ne!(taru.points, hume.points);
        let program = taru.program.as_ref().unwrap();
        assert!(program.presents_effects());
        assert!(!taru.particles.generators().is_empty());
        let (set, particles, _) = crate::original_emote::resolve_event_action_program(
            &load(root, usize::from(file)),
            Some(load(root, 0)),
            &load(root, 19776),
            *b"main",
        )
        .unwrap();
        assert_eq!(program, &set);
        assert_eq!(taru.particles, particles);
    }
}
