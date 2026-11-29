//! Private owned-window/font attribute and paired-ring presentation checks.
use std::{path::Path, sync::Arc};
use ui::game::{GameHud, Hit, Modal, Model};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 2 {
        return Err("verify_attribute_ui RANK8_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    use ui::game::{GearSlotChoice, WeaponChoice};
    let mut career = world_core::jobs::Career::start_campaign_encounters(
        world_core::jobs::Job::WhiteMage,
        world_core::campaign::Campaign::SanDoria,
    )?;
    career.award(
        world_core::campaign::progression()?
            .threshold(50)
            .ok_or("Missing level50 threshold")?,
        world_core::job_content::rules_for(career)?,
    )?;
    let mut bag = world_core::inventory::Bag::default();
    bag.enable_loadout(career, world_core::journey::Journey::Available)?;
    bag.add(world_core::inventory::Item::SaintlyRing, 2);
    bag.equip_slot(
        world_core::loadout::Slot::RingLeft,
        Some(world_core::inventory::Item::SaintlyRing),
        career,
    );
    let values = world_core::attributes::player(career, bag);
    let mut model=Model {
        gil:Some(2000),
        modal:Some(Modal::Skills { page:0,family_blocker:Some("Melee families unavailable".into()),blade_blocker:Some("Blade skills unavailable".into()),defense_blocker:Some("Defenses unavailable".into()),ranged_blocker:Some("Ranged unavailable".into()),fire_blocker:Some("Equip ranged gear and ammunition".into()),
            rows:world_core::melee_skills::Skill::ALL.into_iter().map(|skill|format!("{} 0.0/{} (used0)",skill.label(),world_core::melee_skills::active_cap(career,skill))).collect(),
            attributes:world_core::attributes::Attribute::ALL.into_iter().map(|a|format!("{} {} (approx)",a.label(),values.get(a))).collect(),
            combat:"Legacy melee".into(),
            attribute_blocker:Some("Attributes adopted".into()),
            physical_blocker:Some("Legacy melee".into()),
            trait_blocker:None,
            traits_enabled:false,
            summary:"Owned gear applies signed bonuses. Base growth above50 remains approximate. MND affects Stoneskin; VIT affects Chakra. Other attribute combat effects pending.".into(),
        }),
        name:"Private attributes preview".into(),job:"White Mage Lv50".into(),hp:(200,296),mp:(100,187),tp:0,exp:None,status:"".into(),message:None,target:None,objective:"Shared attribute preview".into(),objective_detail:"".into(),chat:vec![],
    };
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (screen, name) in [
        ((1280, 720), "attributes.png"),
        ((720, 480), "attributes-small.png"),
    ] {
        hud.update(model.clone(), screen, 1.);
        if hud.hit_center(Hit::AdoptAttributes).is_some() {
            return Err("Already-adopted attributes enabled".into());
        }
        let (x, y) = hud
            .hit_center(Hit::SkillsClose)
            .ok_or("Skills close unreachable")?;
        if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
            return Err("Skills control outside screen".into());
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
    model.modal = Some(Modal::Equipment {
        slots: world_core::loadout::Slot::ALL
            .into_iter()
            .map(|s| GearSlotChoice {
                id: s as u8,
                label: s.label().into(),
                item: if s == world_core::loadout::Slot::RingLeft {
                    "Saintly Ring"
                } else {
                    "Empty"
                }
                .into(),
            })
            .collect(),
        slot: world_core::loadout::Slot::RingRight as u8,
        choices: vec![
            WeaponChoice {
                id: None,
                label: "Empty".into(),
                equipped: false,
            },
            WeaponChoice {
                id: Some(13282),
                label: "Saintly Ring".into(),
                equipped: false,
            },
        ],
        selected: Some(13282),
        details: vec![
            "MND+2 | Lv10".into(),
            "MND:Stoneskin VIT:Chakra; rest pending".into(),
        ],
        defense: 0,
        status: "Ready: second owned copy".into(),
        equip_enabled: true,
        owner: None,
    });
    let screen = (720, 480);
    hud.update(model, screen, 1.);
    let (x, y) = hud
        .hit_center(Hit::Equip(Some(13282)))
        .ok_or("Equip control unreachable")?;
    if x < 0. || y < 0. || x >= 720. || y >= 480. {
        return Err("Equip control outside screen".into());
    }
    let c = hud.canvas();
    renderer::OffscreenFrame {
        width: c.width,
        height: c.height,
        bytes_per_row: c.width * 4,
        pixels: c.pixels.clone(),
    }
    .write_png(&out.join("paired-ring.png"))
    .map_err(|e| e.to_string())?;
    println!("PASS owned attribute/paired-ring UI and hit bounds; private preview, no gameplay acceptance");
    Ok(())
}
