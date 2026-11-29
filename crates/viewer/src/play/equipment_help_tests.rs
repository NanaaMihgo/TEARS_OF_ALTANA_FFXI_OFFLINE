//! Ordinary read-only help controls. Native capture is opt-in below a private
//! output directory; carried items/level are labelled analytical eligibility.
use super::*;
use ui::game::{GameHud, Hit, Modal};
use world_core::{inventory::Item, jobs::Job, loadout::Slot};

const CASES: [(Item, Slot); 11] = [
    (Item::PuppetryTaj, Slot::Head),
    (Item::PuppetryTobe, Slot::Body),
    (Item::PuppetryDastanas, Slot::Hands),
    (Item::PuppetryChuridars, Slot::Legs),
    (Item::PuppetryBabouches, Slot::Feet),
    (Item::Animator, Slot::Range),
    (Item::TurboAnimator, Slot::Range),
    (Item::AnimatorPlusOne, Slot::Range),
    (Item::AutomatonOil, Slot::Ammo),
    (Item::AutomatonOilPlusOne, Slot::Ammo),
    (Item::AutomatonOilPlusTwo, Slot::Ammo),
];
fn fixture() -> PlayState {
    let mut play = super::tests::campaign_play(Job::Puppetmaster, |cp| {
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        // These carried copies isolate presentation. Actual purchases/reports,
        // level/equip edges and earned policy are separate host proofs.
        for (item, _) in CASES {
            assert!(cp.inventory.add(item, 1));
        }
    });
    assert_eq!(play.key(KeyCode::KeyI, false), KeyAction::Handled);
    play
}
fn select(play: &mut PlayState, item: Item, slot: Slot) {
    let shown = play.game_modal().unwrap();
    assert!(play.modal_input(&shown, Hit::GearSlot(slot as u8)));
    let shown = play.game_modal().unwrap();
    assert!(play.modal_input(&shown, Hit::ChooseWeapon(Some(item as u32))));
}
#[test]
fn puppetmaster_equipment_help_ordinary_controls_preserve_selection_gameplay_and_stale_intents() {
    let mut play = fixture();
    for (item, slot) in CASES {
        select(&mut play, item, slot);
        let before = play.snapshot(42);
        let gear = play.game_modal().unwrap();
        let Modal::Equipment { details, .. } = &gear else {
            panic!("ordinary equipment absent")
        };
        let wanted = details.clone();
        assert!(play.modal_input(&gear, Hit::EquipmentHelp));
        let help = play.game_modal().unwrap();
        assert!(matches!(&help, Modal::EquipmentHelp { title, details }
            if title == item.label() && *details == wanted));
        assert!(play.snapshot(42) == before);
        assert!(!play.modal_input(&help, Hit::Equip(Some(item as u32))));
        assert!(play.snapshot(42) == before);
        assert!(play.modal_input(&help, Hit::EquipmentHelpClose));
        assert_eq!(play.game_modal().unwrap(), gear);
        assert!(!play.modal_input(&help, Hit::EquipmentHelpClose));
        assert!(play.snapshot(42) == before);
        assert_eq!(play.key(KeyCode::KeyH, false), KeyAction::Handled);
        assert!(play.equipment_help_open());
        assert_eq!(play.key(KeyCode::Escape, false), KeyAction::Handled);
        assert_eq!(play.game_modal().unwrap(), gear);
        assert!(play.snapshot(42) == before);
    }
    let gear = play.game_modal().unwrap();
    assert!(play.modal_input(&gear, Hit::EquipmentHelp));
    play.open_items();
    assert!(!play.equipment_help_open() && !play.gear_help_open);
}

fn click(hud: &GameHud, hit: Hit, screen: (u32, u32)) -> (Modal, Hit) {
    let point = hud.hit_center(hit).expect("ordinary native help hit");
    let actual = hud
        .modal_hit(point, screen, 1.)
        .expect("native pointer bounds");
    assert_eq!(actual.1, hit);
    actual
}
fn contains_words_in_order(visible: &str, expected: &str) -> bool {
    let mut words = visible.split_whitespace();
    expected
        .split_whitespace()
        .all(|wanted| words.by_ref().any(|word| word == wanted))
}
#[test]
fn puppetmaster_equipment_help_owned_native_all_selected_words_and_pages_are_reachable() {
    let Some(base) = std::env::var_os("FFXI_PUPPETMASTER_HELP_NATIVE_BASE") else {
        return; // Native proof is only claimed for the explicit opt-in run.
    };
    let out = std::path::PathBuf::from(
        std::env::var_os("FFXI_PUPPETMASTER_HELP_NATIVE_OUT")
            .expect("native help requires an explicit fresh private output"),
    );
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let parent = out.parent().unwrap().canonicalize().unwrap();
    assert!(
        (parent.starts_with(repo.join("target")) || parent.starts_with("/tmp")) && !out.exists()
    );
    std::fs::create_dir(&out).unwrap();
    let base = std::path::PathBuf::from(base);
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin")).unwrap();
    let font_bytes = bundle.font.len();
    let mut hud = GameHud::new(bundle.font).unwrap();
    let skin = asset_cache::ui_skin::read(&base.join("window.skin")).unwrap();
    hud.set_window_skin(Some(std::sync::Arc::new(
        ui::skin::WindowSkin::new(skin.images.map(|image| image.rgba)).unwrap(),
    )));
    let art = asset_cache::ui_art::read(&base.join("menu.art")).unwrap();
    hud.set_ui_art(Some(std::sync::Arc::new(
        ui::art::UiArt::new(art.glyphs, art.pointer).unwrap(),
    )));
    let mut play = fixture();
    let mut captures = 0;
    let mut report = format!("PUP native help: actual ordinary selected descriptions; analytic carried copies/level; no profile/equipment/clock mutation\nowned_base={} font_bytes={}\n", base.canonicalize().unwrap().display(), font_bytes);
    for screen in [(1280, 720), (640, 480)] {
        for (item, slot) in CASES {
            select(&mut play, item, slot);
            let before = play.snapshot(42);
            let model = play.game_ui_model("Native help fixture");
            let _ = hud.update(model.clone(), screen, 1.);
            let (shown, hit) = click(&hud, Hit::EquipmentHelp, screen);
            assert_eq!(Some(&shown), model.modal.as_ref());
            assert!(play.modal_input(&shown, hit));
            hud.first_page();
            let model = play.game_ui_model("Native help fixture");
            let Some(Modal::EquipmentHelp { title, details }) = &model.modal else {
                panic!("actual selected help absent")
            };
            assert_eq!(title, item.label());
            let expected = details.join(" ");
            let _ = hud.update(model.clone(), screen, 1.);
            let pages = hud.page_info().1;
            let mut visible = Vec::new();
            for page in 1..=pages {
                let _ = hud.update(model.clone(), screen, 1.);
                assert_eq!(hud.page_info(), (page, pages));
                visible.extend(hud.visible_lines().iter().cloned());
                let point = hud.hit_center(Hit::EquipmentHelpClose).unwrap();
                assert!(
                    point.0 > 0.
                        && point.0 < screen.0 as f32
                        && point.1 > 0.
                        && point.1 < screen.1 as f32
                );
                let c = hud.canvas();
                renderer::OffscreenFrame {
                    width: c.width,
                    height: c.height,
                    bytes_per_row: c.width * 4,
                    pixels: c.pixels.clone(),
                }
                .write_png(&out.join(format!(
                    "pup-help-{}-{}x{}-page{page}.png",
                    item as u32, screen.0, screen.1
                )))
                .unwrap();
                captures += 1;
                if page < pages {
                    let (shown, hit) = click(&hud, Hit::DialoguePage(true), screen);
                    assert_eq!(Some(&shown), model.modal.as_ref());
                    assert_eq!(hit, Hit::DialoguePage(true));
                    hud.page(true); // The same interception as main's pointer dispatch.
                }
            }
            assert!(
                contains_words_in_order(&visible.join(" "), &expected),
                "selected {} lost source help words: {:?}",
                item.label(),
                visible
            );
            assert!(crate::equipment_help_page_input(
                &play,
                |forward| hud.page(forward),
                KeyCode::PageDown,
                false
            ));
            let _ = hud.update(model.clone(), screen, 1.);
            assert_eq!(hud.page_info(), (pages, pages));
            assert!(crate::equipment_help_page_input(
                &play,
                |forward| hud.page(forward),
                KeyCode::PageUp,
                false
            ));
            let _ = hud.update(model.clone(), screen, 1.);
            assert_eq!(hud.page_info(), (pages.saturating_sub(1).max(1), pages));
            let page = hud.page_info();
            assert!(crate::equipment_help_page_input(
                &play,
                |forward| hud.page(forward),
                KeyCode::PageDown,
                true
            ));
            let _ = hud.update(model.clone(), screen, 1.);
            assert_eq!(
                hud.page_info(),
                page,
                "key repeat cannot advance a help page"
            );
            let (shown, hit) = click(&hud, Hit::EquipmentHelpClose, screen);
            assert!(play.modal_input(&shown, hit));
            assert!(!play.equipment_help_open());
            assert_eq!(play.gear_slot, slot);
            assert_eq!(play.equipment_choice, Some(item));
            assert!(play.snapshot(42) == before);
            report.push_str(&format!(
                "item={} screen={}x{} pages={} all-source-words=true checkpoint-unchanged=true\n",
                item as u32, screen.0, screen.1, pages
            ));
        }
    }
    // Separate positive keyboard stress: actual help stays open, while HUD's
    // text is deliberately synthetic. This proves routing, not an item effect.
    let before = play.snapshot(42);
    let shown = play.game_modal().unwrap();
    assert!(play.modal_input(&shown, Hit::EquipmentHelp));
    let mut synthetic = play.game_ui_model("Native help fixture");
    synthetic.modal = Some(Modal::EquipmentHelp {
        title: "Synthetic keyboard pagination; not selected item content".into(),
        details: vec![(0..720)
            .map(|n| format!("keyword{n:03}"))
            .collect::<Vec<_>>()
            .join(" ")],
    });
    let _ = hud.update(synthetic.clone(), (640, 480), 1.);
    let pages = hud.page_info().1;
    assert!(pages > 1);
    assert!(crate::equipment_help_page_input(
        &play,
        |forward| hud.page(forward),
        KeyCode::PageDown,
        false
    ));
    let _ = hud.update(synthetic.clone(), (640, 480), 1.);
    assert_eq!(hud.page_info(), (2, pages));
    assert!(crate::equipment_help_page_input(
        &play,
        |forward| hud.page(forward),
        KeyCode::PageDown,
        true
    ));
    let _ = hud.update(synthetic.clone(), (640, 480), 1.);
    assert_eq!(hud.page_info(), (2, pages));
    assert!(crate::equipment_help_page_input(
        &play,
        |forward| hud.page(forward),
        KeyCode::PageUp,
        false
    ));
    let _ = hud.update(synthetic, (640, 480), 1.);
    assert_eq!(hud.page_info(), (1, pages));
    assert!(play.snapshot(42) == before);
    report.push_str("synthetic-keyboard-positive-page=true repeat-suppressed=true; separate from selected-content proof\n");
    assert!(captures >= 22);
    report.push_str(&format!("captures={captures}\n"));
    std::fs::write(out.join("proof.txt"), report).unwrap();
}
