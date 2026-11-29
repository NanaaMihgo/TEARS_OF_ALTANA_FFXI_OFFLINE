//! Opt-in actual ScenePet/GPU proof using converted caches only. Prior assembly
//! ownership, level75 skills, placement and carried TP are analytical input
//! contexts, not ordinary admission or acquisition proofs. Actual PET payment,
//! ticking, cancellation, codec retention and release operate on those inputs.
use super::{pet_animation::Pose, ScenePet};
use asset_cache::{proof_output::Output, puppetmaster_appearance::Registry};
use engine::mesh::{Bounds, MeshData};
use glam::{Mat4, Vec3};
use renderer::{mesh::MeshRenderer, Headless};
use std::{fmt::Write, path::PathBuf};
use world_core::{
    pets::{self, Admission, Order, Owner, Target},
    puppetmaster::{self as pup, Action, Frame, Head},
    puppetmaster_feedback_catalog as feedback,
    puppetmaster_toolkit::{self as toolkit, NativeSpell},
    puppetmaster_toolkit_catalog as spells, puppetmaster_trial as trial,
    puppetmaster_trial_instance as instance, puppetmaster_trial_runtime as runtime,
    spellbook::Spell,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn admit_player(field: &mut pets::Field, profile: u16) {
    let mut admission = Admission::called(
        Owner::Player,
        profile,
        75,
        trial::ARENA_SCENE,
        instance::derived_population(),
    )
    .unwrap();
    admission.tp = 1500; // Explicit prior-resource context; no combat earning claim.
    assert!(field.player_mut().admit(admission).unwrap());
    assert!(field.player_mut().place(
        trial::ARENA_SCENE,
        instance::derived_population(),
        Vec3::new(-0.8, 0., 0.2),
        0.35
    ));
}
fn fixture(profile: u16) -> pets::Field {
    let mut field = pets::Field::default();
    admit_player(&mut field, profile);
    field
}
fn admit_trial_hostile(field: &mut pets::Field) {
    // Existing authored trial owner/profile constants, not a new NPC identity
    // or a claim that the owned Harlequin body is a certified native Valkeng.
    let mut admission = Admission::called(
        Owner::Hostile(trial::MENTOR_ACTOR),
        runtime::VALKENG_PROFILE,
        runtime::OWNER_LEVEL,
        trial::ARENA_SCENE,
        instance::derived_population(),
    )
    .unwrap();
    admission.hp = runtime::VALKENG_HP;
    admission.mp = runtime::VALKENG_MP;
    assert!(field.hostile_mut().admit(admission).unwrap());
    assert!(field.hostile_mut().place(
        trial::ARENA_SCENE,
        instance::derived_population(),
        Vec3::new(0.8, 0., 0.1),
        -0.4
    ));
}
fn attack_order(field: &mut pets::Field) {
    assert!(field
        .player_mut()
        .set_target(Some(Target::Enemy(trial::MENTOR_ACTOR))));
    assert!(field.player_mut().set_order(Order::Attack));
}
fn advance(field: &mut pets::Field, tick: &mut u64, frames: u16) {
    for _ in 0..frames {
        field.player_mut().tick();
        field.hostile_mut().tick();
        *tick += 1;
    }
}
fn world_bounds(mesh: &MeshData, transform: Mat4) -> Bounds {
    let local = mesh.bounds().unwrap();
    let mut result = Bounds::empty();
    for x in [local.min[0], local.max[0]] {
        for y in [local.min[1], local.max[1]] {
            for z in [local.min[2], local.max[2]] {
                result.extend(transform.transform_point3(Vec3::new(x, y, z)).to_array());
            }
        }
    }
    result
}

struct Probe {
    gpu: Headless,
    registry: Registry,
    output: Output,
    report: String,
    captures: usize,
}
impl Probe {
    fn scenes(&self) -> [ScenePet; 2] {
        ScenePet::new(
            &self.gpu.device,
            &self.gpu.queue,
            FORMAT,
            self.registry.clone(),
        )
    }
    fn update(&self, scene: &mut ScenePet, field: &pets::Field, tick: u64) -> bool {
        let before = field.encode();
        let visible = scene
            .update(&self.gpu.device, &self.gpu.queue, field, tick)
            .unwrap();
        assert_eq!(
            field.encode(),
            before,
            "renderer changed actual PET resources/context"
        );
        visible
    }
    fn reference(&self, pose: Pose) -> MeshRenderer {
        let model = self.registry.get(pose.profile).unwrap();
        let mesh = model.mesh(pose.tag, pose.frame).unwrap();
        let mut render = MeshRenderer::new(&self.gpu.device, FORMAT);
        render.upload_dynamic(&self.gpu.device, &self.gpu.queue, &mesh);
        render
            .attach_surface(
                &self.gpu.device,
                &self.gpu.queue,
                &mesh,
                &model.surface().unwrap(),
            )
            .unwrap();
        render.set_model(pose.transform);
        render.set_unlit(true);
        render.set_fog_enabled(false);
        render
    }
    fn fit(&self, pose: Pose) -> Bounds {
        let model = self.registry.get(pose.profile).unwrap();
        let mut fit = Bounds::empty();
        // Fixed authored per-tag union across the same five source fractions
        // as the accepted laboratory. Actual mesh/root coordinates are intact.
        for fraction in [0., 0.25, 0.5, 0.75, 1.] {
            let mesh = model
                .mesh(pose.tag, model.period(pose.tag).unwrap() * fraction)
                .unwrap();
            let bounds = world_bounds(&mesh, pose.transform);
            fit.extend(bounds.min);
            fit.extend(bounds.max);
        }
        fit
    }
    fn check(
        &mut self,
        scene: &mut ScenePet,
        field: &pets::Field,
        tick: u64,
        name: &str,
        tag: [u8; 4],
    ) -> Pose {
        assert!(self.update(scene, field, tick));
        let pose = scene
            .pose
            .expect("actual ScenePet must select a native cache pose");
        assert_eq!(pose.tag, tag, "{name}");
        let model = self.registry.get(pose.profile).unwrap();
        let mesh = model.mesh(pose.tag, pose.frame).unwrap();
        assert_eq!(
            scene.renderer.upload_stats().source_vertices,
            mesh.vertices.len()
        );
        assert_eq!(
            scene.renderer.triangle_count() as usize,
            mesh.triangle_count()
        );
        assert_eq!(
            scene.renderer.surface_stats().unwrap().images,
            model.surface().unwrap().images.len()
        );
        assert!(
            mesh.vertices.len() > 100,
            "native proof cannot count marker topology"
        );
        let mut reference = self.reference(pose);
        scene.renderer.set_unlit(true);
        scene.renderer.set_fog_enabled(false);
        let (vp, eye) =
            renderer::mesh::frame_bounds_dir(&self.fit(pose), 1., Vec3::new(0.35, 0.08, 1.));
        let actual =
            scene
                .renderer
                .render_offscreen(&self.gpu.device, &self.gpu.queue, vp, eye, 384, 384);
        let expected =
            reference.render_offscreen(&self.gpu.device, &self.gpu.queue, vp, eye, 384, 384);
        assert_eq!(
            actual.pixels, expected.pixels,
            "{name}: actual consumer differs from native geometry/textures/transform"
        );
        assert!(
            actual.non_background_count() > 147,
            "{name}: native body not visible"
        );
        self.output
            .write(&format!("{name}.png"), &actual.png_bytes())
            .unwrap();
        writeln!(
            self.report,
            "{name}\t{}\t{}\t{}\t{:.6}\t{}\t{}",
            pose.profile,
            pose.generation,
            String::from_utf8_lossy(&pose.tag),
            pose.frame,
            mesh.vertices.len(),
            actual.non_background_count()
        )
        .unwrap();
        self.captures += 1;
        pose
    }
    fn dual(&mut self, scenes: &mut [ScenePet; 2]) {
        let [player, hostile] = scenes;
        let p = player.pose.unwrap();
        let h = hostile.pose.unwrap();
        assert_ne!(p.profile, h.profile);
        assert_ne!(p.transform, h.transform);
        let mut bounds = self.fit(p);
        let other = self.fit(h);
        bounds.extend(other.min);
        bounds.extend(other.max);
        let (vp, eye) = renderer::mesh::frame_bounds_dir(&bounds, 1., Vec3::new(0., 0.08, 1.));
        let actual = player.renderer.render_offscreen_with_actor(
            &self.gpu.device,
            &self.gpu.queue,
            vp,
            eye,
            (768, 768),
            &mut hostile.renderer,
        );
        let mut p_ref = self.reference(p);
        let mut h_ref = self.reference(h);
        let expected = p_ref.render_offscreen_with_actor(
            &self.gpu.device,
            &self.gpu.queue,
            vp,
            eye,
            (768, 768),
            &mut h_ref,
        );
        assert_eq!(
            actual.pixels, expected.pixels,
            "dual actual native consumers disagree with their independent bodies"
        );
        assert!(actual.non_background_count() > 1000);
        self.output
            .write("dual-player-hostile.png", &actual.png_bytes())
            .unwrap();
        self.captures += 1;
    }
}

#[test]
fn puppetmaster_pet_native_scene_consumer_all24_paid_phases_and_lifecycle() {
    let (manifest, output) = match (
        std::env::var_os("FFXI_PUPPETMASTER_APPEARANCES"),
        std::env::var_os("FFXI_PUPPETMASTER_PET_NATIVE_OUT"),
    ) {
        (None, None) => return, // This ordinary test run makes no native claim.
        (Some(manifest), Some(output)) => (PathBuf::from(manifest), PathBuf::from(output)),
        _ => panic!("native ScenePet proof requires both explicit environment paths"),
    };
    assert!(manifest.is_absolute() && output.is_absolute());
    let manifest = manifest.canonicalize().unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let output = Output::create(&output, &target, manifest.parent().unwrap()).unwrap();
    let registry = Registry::read(&manifest).unwrap();
    assert!(registry.complete());
    let gpu = Headless::new().expect("native ScenePet proof requires actual GPU");
    if let Ok(expected) = std::env::var("FFXI_PROBE_GPU_NAME") {
        assert!(gpu.adapter_info.name.contains(&expected));
    }
    output.write("scope.txt",b"Actual ScenePet native-cache consumer. Analytical prior assembly ownership, level 75 skills, placement and 1500 TP input contexts; no ordinary admission/acquisition claim. Actual PET begin_action payments, live ticks, cancellation, placement, release and codec retention are exercised. PET codec restore is not Host disk Continue. Comparison uses actual native topology/textures and world transforms through independent GPU upload. Camera uses fixed five-fraction per-profile/raw-tag union; unlit/no-fog inspection policy. No exact native WS/spell association or human fidelity acceptance.\n").unwrap();
    output
        .write(
            "adapter.txt",
            format!("{:?}\n", gpu.adapter_info).as_bytes(),
        )
        .unwrap();
    let mut probe = Probe {
        gpu,
        registry,
        output,
        report: "case\tprofile\tgeneration\traw_tag\tframe\tvertices\tvisible_pixels\n".into(),
        captures: 0,
    };
    let mut scenes = probe.scenes();
    for head in Head::ALL {
        for frame in Frame::ALL {
            let profile = pup::profile(head, frame);
            let field = fixture(profile);
            let pose = probe.check(
                &mut scenes[0],
                &field,
                0,
                &format!("body-p{profile}"),
                *b"idl0",
            );
            assert_eq!(pose.profile, profile);
            assert_eq!(pose.generation, field.player().generation());
            assert!(!probe.update(&mut scenes[1], &field, 0));
        }
    }
    // Separate simultaneous slots: actual authored hostile context and a
    // different selected player body. No player-assembly inference for hostile.
    let mut field = fixture(pup::profile(Head::Stormwaker, Frame::Stormwaker));
    admit_trial_hostile(&mut field);
    probe.check(&mut scenes[0], &field, 100, "dual-player", *b"idl0");
    let hostile = probe.check(&mut scenes[1], &field, 100, "dual-hostile", *b"idl0");
    assert_eq!(hostile.profile, runtime::VALKENG_PROFILE);
    probe.dual(&mut scenes);
    let exception = trial::boss::Action::ExceptionalStun;
    let (windup, recovery) = exception.timing();
    let hostile_mp = field.hostile().mp();
    assert!(field.hostile_mut().begin_action(
        exception.action_id(),
        Target::Friendly(pets::Recipient::Player),
        windup,
        recovery,
        exception.mp(),
        0
    ));
    assert_eq!(field.hostile().mp(), hostile_mp - exception.mp());
    probe.check(
        &mut scenes[1],
        &field,
        100,
        "trial-hostile-paid-stun-raise",
        *b"ma10",
    );
    let mut tick = 100;
    advance(&mut field, &mut tick, 80);
    let phase = probe.check(
        &mut scenes[1],
        &field,
        tick,
        "trial-hostile-paid-stun-hold",
        *b"ma20",
    );
    let restored = pets::Field::decode(&field.encode()).unwrap();
    let mut cold = probe.scenes();
    assert_eq!(
        probe.check(
            &mut cold[1],
            &restored,
            tick,
            "trial-hostile-codec-restored",
            *b"ma20"
        ),
        phase
    );
    assert!(field.hostile_mut().cancel_action());
    assert_eq!(field.hostile().mp(), hostile_mp - exception.mp());
    field.hostile_mut().release();
    assert!(!probe.update(&mut scenes[1], &field, tick));
    assert!(scenes[1].pose.is_none());
    assert!(probe.update(&mut scenes[0], &field, tick));
    let resources = (
        field.player().hp(),
        field.player().mp(),
        field.player().tp(),
    );
    assert!(field
        .player_mut()
        .set_position(Vec3::new(-0.6, 0., 0.2), 0.35));
    probe.check(
        &mut scenes[0],
        &field,
        240,
        "actual-position-walk",
        *b"wlk0",
    );
    assert!(field
        .player_mut()
        .set_position(Vec3::new(0.4, 0., 0.2), 0.35));
    probe.check(&mut scenes[0], &field, 250, "actual-position-run", *b"run0");
    assert_eq!(
        (
            field.player().hp(),
            field.player().mp(),
            field.player().tp()
        ),
        resources
    );

    let mut field = fixture(pup::profile(Head::Harlequin, Frame::Harlequin));
    attack_order(&mut field);
    let mut tick = 1000;
    let recovery = field.player().profile().unwrap().cycle;
    assert!(field.player_mut().begin_action(
        Action::Melee as u16,
        Target::Enemy(trial::MENTOR_ACTOR),
        Action::Melee.windup(),
        recovery,
        0,
        0
    ));
    probe.check(&mut scenes[0], &field, tick, "melee-start", *b"at00");
    advance(&mut field, &mut tick, 7);
    let mid = probe.check(&mut scenes[0], &field, tick, "melee-mid", *b"at00");
    let bytes = field.encode();
    let paused = probe.check(&mut scenes[0], &field, tick, "melee-paused", *b"at00");
    assert_eq!(mid, paused);
    assert_eq!(field.encode(), bytes);
    let restored = pets::Field::decode(&bytes).unwrap();
    let mut cold = probe.scenes();
    let restored_pose = probe.check(
        &mut cold[0],
        &restored,
        tick,
        "melee-codec-restored",
        *b"at00",
    );
    assert_eq!(mid, restored_pose);
    advance(&mut field, &mut tick, Action::Melee.windup() - 7);
    let paid = field.player_mut().take_ready_action().unwrap();
    assert_eq!(paid.action, Action::Melee as u16);
    assert!(field.player().recovery() > 0);
    probe.check(
        &mut scenes[0],
        &field,
        tick,
        "melee-completed-no-replay",
        *b"btl0",
    );

    let mut field = fixture(pup::profile(Head::Stormwaker, Frame::Stormwaker));
    let spell = NativeSpell::Common(Spell::Fire);
    assert!(spells::eligible(
        spell,
        Head::Stormwaker,
        Frame::Stormwaker,
        75,
        286
    ));
    let row = spells::row(spell).unwrap();
    let quote = toolkit::quote_spell(spell, false, false, false, 0, 0, 1).unwrap();
    let mp = field.player().mp();
    assert!(field.player_mut().begin_action(
        spell.action(),
        Target::Enemy(trial::MENTOR_ACTOR),
        row.windup,
        row.recovery,
        quote.quoted_mp,
        0
    ));
    assert_eq!(field.player().mp(), mp - quote.quoted_mp);
    probe.check(&mut scenes[0], &field, 2000, "spell-raise", *b"ma10");
    let mut tick = 2000;
    advance(&mut field, &mut tick, 80);
    probe.check(&mut scenes[0], &field, tick, "spell-hold", *b"ma20");
    assert!(field.player_mut().cancel_action());
    assert_eq!(field.player().mp(), mp - quote.quoted_mp);
    probe.check(
        &mut scenes[0],
        &field,
        tick,
        "spell-interrupted-no-refund",
        *b"idl0",
    );

    let mut field = fixture(pup::profile(Head::Sharpshot, Frame::Sharpshot));
    let before = field.player();
    assert!(field.player_mut().begin_action(
        Action::Ranged as u16,
        Target::Enemy(trial::MENTOR_ACTOR),
        Action::Ranged.windup(),
        before.profile().unwrap().cycle,
        0,
        0
    ));
    let mut tick = 3000;
    probe.check(&mut scenes[0], &field, tick, "ranged-raise", *b"wz00");
    advance(&mut field, &mut tick, 20);
    probe.check(&mut scenes[0], &field, tick, "ranged-hold", *b"wz10");
    advance(&mut field, &mut tick, 20);
    probe.check(&mut scenes[0], &field, tick, "ranged-return", *b"wz20");
    assert_eq!(
        (
            field.player().hp(),
            field.player().mp(),
            field.player().tp()
        ),
        (before.hp(), before.mp(), before.tp())
    );
    let mut ws_field = fixture(pup::profile(Head::Valoredge, Frame::Valoredge));
    let ws = feedback::ws(feedback::BONE_CRUSHER).unwrap();
    let prior_tp = ws_field.player().tp();
    assert!(ws_field.player_mut().begin_action(
        ws.action,
        Target::Enemy(trial::MENTOR_ACTOR),
        ws.windup,
        ws.recovery,
        0,
        prior_tp
    ));
    assert_eq!(ws_field.player().tp(), 0);
    probe.check(
        &mut scenes[0],
        &ws_field,
        4000,
        "physical-ws-paid-tp",
        *b"at20",
    );
    // Actual world unplacement retires presentation without refunding a paid
    // windup. A newly admitted generation cannot inherit the old action pose.
    let old_generation = ws_field.player().generation();
    ws_field.player_mut().arrive();
    assert!(!probe.update(&mut scenes[0], &ws_field, 4001));
    assert!(scenes[0].pose.is_none());
    assert_eq!(ws_field.player().tp(), 0);
    ws_field.player_mut().release();
    assert!(!probe.update(&mut scenes[0], &ws_field, 4002));
    admit_player(
        &mut ws_field,
        pup::profile(Head::Harlequin, Frame::Harlequin),
    );
    assert!(ws_field.player().generation() > old_generation);
    probe.check(
        &mut scenes[0],
        &ws_field,
        4003,
        "replacement-generation",
        *b"idl0",
    );
    ws_field.player_mut().release();
    admit_player(&mut ws_field, 2); // Existing rabbit profile retains foundation marker.
    assert!(probe.update(&mut scenes[0], &ws_field, 4004));
    assert!(scenes[0].pose.is_none());
    assert!(scenes[0].renderer.surface_stats().is_none());
    assert!(scenes[0].renderer.upload_stats().source_vertices < 100);
    assert_eq!(probe.captures, 45);
    probe
        .output
        .write("observations.tsv", probe.report.as_bytes())
        .unwrap();
    probe.output.write("summary.txt",format!("PASS actual ScenePet:24 bodies, independent slots, paid phases, pause, codec restore/no replay, actual retirement/replacement/fallback; {} GPU captures. Qualified analytical prior input contexts; Host disk Continue and ordinary admission remain separate.\n",probe.captures).as_bytes()).unwrap();
}
