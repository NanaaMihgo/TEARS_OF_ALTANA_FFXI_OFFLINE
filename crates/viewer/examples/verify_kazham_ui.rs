//! Private owned-window/font Kazham passage previews and hit-bound checks.
use std::{path::Path, sync::Arc};
use ui::game::{GameHud, Hit, Modal, Model, ServiceChoice};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 2 {
        return Err("verify_kazham_ui RANK8_PACKAGE NEW_PRIVATE_OUTPUT".into());
    }
    let base = Path::new(&a[0]);
    let out = Path::new(&a[1]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with("/tmp") && !parent.starts_with(repo.join("target")) {
        return Err("Use /tmp or external target".into());
    }
    if out.exists() {
        return Err("Output must be new".into());
    }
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
        gil: Some(148200),
        modal: None,
        name: "Private passage preview".into(),
        job: "WHM1".into(),
        hp: (11, 28),
        mp: (0, 16),
        tp: 0,
        exp: None,
        status: "".into(),
        message: None,
        target: None,
        objective: "Kazham passage".into(),
        objective_detail: "Source/private only".into(),
        chat: vec![],
    };
    let choice = |id, label: &str, reason: Option<&str>| ServiceChoice {
        item: None,
        id,
        label: label.into(),
        blocker: reason.map(str::to_owned),
    };
    let cases=[
        ("request",vec!["Airship pass for Kazham | 148,200 gil carried".into(),"Carried keys: Ghelsba 0 / Palborough 0 / Giddeus 0. Bring all three to Guddal, or choose the 148,000 gil purchase.".into(),"Key drops: Fort Ghelsba / Orcish Fighter; Palborough / Copper Quadav; Giddeus / Yagudo Votary. 25% offline chance; collect overflow in Items.".into()],vec![choice(1,"G Trade all three carried chest keys",Some("Carry Ghelsba, Palborough and Giddeus Chest Keys")),choice(2,"P Purchase pass | review 148,000-gil price",None)]),
        ("confirmation",vec!["Spend 148,000 gil to buy the permanent airship pass for Kazham? Carried gil: 148200.".into(),"The three-key quest route remains available if you keep your gil. This pass is separate from the rank 5 city airship pass.".into(),"The pass price does not include the 200 gil fare for each future journey. Press Y to buy or N to return.".into()],vec![choice(7,"Y Buy permanent pass | 148,000 gil",None),choice(8,"N Keep my gil | return to passage choices",None)]),
        ("voyage",vec!["Port Jeuno to Kazham | Departure in 08:48 | Paused".into(),"200 gil is reserved until arrival. The saved wait and flight use normal game time; pause freezes both.".into(),"Offline adaptation: wait at the dock, then load the arrival. Cancelling keeps your fare. Esc opens the save/pause menu.".into()],vec![choice(4,"X Cancel voyage | no fare charged",None),choice(5,"Space Resume voyage",None)]),
    ];
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for screen in [(720, 480), (1280, 720)] {
        for (name, status, choices) in &cases {
            model.modal = Some(Modal::Passage {
                title: if *name == "confirmation" {
                    "Confirm Kazham pass purchase"
                } else {
                    "Kazham passage service"
                }
                .into(),
                status: status.clone(),
                choices: choices.clone(),
                close: "Esc Close service / save menu".into(),
            });
            hud.update(model.clone(), screen, 1.);
            for c in choices {
                let hit = hud.hit_center(Hit::PassageAction(c.id));
                if hit.is_some() != c.blocker.is_none() {
                    return Err("Disabled passage hit or missing control".into());
                }
                if let Some((x, y)) = hit {
                    if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                        return Err("Passage button outside viewport".into());
                    }
                }
            }
            if hud.hit_center(Hit::PassageClose).is_none() {
                return Err("Missing passage close/menu control".into());
            }
            let c = hud.canvas();
            renderer::OffscreenFrame {
                width: c.width,
                height: c.height,
                bytes_per_row: c.width * 4,
                pixels: c.pixels.clone(),
            }
            .write_png(&out.join(format!("{name}-{}x{}.png", screen.0, screen.1)))
            .map_err(|e| e.to_string())?;
        }
    }
    println!("PASS owned UI passage, purchase review and voyage previews; disabled hits and viewport bounds. No human gameplay acceptance.");
    Ok(())
}
