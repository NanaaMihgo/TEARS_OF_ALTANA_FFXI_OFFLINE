//! Source-bound private pet presentation; this fixture grants no playable job.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    pets::{Admission, Command, Owner, Recipient, State, Target},
};
fn details(pet: State) -> Vec<String> {
    let d = pet.profile().unwrap();
    let mut lines = vec![
        format!("{} | {} | Level {}", d.label, d.kind.label(), pet.level()),
        format!(
            "HP {}/{} | MP {}/{} | TP {}/3000",
            pet.hp(),
            pet.caps().hp,
            pet.mp(),
            pet.caps().mp,
            pet.tp()
        ),
        "Owner: Hostile enemy | Follow".into(),
    ];
    lines.push(if let Some(p) = pet.pending() {
        format!(
            "Acting: {:.1}s | Paid MP {} | TP {}",
            f32::from(p.remaining) / 60.,
            p.paid_mp,
            p.paid_tp
        )
    } else {
        "No attack target selected".into()
    });
    lines
}
fn rows(pet: State) -> Vec<AbilityChoice> {
    let mut rows: Vec<_> = [
        Command::Follow,
        Command::Stay,
        Command::Attack,
        Command::Dismiss,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, command)| AbilityChoice {
        id: 400 + i as u16,
        label: format!("Pet: {}", command.label()),
        details: vec!["No pet is present".into()],
        blocker: Some("No living player pet".into()),
        cancel_blocker: None,
    })
    .collect();
    rows.push(AbilityChoice {
        id: 404,
        label: "Target hostile pet".into(),
        details: details(pet),
        blocker: None,
        cancel_blocker: None,
    });
    rows
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_e_pet_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
    }
    let base = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let parent = out
        .parent()
        .ok_or("Missing output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if (!parent.starts_with("/tmp") && !parent.starts_with(repo.join("target"))) || out.exists() {
        return Err("Use a fresh private output below /tmp or target".into());
    }
    let owner = world_core::field_magic::ACTORS[0];
    let area = Definition::new_with_spawn(
        Binding {
            scene: 42,
            area_ordinal: 120,
            entity_slot: 6840,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: owner,
            source_row: 29,
            name: "Yagudo Theologist".into(),
            home: glam::Vec3::new(0., 0., 2.),
            radius: 0.3,
            height: 1.,
            role: Role::Hostile,
        }],
        glam::Vec3::ZERO,
    )?;
    world_core::enemies::builtin()?.validate_area(&area)?;
    let mut pet = State::default();
    assert!(pet.admit(Admission::called(
        Owner::Hostile(owner),
        4,
        1,
        42,
        area.identity()
    )?)?);
    assert!(pet.place(42, area.identity(), glam::Vec3::new(1., 0., 0.), 0.));
    let idle = pet;
    assert_eq!(pet.grant_tp(1000), 1000);
    assert!(pet.begin_action(1, Target::Friendly(Recipient::Player), 30, 240, 10, 500));
    pet.validate()?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin"))?;
    let mut hud = GameHud::new(bundle.font)?;
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|i| i.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    let mut model = Model {
        name: "Private pet preview".into(),
        job: "Shared pet foundation".into(),
        hp: (100, 100),
        mp: (0, 0),
        tp: 0,
        exp: None,
        gil: None,
        status: String::new(),
        message: None,
        target: None,
        objective: "Source-bound hostile pet fixture".into(),
        objective_detail: "Presentation only; job availability remains gated".into(),
        chat: Vec::new(),
        modal: None,
    };
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, pet, selected, expected) in [
        ("pet-idle", idle, 404, Hit::UseAbility(404)),
        ("pet-paid", pet, 404, Hit::UseAbility(404)),
        ("pet-refusal", pet, 400, Hit::ChooseAbility(400)),
    ] {
        model.modal = Some(Modal::Abilities {
            selected,
            rows: rows(pet),
        });
        for screen in [(640, 480), (1280, 720)] {
            hud.update(model.clone(), screen, 1.);
            let (x, y) = hud
                .hit_center(expected)
                .ok_or_else(|| format!("{name}: expected control missing at {screen:?}"))?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err(format!("{name}: control outside screen"));
            }
            let canvas = hud.canvas();
            renderer::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels: canvas.pixels.clone(),
            }
            .write_png(&out.join(format!("{name}-{}x{}.png", screen.0, screen.1)))
            .map_err(|e| e.to_string())?;
        }
    }
    println!("PASS six native pet UI captures and bounded controls; private source-checked presentation only");
    Ok(())
}
