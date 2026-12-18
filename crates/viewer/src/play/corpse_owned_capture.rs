//! Offscreen proof of a defeated monster's corpse loop and despawn fade
//! (`cor0` after `ded0`, then `kesu`) and of a knockback's drawn
//! displacement, on an owned monster body. Controlled fixture: a flat
//! synthetic area and a 1 HP practice round; the ordinary host attack,
//! victory and population clock run. Runs only with an owned install and
//! `FFXI_CORPSE_CAPTURE_OUTPUT` (a new folder outside the repository); it
//! writes one PNG per age and a report.
use super::*;
use crate::npc_animation::Playback;
use asset_cache::creature::{Creature, Motion};
use std::path::Path;
const ACTOR: u32 = 0x010aa001;
const SCENE: u64 = 0xfed0_fed0_0000_0171;

fn arena() -> Authority {
    use world_core::area::{Actor, Binding, Definition, Role};
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: 170,
                entity_slot: 6890,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: ACTOR,
                source_row: 1,
                name: "Corpse Fixture".into(),
                home: Vec3::new(2., 0., 0.),
                radius: 0.4,
                height: 1.5,
                role: Role::Hostile,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
            [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
        ]),
        Vec2::ZERO,
        SCENE,
        area,
    )
    .unwrap()
}

/// The first plain owned monster rig of the engine's table that keeps its
/// corpse loop.
fn corpse_rig(root: &Path) -> Creature {
    let rows = asset_cache::monster_models::table().unwrap();
    rows.iter()
        .filter(|r| r.model.is_some() && r.export == asset_cache::monster_models::Export::Owned)
        .find_map(|r| {
            r.export
                .load_fitted(root, Path::new(&r.source), r.fit)
                .ok()
                .filter(|c| c.has_corpse() && death_ticks(c) < 200)
        })
        .expect("an owned monster rig with its corpse loop")
}

/// The host ticks the creature's death clip takes at its own rate.
fn death_ticks(c: &Creature) -> u32 {
    (c.period(Motion::Downed).unwrap() / c.frames_per_tick(Motion::Downed).unwrap()).ceil() as u32
}

#[test]
fn corpse_loop_kesu_fade_and_knockback_owned_gpu_capture() {
    let (Some(root), Some(output)) = (
        owned_tests::install(),
        std::env::var_os("FFXI_CORPSE_CAPTURE_OUTPUT"),
    ) else {
        return;
    };
    let root = Path::new(&root);
    let output = std::path::PathBuf::from(output);
    assert!(output.is_absolute());
    std::fs::create_dir(&output).expect("exclusive new capture output required");
    let actor = Arc::new(corpse_rig(root));
    let mut authority = arena();
    let mut cp = authority.checkpoint();
    let mut round = world_core::practice::Round::for_opponent(
        world_core::practice::Opponent::Area(ACTOR),
        cp.health.hp,
    );
    round.enemy_hp = 1;
    cp.practice = Some(round);
    cp.area_motion = world_core::area_motion::Motion::from_population(
        authority.state().area.as_deref().unwrap(),
        &cp.area_combat,
        cp.practice,
    );
    authority.restore(cp).unwrap();
    let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
    assert!(play.command(Command::Attack));
    for _ in 0..120 {
        if play.area_combat.remaining(ACTOR).is_some_and(|n| n > 0) {
            break;
        }
        play.update(Vec2::ZERO, 1. / 60.);
    }
    let total = world_core::area_combat::respawn_ticks(ACTOR);
    assert!(play.area_combat.remaining(ACTOR).is_some_and(|n| n > 0));
    let gpu = renderer::Headless::new().expect("corpse capture requires a GPU adapter");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mesh = actor.mesh(Motion::Idle, 0.).unwrap();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in &mesh.vertices {
        lo = lo.min(Vec3::from(v.position));
        hi = hi.max(Vec3::from(v.position));
    }
    let home = Vec3::new(2., 0., 0.);
    let center = home + (lo + hi) * 0.5;
    let radius = (hi - lo).length().max(1.);
    let eye = center + Vec3::new(0., radius * 0.4, radius * 2.5);
    let vp = renderer::perspective(45f32.to_radians(), 4. / 3., 0.1, radius * 20.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    let mut scene = renderer::mesh::MeshRenderer::new_with_cull(&gpu.device, format, None);
    let mut renderer = renderer::mesh::MeshRenderer::new_with_cull(&gpu.device, format, None);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, &mesh, &actor.surface().unwrap())
        .unwrap();
    renderer.set_unlit(true);
    renderer.set_fog_enabled(false);
    let mut p = Playback::creature(actor.clone());
    let mut notes = vec![format!("adapter={:?}", gpu.adapter_info)];
    let mut render = |play: &PlayState, p: &mut Playback, name: &str| {
        if let Some(mesh) = p.update(play, ACTOR, true, 1. / 60.).unwrap() {
            renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
        }
        let alpha = p.defeat_alpha(play, ACTOR).unwrap();
        renderer.set_layer_opacity(alpha);
        let npc = play.npcs.iter().find(|n| n.id == ACTOR).unwrap();
        renderer.set_model(npc_model(play, npc));
        let shown = p.visible(play, ACTOR);
        let frame = if shown {
            scene.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (640, 480),
                &mut renderer,
            )
        } else {
            scene.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 640, 480)
        };
        frame
            .write_png(&output.join(format!("{name}.png")))
            .unwrap();
        (alpha, shown, frame)
    };
    let mut frames = Vec::new();
    let death = death_ticks(&actor);
    let (dying, early, late) = (death / 2, death + 20, death + 70);
    notes.push(format!("death clip {death} ticks"));
    for age in [dying, early, late, 299, 345, 389, 395] {
        while total - play.area_combat.remaining(ACTOR).unwrap() < age {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        let (alpha, shown, frame) = render(&play, &mut p, &format!("corpse-age{age:03}"));
        let motion = p.creature_clip().map(|(name, _, _)| name).unwrap_or("?");
        notes.push(format!(
            "age {age}: motion {motion} alpha {alpha} shown {shown} pixels {}",
            frame.non_background_count()
        ));
        if age == dying {
            assert_eq!(motion, "downed");
        } else if age == early || age == late {
            assert_eq!(motion, "corpse", "the corpse loop follows the death clip");
            let (want, frame) = crate::npc_animation::downed_pose(&actor, age as u16).unwrap();
            assert_eq!(want, Motion::Corpse);
            assert!(
                p.mesh().unwrap() == actor.mesh(Motion::Corpse, frame).unwrap(),
                "the drawn pose is the corpse loop's frame"
            );
        }
        if age < 300 {
            assert_eq!(alpha, 1.);
        } else if age < 390 {
            assert!(alpha > 0. && alpha < 1., "kesu fade at {age}: {alpha}");
        } else {
            assert_eq!(alpha, 0., "faded out");
        }
        frames.push((age, frame));
    }
    // The corpse loop moves (two corpse frames differ) and the fade thins
    // the body on screen.
    let pixels = |age| {
        frames
            .iter()
            .find(|(a, _)| *a == age)
            .unwrap()
            .1
            .pixels
            .clone()
    };
    notes.push(format!(
        "corpse frames at {early} and {late} differ on screen: {}",
        pixels(early) != pixels(late)
    ));
    let count = |age| {
        frames
            .iter()
            .find(|(a, _)| *a == age)
            .unwrap()
            .1
            .non_background_count()
    };
    assert!(count(299) > 0);
    // Knockback: the drawn body is displaced along the push from the
    // player, then eased back; the host's position never moves.
    let host = play.npcs.iter().find(|n| n.id == ACTOR).unwrap().position;
    let push = asset_cache::action_effects::knockback::Push::level(4).unwrap();
    let now = play.clock.ticks() as f32;
    let mut live = PlayState::from_client(Client::diagnostic(arena()).unwrap(), None);
    // A fresh body per frame: the same idle pose, so only the place differs.
    let idle = || Playback::creature(actor.clone());
    live.knockback.set_now(now);
    let (_, _, before) = render(&live, &mut idle(), "knockback-before");
    assert!(live
        .knockback
        .start(ACTOR, now, push, false, live.player.position, host));
    live.knockback.set_now(now + f32::from(push.settled()));
    let (_, _, pushed) = render(&live, &mut idle(), "knockback-pushed");
    let npc = live.npcs.iter().find(|n| n.id == ACTOR).unwrap();
    let moved = live.npc_drawn_position(npc) - npc.position;
    let shift = moved.length();
    assert!(shift > push.total() * 0.9);
    let away = npc.position - live.player.position;
    assert!(moved.dot(away) > 0., "pushed away from the player");
    notes.push(format!(
        "player {:?}, host {:?}, displaced by {moved:?}",
        live.player.position, npc.position
    ));
    assert_eq!(npc.position, host, "the host position never moves");
    assert!(
        before.pixels != pushed.pixels,
        "the pushed body is drawn elsewhere"
    );
    live.knockback.set_now(now + f32::from(push.length()));
    let (_, _, back) = render(&live, &mut idle(), "knockback-back");
    assert!(
        before.pixels == back.pixels,
        "the body is back where the host keeps it"
    );
    notes.push(format!(
        "knockback level 4: drawn {:.3} from the host position at its farthest, back after {} ticks",
        shift,
        push.length()
    ));
    std::fs::write(output.join("report.txt"), notes.join("\n") + "\n").unwrap();
}
