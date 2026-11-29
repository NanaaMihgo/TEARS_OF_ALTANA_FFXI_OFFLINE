#[test]
fn owned_non_pc_reaction_playback_uses_bound_rig_slot_and_pause() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    use asset_cache::action_effects::scheduler::ResolvedReaction;
    use asset_cache::creature_reactions::{Bank, CreatureBinding, MammetBinding};
    use std::{path::Path, sync::Arc};
    let root = Path::new(&root);
    let terrain =
        asset_cache::zone::terrain_mesh(&std::fs::read(root.join("ROM/0/126.DAT")).unwrap())
            .unwrap();
    let play = PlayState::new(&terrain).unwrap();
    let mut cases = Vec::new();
    for (label, source) in [("templar", "ROM/6/87.DAT"), ("priest", "ROM/6/92.DAT")] {
        let rig = Arc::new(Creature::load_owned_candidate(root, Path::new(source)).unwrap());
        let bank = Arc::new(Bank::owned_yagudo(root, Path::new(source), &rig).unwrap());
        if std::env::var_os("FFXI_CREATURE_REACTIONS").is_some() {
            let other_id = if label == "templar" {
                0x7e44aa442893f642
            } else {
                0x53e6ccd10fd65d4e
            };
            let other = crate::npc_body::reaction_bank(
                asset_cache::creature_reactions::Owner::Creature,
                other_id,
            )
            .expect("other Yagudo sidecar");
            assert!(
                CreatureBinding::new(rig.clone(), other).is_err(),
                "wrong actor's same-skeleton bank is rejected"
            );
        }
        let binding = CreatureBinding::new(rig.clone(), bank).unwrap();
        let mut playback = Playback::creature(rig);
        if std::env::var_os("FFXI_CREATURE_REACTIONS").is_some() {
            assert!(
                matches!(&playback, Playback::Creature { reaction: Some(r), .. } if matches!(&r.binding, ReactionBinding::Creature(_))),
                "{label} sidecar path discovery"
            );
        }
        if let Playback::Creature {
            generation,
            reaction,
            ..
        } = &mut playback
        {
            *reaction = Some(CreatureReaction::new(
                ReactionBinding::Creature(binding),
                *generation,
            ));
        }
        cases.push((label, playback));
    }
    let fallback = Arc::new(Creature::load_owned_mammet(root, Path::new("ROM3/5/23.DAT")).unwrap());
    let mammet = Arc::new(asset_cache::mammet::Mammet::load(root, 2305).unwrap());
    let bank = Arc::new(Bank::owned_mammet(root, &mammet).unwrap());
    let binding = MammetBinding::new(mammet.clone(), bank).unwrap();
    let mut playback = Playback::creature(fallback);
    playback.attach_mammet(mammet);
    if std::env::var_os("FFXI_CREATURE_REACTIONS").is_some() {
        assert!(
            matches!(&playback, Playback::Creature { reaction: Some(r), .. } if matches!(&r.binding, ReactionBinding::Mammet(_))),
            "Mammet sidecar path discovery"
        );
        assert!(crate::npc_body::reaction_bank(
            asset_cache::creature_reactions::Owner::Creature,
            0
        )
        .is_none());
        assert!(
            crate::npc_body::reaction_bank(asset_cache::creature_reactions::Owner::Mammet, 0)
                .is_none()
        );
    }
    if let Playback::Creature {
        generation,
        reaction,
        mammet: Some(_),
        ..
    } = &mut playback
    {
        *reaction = Some(CreatureReaction::new(
            ReactionBinding::Mammet(binding),
            *generation,
        ));
    }
    cases.push(("mammet", playback));
    let output = std::env::var_os("FFXI_CREATURE_REACTION_OUTPUT").map(std::path::PathBuf::from);
    let gpu = output.as_ref().map(|out| {
        let parent = out.parent().unwrap().canonicalize().unwrap();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        assert!(!parent.starts_with(repo) && !parent.starts_with(root.canonicalize().unwrap()));
        std::fs::create_dir(out).unwrap();
        renderer::Headless::new().expect("private reaction capture requires a GPU")
    });
    for (label, mut playback) in cases {
        let generation = playback.action_generation().unwrap();
        let base = playback.mesh().unwrap();
        let surface = playback.surface().unwrap();
        let request = ResolvedReaction {
            family: *b"dfi?",
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.8f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        playback.set_action_scene(Some(42));
        playback.set_action_tick(0);
        assert!(!playback.native_react(&request, generation + 1, 0).unwrap());
        assert!(playback.native_react(&request, generation, 0).unwrap());
        let id = 0x0101f001;
        playback.update(&play, id, true, 0.).unwrap();
        playback.set_action_tick(1);
        playback.update(&play, id, true, 0.).unwrap();
        let hit = playback.mesh().unwrap();
        assert_ne!(base, hit, "{label} uses its owned reaction");
        assert!(playback
            .creature_bone_frames()
            .unwrap()
            .unwrap()
            .iter()
            .all(|m| m.is_finite()));
        playback.set_action_tick(2);
        playback.update(&play, id, false, 0.).unwrap();
        assert_eq!(
            playback.mesh().unwrap(),
            hit,
            "{label} pauses without servicing its slot"
        );
        if let (Some(gpu), Some(out)) = (&gpu, &output) {
            let mut renderer = renderer::mesh::MeshRenderer::new_with_cull(
                &gpu.device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                None,
            );
            renderer.set_unlit(true);
            renderer.set_fog_enabled(false);
            let (view, eye) = renderer::mesh::frame_bounds_dir(
                &base.bounds().unwrap(),
                1.,
                glam::Vec3::new(0., 0.2, 1.),
            );
            renderer.upload_dynamic(&gpu.device, &gpu.queue, &base);
            renderer
                .attach_surface(&gpu.device, &gpu.queue, &base, &surface)
                .unwrap();
            let before = renderer.render_offscreen(&gpu.device, &gpu.queue, view, eye, 512, 512);
            renderer.update_dynamic(&gpu.queue, &hit).unwrap();
            let after = renderer.render_offscreen(&gpu.device, &gpu.queue, view, eye, 512, 512);
            assert_ne!(
                before.pixels, after.pixels,
                "{label} reaction changes GPU output"
            );
            before
                .write_png(&out.join(format!("{label}-base.png")))
                .unwrap();
            after
                .write_png(&out.join(format!("{label}-reaction.png")))
                .unwrap();
        }
        playback.set_action_scene(None);
        playback.update(&play, id, false, 0.).unwrap();
        assert_eq!(
            playback.mesh().unwrap(),
            base,
            "{label} retires on scene change"
        );
    }
}
