//! re913: the character select (Modern and, with `lobby.ui`, Classic) with
//! a three-character roster at 1280x720, 1920x1080, 2560x1440 and
//! 2560x1300, painted on the CPU from private owned caches, for judging the
//! text font on real pixels (the user's report was the Modern select in
//! Classic (game)).
//!
//! capture_select_text <UI_CACHE_DIR with menu.art, window.skin [, lobby.ui]> <NEW_PRIVATE_OUTPUT_DIR>
//! `FFXI_UI_FONT` is the owned font cache, `FFXI_UI_FONT_CHOICE` the Text
//! font (engine, game). Writes `<style>-select-<W>x<H>.png` only.
use std::{path::Path, sync::Arc};
use ui::title::{RosterRow, Screen, TitleHud, TitleModel};

fn row(name: &str, body: &str, job: &str) -> RosterRow {
    RosterRow {
        name: name.into(),
        body: body.into(),
        look: "Face 1A, Medium".into(),
        job: job.into(),
        area: "Southern San d'Oria".into(),
        nation: "San d'Oria".into(),
        time: Some("2026-11-27 10:12".into()),
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [base, out] = args.as_slice() else {
        return Err("capture_select_text UI_CACHE_DIR NEW_PRIVATE_OUTPUT_DIR".into());
    };
    let (base, out) = (Path::new(base), Path::new(out));
    if out.exists() {
        return Err("output exists".into());
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let font = std::fs::read(std::env::var_os("FFXI_UI_FONT").ok_or("set FFXI_UI_FONT")?)
        .map_err(|e| e.to_string())?;
    let mut hud = TitleHud::new(font)?;
    ui::font::use_text_mode(ui::font::text_mode_named(
        std::env::var("FFXI_UI_FONT_CHOICE").ok().as_deref(),
    ));
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|image| image.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    let model = TitleModel {
        screen: Screen::Roster {
            heading: "Select Character".into(),
            rows: vec![
                row("george", "Hume male", "Warrior Lv 1"),
                row("MithraBum", "Mithra", "Warrior Lv 1"),
                row("Feet", "Mithra", "Warrior Lv 7"),
            ],
            cursor: 2,
        },
        message: None,
        hint: "Up/Down choose | Enter play | Del delete | Esc back".into(),
    };
    let lobby = base.join("lobby.ui");
    let mut styles = vec![("modern", true)];
    if lobby.is_file() {
        styles.push(("classic", false));
    }
    for (style, modern) in styles {
        hud.set_modern(modern);
        if !modern {
            let layout = viewer::lobby_art::layout_art(&asset_cache::ui_lobby::read(&lobby)?)?;
            hud.set_layout_art(Some(Arc::new(layout)));
        }
        // 2560x1300: the user's report's UI scale (1.81: the race line at
        // one cell, names and the job line at two, the heading at three).
        for screen in [(1280, 720), (1920, 1080), (2560, 1440), (2560, 1300)] {
            hud.invalidate();
            hud.update(&model, screen, 1.)
                .ok_or_else(|| format!("{style} {screen:?}: nothing painted"))?;
            let canvas = hud.canvas();
            renderer::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels: canvas.pixels.clone(),
            }
            .write_png(&out.join(format!("{style}-select-{}x{}.png", screen.0, screen.1)))
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
