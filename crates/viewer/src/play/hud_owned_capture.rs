//! Opt-in graphical acceptance of the production owned HUD -> host action path.
//! No profile files or user saves are opened; fixture setup is explicitly trusted.
use super::*;
use renderer::{mesh::MeshRenderer, overlay::OverlayRenderer};

#[test]
fn owned_hud_graphical_magic_cancel_payment_and_cast() {
    let Some(output) = std::env::var_os("FFXI_OWNED_HUD_ACTION_CAPTURE") else {
        return;
    };
    use ui::{field::MenuKind, game::Hit};
    use world_core::{
        jobs::Job,
        spellbook::{Scroll, Spell},
    };
    let out = std::path::PathBuf::from(output);
    assert!(!out.exists(), "capture output must be exclusive");
    let parent = out.parent().unwrap().canonicalize().unwrap();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(
        !parent.starts_with(repo),
        "private captures belong outside repository"
    );
    std::fs::create_dir(&out).unwrap();
    let hud_path = std::env::var_os("FFXI_UI_HUD").expect("actual owned HUD v3 cache required");
    let bytes = std::fs::read(&hud_path).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        3,
        "v3 navigation records required"
    );
    let cache = asset_cache::ui_hud::read(std::path::Path::new(&hud_path)).unwrap();
    for name in ["mgcmenu", "abimenu", "magic", "ability"] {
        assert!(cache.menu(name).is_some(), "actual {name} record absent");
    }
    let art = Arc::new(viewer::lobby_art::hud_art(&cache).unwrap());
    let mut play = super::tests::menu_play(Job::WhiteMage);
    assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
    let mut saved = play.snapshot(42);
    saved.health.hp = 1;
    play.restore(saved, 42).unwrap();
    play.set_field_art(Some(art.clone()));
    assert!(play.owned_field_hud());
    let registry = asset_cache::avatar::Registry::read(std::path::Path::new(
        &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned avatar registry required"),
    ))
    .unwrap();
    let character = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap();
    let local = character
        .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
        .unwrap();
    let bones = character.original_bone_frames(&local, None, None).unwrap();
    let at = play.player.position;
    let pose = crate::effects::ActorPose {
        semantics: None,
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        id: crate::effects::ActorId::Player,
        race: 1,
        world: Mat4::from_translation(at),
        bones,
        size: character.original_parameters().unwrap().0,
        head_model: Some(13),
        ranged: asset_cache::action_effects::RangedEquipment::Empty,
        generation: 1,
    };
    let gpu = renderer::Headless::new().expect("GPU required for graphical acceptance");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut terrain = MeshData::new();
    for tri in [
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ] {
        terrain.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.16; 3]);
    }
    let mut floor = MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let mut body = MeshRenderer::new(&gpu.device, format);
    let mesh = character.mesh_from_local(&local, None).unwrap();
    body.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    body.attach_surface(
        &gpu.device,
        &gpu.queue,
        &mesh,
        &character.surface().unwrap(),
    )
    .unwrap();
    body.set_model(pose.world);
    let screen = (1280, 720);
    let eye = at + Vec3::new(0., 2.8, 6.);
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
        * Mat4::look_at_rh(eye, at + Vec3::Y, Vec3::Y);
    let mut hud = crate::load_hud().unwrap();
    hud.set_field_art(Some(art));
    hud.set_ui_art(crate::load_ui_art().unwrap());
    hud.set_window_skin(crate::load_ui_skin().unwrap());
    hud.set_gameplay_mode(true);
    let mut overlay = OverlayRenderer::new(&gpu.device, format);
    let mut plates =
        crate::nameplates::Nameplates::new(crate::load_font().unwrap(), format).unwrap();
    plates.set_own_name(Some("Traveler"));
    // This cache carries the real sub-target cursor. A target-phase image
    // without its production cursor is not accepted as graphical target proof.
    let colours = asset_cache::ui_combat::read_colours(std::path::Path::new(
        &std::env::var_os("FFXI_UI_NAMECOL").expect("owned target cursor cache required"),
    ));
    assert!(colours.is_ok(), "owned name/target art must decode");
    assert_eq!(std::env::var("FFXI_AUDIO_DEVICE").unwrap(), "null");
    let audio = crate::music::Bgm::from_optional_pcm(None).unwrap();
    audio.active(true);
    let sfx = crate::ui_sfx::UiSfx::from_environment().expect("owned UI SFX cache required");
    let mut effects = crate::effects::Effects::new(&gpu.device, &gpu.queue, format);
    assert!(
        effects.has_owned_action_cache(),
        "actual cast/result cache required"
    );
    let mut report = vec![format!("adapter={:?}",gpu.adapter_info), format!("HUD v3 source fingerprints={:x?}",cache.sources),
        "Scope: production owned FieldArt nav, SceneHud painter/hit map, host PlayState requests, nameplate sub-target cursor, Effects/ParticlePool and null audio. Trusted WHM/scroll inventory/wounded setup; actual owned Hume rig at a fixed standing pose over a diagnostic floor. This is a scripted graphical route, not native desktop input, earned campaign progression, moving-bone reconstruction or listening proof.".into()];
    std::fs::write(
        out.join("report.txt"),
        format!("INCOMPLETE\n{}", report.join("\n")),
    )
    .unwrap();
    let mut capture = |play: &mut PlayState, hud: &mut ui::hud::SceneHud, name: &str| {
        hud.set_field(play.field_hud("Traveler"));
        if let Some(canvas) = hud.update_game(play.game_ui_model("Traveler"), screen, 1.) {
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
        }
        plates
            .update(
                &gpu.device,
                &gpu.queue,
                play,
                crate::nameplates::View {
                    camera: (vp, eye),
                    screen,
                    dpi: 1.,
                    playing: true,
                },
            )
            .unwrap();
        let mut actors = vec![&mut body];
        actors.extend(
            effects
                .update_all(
                    &gpu.device,
                    &gpu.queue,
                    format,
                    play,
                    true,
                    eye,
                    std::slice::from_ref(&pose),
                    Some(&audio),
                )
                .unwrap(),
        );
        let mut overlays = plates.overlays();
        overlays.push(&overlay);
        let frame = floor.render_offscreen_with_overlays(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            screen,
            &mut actors,
            &overlays,
        );
        frame.write_png(&out.join(format!("{name}.png"))).unwrap();
        std::fs::write(
            out.join(format!("{name}.txt")),
            format!(
                "host_tick={} HP={} MP={} cast={:?} target={:?}\nvisible HUD lines:\n{}",
                play.clock.ticks(),
                play.health.hp,
                play.magic.mana,
                play.real_magic.cast(),
                play.sub_target(),
                hud.visible_lines().join("\n")
            ),
        )
        .unwrap();
        frame
    };
    let mut sounds = Vec::new();
    let mut route_sound = |play: &mut PlayState| {
        for sound in play.take_ui_sounds() {
            let submitted = sfx.play(sound, &audio);
            sounds.push(format!("{sound:?}:submitted={submitted}"));
        }
    };
    capture(&mut play, &mut hud, "00-field");
    play.key(KeyCode::NumpadSubtract, false);
    assert_eq!(play.hud_menu(), Some((MenuKind::Main, 1)));
    capture(&mut play, &mut hud, "01-main");
    for _ in 0..2 {
        play.key(KeyCode::ArrowDown, false);
    }
    assert_eq!(
        play.hud_menu(),
        Some((MenuKind::Main, 3)),
        "actual owned nav must reach Magic"
    );
    capture(&mut play, &mut hud, "02-magic-selected");
    play.key(KeyCode::Enter, false);
    assert_eq!(play.hud_menu(), Some((MenuKind::Magic, 1)));
    capture(&mut play, &mut hud, "03-magic-categories");
    play.key(KeyCode::Enter, false);
    let list = play.field_hud("Traveler").actions.unwrap();
    assert_eq!(list.title, "White Magic");
    assert_eq!(list.rows.iter().map(|r| r.id).collect::<Vec<_>>(), [1]);
    assert!(list.rows[0].blocker.is_none());
    capture(&mut play, &mut hud, "04-white-magic-cure");
    assert!(
        hud.visible_lines().iter().any(|s| s.contains("Cure")),
        "actual action row must paint its owned text"
    );
    let before = play.snapshot(42);
    // Use the actual painted button centre and hit map, then the production
    // modal handler. Do not invoke CastReal directly in this route.
    let click = hud
        .modal_hit_center(Hit::FieldMenuConfirm(1))
        .expect("painted Cure confirm button");
    let (shown, hit) = hud.modal_hit(click, screen, 1.).unwrap();
    assert_eq!(hit, Hit::FieldMenuConfirm(1));
    assert!(play.modal_input(&shown, hit));
    assert!(play.sub_target().is_some());
    assert!(play.real_magic.cast().is_none());
    let target_frame = capture(&mut play, &mut hud, "05-choose-self");
    assert!(play.sub_target_mark().is_some());
    assert!(
        play.field_hud("Traveler").menu.is_none(),
        "target choice cannot resurrect a replaced category press"
    );
    play.sub_target_key(KeyCode::Escape, false, false);
    assert!(play.sub_target().is_none());
    assert_eq!(
        play.snapshot(42),
        before,
        "target cancel must preserve every host checkpoint field"
    );
    let canceled_frame = capture(&mut play, &mut hud, "06-cancel-restores-list");
    assert_ne!(
        target_frame.pixels, canceled_frame.pixels,
        "graphical target/list phases must differ"
    );
    route_sound(&mut play);
    let click = hud.modal_hit_center(Hit::FieldMenuConfirm(1)).unwrap();
    let (shown, hit) = hud.modal_hit(click, screen, 1.).unwrap();
    assert!(play.modal_input(&shown, hit));
    capture(&mut play, &mut hud, "07-choose-self-again");
    play.sub_target_key(KeyCode::Enter, false, false);
    assert!(play.sub_target().is_none());
    assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
    assert_eq!(
        play.magic.mana,
        before.magic.mana - Spell::Cure.definition().mp
    );
    assert_eq!(play.health.hp, before.health.hp);
    assert!(
        !play.modal_input(&shown, hit),
        "stale list click cannot submit/pay twice"
    );
    let paid_mp = play.magic.mana;
    let paid_tick = play.clock.ticks();
    let duration = play.real_magic.definition(Spell::Cure).casting_ticks;
    assert!(play.field_hud("Traveler").cast.is_some());
    assert!(
        play.field_hud("Traveler").menu.is_none(),
        "paid cast cannot resurrect the Magic category"
    );
    capture(&mut play, &mut hud, "08-paid-cast-start");
    route_sound(&mut play);
    let mut previous_mp = paid_mp;
    for age in 1..=240u16 {
        play.update(Vec2::ZERO, 1. / 60.);
        assert!(
            play.magic.mana >= previous_mp,
            "no further charge is permitted after the single accepted payment; ordinary passive MP regeneration remains allowed"
        );
        previous_mp = play.magic.mana;
        if [9, 45, duration, duration + 20, 240].contains(&age) {
            capture(&mut play, &mut hud, &format!("09-cast-age-{age:03}"));
        }
    }
    assert!(
        play.magic.mana >= paid_mp,
        "completion cannot charge a second time"
    );
    assert!(play.health.hp > before.health.hp);
    assert!(play.real_magic.cast().is_none());
    assert_eq!(
        play.real_magic.event(),
        world_core::real_magic::Event::Healed
    );
    let heals = play
        .battle
        .entries()
        .iter()
        .filter(|e| {
            e.tick >= paid_tick
                && matches!(
                    e.kind,
                    world_core::battle::Kind::Healed {
                        source: world_core::battle::Source::Real(Spell::Cure),
                        ..
                    }
                )
        })
        .count();
    assert_eq!(
        heals, 1,
        "one accepted UI cast must yield one authoritative heal receipt"
    );
    let casts = play
        .battle
        .entries()
        .iter()
        .filter(|e| {
            e.tick >= paid_tick
                && matches!(
                    e.kind,
                    world_core::battle::Kind::Casting(world_core::battle::Source::Real(
                        Spell::Cure
                    ))
                )
        })
        .count();
    assert_eq!(
        casts, 1,
        "one UI confirmation yields one authoritative cast receipt"
    );
    report.push(format!("PASS target cancel checkpoint exact; painted Cure confirmation -> target Enter -> one host cast; HP {}->{}, MP {}->{} with monotonic MP after the single initial payment (normal passive regeneration permitted); one cast and one heal receipt; no duplicate payment on stale list click.",before.health.hp,play.health.hp,before.magic.mana,play.magic.mana));
    report.push(format!(
        "UI SFX requested through production null backend: {}",
        sounds.join(", ")
    ));
    std::fs::write(
        out.join("report.txt"),
        format!("PASS\n{}", report.join("\n")),
    )
    .unwrap();
    println!("PASS graphical owned HUD route {}", out.display());
}

#[test]
fn owned_hud_graphical_provoke_target_cancel_and_recast() {
    let Some(output) = std::env::var_os("FFXI_OWNED_HUD_PROVOKE_CAPTURE") else {
        return;
    };
    use ui::{field::MenuKind, game::Hit};
    use world_core::{jobs::Job, party_abilities::Ability};
    let out = std::path::PathBuf::from(output);
    assert!(!out.exists(), "capture output must be exclusive");
    let parent = out.parent().unwrap().canonicalize().unwrap();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(!parent.starts_with(repo));
    std::fs::create_dir(&out).unwrap();
    let cache = asset_cache::ui_hud::read(std::path::Path::new(
        &std::env::var_os("FFXI_UI_HUD").expect("owned HUD required"),
    ))
    .unwrap();
    assert!(cache.menu("abimenu").is_some() && cache.menu("ability").is_some());
    let art = Arc::new(viewer::lobby_art::hud_art(&cache).unwrap());
    // The existing host test fixture creates an area-bound hostile and trusted
    // high-level WAR with the real dependency chain already adopted.
    let (mut play, scene) =
        super::party_abilities::tests::fixture(Job::Warrior, true, false, false);
    let target = play
        .npcs
        .iter()
        .find(|n| n.id == 0x01064006)
        .unwrap()
        .clone();
    play.set_field_art(Some(art.clone()));
    assert!(play.owned_field_hud());
    let registry = asset_cache::avatar::Registry::read(std::path::Path::new(
        &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned avatar registry required"),
    ))
    .unwrap();
    let character = registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .unwrap();
    let local = character
        .sample_locomotion(asset_cache::character::Locomotion::Idle, 0.)
        .unwrap();
    let body_mesh = character.mesh_from_local(&local, None).unwrap();
    let rig_path =
        std::env::var_os("FFXI_STONE_TARGET_CREATURE").expect("owned creature fixture required");
    let rig =
        Arc::new(asset_cache::creature::Creature::read(std::path::Path::new(&rig_path)).unwrap());
    let creature = crate::npc_animation::Playback::creature(rig);
    let enemy_mesh = creature.mesh().unwrap();
    let gpu = renderer::Headless::new().expect("GPU required for graphical acceptance");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut terrain = MeshData::new();
    for tri in [
        [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
        [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
    ] {
        terrain.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.16; 3]);
    }
    let mut floor = MeshRenderer::new(&gpu.device, format);
    floor.upload(&gpu.device, &gpu.queue, &terrain);
    let mut body = MeshRenderer::new(&gpu.device, format);
    body.upload_dynamic(&gpu.device, &gpu.queue, &body_mesh);
    body.attach_surface(
        &gpu.device,
        &gpu.queue,
        &body_mesh,
        &character.surface().unwrap(),
    )
    .unwrap();
    body.set_model(Mat4::from_translation(play.player.position));
    let mut enemy = MeshRenderer::new(&gpu.device, format);
    enemy.upload_dynamic(&gpu.device, &gpu.queue, &enemy_mesh);
    enemy
        .attach_surface(
            &gpu.device,
            &gpu.queue,
            &enemy_mesh,
            &creature.surface().unwrap(),
        )
        .unwrap();
    enemy.set_model(Mat4::from_translation(target.position));
    let screen = (1280, 720);
    let eye = play.player.position + Vec3::new(4., 3., 7.);
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
        * Mat4::look_at_rh(eye, play.player.position + Vec3::new(0., 1., 1.), Vec3::Y);
    let mut hud = crate::load_hud().unwrap();
    hud.set_field_art(Some(art));
    hud.set_ui_art(crate::load_ui_art().unwrap());
    hud.set_window_skin(crate::load_ui_skin().unwrap());
    hud.set_gameplay_mode(true);
    let mut overlay = OverlayRenderer::new(&gpu.device, format);
    let mut plates =
        crate::nameplates::Nameplates::new(crate::load_font().unwrap(), format).unwrap();
    plates.set_own_name(Some("Traveler"));
    asset_cache::ui_combat::read_colours(std::path::Path::new(
        &std::env::var_os("FFXI_UI_NAMECOL").expect("owned target cursor required"),
    ))
    .unwrap();
    std::fs::write(out.join("report.txt"), "INCOMPLETE\n").unwrap();
    let mut capture = |play: &mut PlayState, hud: &mut ui::hud::SceneHud, name: &str| {
        hud.set_field(play.field_hud("Traveler"));
        if let Some(canvas) = hud.update_game(play.game_ui_model("Traveler"), screen, 1.) {
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
        }
        plates
            .update(
                &gpu.device,
                &gpu.queue,
                play,
                crate::nameplates::View {
                    camera: (vp, eye),
                    screen,
                    dpi: 1.,
                    playing: true,
                },
            )
            .unwrap();
        let mut overlays = plates.overlays();
        overlays.push(&overlay);
        let frame = floor.render_offscreen_with_overlays(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            screen,
            &mut [&mut body, &mut enemy],
            &overlays,
        );
        frame.write_png(&out.join(format!("{name}.png"))).unwrap();
        std::fs::write(
            out.join(format!("{name}.txt")),
            format!(
                "tick={} target={:?} cooldown={}\n{}",
                play.clock.ticks(),
                play.sub_target(),
                play.party_abilities.cooldown(Ability::Provoke),
                hud.visible_lines().join("\n")
            ),
        )
        .unwrap();
        frame
    };
    capture(&mut play, &mut hud, "00-field");
    play.key(KeyCode::NumpadSubtract, false);
    for _ in 0..12 {
        if play.hud_menu() == Some((MenuKind::Main, 5)) {
            break;
        }
        play.key(KeyCode::ArrowDown, false);
    }
    assert_eq!(play.hud_menu(), Some((MenuKind::Main, 5)));
    capture(&mut play, &mut hud, "01-abilities");
    play.key(KeyCode::Enter, false);
    assert_eq!(play.hud_menu(), Some((MenuKind::Abilities, 1)));
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    let list = play.field_hud("Traveler").actions.unwrap();
    let index = list
        .rows
        .iter()
        .position(|r| r.id == 8000 && r.label == "Provoke")
        .expect("WAR Provoke row");
    for _ in 0..index {
        play.key(KeyCode::ArrowDown, false);
    }
    assert_eq!(
        play.field_hud("Traveler").actions.unwrap().rows[index].id,
        8000
    );
    capture(&mut play, &mut hud, "02-provoke-list");
    assert!(hud
        .visible_lines()
        .iter()
        .any(|line| line.contains("Provoke")));
    assert_eq!(play.field_hud("Traveler").actions.unwrap().target, None);
    assert!(!hud
        .visible_lines()
        .iter()
        .any(|line| line.contains("Target: Self")));
    let before = play.snapshot(scene);
    let click = hud
        .modal_hit_center(Hit::FieldMenuConfirm(8000))
        .expect("painted Provoke button");
    let (shown, hit) = hud.modal_hit(click, screen, 1.).unwrap();
    assert_eq!(hit, Hit::FieldMenuConfirm(8000));
    assert!(play.modal_input(&shown, hit));
    assert_eq!(
        play.sub_target().unwrap().candidate,
        super::sub_target::Candidate::Npc(target.id)
    );
    assert!(play.sub_target_mark().is_some());
    let choosing = capture(&mut play, &mut hud, "03-choose-enemy");
    play.sub_target_key(KeyCode::Escape, false, false);
    assert!(play.sub_target().is_none());
    assert_eq!(
        play.snapshot(scene),
        before,
        "cancel must preserve host checkpoint"
    );
    let canceled = capture(&mut play, &mut hud, "04-cancel-list");
    assert_ne!(choosing.pixels, canceled.pixels);
    let click = hud.modal_hit_center(Hit::FieldMenuConfirm(8000)).unwrap();
    let (shown, hit) = hud.modal_hit(click, screen, 1.).unwrap();
    assert!(play.modal_input(&shown, hit));
    play.sub_target_key(KeyCode::Enter, false, false);
    assert!(play.sub_target().is_none());
    assert_eq!(play.party_abilities.cooldown(Ability::Provoke), 1800);
    assert_eq!(play.enmity.entry(target.id, 0).unwrap().1, 1800);
    assert!(play.practice.is_some_and(|r| r.active()));
    let paid = play.snapshot(scene);
    assert!(
        !play.modal_input(&shown, hit),
        "stale click cannot repeat ability"
    );
    assert_eq!(play.snapshot(scene), paid);
    capture(&mut play, &mut hud, "05-provoke-used");
    // Reopen the same real menu and deliberately retry during recast.
    play.key(KeyCode::NumpadSubtract, false);
    for _ in 0..12 {
        if play.hud_menu() == Some((MenuKind::Main, 5)) {
            break;
        }
        play.key(KeyCode::ArrowDown, false);
    }
    assert_eq!(play.hud_menu(), Some((MenuKind::Main, 5)));
    play.key(KeyCode::Enter, false);
    play.key(KeyCode::ArrowDown, false);
    play.key(KeyCode::Enter, false);
    let list = play.field_hud("Traveler").actions.unwrap();
    let index = list.rows.iter().position(|r| r.id == 8000).unwrap();
    for _ in 0..index {
        play.key(KeyCode::ArrowDown, false);
    }
    assert!(play.field_hud("Traveler").actions.unwrap().rows[index]
        .blocker
        .is_some());
    capture(&mut play, &mut hud, "06-recast-refusal");
    assert!(!hud
        .visible_lines()
        .iter()
        .any(|line| line.contains("Target: Self")));
    let before_retry = play.snapshot(scene);
    play.key(KeyCode::Enter, false);
    if play.sub_target().is_some() {
        play.sub_target_key(KeyCode::Enter, false, false);
    }
    assert_eq!(
        play.snapshot(scene),
        before_retry,
        "recast refusal cannot pay or alter host state"
    );
    std::fs::write(out.join("report.txt"), format!("PASS\nadapter={:?}\nScope: owned HUD v3, owned Hume body and owned creature rig {rig_path:?} in a controlled diagnostic floor. Existing trusted level-50 WAR/adoption fixture and hostile Young Wild Rabbit authority target; the visible creature is an explicitly associated stand-in. Painted Provoke row, hostile target cancellation, one accepted use and enmity/recast, stale-click and recast refusal. Scripted UI and fixed poses; no earned progression, native server rule, motion or sound claim.\ntarget={:08x} recast=1800 enmity=1800\n", gpu.adapter_info, target.id)).unwrap();
}
