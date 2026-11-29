//! Offscreen proof of the armed original-clip bodies read from a published
//! avatar registry: each bound real weapon model drawn in the body's own
//! pose (sheathed, drawing, engaged, each swing, stowing, engaged run), plus
//! the bare-handed bank and the authored ranged model. Shields have no
//! binding: an owned shield model (sub 32, proof scope only) is added to a
//! proof copy of each body to show the shield bone and the shield movement
//! file, next to the same shield under the no-shield movement. No item joins
//! beyond the authored bindings.
//!
//! `preview_armed_avatars <owned-root> <avatars.registry> <new-output-directory>`
//!
//! `preview_armed_avatars --presented <owned-root> <avatars.registry> <new-output>`
//! draws the original-clip presentations of Hume male/female and Elvaan
//! male/female (a version-5 registry) with all six authored artifact weapons
//! and the authored ranged model, in the same frames.
//!
//! `preview_armed_avatars --shots <owned-root> <avatars.registry> <new-output>`
//! (Stage S3l) draws the ranged shot sequence of the authored ranged model
//! on all eight original-clip bodies (the four bodies and the four
//! presentations): its class's `lc##` draw and hold, then `ls##` release,
//! sheathed and with the axe engaged. The bow must be hidden at the draw
//! start and the release end and shown mid-draw, in the hold and mid-release.
use asset_cache::{
    avatar,
    character::{AnimatedCharacter, Gesture, Locomotion},
    original_armory::{Armament, Stance},
    original_avatar,
    original_ranged::{Phase as ShotPhase, Shot},
    proof_output::Output,
};
use formats::pc_tables::ModelSlot;
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{fmt::Write, path::PathBuf};
use world_core::appearance::Appearance;

const BODIES: [(Appearance, &str); 4] = [
    (Appearance::TarutaruMale, "tarutaru-male"),
    (Appearance::TarutaruFemale, "tarutaru-female"),
    (Appearance::Mithra, "mithra"),
    (Appearance::Galka, "galka"),
];

/// Owned shield model used for the shield proofs (Sub `info` byte 5 = 1).
const PROOF_SHIELD: u16 = 32;

/// Authored weapon bindings shown: the Warrior and Red Mage rewards, the
/// paired Monk cesti (main and sub of one model), the authored ranged model
/// alone and with the axe; then the proof shield alone and with the axe,
/// and (`noshieldmove`) the same shield forced onto the no-shield movement.
const CASES: [(&str, &[(u8, u16)]); 9] = [
    ("bare", &[]),
    ("war79", &[(6, 79)]),
    ("rdm251", &[(6, 251)]),
    ("mnk130", &[(6, 130), (7, 130)]),
    ("rng33", &[(8, 33)]),
    ("war79-rng33", &[(6, 79), (8, 33)]),
    ("shield32", &[(7, PROOF_SHIELD)]),
    ("war79-shield32", &[(6, 79), (7, PROOF_SHIELD)]),
    ("noshieldmove-shield32", &[(7, PROOF_SHIELD)]),
];

/// The six authored artifact weapons (Monk's cesti on both hands) and the
/// authored ranged model, for the presented calibrated bodies.
const PRESENTED_CASES: [(&str, &[(u8, u16)]); 9] = [
    ("bare", &[]),
    ("war79", &[(6, 79)]),
    ("mnk130", &[(6, 130), (7, 130)]),
    ("whm112", &[(6, 112)]),
    ("blm220", &[(6, 220)]),
    ("rdm251", &[(6, 251)]),
    ("thf161", &[(6, 161)]),
    ("rng33", &[(8, 33)]),
    ("war79-rng33", &[(6, 79), (8, 33)]),
];
const PRESENTED: [(world_core::appearance::BodyKey, &str); 4] = [
    (world_core::appearance::BodyKey::HumeMale, "hume-male"),
    (world_core::appearance::BodyKey::HumeFemale, "hume-female"),
    (world_core::appearance::BodyKey::ElvaanMale, "elvaan-male"),
    (
        world_core::appearance::BodyKey::ElvaanFemale,
        "elvaan-female",
    ),
];

/// Shot sequence frames: (label, phase, routine ticks, bow must show).
const SHOT_FRAMES: [(&str, ShotPhase, f32, Option<bool>); 12] = [
    ("aim000", ShotPhase::Aim, 0., Some(false)),
    ("aim014", ShotPhase::Aim, 14., None),
    ("aim024", ShotPhase::Aim, 24., None),
    ("aim030", ShotPhase::Aim, 30., None),
    ("aim060", ShotPhase::Aim, 60., Some(true)),
    ("aim116", ShotPhase::Aim, 116., Some(true)),
    ("hold200", ShotPhase::Aim, 200., Some(true)),
    ("release004", ShotPhase::Release, 4., Some(true)),
    ("release030", ShotPhase::Release, 30., Some(true)),
    ("release060", ShotPhase::Release, 60., None),
    ("release068", ShotPhase::Release, 68., None),
    ("release085", ShotPhase::Release, 85., Some(false)),
];

fn shots(
    owned: &std::path::Path,
    registry: &avatar::Registry,
    target: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let mut observations = "body	case	routine	frame	clip	body_pixels	weapon_pixels	bow_extent
"
    .to_owned();
    let mut bodies = Vec::new();
    for (appearance, key) in BODIES {
        bodies.push((key.to_owned(), registry.character(appearance)?));
    }
    for (body, key) in PRESENTED {
        bodies.push((
            format!("original-{key}"),
            registry
                .presentation(body)
                .ok_or("Registry lacks a presentation")?,
        ));
    }
    for (key, c) in bodies {
        let armory = c.armory().ok_or("Registry body lacks an armory")?;
        let routine = armory
            .shot_routine(&[(8, 33)])
            .ok_or("Registry body lacks the ranged routine (needs avatars-v7)")?;
        for (case, models, stance) in [
            ("rng33", &[(8, 33)][..], Stance::Sheathed),
            ("war79-rng33", &[(6, 79), (8, 33)][..], Stance::Engaged),
        ] {
            let armament = armory.armament(models).ok_or("Bound weapon lacks a bank")?;
            let battle = c.battle_ticks(armament)? * 0.25;
            let idle = c.period(Locomotion::Idle)? * 0.3;
            for (label, phase, ticks, must) in SHOT_FRAMES {
                let shot = Shot {
                    class: routine.class(),
                    phase,
                    ticks,
                };
                let local = c.sample_armed_shot(
                    Locomotion::Idle,
                    idle,
                    armament,
                    stance,
                    battle,
                    Some(shot),
                )?;
                let body = c.armed_mesh_from_local(&local, None, armament)?;
                let all = c.armed_weapons(&local, None, armament, models)?;
                let bow = c.armed_weapons(&local, None, armament, &[(8, 33)])?;
                let first = Vec3::from(bow.vertices[0].position);
                let extent = bow
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(v.position).distance(first))
                    .fold(0., f32::max);
                let surface = c.armed_weapon_surface(models)?;
                let (body_pixels, weapon_pixels) = render(
                    &gpu,
                    &c,
                    &body,
                    Some(&(all, surface)),
                    &output,
                    &format!("{key}-{case}-{label}"),
                )?;
                let step = match phase {
                    ShotPhase::Aim => routine.aim(),
                    ShotPhase::Release => routine.release(),
                }
                .iter()
                .rev()
                .find(|s| f32::from(s.start()) <= ticks)
                .map_or("-".into(), |s| {
                    format!("{}?", String::from_utf8_lossy(&s.family()))
                });
                writeln!(
                    observations,
                    "{key}\t{case}\t{}{:02}\t{label}\t{step}\t{body_pixels}\t{weapon_pixels}\t{extent:.3}",
                    if phase == ShotPhase::Aim { "lc" } else { "ls" },
                    routine.class()
                )
                .unwrap();
                if let Some(shown) = must {
                    if shown != (extent > 0.3) || (case == "rng33" && shown != (weapon_pixels > 30))
                    {
                        return Err(format!(
                            "{key} {case} {label}: bow shown={} (extent {extent:.3}, {weapon_pixels} px), expected {shown}",
                            extent > 0.3
                        )
                        .into());
                    }
                }
            }
        }
    }
    output.write("shots.tsv", observations.as_bytes())?;
    output.verify()?;
    println!("PASS ranged shot proof: {}", output.path().display());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--shots") {
        if args.len() != 4 {
            return Err(
                "preview_armed_avatars --shots <owned-root> <avatars.registry> <new-output>".into(),
            );
        }
        let registry = avatar::Registry::read(&PathBuf::from(&args[2]))?;
        return shots(
            &PathBuf::from(&args[1]),
            &registry,
            &PathBuf::from(&args[3]),
        );
    }
    let presented = args.first().is_some_and(|a| a == "--presented");
    if presented {
        args.remove(0);
    }
    if args.len() != 3 {
        return Err(
            "preview_armed_avatars [--presented] <owned-root> <avatars.registry> <new-output>"
                .into(),
        );
    }
    let owned = PathBuf::from(&args[0]);
    let registry = avatar::Registry::read(&PathBuf::from(&args[1]))?;
    let target = PathBuf::from(&args[2]);
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(&target, allowed, &owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let mut observations =
        "body\tcase\tclass\tshield_move\tframe\tbody_pixels\tweapon_pixels\tweapon_hand_distance\tweapon_centre\n".to_owned();
    let mut bodies = Vec::new();
    if presented {
        for (body, key) in PRESENTED {
            let character = registry
                .presentation(body)
                .ok_or("Registry lacks a presentation")?;
            bodies.push((key, character.clone(), character, &PRESENTED_CASES));
        }
    } else {
        for (appearance, key) in BODIES {
            let registered = registry.character(appearance)?;
            let proof = std::sync::Arc::new(original_avatar::with_proof_models(
                &owned,
                appearance,
                &registered,
                &[(ModelSlot::Sub, PROOF_SHIELD)],
            )?);
            bodies.push((key, registered, proof, &CASES));
        }
    }
    for (key, registered, proof, cases) in bodies {
        for &(case, models) in cases.iter() {
            let c = if models.contains(&(7, PROOF_SHIELD)) {
                &proof
            } else {
                &registered
            };
            let armory = c.armory().ok_or("Registry body lacks an armory")?;
            let mut armament = if models.is_empty() {
                Armament::UNARMED
            } else {
                armory.armament(models).ok_or("Bound weapon lacks a bank")?
            };
            if case.starts_with("noshieldmove") {
                armament.shield = false;
            }
            let swings = armory
                .bank(armament.class)
                .ok_or("Missing bank")?
                .swings()
                .len() as u8;
            let draw = c.stance_ticks(armament, true);
            let stow = c.stance_ticks(armament, false);
            let battle = c.battle_ticks(armament)?;
            let idle = c.period(Locomotion::Idle)? * 0.3;
            let run = c.period(Locomotion::Run)? * 0.3;
            let frames = [
                ("idle", Locomotion::Idle, idle, Stance::Sheathed, None),
                (
                    "draw",
                    Locomotion::Idle,
                    idle,
                    draw.map_or(Stance::Engaged, |t| Stance::Drawing(t * 0.5)),
                    None,
                ),
                ("engaged", Locomotion::Idle, idle, Stance::Engaged, None),
                (
                    "attack0",
                    Locomotion::Idle,
                    idle,
                    Stance::Engaged,
                    Some((Gesture::Strike, 0.45)),
                ),
                (
                    "attack1",
                    Locomotion::Idle,
                    idle,
                    Stance::Engaged,
                    Some((Gesture::Strike, 0.45)),
                ),
                (
                    "attack2",
                    Locomotion::Idle,
                    idle,
                    Stance::Engaged,
                    Some((Gesture::Strike, 0.45)),
                ),
                (
                    "stow",
                    Locomotion::Idle,
                    idle,
                    stow.map_or(Stance::Sheathed, |t| Stance::Stowing(t * 0.5)),
                    None,
                ),
                ("engaged-run", Locomotion::Run, run, Stance::Engaged, None),
                ("run", Locomotion::Run, run, Stance::Sheathed, None),
            ];
            for (label, state, frame, stance, gesture) in frames {
                // Swing n plays only when the bank holds it (no wrapped copies).
                let swing = label
                    .strip_prefix("attack")
                    .map_or(0, |n| n.parse::<u8>().unwrap_or(0));
                if swing >= swings {
                    continue;
                }
                let armament = armament.with_swing(swing);
                let local = c.sample_armed(state, frame, armament, stance, battle * 0.25)?;
                let body = c
                    .armed_mesh_from_local(&local, gesture, armament)
                    .map_err(|e| e.to_string())?;
                let hand = c
                    .armed_hand_from_local(&local, gesture, armament)
                    .map_err(|e| e.to_string())?
                    .transform_point3(Vec3::ZERO);
                let weapon = if models.is_empty() {
                    None
                } else {
                    Some((
                        c.armed_weapons(&local, gesture, armament, models)
                            .map_err(|e| e.to_string())?,
                        c.armed_weapon_surface(models).map_err(|e| e.to_string())?,
                    ))
                };
                let distance = weapon.as_ref().map_or(f32::NAN, |(mesh, _)| {
                    mesh.vertices
                        .iter()
                        .map(|v| Vec3::from(v.position).distance(hand))
                        .fold(f32::INFINITY, f32::min)
                });
                let centre = weapon.as_ref().map_or(Vec3::NAN, |(mesh, _)| {
                    mesh.vertices
                        .iter()
                        .map(|v| Vec3::from(v.position))
                        .sum::<Vec3>()
                        / mesh.vertices.len().max(1) as f32
                });
                let (body_pixels, weapon_pixels) = render(
                    &gpu,
                    c,
                    &body,
                    weapon.as_ref(),
                    &output,
                    &format!("{key}-{case}-{label}"),
                )?;
                writeln!(
                    observations,
                    "{key}\t{case}\t{}/{}\t{}\t{label}\t{body_pixels}\t{weapon_pixels}\t{distance:.3}\t{:.3},{:.3},{:.3}",
                    armament.class,
                    armament.variant,
                    armament.shield,
                    centre.x,
                    centre.y,
                    centre.z
                )
                .unwrap();
                // Main weapons must show in every frame; sidearms are
                // recorded (a stowed ranged weapon may sit behind the body).
                let main_only = models.iter().all(|(slot, _)| *slot == 6 || *slot == 7)
                    && !models.contains(&(7, PROOF_SHIELD));
                if weapon.is_some() && weapon_pixels < 30 && main_only {
                    return Err(format!("{key} {case} {label}: weapon not visible").into());
                }
            }
        }
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.verify()?;
    println!("PASS armed avatar proof: {}", output.path().display());
    Ok(())
}

fn render(
    gpu: &Headless,
    c: &AnimatedCharacter,
    body: &engine::mesh::MeshData,
    weapon: Option<&(engine::mesh::MeshData, engine::surface::MeshSurface)>,
    output: &Output,
    name: &str,
) -> Result<(usize, usize), String> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    let mut actor = MeshRenderer::new(&gpu.device, format);
    actor.upload_dynamic(&gpu.device, &gpu.queue, body);
    actor.attach_surface(
        &gpu.device,
        &gpu.queue,
        body,
        &c.surface().map_err(|e| e.to_string())?,
    )?;
    let mut prop = MeshRenderer::new(&gpu.device, format);
    let mut bounds = body.bounds().ok_or("Empty body")?;
    if let Some((mesh, surface)) = weapon {
        prop.upload_dynamic(&gpu.device, &gpu.queue, mesh);
        prop.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
        for v in &mesh.vertices {
            bounds.extend(v.position);
        }
    }
    let mut counts = (0, 0);
    for (view, direction) in [
        ("front", Vec3::new(0.55, 0.25, 1.)),
        ("back", Vec3::new(-0.55, 0.25, -1.)),
    ] {
        // Tight framing (small bodies stay readable).
        let center = Vec3::from(bounds.center());
        let radius = 0.5 * Vec3::from(bounds.size()).length();
        let fov = std::f32::consts::FRAC_PI_4;
        let eye = center + direction.normalize() * (radius / (fov * 0.5).sin() * 1.05);
        let vp = glam::Mat4::perspective_rh(fov, 1., radius * 0.01, radius * 8.)
            * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
        let without = scene.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (512, 512),
            &mut [&mut actor],
            None,
        );
        let with = if weapon.is_some() {
            scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (512, 512),
                &mut [&mut actor, &mut prop],
                None,
            )
        } else {
            scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (512, 512),
                &mut [&mut actor],
                None,
            )
        };
        let changed = with
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(without.pixels.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        counts.0 = counts.0.max(without.non_background_count());
        counts.1 = counts.1.max(changed);
        output.write(&format!("{name}-{view}.png"), &with.png_bytes())?;
    }
    Ok(counts)
}
