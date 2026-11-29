//! Headless front-end S1 captures: the title menu, character select, the
//! delete confirmation and backup, the creation panel and the busy screen,
//! painted on the CPU from private owned caches (no GPU, no window).
//!
//! verify_title_ui <UI_CACHE_DIR with menu.art, window.skin, title.art [, lobby.ui]> <NEW_PRIVATE_OUTPUT>
//! With `lobby.ui` (front end S2e) the scenario repeats with the owned lobby
//! layouts in a second scratch roster, writing `owned-` captures.
//! The scratch save directory is `<output>/profile`; nothing else is written.
use std::{collections::HashMap, path::Path, sync::Arc};
use ui::title::{Screen, TitleHit, TitleHud};
use viewer::frontend::{self, Action, FrontEnd, Key, Phase};
use world_host::identity::{Appearance, CharacterEntry};

fn font() -> Result<Vec<u8>, String> {
    if let Some(path) = std::env::var_os("FFXI_UI_FONT") {
        return std::fs::read(&path).map_err(|e| format!("read font {path:?}: {e}"));
    }
    [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
    .ok_or("no font; set FFXI_UI_FONT".into())
}
fn write(hud: &TitleHud, out: &Path, name: &str) -> Result<(), String> {
    let canvas = hud.canvas();
    renderer::OffscreenFrame {
        width: canvas.width,
        height: canvas.height,
        bytes_per_row: canvas.width * 4,
        pixels: canvas.pixels.clone(),
    }
    .write_png(&out.join(format!("{name}-{}x{}.png", canvas.width, canvas.height)))
    .map_err(|e| e.to_string())
}
fn paint(
    hud: &mut TitleHud,
    front: &FrontEnd,
    panel: Option<Vec<String>>,
    screen: (u32, u32),
    dpi: f32,
    out: &Path,
    name: &str,
) -> Result<(), String> {
    hud.invalidate();
    hud.update(&front.model(panel, None), screen, dpi)
        .ok_or_else(|| format!("{name}: nothing painted"))?;
    write(hud, out, name)
}
fn hits(hud: &TitleHud, screen: (u32, u32)) -> Vec<TitleHit> {
    let mut found = Vec::new();
    for y in (0..screen.1).step_by(2) {
        for x in (0..screen.0).step_by(16) {
            if let Some(hit) = hud.hit((x as f32, y as f32)) {
                if !found.contains(&hit) {
                    found.push(hit);
                }
            }
        }
    }
    found
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_title_ui UI_CACHE_DIR NEW_PRIVATE_OUTPUT".into());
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
    let temp = std::env::temp_dir()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if (!parent.starts_with("/tmp")
        && !parent.starts_with(&temp)
        && !parent.starts_with(repo.join("target")))
        || out.exists()
    {
        return Err("Use a fresh private output below /tmp, TMPDIR or target".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let root = out.join("profile");
    let mut hud = TitleHud::new(font()?)?;
    // re908: `FFXI_UI_FONT_CHOICE` (engine, game, smoothed) as the player's
    // Text font when `FFXI_UI_FONT` is the owned font cache.
    ui::font::use_text_mode(ui::font::text_mode_named(
        std::env::var("FFXI_UI_FONT_CHOICE").ok().as_deref(),
    ));
    // re858: the logo subtitle's serif, as the viewer picks it (optional).
    hud.set_subtitle_font(
        [
            "/usr/share/fonts/truetype/liberation2/LiberationSerif-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()),
    );
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|image| image.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    let title = asset_cache::ui_title::read(&base.join("title.art"))?;
    let title_art = Arc::new(ui::title::TitleArt::new(title.key_art, title.logos)?);
    hud.set_title_art(Some(title_art.clone()));
    run(&mut hud, title_art.clone(), out, &root, "")?;
    let lobby = base.join("lobby.ui");
    let owned = lobby.is_file();
    if owned {
        let layout = viewer::lobby_art::layout_art(&asset_cache::ui_lobby::read(&lobby)?)?;
        hud.set_layout_art(Some(Arc::new(layout)));
        run(
            &mut hud,
            title_art,
            out,
            &out.join("profile-owned"),
            "owned-",
        )?;
    }
    println!(
        "PASS front-end S1 captures: title (3 sizes, no-art fallback), select, delete confirm/backup, creation, busy, full roster; owned lobby layouts: {}; scratch saves in {}",
        if owned { "same scenario, owned- captures" } else { "not supplied" },
        root.display()
    );
    Ok(())
}

/// The S1 scenario; `tag` prefixes every capture name.
fn run(
    hud: &mut TitleHud,
    title_art: Arc<ui::title::TitleArt>,
    out: &Path,
    root: &Path,
    tag: &str,
) -> Result<(), String> {
    let areas = HashMap::new();
    let wide = (1280, 720);

    // 1. A fresh save directory: only New Character and Quit are live.
    let mut front = FrontEnd::new(frontend::summary(root, &areas));
    if root.exists() {
        return Err("Reading the roster created the save directory".into());
    }
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}title-empty"),
    )?;

    // 2. Three characters, then the title at three sizes / DPI.
    let mut entry = CharacterEntry::load(root);
    entry.enter_with_starting_job(
        "Explorer".into(),
        Appearance::Default,
        Some(world_core::jobs::Job::Warrior),
    )?;
    drop(entry);
    let mut entry = CharacterEntry::load(root);
    entry.create_with_starting_job(
        "Wanderer".into(),
        Appearance::Alternate,
        Some(world_core::jobs::Job::BlackMage),
    )?;
    entry.create_with_starting_job(
        "Seeker".into(),
        Appearance::Default,
        Some(world_core::jobs::Job::Thief),
    )?;
    drop(entry);
    front.refresh(frontend::summary(root, &areas));
    front = FrontEnd::new(frontend::summary(root, &areas));
    for (screen, dpi) in [(wide, 1.), ((640, 480), 1.), ((2560, 1440), 2.)] {
        paint(hud, &front, None, screen, dpi, out, &format!("{tag}title"))?;
        let found = hits(hud, screen);
        for i in 0..frontend::MENU.len() {
            if !found.contains(&TitleHit::Item(i)) {
                return Err(format!("title item {i} has no hit region at {screen:?}"));
            }
        }
    }
    hud.set_title_art(None);
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}title-no-owned-art"),
    )?;
    hud.set_title_art(Some(title_art.clone()));

    // 3. Continue -> character select.
    front.key(Key::Enter);
    if front.phase != Phase::Roster(frontend::Purpose::Continue) {
        return Err("Continue did not open character select".into());
    }
    paint(hud, &front, None, wide, 1., out, &format!("{tag}select"))?;
    // The owned info panel details only the highlighted character.
    let expect: &[&str] = if tag.is_empty() {
        &["Explorer", "Wanderer", "Seeker", "Black Mage Lv 1"]
    } else {
        &["Explorer", "Wanderer", "Seeker"]
    };
    for name in expect {
        if !hud.visible_lines().iter().any(|l| l.contains(name)) {
            return Err(format!("select screen is missing {name}"));
        }
    }
    front.key(Key::Up);
    match front.key(Key::Enter) {
        Action::Continue { name, journey } if name == "Wanderer" && !journey => {}
        other => return Err(format!("unexpected select action {other:?}")),
    }

    // 4. Delete with confirmation and a dated backup.
    front.key(Key::Escape);
    front.key(Key::Down);
    front.key(Key::Down);
    front.key(Key::Enter);
    front.key(Key::Down);
    front.key(Key::Enter);
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}delete-confirm"),
    )?;
    if !matches!(
        front.model(None, None).screen,
        Screen::Confirm { yes: false, .. }
    ) {
        return Err("Delete confirmation must default to No".into());
    }
    front.key(Key::Left);
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}delete-confirm-yes"),
    )?;
    let (index, name) = match front.key(Key::Enter) {
        Action::Delete { index, name } => (index, name),
        other => return Err(format!("unexpected delete action {other:?}")),
    };
    let mut entry = CharacterEntry::load(root);
    let backup = entry.delete(index)?;
    drop(entry);
    front.refresh(frontend::summary(root, &areas));
    front.message = Some(format!(
        "{name} was moved to {}.",
        backup.strip_prefix(root).unwrap_or(&backup).display()
    ));
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}delete-done"),
    )?;
    if !backup.join("DELETED.txt").is_file() || front.entries().len() != 2 {
        return Err("Delete did not leave a backup and a two-character roster".into());
    }

    front.message = None;
    // 5. Creation panel in the title frame (the existing editor's lines) and
    // the busy screen shown while a world loads.
    front.phase = Phase::Creating;
    paint(
        hud,
        &front,
        Some(vec![
            "Create Another Character".into(),
            "Name: Newcomer_".into(),
            "Body: Hume male / A | Left/Right change".into(),
            "Starting job: Red Mage | Up/Down change".into(),
            "Enter Create and Start Fresh | Esc Cancel".into(),
            "Type a name (1 to 24 letters) | Backspace Edit".into(),
            "Cure/Stone scrolls included; K opens character and magic.".into(),
        ]),
        wide,
        1.,
        out,
        "creating",
    )?;
    if !tag.is_empty() {
        // 5b. Owned creation (S2f/S2g/S2j): race, face, hair, size, job,
        // name, nation, confirm (the original's order).
        let typed = Some(vec!["Newcomer".to_string()]);
        front.begin_create(Appearance::LEGACY_CALIBRATED.to_vec());
        let steps = [
            "race", "face", "hair", "size", "job", "name", "nation", "confirm",
        ];
        for (k, step) in steps.iter().enumerate() {
            paint(
                hud,
                &front,
                typed.clone(),
                wide,
                1.,
                out,
                &format!("{tag}create-{step}"),
            )?;
            // S2h/S2j: the owned creation screens leave their background
            // transparent for the 3D preview, except Nation and Confirm,
            // where the original turns the preview off.
            let preview = !matches!(*step, "nation" | "confirm");
            if hud.see_through() != preview {
                return Err(format!("create {step} see-through should be {preview}"));
            }
            let found = hits(hud, wide);
            let want: Vec<TitleHit> = match *step {
                "race" | "face" => (0..8).map(TitleHit::Row).collect(),
                "hair" => (0..2).map(TitleHit::Row).collect(),
                "size" | "nation" => (0..3).map(TitleHit::Row).collect(),
                "job" => (0..6).map(TitleHit::Row).collect(),
                "name" => vec![],
                _ => vec![TitleHit::Yes, TitleHit::No],
            };
            if let Some(missing) = want.iter().find(|h| !found.contains(h)) {
                return Err(format!("create {step} has no hit region for {missing:?}"));
            }
            if *step == "name" && !hud.visible_lines().iter().any(|l| l == "Newcomer_") {
                return Err("create name step does not show the typed name".into());
            }
            if k + 1 < steps.len() {
                front.key(Key::Enter);
            }
        }
        match front.key(Key::Enter) {
            // Hume male's first offered head without head caches: Face 7 A.
            Action::Create {
                appearance: Appearance::Alternate,
                look,
                job: world_core::jobs::Job::Warrior,
                ..
            } if look == Appearance::Alternate.implied_look() => {}
            other => return Err(format!("unexpected create action {other:?}")),
        }
        front.create = None;
    }
    front.busy("Loading Explorer...");
    paint(hud, &front, None, wide, 1., out, &format!("{tag}busy"))?;
    if hud.see_through() {
        return Err("the busy screen must stay opaque".into());
    }

    // 6. A full roster of eight disables New Character.
    let mut entry = CharacterEntry::load(root);
    for name in ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"] {
        entry.create_with_starting_job(
            name.into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Monk),
        )?;
    }
    drop(entry);
    let mut front = FrontEnd::new(frontend::summary(root, &areas));
    front.key(Key::Enter);
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}select-full"),
    )?;
    paint(
        hud,
        &front,
        None,
        (640, 480),
        1.,
        out,
        &format!("{tag}select-full"),
    )?;
    front.key(Key::Escape);
    front.key(Key::Down);
    front.key(Key::Enter);
    paint(
        hud,
        &front,
        None,
        wide,
        1.,
        out,
        &format!("{tag}title-full"),
    )?;
    Ok(())
}
