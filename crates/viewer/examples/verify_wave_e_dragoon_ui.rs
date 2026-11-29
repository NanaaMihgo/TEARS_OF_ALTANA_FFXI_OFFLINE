//! Bounded Dragoon DRG panels; this private fixture grants no progression.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
use world_core::{dragoon as drg, dragoon_gear as gear, dragoon_rewards::Merit};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_e_dragoon_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    drg::validate_definition()?;
    world_core::merits::validate_definition()?;
    world_core::dragoon_rewards::validate_definition()?;
    let mut model = Model {
        name: "Private Dragoon preview".into(),
        job: "Dragoon presentation".into(),
        hp: (700, 1000),
        mp: (0, 0),
        tp: 1000,
        exp: None,
        gil: Some(50000),
        status: String::new(),
        message: None,
        target: None,
        objective: "Dragoon controls".into(),
        objective_detail: "Private rendering; earned progression is verified separately".into(),
        chat: Vec::new(),
        modal: None,
    };
    let abilities: Vec<_> = drg::Ability::EVERY
        .into_iter()
        .map(|a| AbilityChoice {
            id: 479 + a as u16,
            label: a.label().into(),
            blocker: None,
            cancel_blocker: Some("Paid recast remains spent".into()),
            details: vec![
                format!(
                    "Level {} | Recast {}s",
                    a.definition().level,
                    a.definition().recast / 60
                ),
                "Wyvern HP800 | MP0 | TP1000 | One pet slot".into(),
                "Real action costs, range and recasts apply".into(),
            ],
        })
        .collect();
    let merits: Vec<_> = Merit::EVERY
        .into_iter()
        .map(|m| AbilityChoice {
            id: 489 + m as u16,
            label: format!("{} 0/5", m.label()),
            blocker: Some("No earned merit points".into()),
            cancel_blocker: Some("No active effect".into()),
            details: vec![
                format!("Group{} 0/10 | Unspent0", m.group()),
                "Main DRG75 | Home job station".into(),
            ],
        })
        .collect();
    let artifacts: Vec<_> = gear::tables()
        .iter()
        .map(|s| AbilityChoice {
            id: 500 + s.piece as u16,
            label: format!(
                "Earn {}",
                if s.piece == world_core::artifact_chains::Piece::Hands {
                    "Drachen Fng. Gnt."
                } else {
                    s.item.label()
                }
            ),
            blocker: Some("Visit this artifact's location".into()),
            cancel_blocker: Some("No active effect".into()),
            details: vec![
                s.item.label().into(),
                format!("Main DRG{} | {}", s.level, s.source),
                s.key.map_or(
                    "Win the encounter or speak with this character".into(),
                    |k| format!("Consumes one {}", k.label()),
                ),
                "Each piece can be earned once".into(),
            ],
        })
        .collect();
    let supply = gear::supply(world_core::inventory::Item::Angon).ok_or("Missing Angon source")?;
    let angon = vec![AbilityChoice {
        id: 500,
        label: "Buy Angon".into(),
        blocker: None,
        cancel_blocker: Some("No active effect".into()),
        details: vec![
            format!("Valeriano | {}gil | Owned0/{}", supply.price, supply.stack),
            "Main DRG75 | Equip in Ammo | One per use".into(),
        ],
    }];
    let quest = vec![AbilityChoice {
        id: 507,
        label: "Learn Impulse Drive".into(),
        blocker: Some("Earn Polearm skill240".into()),
        cancel_blocker: Some("No active effect".into()),
        details: vec![
            "Main DRG75 | Polearm240 | Home station | 12000gil".into(),
            "Learn permanently".into(),
        ],
    }];
    let blocked = vec![AbilityChoice {
        id: 481,
        label: "Call Wyvern".into(),
        blocker: Some("Your pet slot is occupied".into()),
        cancel_blocker: Some("No active effect".into()),
        details: vec![
            "Wyvern HP800 | TP1000 | Ready in600s".into(),
            "Dismiss or release your existing pet before calling another".into(),
        ],
    }];
    let mut panels = Vec::new();
    for (name, selected, rows, expected) in [
        ("drg-first", 480, abilities.clone(), Hit::UseAbility(480)),
        ("drg-last", 489, abilities, Hit::UseAbility(489)),
        (
            "drg-merit-first",
            490,
            merits.clone(),
            Hit::ChooseAbility(490),
        ),
        ("drg-merit-last", 498, merits, Hit::ChooseAbility(498)),
        (
            "drg-af-first",
            501,
            artifacts.clone(),
            Hit::ChooseAbility(501),
        ),
        (
            "drg-af-hands",
            504,
            artifacts.clone(),
            Hit::ChooseAbility(504),
        ),
        ("drg-af-last", 506, artifacts, Hit::ChooseAbility(506)),
        ("drg-angon", 500, angon, Hit::UseAbility(500)),
        ("drg-quest", 507, quest, Hit::ChooseAbility(507)),
        ("drg-blocked-call", 481, blocked, Hit::ChooseAbility(481)),
    ] {
        panels.push((name, Modal::Abilities { selected, rows }, expected));
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, modal, expected) in panels {
        model.modal = Some(modal);
        for screen in [(640, 480), (1280, 720)] {
            hud.update(model.clone(), screen, 1.);
            if let Some(Modal::Abilities { selected, .. }) = &model.modal {
                if hud.hit_center(Hit::CancelAbility(*selected)).is_some() {
                    return Err(format!(
                        "{name}: non-removable action exposes Remove effect"
                    ));
                }
            }
            if name.starts_with("drg-af-")
                && !hud
                    .visible_lines()
                    .iter()
                    .any(|line| line == "Earn Drachen Fng. Gnt.")
            {
                return Err(format!("{name}: native artifact row loses the complete hands abbreviation at {screen:?}"));
            }
            if name == "drg-af-hands"
                && !hud
                    .visible_lines()
                    .iter()
                    .any(|line| line == "Drachen Finger Gauntlets")
            {
                return Err(format!(
                    "{name}: selected full hands identity is clipped at {screen:?}"
                ));
            }
            if name == "drg-blocked-call" && hud.hit_center(Hit::UseAbility(481)).is_some() {
                return Err("Blocked Call Wyvern exposes a usable control".into());
            }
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
    println!("PASS twenty native Dragoon captures with bounded enabled and blocked controls; private presentation only");
    Ok(())
}
