//! Headless front-end S2 captures: each owned lobby/creation menu painted by
//! `ui::layout` from a private `FFXIUILB` cache, plus nav and hit checks on
//! the owned records. CPU only; nothing but PNGs below the new output dir.
//!
//! verify_lobby_layout <LOBBY_CACHE> <NEW_PRIVATE_OUTPUT> [WxH]
use std::path::Path;
use ui::hud::Canvas;
use ui::layout::{Dir, LayoutArt, Look, Transform};

/// The screens to capture: (file name, menus back to front, focused menu).
pub const SCREENS: &[(&str, &[&str], &str)] = &[
    ("lobby", &["loby1win", "loby2win"], "loby2win"),
    (
        "select",
        &["bgnamese", "dbnamese", "acnamese", "lobyhelp"],
        "dbnamese",
    ),
    ("race", &["chmkrace", "race1", "lobyhelp"], "chmkrace"),
    ("face", &["chmkface", "lobyhelp"], "chmkface"),
    ("hair", &["chmkhair", "lobyhelp"], "chmkhair"),
    ("size", &["chmksize", "lobyhelp"], "chmksize"),
    ("job", &["chmkjobs", "lobyhelp"], "chmkjobs"),
    ("nation", &["chmktown", "nation1", "lobyhelp"], "chmktown"),
    ("name", &["chmkname", "lobyhelp"], "chmkname"),
    ("world", &["chmkserv", "worldsel", "lobyhelp"], "worldsel"),
    ("confirm", &["ptc6yesn"], "ptc6yesn"),
    ("delete", &["bgnamese", "dbnamese", "ptc9dele"], "ptc9dele"),
];

fn paint(
    art: &LayoutArt,
    menus: &[&str],
    focus_menu: &str,
    focus: usize,
    size: (u32, u32),
) -> Result<Canvas, String> {
    let mut c = Canvas {
        width: size.0,
        height: size.1,
        pixels: [0, 0, 0, 255].repeat((size.0 * size.1) as usize),
    };
    for name in menus {
        let m = art
            .menu(name)
            .ok_or_else(|| format!("missing menu {name}"))?;
        let t = Transform::fit(m.space, size);
        let active = *name == focus_menu;
        art.paint_menu(&mut c, m, t, |i| Look {
            focused: active && i == focus,
            ..Look::default()
        });
        if active {
            art.paint_cursor(&mut c, m, t, focus, 0);
        }
    }
    Ok(c)
}

fn write(c: &Canvas, out: &Path, name: &str) -> Result<(), String> {
    renderer::OffscreenFrame {
        width: c.width,
        height: c.height,
        bytes_per_row: c.width * 4,
        pixels: c.pixels.clone(),
    }
    .write_png(&out.join(format!("{name}-{}x{}.png", c.width, c.height)))
    .map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 || a.len() > 3 {
        return Err("verify_lobby_layout <LOBBY_CACHE> <NEW_PRIVATE_OUTPUT> [WxH]".into());
    }
    let out = Path::new(&a[1]);
    let tmp = std::env::var_os("TMPDIR").map(std::path::PathBuf::from);
    if out.exists()
        || !out.is_absolute()
        || !(out.starts_with("/tmp") || tmp.is_some_and(|t| out.starts_with(t)))
    {
        return Err("Use a fresh absolute private output below /tmp or TMPDIR".into());
    }
    let size = match a.get(2) {
        Some(s) => {
            let (w, h) = s.split_once('x').ok_or("size is WxH")?;
            (
                w.parse().map_err(|_| "bad width")?,
                h.parse().map_err(|_| "bad height")?,
            )
        }
        None => (1280, 720),
    };
    let lobby = asset_cache::ui_lobby::read(Path::new(&a[0]))?;
    let art = viewer::lobby_art::layout_art(&lobby)?;

    // Owned nav: the lobby main menu runs Select, Create, Delete, Config, Back.
    let lm = art.menu("loby2win").unwrap();
    if lm.tab_order() != [1, 2, 3, 5, 4] {
        return Err(format!("loby2win tab order {:?}", lm.tab_order()));
    }
    let mut at = lm.first_focus().unwrap();
    let mut down = vec![at];
    for _ in 0..4 {
        at = lm.step(at, Dir::Down);
        down.push(at);
    }
    if down != [1, 2, 3, 5, 4] {
        return Err(format!("loby2win down order {down:?}"));
    }
    // Race list: eight rows; the side arrows are not focusable.
    let race = art.menu("chmkrace").unwrap();
    if race.tab_order() != (1..=8).collect::<Vec<_>>() || race.focusable(9) {
        return Err(format!("chmkrace tab order {:?}", race.tab_order()));
    }
    // Character select: 16 slots in two columns; Right moves across.
    let sel = art.menu("dbnamese").unwrap();
    if sel.tab_order().len() != 16 || sel.step(1, Dir::Right) == 1 {
        return Err(format!("dbnamese order {:?}", sel.tab_order()));
    }

    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut count = 0;
    for (file, menus, focus_menu) in SCREENS {
        let m = art.menu(focus_menu).unwrap();
        let focus = m.first_focus().unwrap_or(0);
        write(&paint(&art, menus, focus_menu, focus, size)?, out, file)?;
        count += 1;
    }
    // The lobby with each main-menu button focused in turn.
    for (k, f) in lm.tab_order().into_iter().enumerate() {
        write(
            &paint(&art, &["loby1win", "loby2win"], "loby2win", f, size)?,
            out,
            &format!("lobby-focus{k}"),
        )?;
        count += 1;
    }
    // Hit rects land inside the window and on the painted buttons.
    let t = Transform::fit(lm.space, size);
    let mut c = paint(&art, &["loby1win"], "", 0, size)?;
    let hits = art.paint_menu(&mut c, lm, t, |_| Look::default());
    for (i, [x, y, w, h]) in &hits {
        if *x < 0.
            || *y < 0.
            || x + w > size.0 as f32
            || y + h > size.1 as f32
            || *w <= 0.
            || *h <= 0.
        {
            return Err(format!("loby2win element {i} hit rect outside the window"));
        }
    }
    println!(
        "PASS front-end S2 layout: {count} captures at {}x{}, owned nav (lobby 1-2-3-5-4, race 1..8, select 16 slots), {} lobby hit rects in window; out {}",
        size.0,
        size.1,
        hits.len(),
        out.display()
    );
    Ok(())
}
