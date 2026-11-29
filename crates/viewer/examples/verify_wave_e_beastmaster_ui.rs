//! Bounded source-defined BST panels; this private fixture grants no progression.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
use world_core::{beastmaster as bst, beastmaster_gear as gear, beastmaster_rewards::Merit};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_e_beastmaster_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    gear::validate_runtime()?;
    bst::validate_definition()?;
    let mut model = Model {
        name: "Private Beastmaster preview".into(),
        job: "Beastmaster presentation".into(),
        hp: (700, 1000),
        mp: (0, 0),
        tp: 1000,
        exp: None,
        gil: Some(50000),
        status: String::new(),
        message: None,
        target: None,
        objective: "Source-defined Beastmaster controls".into(),
        objective_detail: "Private rendering; earned progression is verified separately".into(),
        chat: Vec::new(),
        modal: None,
    };
    let abilities: Vec<_> = bst::Ability::EVERY
        .into_iter()
        .map(|a| AbilityChoice {
            id: 409 + a as u16,
            label: a.label().into(),
            blocker: None,
            cancel_blocker: Some("Paid recast remains spent".into()),
            details: vec![
                format!(
                    "Level {} | Active {}s | Recast {}s",
                    a.definition().level,
                    a.definition().duration / 60,
                    a.definition().recast / 60
                ),
                "Actual owned pet; source, resource and target checks apply".into(),
            ],
        })
        .collect();
    let ready: Vec<_> = bst::MoveId::READY
        .into_iter()
        .map(|m| AbilityChoice {
            id: 360 + m as u16,
            label: format!("Ready: {}", m.label()),
            blocker: None,
            cancel_blocker: Some("Paid TP and charges retained".into()),
            details: vec![
                format!(
                    "{} charges | 3/3 available | Pet TP1000/3000",
                    m.definition().charges
                ),
                "Requires the called pet's own supported move; spends all current pet TP".into(),
            ],
        })
        .collect();
    let merits: Vec<_> = Merit::EVERY
        .into_iter()
        .map(|m| AbilityChoice {
            id: 429 + m as u16,
            label: format!("{} 0/5", m.label()),
            blocker: Some("No earned merit points".into()),
            cancel_blocker: None,
            details: vec![
                format!("Group{} 0/10 | Shared earned pool0", m.group()),
                "Main BST75 and the home job station are required".into(),
            ],
        })
        .collect();
    let supply: Vec<_> = gear::supplies()
        .iter()
        .enumerate()
        .map(|(i, s)| AbilityChoice {
            id: 440 + i as u16,
            label: format!("Buy {}", s.item.label()),
            blocker: None,
            cancel_blocker: None,
            details: vec![
                format!("Valeriano | {} gil | Owned0/{}", s.price, s.stack),
                format!("Equip in Ammo | Minimum level{}", s.level),
                "One paid unit per purchase; no resale".into(),
            ],
        })
        .collect();
    let artifacts: Vec<_> = gear::tables()
        .iter()
        .map(|s| AbilityChoice {
            id: 453 + s.piece as u16,
            label: format!("Earn {}", s.item.label()),
            blocker: Some("Visit this artifact's actual source".into()),
            cancel_blocker: None,
            details: vec![
                format!("Main BST{} | {} in area{}", s.level, s.source, s.area),
                s.key.map_or(
                    "Actual source interaction or resolved victory".into(),
                    |key| format!("Consumes one {}", key.label()),
                ),
                "Native identity; authored offline acquisition route".into(),
            ],
        })
        .collect();
    let quest = vec![AbilityChoice {
        id: 472,
        label: "Learn Quested Axe skill".into(),
        blocker: Some("Earn Axe skill250".into()),
        cancel_blocker: None,
        details: vec![
            "Earned main BST75 | Axe250 | Home station | 12000gil".into(),
            "Retained across job changes and merit respec".into(),
        ],
    }];
    let mut panels = Vec::new();
    for (name, selected, rows, expected) in [
        ("bst-first", 410, abilities.clone(), Hit::UseAbility(410)),
        ("bst-last", 419, abilities, Hit::UseAbility(419)),
        ("bst-ready-first", 460, ready.clone(), Hit::UseAbility(460)),
        ("bst-ready-last", 471, ready, Hit::UseAbility(471)),
        (
            "bst-merit-first",
            430,
            merits.clone(),
            Hit::ChooseAbility(430),
        ),
        ("bst-merit-last", 438, merits, Hit::ChooseAbility(438)),
        (
            "bst-supply-first",
            440,
            supply.clone(),
            Hit::UseAbility(440),
        ),
        ("bst-supply-last", 453, supply, Hit::UseAbility(453)),
        (
            "bst-af-first",
            454,
            artifacts.clone(),
            Hit::ChooseAbility(454),
        ),
        ("bst-af-last", 459, artifacts, Hit::ChooseAbility(459)),
        ("bst-quest", 472, quest, Hit::ChooseAbility(472)),
    ] {
        panels.push((name, Modal::Abilities { selected, rows }, expected));
    }
    panels.push((
        "bst-scan",
        Modal::Abilities {
            selected: 420,
            rows: vec![AbilityChoice {
                id: 420,
                label: "Wide Scan".into(),
                blocker: None,
                cancel_blocker: None,
                details: vec![
                    "Earned native range125m | Actual visible hostile poses".into(),
                    "Lists nearby targets in the battle log".into(),
                ],
            }],
        },
        Hit::UseAbility(420),
    ));
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, modal, expected) in panels {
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
    println!("PASS twenty-four native BST source-defined UI captures and bounded controls; private presentation only");
    Ok(())
}
