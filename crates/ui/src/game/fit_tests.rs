//! re841: the Classic engine windows measured with the client's own text
//! font (`crate::font::metrics_fixture`: its advances and line, no owned
//! data): every label, help line and row must fit its box at 1280x720 and,
//! with the retail field's whole-factor scale, at 2560x1440.
use super::*;

fn hud() -> GameHud {
    GameHud::new(crate::font::metrics_fixture().encode().unwrap()).unwrap()
}

/// Paint `modal` at both sizes and return every clipped text.
fn clipped(modal: Modal) -> Vec<String> {
    let mut hud = hud();
    let mut out = Vec::new();
    for (screen, retail) in [((1280, 720), None), ((2560, 1440), Some(200))] {
        hud.set_retail_field(retail.map(|ui_percent| crate::field::RetailField {
            log_rows: 0,
            ui_percent,
        }));
        hud.update(panel_model(modal.clone()), screen, 1.).unwrap();
        out.extend(hud.clipped_texts().iter().cloned());
    }
    out
}

fn shop(details: &str, confirm: bool) -> Modal {
    Modal::Shop {
        actor: 1,
        title: "Ostalie's Armor Shop".into(),
        sell: false,
        choices: [
            "Scroll of Protectra II",
            "Bronze Subligar +1",
            "Hume Tunic (Provisional ID)",
            "Crossbow Bolt",
        ]
        .iter()
        .enumerate()
        .map(|(i, l)| ShopChoice {
            id: i as u32,
            label: (*l).into(),
            unit: 12_480,
            owned: 12,
        })
        .collect(),
        details: details.into(),
        selected: Some(0),
        quantity: 99,
        gil: 1_234_567,
        total: 1_235_520,
        blocker: None,
        confirmation: confirm.then(|| ShopConfirmation {
            label: "Scroll of Protectra II".into(),
            count: 99,
            total: 1_235_520,
            yes: true,
            all: false,
            blocker: None,
        }),
        category: Some("Weapons (37)".into()),
    }
}

#[test]
fn shop_rows_details_and_help_fit_in_the_clients_font() {
    for confirm in [false, true] {
        let wide =
            "DMG 12 | Delay 504 | Lv10 | WAR/MNK/WHM/BLM/RDM/THF | Crossbow: needs bolts | Stack 1";
        assert_eq!(clipped(shop(wide, confirm)), Vec::<String>::new());
    }
}

#[test]
fn journal_body_takes_the_fonts_own_line_before_it_would_clip() {
    let body = [
        "Status: Active",
        "",
        "The consul of San d'Oria has asked you to look into the Orcish \
         movements in the forests east of the city. Scouts report a camp \
         beyond the river where the Orcs gather their beastmen allies.",
        "",
        "Report to the gate guard at the Southern San d'Oria entrance, then \
         travel through Ronfaure toward the Jugner Forest and find the camp. \
         Defeat the Orcish leader and recover the battle plans he carries.",
        "",
        "Reward: 1000 gil and a rank point toward the next mission.",
    ]
    .join("\n");
    let modal = Modal::Journal {
        kind: Default::default(),
        page: 0,
        pages: 3,
        title: "Mission 2-1: The Rescue Drill and the Orcish Camp Beyond the River".into(),
        body,
    };
    assert_eq!(clipped(modal), Vec::<String>::new());
}

/// The engine windows take the retail field's 2x at 2560x1440 and their
/// hits still answer.
#[test]
fn engine_windows_take_the_retail_fields_whole_factor() {
    let mut hud = hud();
    let modal = shop("Restores up to 30 HP", false);
    hud.update(panel_model(modal.clone()), (2560, 1440), 1.)
        .unwrap();
    let one = hud.hit_regions();
    hud.set_retail_field(Some(crate::field::RetailField {
        log_rows: 0,
        ui_percent: 200,
    }));
    hud.update(panel_model(modal), (2560, 1440), 1.).unwrap();
    let two = hud.hit_regions();
    let close = |hits: &[(Rect, Hit)]| hits.iter().find(|(_, h)| *h == Hit::ShopClose).unwrap().0;
    let (a, b) = (close(&one), close(&two));
    assert_eq!((b.w, b.h), (a.w * 2, a.h * 2));
    let centre = (b.x as f32 + b.w as f32 / 2., b.y as f32 + b.h as f32 / 2.);
    assert_eq!(
        hud.modal_hit(centre, (2560, 1440), 1.).map(|(_, h)| h),
        Some(Hit::ShopClose)
    );
}

/// Every page of the journal window with the longest names it shows.
#[test]
fn the_journals_lists_and_text_fit_in_the_clients_font() {
    use crate::journal_view::{tests::full, Pane, View};
    for pane in [Pane::Groups, Pane::Entries, Pane::Text] {
        let view = View { pane, ..full() };
        assert_eq!(clipped(Modal::QuestLog(view)), Vec::<String>::new());
    }
}
