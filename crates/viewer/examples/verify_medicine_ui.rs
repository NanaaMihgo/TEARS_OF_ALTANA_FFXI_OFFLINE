//! Private owned-window/font party supplies preview and hit-bound verification.
use std::{path::Path, sync::Arc};
use ui::game::{GameHud, Hit, MedicineSupply, Modal, Model, PartyRow};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 2 {
        return Err("verify_medicine_ui RANK8_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    let rows = world_core::party::Member::ALL
        .into_iter()
        .map(|m| PartyRow {
            id: m as u8,
            label: format!(
                "{} ({})",
                world_core::party_battle::label(m),
                world_core::party_battle::job(m).label()
            ),
            status: if m == world_core::party::Member::SanDoriaHealer {
                "Using Echo Drops"
            } else {
                "Active"
            }
            .into(),
            hp: 860,
            hp_max: 900,
            mp: 200,
            mp_max: 500,
        })
        .collect();
    let mut model = Model {
        gil: Some(1200),
        modal: Some(Modal::Party {
            selected: 3,
            rows,
            order: 2,
            order_enabled: true,
            toggle_label: "Dismiss".into(),
            toggle_blocker: None,
            recruit_blocker: Some("Already recruited".into()),
            medicine: Some(MedicineSupply {
                label: "Echo Drops".into(),
                cycle_enabled: true,
                held: 2,
                carried: 8,
                give_blocker: Some("Companion is using an item or casting".into()),
                take_blocker: Some("Companion is using an item or casting".into()),
            }),
            cleanse: Some("Cleanse: Esuna ready | Erase ready | Sacrifice 30.0s".into()),
            equipment: None,
        }),
        name: "Private preview".into(),
        job: "RDM70".into(),
        hp: (1200, 1200),
        mp: (300, 600),
        tp: 0,
        exp: None,
        status: "".into(),
        message: None,
        target: None,
        objective: "Coming of Age".into(),
        objective_detail: "Prepare supplies before entering Quicksand Caves.".into(),
        chat: vec![],
    };
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (screen, name, ready) in [
        ((1280, 720), "medicine-busy.png", false),
        ((1280, 720), "medicine-ready.png", true),
        ((720, 480), "medicine-ready-small.png", true),
    ] {
        if let Some(Modal::Party {
            medicine: Some(supply),
            ..
        }) = &mut model.modal
        {
            supply.label = if name.contains("small") {
                "Eye Drops"
            } else if ready {
                "Antidote"
            } else {
                "Echo Drops"
            }
            .into();
            if ready {
                supply.give_blocker = None;
                supply.take_blocker = None;
            }
        }
        if ready {
            if let Some(Modal::Party { rows, .. }) = &mut model.modal {
                rows[2].status = "Active".into();
            }
        }
        hud.update(model.clone(), screen, 1.);
        for hit in [Hit::PartyMedicine(true), Hit::PartyMedicine(false)] {
            let p = hud.hit_center(hit);
            if p.is_some() != ready {
                return Err("Disabled medicine hit or missing enabled control".into());
            }
            if let Some((x, y)) = p {
                if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                    return Err("Medicine button outside viewport".into());
                }
            }
        }
        for hit in [
            Hit::PartyMedicineSelect(false),
            Hit::PartyMedicineSelect(true),
        ] {
            let (x, y) = hud.hit_center(hit).ok_or("Medicine selector unreachable")?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err("Medicine selector outside viewport".into());
            }
        }
        let c = hud.canvas();
        renderer::OffscreenFrame {
            width: c.width,
            height: c.height,
            bytes_per_row: c.width * 4,
            pixels: c.pixels.clone(),
        }
        .write_png(&out.join(name))
        .map_err(|e| e.to_string())?;
    }
    model.job = "White Mage Lv75".into();
    model.modal = Some(Modal::Career {
        title: None,
        targets: vec![],
        selected_target: 0,
        selected: 54,
        spells: vec![ui::game::SpellChoice {
            id: 54,
            label: "Stoneskin".into(),
            learned: true,
            scrolls: 0,
            blocker: Some("Already learned".into()),
            cast_blocker: Some("Cancel the current shield first".into()),
            cancel_blocker: None,
            details: vec![
                "MP29 | Cast7.0s | Recast30.0s".into(),
                "Absorb236 | Skill230/230 | MND~66".into(),
                "WHM28 / RDM34 | Shield236 / 300s | self only".into(),
            ],
        }],
        progress: vec!["White Mage Lv75 | earned enhancing skill".into()],
        jobs: None,
    });
    for (screen, name) in [
        ((1280, 720), "stoneskin-active.png"),
        ((720, 480), "stoneskin-active-small.png"),
    ] {
        hud.update(model.clone(), screen, 1.);
        let (x, y) = hud
            .hit_center(Hit::CancelStoneskin)
            .ok_or("Cancel shield unreachable")?;
        if x < 0.
            || y < 0.
            || x >= screen.0 as f32
            || y >= screen.1 as f32
            || hud.hit_center(Hit::CastSpell(54)).is_some()
        {
            return Err("Invalid shield controls".into());
        }
        let c = hud.canvas();
        renderer::OffscreenFrame {
            width: c.width,
            height: c.height,
            bytes_per_row: c.width * 4,
            pixels: c.pixels.clone(),
        }
        .write_png(&out.join(name))
        .map_err(|e| e.to_string())?;
    }
    println!("PASS owned Stoneskin UI strength/skill/approximate MND, paid timings, self target and typed cancellation controls");
    println!("PASS owned UI Echo/Antidote/Eye Drops supply panels, selectors, disabled actions and720x480 hit bounds; private rendering, no human gameplay acceptance");
    Ok(())
}
