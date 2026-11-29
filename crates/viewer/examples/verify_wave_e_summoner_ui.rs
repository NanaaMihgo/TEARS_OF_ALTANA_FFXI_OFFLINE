//! Bounded native Summoner presentation. No profile or progression is created.
use std::{path::Path, sync::Arc};
use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
use world_core::{
    summoner::{Ability, Summon},
    summoner_gear as gear,
    summoner_pacts::{Effect, Group, Id},
    summoner_rewards::Merit,
};
fn row(id: u16, label: String, details: Vec<String>) -> AbilityChoice {
    AbilityChoice {
        id,
        label,
        details,
        blocker: None,
        cancel_blocker: Some("No active effect".into()),
    }
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_wave_e_summoner_ui CACHED_PACKAGE NEW_PRIVATE_OUTPUT".into());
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
    gear::validate_runtime()?;
    world_core::summoner::validate_definition()?;
    world_core::summoner_rewards::validate_definition()?;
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
    let model = Model {
        name: "Private Summoner preview".into(),
        job: "Summoner presentation".into(),
        hp: (700, 1000),
        mp: (800, 1000),
        tp: 1000,
        status: "Carbuncle HP410/600 | Upkeep1MP/3s".into(),
        exp: None,
        gil: Some(80000),
        message: None,
        target: None,
        objective: "Summoner controls".into(),
        objective_detail: "Private rendering; earned progression is verified separately".into(),
        chat: Vec::new(),
        modal: None,
    };
    let summons: Vec<_> = Summon::ALL
        .into_iter()
        .map(|s| {
            row(
                1000 + s as u16,
                format!("Summon {}", s.label()),
                vec![
                    format!("{} | Level {} | Learned", s.label(), s.level()),
                    if s.terminal() {
                        "Astral Flow and all current master MP required".into()
                    } else {
                        format!("Master MP800 | Summon cost {}", s.mp())
                    },
                    "Summon recast0s | Summoning skill269".into(),
                    "No living avatar or spirit".into(),
                ],
            )
        })
        .collect();
    let abilities: Vec<_> = Ability::ALL
        .into_iter()
        .map(|a| {
            row(
                1019 + a as u16,
                a.label().into(),
                vec![
                    format!("{} | Level {}", a.label(), a.level()),
                    "Astral Flow120s | Favor60s".into(),
                    "Avatar HP410/600 | TP1000 | Upkeep1MP/3s".into(),
                ],
            )
        })
        .collect();
    let pacts: Vec<_> = Id::ALL
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            let d = id.definition();
            row(
                1030 + i as u16,
                d.label.into(),
                vec![
                    format!(
                        "{} | {} | Level {}",
                        d.summon.label(),
                        if d.group == Group::Rage {
                            "Rage"
                        } else {
                            "Ward"
                        },
                        d.level
                    ),
                    format!("Master MP800 | Cost {}", if d.flow { 800 } else { d.mp }),
                    "Rage0s | Ward0s | Captured target".into(),
                    if d.flow {
                        "Astral Flow and actual MP required".into()
                    } else if d.merit {
                        "Earned Group2 pact rank3/5".into()
                    } else {
                        "Paid master MP; no pet-MP substitution".into()
                    },
                ],
            )
        })
        .collect();
    let merits: Vec<_> = Merit::EVERY
        .into_iter()
        .map(|m| {
            row(
                1109 + m as u16,
                format!(
                    "{} {}/5",
                    match m {
                        Merit::PhysicalAccuracy => "Pet physical acc.",
                        Merit::PhysicalAttack => "Pet physical atk.",
                        Merit::MagicAccuracy => "Pet magic acc.",
                        Merit::MagicAttack => "Pet magic atk.",
                        Merit::CastTime => "Summoning cast",
                        _ => m.label(),
                    },
                    2
                ),
                vec![
                    m.label().into(),
                    format!("Main75 | Group{} 4/10 | Unspent6", m.group()),
                    "Spend one earned point at the home job station".into(),
                ],
            )
        })
        .collect();
    let acquisitions: Vec<_> = gear::ACQUISITIONS
        .iter()
        .map(|r| {
            row(
                1122 + r.summon as u16,
                format!("Earn {}", r.summon.label()),
                vec![
                    format!(
                        "{} | Main SMN{} | {}gil",
                        r.summon.label(),
                        r.level,
                        r.price
                    ),
                    r.label.into(),
                    if r.ruby {
                        "Trade Carbuncle's Ruby from the authored Blade Bat route".into()
                    } else {
                        "Win the actual source encounter before paying the pact fee".into()
                    },
                ],
            )
        })
        .collect();
    let af: Vec<_> = gear::tables()
        .iter()
        .map(|r| {
            row(
                1159 + r.piece as u16,
                format!("Earn {}", r.item.label()),
                vec![
                    r.item.label().into(),
                    format!("Main SMN{} | {}", r.level, r.source),
                    "Earned once; plain stats with no hidden bonuses".into(),
                ],
            )
        })
        .collect();
    let supplies: Vec<_> = gear::supplies()
        .iter()
        .enumerate()
        .map(|(i, s)| {
            row(
                1142 + i as u16,
                format!("Buy {} pact", Summon::decode(i as u8).unwrap().label()),
                vec![
                    s.item.label().into(),
                    format!("Valeriano | {}gil | Single use", s.price),
                    "Consumes the actual pact to learn its spirit summon".into(),
                ],
            )
        })
        .collect();
    let mut cases: Vec<(String, Vec<AbilityChoice>, u16, bool)> = Vec::new();
    for (name, rows) in [
        ("summons", summons),
        ("abilities", abilities),
        ("pacts", pacts),
        ("merits", merits),
        ("acquisitions", acquisitions),
        ("artifacts", af),
        ("contracts", supplies),
    ] {
        for last in [false, true] {
            let selected = if last {
                rows.last().unwrap().id
            } else {
                rows[0].id
            };
            cases.push((
                format!("smn-{name}-{}", if last { "last" } else { "first" }),
                rows.clone(),
                selected,
                true,
            ));
        }
    }
    let mut blocked = row(
        1008,
        "Summon Carbuncle".into(),
        vec![
            "Carbuncle | Level1 | Not learned".into(),
            "Earn the actual Ruby quest and pay its pact fee".into(),
        ],
    );
    blocked.blocker = Some("Carbuncle is not learned".into());
    cases.push(("smn-blocked-unearned".into(), vec![blocked], 1008, false));
    let mut blocked = row(
        1030,
        "Poison Nails".into(),
        vec![
            "Carbuncle | Rage | Master MP3".into(),
            "Actual master MP is below this pact's cost".into(),
        ],
    );
    blocked.blocker = Some("Not enough MP".into());
    cases.push(("smn-blocked-pact-mp".into(), vec![blocked], 1030, false));
    // Private effect-state presentation: actual catalog powers and finite pools,
    // without constructing a character, admitting a pact or touching a profile.
    let (stone_index, stone_id) = Id::ALL
        .into_iter()
        .enumerate()
        .find(|(_, id)| id.definition().effect == Effect::Stoneskin)
        .ok_or("Missing Stoneskin pact")?;
    let (blink_index, blink_id) = Id::ALL
        .into_iter()
        .enumerate()
        .find(|(_, id)| id.definition().effect == Effect::Blink)
        .ok_or("Missing Blink pact")?;
    let stone = stone_id.definition();
    let blink = blink_id.definition();
    let mut effects = world_core::summoner_wards::Field::default();
    if !effects.apply(0, Effect::Stoneskin, stone.power, stone.duration)
        || !effects.apply(0, Effect::Blink, blink.power, blink.duration)
        || effects.absorb(0, 37) != 0
        || !effects.consume_blink(0)
    {
        return Err("Private finite Ward fixture did not consume its actual pools".into());
    }
    let effects = world_core::summoner_wards::Field::decode(&effects.encode())?;
    let skin = effects.effect(0, Effect::Stoneskin);
    let shadows = effects.effect(0, Effect::Blink);
    for (name, index, def, kind, buff) in [
        (
            "smn-ward-stoneskin-pool",
            stone_index,
            stone,
            "Stoneskin",
            skin,
        ),
        ("smn-ward-blink-pool", blink_index, blink, "Blink", shadows),
    ] {
        let selected = 1030 + index as u16;
        let detail = format!(
            "Own {kind}: {}/{} | {}s | 2 Wards",
            buff.pool,
            buff.power,
            buff.remaining.div_ceil(60)
        );
        let r = row(
            selected,
            def.label.into(),
            vec![
                format!("{} | Private Ward fixture", def.label),
                format!("Master MP800 | Cost{} | Captured target", def.mp),
                "Rage0s | Ward0s".into(),
                "Avatar HP410/600 | Upkeep1MP/3s".into(),
                detail,
                "Favor: no own bonus | 0s".into(),
            ],
        );
        cases.push((name.into(), vec![r], selected, true));
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for (name, rows, selected, enabled) in cases {
        for screen in [(1280, 720), (640, 480)] {
            let mut m = model.clone();
            let detail = rows.iter().find(|r| r.id == selected).unwrap().details[0].clone();
            m.modal = Some(Modal::Abilities {
                rows: rows.clone(),
                selected,
            });
            hud.update(m, screen, 1.);
            if hud.hit_center(Hit::CancelAbility(selected)).is_some() {
                return Err(format!(
                    "{name}: non-removable action exposes Remove effect"
                ));
            }
            if hud.hit_center(Hit::UseAbility(selected)).is_some() != enabled {
                return Err(format!("{name}: actual blocked/enabled control disagrees"));
            }
            if name.starts_with("smn-ward-") {
                let expected = rows.iter().find(|r| r.id == selected).unwrap().details[4].clone();
                if !hud.visible_lines().iter().any(|l| l == &expected) {
                    return Err(format!("{name}: actual consumed Ward pool detail is clipped at {screen:?}: {expected}"));
                }
            }
            if !hud.visible_lines().iter().any(|l| l == &detail) {
                return Err(format!(
                    "{name}: selected detail loses its complete identity at {screen:?}: {detail}"
                ));
            }
            let expected = if enabled {
                Hit::UseAbility(selected)
            } else {
                Hit::AbilitiesClose
            };
            let (x, y) = hud
                .hit_center(expected)
                .ok_or_else(|| format!("{name}: expected control absent"))?;
            if x < 0. || y < 0. || x >= screen.0 as f32 || y >= screen.1 as f32 {
                return Err(format!("{name}: control leaves screen"));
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
    println!("PASS thirty-six native Summoner captures; selected identities, bounds and honest blocked controls; private presentation only");
    Ok(())
}
