//! Bounded native UI rendering with cached fonts/skin and source job identities.
//! This private presentation fixture does not grant or prove earned progression.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model, SpellChoice};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_d_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin"))?;
    let mut hud = GameHud::new(bundle.font)?;
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|image| image.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    let mut model = Model {
        name: "Private Wave D preview".into(),
        job: "Dark Knight Lv75".into(),
        hp: (700, 1000),
        mp: (300, 400),
        tp: 1000,
        exp: None,
        gil: Some(50000),
        status: String::new(),
        message: None,
        target: None,
        objective: "Wave D presentation fixture".into(),
        objective_detail: "Authored offline rules; earned acceptance remains separate".into(),
        chat: Vec::new(),
        modal: None,
    };
    use world_core::{dark_knight as dk, dark_knight_rewards as rewards, dark_magic};
    let abilities: Vec<_> = dk::Ability::EVERY
        .into_iter()
        .map(|ability| AbilityChoice {
            id: ability.menu_id(),
            label: ability.label().into(),
            details: vec![
                format!("Level {} | Active 0s | Ready", ability.definition().level),
                "Paid timers survive travel and job changes".into(),
            ],
            blocker: None,
            cancel_blocker: Some("Effect expires normally".into()),
        })
        .collect();
    let merits: Vec<_> = rewards::Merit::EVERY
        .into_iter()
        .map(|merit| AbilityChoice {
            id: 309 + merit as u16,
            label: format!("{} 0/5", merit.label()),
            details: vec!["Group 2: 0/10 | Shared unspent merits: 0".into()],
            blocker: Some("Not enough earned merit points".into()),
            cancel_blocker: None,
        })
        .collect();
    let spells: Vec<_> = dark_magic::Spell::EVERY
        .into_iter()
        .map(|spell| SpellChoice {
            id: 1000 + spell as u16,
            label: spell.label().into(),
            learned: true,
            scrolls: 0,
            blocker: Some("Already learned".into()),
            cast_blocker: None,
            cancel_blocker: Some("Move to interrupt; payment retained".into()),
            details: vec![
                format!(
                    "DRK {} | MP {}",
                    spell.definition().level,
                    spell.definition().mp
                ),
                format!(
                    "Cast {}s | Recast {}s",
                    spell.definition().cast_ticks / 60,
                    spell.definition().recast_ticks / 60
                ),
                "Authored offline potency and supplier prices".into(),
            ],
        })
        .collect();
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let mut panels = vec![
        (
            "drk-first",
            Modal::Abilities {
                selected: dk::Ability::LastResort.menu_id(),
                rows: abilities.clone(),
            },
            Hit::UseAbility(dk::Ability::LastResort.menu_id()),
        ),
        (
            "drk-last",
            Modal::Abilities {
                selected: dk::Ability::DiabolicEye.menu_id(),
                rows: abilities,
            },
            Hit::UseAbility(dk::Ability::DiabolicEye.menu_id()),
        ),
        (
            "drk-merits",
            Modal::Abilities {
                selected: 310,
                rows: merits,
            },
            Hit::ChooseAbility(310),
        ),
        (
            "drk-magic",
            Modal::Career {
                title: None,
                selected: 1010,
                spells,
                targets: Vec::new(),
                selected_target: 0,
                progress: vec!["Dark magic: paid MP, target, range and interruption checks".into()],
                jobs: None,
            },
            Hit::CastSpell(1010),
        ),
    ];
    let ranger_rows: Vec<_> = world_core::ranger::Ability::EVERY
        .into_iter()
        .map(|a| AbilityChoice {
            id: a.menu_id(),
            label: a.label().into(),
            details: vec![
                format!(
                    "Level {} | Duration {}s | Ready",
                    a.definition().level,
                    a.definition().duration / 60
                ),
                "Paid shot effects retain exact ammo and target bindings".into(),
            ],
            blocker: None,
            cancel_blocker: Some("Effect ends normally".into()),
        })
        .collect();
    let ranger_merits: Vec<_> = world_core::ranger_rewards::Merit::EVERY
        .into_iter()
        .map(|m| AbilityChoice {
            id: 339 + m as u16,
            label: format!("{} 0/5", m.label()),
            details: vec!["Group 2: 0/10 | Shared unspent merits: 0".into()],
            blocker: Some("Not enough earned merit points".into()),
            cancel_blocker: None,
        })
        .collect();
    panels.extend([
        (
            "rng-first",
            Modal::Abilities {
                selected: 330,
                rows: ranger_rows.clone(),
            },
            Hit::UseAbility(330),
        ),
        (
            "rng-last",
            Modal::Abilities {
                selected: 339,
                rows: ranger_rows,
            },
            Hit::UseAbility(339),
        ),
        (
            "rng-merits",
            Modal::Abilities {
                selected: 340,
                rows: ranger_merits,
            },
            Hit::ChooseAbility(340),
        ),
    ]);
    let samurai_rows: Vec<_> = world_core::samurai::Ability::EVERY
        .into_iter()
        .map(|a| AbilityChoice {
            id: 349 + a as u16,
            label: a.label().into(),
            details: vec![
                format!(
                    "Level {} | Duration {}s | Ready",
                    a.definition().level,
                    a.definition().duration / 60
                ),
                "Paid TP and stance timing survive Continue".into(),
            ],
            blocker: None,
            cancel_blocker: Some("Effect ends normally".into()),
        })
        .collect();
    let samurai_merits: Vec<_> = world_core::samurai_rewards::Merit::EVERY
        .into_iter()
        .map(|m| AbilityChoice {
            id: 359 + m as u16,
            label: format!("{} 0/5", m.label()),
            details: vec!["Group 2: 0/10 | Shared unspent merits: 0".into()],
            blocker: Some("Not enough earned merit points".into()),
            cancel_blocker: None,
        })
        .collect();
    let allies = vec![AbilityChoice {
        id: 373,
        label: world_core::party_battle::label(world_core::party::Member::SanDoriaHealer).into(),
        details: vec![
            "Living placed ally | TP 500/3000".into(),
            "Select for Shikikoyo's real surplus TP transfer".into(),
        ],
        blocker: None,
        cancel_blocker: None,
    }];
    panels.extend([
        (
            "sam-first",
            Modal::Abilities {
                selected: 350,
                rows: samurai_rows.clone(),
            },
            Hit::UseAbility(350),
        ),
        (
            "sam-last",
            Modal::Abilities {
                selected: 358,
                rows: samurai_rows,
            },
            Hit::UseAbility(358),
        ),
        (
            "sam-merits",
            Modal::Abilities {
                selected: 360,
                rows: samurai_merits,
            },
            Hit::ChooseAbility(360),
        ),
        (
            "sam-ally",
            Modal::Abilities {
                selected: 373,
                rows: allies,
            },
            Hit::UseAbility(373),
        ),
    ]);
    for (name, modal, expected) in panels {
        model.job = if name.starts_with("rng") {
            "Ranger Lv75".into()
        } else if name.starts_with("sam") {
            "Samurai Lv75".into()
        } else {
            "Dark Knight Lv75".into()
        };
        model.modal = Some(modal);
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
    println!("PASS twenty-two native Wave D UI captures and bounded action controls; private rendering fixture only");
    Ok(())
}
