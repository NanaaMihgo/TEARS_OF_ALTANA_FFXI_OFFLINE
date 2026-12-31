//! Private owned-window/font physical, skill-page and paired-ring checks.
use std::{path::Path, sync::Arc};
use ui::game::{GameHud, Hit, Modal, Model};
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 2 {
        return Err("verify_physical_ui RANK8_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    // Isolated in-memory presentation fixture: never opens a save store.
    let authority = world_core::authority::Authority::new(
        world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
    )?;
    let mut state = authority.state().clone();
    state.career = career;
    state.inventory = bag;
    state.tactical = world_core::tactical::Tactical::start(career)?;
    state.tactical.adopt_melee(career, [0; 4])?;
    let physical = world_core::physical::player(&state);
    let mut model=Model {
        gil:Some(2000),
        modal:Some(Modal::Skills { page:0,first:0,fire_blocker:Some("Equip ranged gear and ammunition".into()),
            rows:world_core::melee_skills::Skill::ALL.into_iter().map(|skill|format!("{} 0.0/{} (used0)",skill.label(),world_core::melee_skills::active_cap(career,skill))).collect(),
            attributes:world_core::attributes::Attribute::ALL.into_iter().map(|a|format!("{} {} (approx)",a.label(),values.get(a))).collect(),
            combat:format!("ATK {} | DEF {} | ACC {} | EVA {}",physical.attack,physical.defense,physical.accuracy,physical.evasion),
            summary:"STR: ATK/fSTR; DEX: ACC/crit; VIT: DEF/fSTR/Chakra; AGI: EVA/crit; MND: Stoneskin. INT/CHR combat pending. Base stats above50, NPC profiles and damage distribution approximate.".into(),
        }),
        name:"Private physical preview".into(),job:"White Mage Lv50".into(),hp:(200,296),mp:(100,187),tp:0,exp:None,status:"".into(),message:None,target:None,objective:"Shared physical preview".into(),objective_detail:"".into(),chat:vec![],
    };
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (screen, name) in [
        ((1280, 720), "physical.png"),
        ((720, 480), "physical-small.png"),
    ] {
        hud.update(model.clone(), screen, 1.);
        let text = hud.visible_lines().join(" ");
        for token in [
            "ATK",
            "DEF",
            "ACC",
            "EVA",
            "INT/CHR combat pending",
            "distribution approximate.",
        ] {
            if !text.contains(token) {
                return Err(format!("Clipped physical text: {token}"));
            }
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
    let mut families = model.clone();
    if let Some(Modal::Skills { page, summary, .. }) = &mut families.modal {
        *page = 1;
        *summary = "Melee skills grow through eligible hits. Two-handed weapons use distinct stats and cadence. Weapon skills for these families remain pending. Earned job levels and owned equipment are required.".into();
    }
    {
        {
            if let Some(Modal::Skills { rows, .. }) = &mut families.modal {
                *rows = world_core::melee_skills::Skill::EXTENDED
                    .into_iter()
                    .map(|skill| {
                        format!(
                            "{}  0.0 / {}  (effective 0)",
                            skill.label(),
                            world_core::melee_skills::active_cap(career, skill)
                        )
                    })
                    .collect();
            }
        }
        for (screen, name) in [
            ((1280, 720), "family-skills.png"),
            ((720, 480), "family-skills-small.png"),
        ] {
            hud.update(families.clone(), screen, 1.);
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::EXTENDED {
                if !text.contains(skill.label()) {
                    return Err(format!("Clipped family skill: {}", skill.label()));
                }
            }
            if !text.contains("Weapon skills for these families remain pending.") {
                return Err("Clipped new-family weapon skill disclosure".into());
            }
            let shown = families.modal.clone().ok_or("Missing family modal")?;
            {
                let hit = Hit::SkillsPage(0);
                let point = hud.hit_center(hit).ok_or("Family control unreachable")?;
                if point.0 < 0.
                    || point.1 < 0.
                    || point.0 >= screen.0 as f32
                    || point.1 >= screen.1 as f32
                {
                    return Err("Family control outside screen".into());
                }
                if hud.modal_hit(point, screen, 1.) != Some((shown.clone(), hit)) {
                    return Err("Family control does not bind painted modal".into());
                }
                if hud.modal_hit(point, (screen.0 + 1, screen.1), 1.).is_some() {
                    return Err("Resized family hit remained active".into());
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
    }
    let mut defenses = families.clone();
    if let Some(Modal::Skills { page, summary, .. }) = &mut defenses.modal {
        *page = 2;
        *summary="Parry cancels eligible hits. Guard and shields reduce damage. Skills rise on successful defenses. Facing and equipment matter. Proc rates and some formulas are authored approximations.".into();
    }
    {
        {
            if let Some(Modal::Skills { rows, .. }) = &mut defenses.modal {
                *rows = world_core::melee_skills::Skill::DEFENSIVE
                    .into_iter()
                    .map(|skill| {
                        format!(
                            "{}  0.0 / {}  (effective 0)",
                            skill.label(),
                            world_core::melee_skills::active_cap(career, skill)
                        )
                    })
                    .collect();
            }
        }
        for (screen, name) in [
            ((1280, 720), "defense-skills.png"),
            ((720, 480), "defense-skills-small.png"),
        ] {
            hud.update(defenses.clone(), screen, 1.);
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::DEFENSIVE {
                if !text.contains(skill.label()) {
                    return Err(format!("Clipped defensive skill: {}", skill.label()));
                }
            }
            if !text.contains("authored approximations.") {
                return Err("Clipped defense approximation disclosure".into());
            }
            let shown = defenses.modal.clone().ok_or("Missing defensive modal")?;
            {
                let hit = Hit::SkillsPage(0);
                let point = hud.hit_center(hit).ok_or("Defense control unreachable")?;
                if point.0 < 0.
                    || point.1 < 0.
                    || point.0 >= screen.0 as f32
                    || point.1 >= screen.1 as f32
                {
                    return Err("Defense control outside screen".into());
                }
                if hud.modal_hit(point, screen, 1.) != Some((shown.clone(), hit)) {
                    return Err("Defense control has wrong typed binding".into());
                }
                if hud.modal_hit(point, (screen.0 + 1, screen.1), 1.).is_some() {
                    return Err("Resized defense hit remained active".into());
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
    }
    let mut ranged = defenses.clone();
    if let Some(Modal::Skills {
        page,
        summary,
        combat,
        ..
    }) = &mut ranged.modal
    {
        *page = 3;
        let shot =
            world_core::ranged_gear::shot(None, Some(world_core::inventory::Item::Pebble), career)?;
        let f = world_core::ranged_combat::player(&state, shot);
        *combat = format!(
            "RATK {} | RACC {} | Ammo 12 | TP {}",
            f.attack,
            f.accuracy,
            world_core::melee_skills::tp_for_delay(shot.delay())
        );
        *summary="F11 fires once. 1 ammo is spent on start; moving/Escape cancels without refund. Returning throws use no ammo. Timing, distance and damage include authored approximations. Ranged Blind/Paralyze is provisional.".into();
    }
    {
        {
            if let Some(Modal::Skills {
                rows, fire_blocker, ..
            }) = &mut ranged.modal
            {
                *rows = world_core::melee_skills::Skill::RANGED
                    .into_iter()
                    .map(|s| {
                        format!(
                            "{}  0.0 / {} (effective 0)",
                            s.label(),
                            world_core::melee_skills::active_cap(career, s)
                        )
                    })
                    .collect();
                *fire_blocker = None;
            }
        }
        for (screen, name) in [
            ((1280, 720), "ranged-skills.png"),
            ((720, 480), "ranged-skills-small.png"),
        ] {
            hud.update(ranged.clone(), screen, 1.);
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::RANGED {
                if !text.contains(skill.label()) {
                    return Err(format!("Clipped ranged skill: {}", skill.label()));
                }
            }
            for token in [
                "without refund.",
                "authored approximations.",
                "provisional.",
            ] {
                if !text.contains(token) {
                    return Err(format!("Clipped ranged policy: {token}"));
                }
            }
            let shown = ranged.modal.clone().ok_or("Missing ranged modal")?;
            for hit in [Hit::SkillsPage(0), Hit::FireRanged] {
                let point = hud.hit_center(hit).ok_or("Ranged control unreachable")?;
                if point.0 < 0.
                    || point.1 < 0.
                    || point.0 >= screen.0 as f32
                    || point.1 >= screen.1 as f32
                {
                    return Err("Ranged control outside screen".into());
                }
                if hud.modal_hit(point, screen, 1.) != Some((shown.clone(), hit)) {
                    return Err("Wrong typed ranged binding".into());
                }
                if hud.modal_hit(point, (screen.0 + 1, screen.1), 1.).is_some() {
                    return Err("Resized ranged hit remained active".into());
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
            "Melee active; INT/CHR pending".into(),
        ],
        defense: 0,
        status: "Ready: second owned copy".into(),
        equip_enabled: true,
        owner: None,
    });
    let screen = (720, 480);
    hud.update(model, screen, 1.);
    if !hud
        .visible_lines()
        .join(" ")
        .contains("Melee active; INT/CHR pending")
    {
        return Err("Clipped equipment consumer disclosure".into());
    }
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
    .write_png(&out.join("physical-paired-ring.png"))
    .map_err(|e| e.to_string())?;
    println!("PASS owned physical/five-family/defense/ranged/paired-ring UI and typed hit bounds; private preview, no gameplay acceptance");
    Ok(())
}
