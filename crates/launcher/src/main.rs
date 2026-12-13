//! Tears of Altana Offline launcher: play and check the game, build or
//! update it from a FINAL FANTASY XI install, switch between builds, and keep
//! the saves backed up. One window, the same on Linux and Windows.
//! See `--help` (HELP below) for the options.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod builds;
mod certify;
mod compat;
mod config;
mod desktop;
mod install;
mod launch;
mod logo;
mod paths;
mod picker;
mod progress;
mod release;
mod rest;
mod saves;
mod tasks;
#[cfg(test)]
mod testdir;
mod theme;
mod title_art;
mod update;

use std::path::PathBuf;

const HELP: &str = "\
Tears of Altana Offline launcher

    tears-of-altana-launcher [--config FILE] [--screen play|build|builds|saves|settings]

Settings are kept in the launcher.toml of the OS config folder unless
--config names another file.

    --install-desktop            Linux: add the launcher to the applications menu

Debug options (used to test the launcher itself):
    --screenshot PNG             save the window once it is idle, then quit
    --screenshot-at SECONDS      take it that long after start instead
    --action check|play|build    press that button once the window is up
    --stop-game-after SECONDS    with --action play: stop the game again
    --window-size WxH            open the window at this size (default 1180x760)
    --first-run                  show the first-run screen";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut config_path = None;
    let mut screen = app::Screen::Play;
    let mut debug = app::Debug::default();
    let mut window_size: [f32; 2] = [1180.0, 760.0];
    while let Some(arg) = args.next() {
        let arg = arg.to_string_lossy().into_owned();
        let mut value = || {
            args.next()
                .map(|v| v.to_string_lossy().into_owned())
                .unwrap_or_else(|| usage(&format!("{arg} needs a value")))
        };
        match arg.as_str() {
            "--config" => config_path = Some(PathBuf::from(value())),
            "--screen" => {
                let v = value();
                screen =
                    app::Screen::parse(&v).unwrap_or_else(|| usage(&format!("unknown screen {v}")));
            }
            "--screenshot" => debug.screenshot = Some(PathBuf::from(value())),
            "--action" => debug.action = Some(value()),
            "--stop-game-after" => {
                debug.stop_game_after = Some(
                    value()
                        .parse()
                        .unwrap_or_else(|_| usage("--stop-game-after takes seconds")),
                );
            }
            "--screenshot-at" => {
                debug.screenshot_at = Some(
                    value()
                        .parse()
                        .unwrap_or_else(|_| usage("--screenshot-at takes seconds")),
                );
            }
            "--window-size" => {
                let v = value();
                let size = v
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
                    .unwrap_or_else(|| usage("--window-size takes WIDTHxHEIGHT"));
                window_size = size;
            }
            "--first-run" => debug.first_run = true,
            "--install-desktop" => {
                match desktop::run() {
                    Ok(files) => files.iter().for_each(|f| println!("wrote {}", f.display())),
                    Err(e) => usage(&e),
                }
                return;
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return;
            }
            _ => usage(&format!("unknown option {arg}")),
        }
    }
    let config_path =
        config_path.unwrap_or_else(|| paths::config_file(&paths::os_env, cfg!(windows)));
    let (config, error) = match config::Config::load(&config_path) {
        Ok(c) => (
            c.map(|mut c| {
                c.resolve_paths(&paths::os_env);
                c
            }),
            None,
        ),
        // A broken file: start with defaults and say so. The next change
        // made in the launcher writes a new file, so keep the old one.
        Err(e) => {
            let kept = config_path.with_extension("toml.bad");
            let note = match std::fs::copy(&config_path, &kept) {
                Ok(_) => format!("{e} (kept as {})", kept.display()),
                Err(_) => e,
            };
            (Some(config::Config::default()), Some(note))
        }
    };

    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Tears of Altana Offline")
        .with_app_id("tears-of-altana-launcher")
        .with_inner_size(window_size)
        .with_min_inner_size([900.0, 600.0])
        .with_icon(logo::icon());
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let result = eframe::run_native(
        "tears-of-altana-launcher",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                config_path,
                config,
                error,
                screen,
                debug,
            )))
        }),
    );
    if let Err(e) = result {
        eprintln!("The launcher window could not open: {e}");
        std::process::exit(1);
    }
}

fn usage(problem: &str) -> ! {
    eprintln!("{problem}; see --help");
    std::process::exit(2);
}
