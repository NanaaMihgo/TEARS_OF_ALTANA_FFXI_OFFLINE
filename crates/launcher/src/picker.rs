//! A folder picker drawn by the launcher itself (no platform dialog
//! library): the folders of one place, up, home, drives on Windows, and a
//! path that can be typed or pasted.
use crate::theme;
use eframe::egui::{self, vec2, RichText};
use std::path::{Path, PathBuf};

pub struct Picker {
    pub field: crate::app::Field,
    pub title: String,
    pub dir: PathBuf,
    typed: String,
    entries: Vec<String>,
    error: Option<String>,
}

pub enum Outcome {
    Open,
    Chosen(PathBuf),
    Cancelled,
}

impl Picker {
    pub fn new(field: crate::app::Field, title: &str, start: Option<&Path>) -> Self {
        let start = start
            .map(Path::to_path_buf)
            .filter(|p| p.is_dir())
            .or_else(|| {
                start.and_then(|p| p.ancestors().find(|a| a.is_dir()).map(Path::to_path_buf))
            })
            .or_else(home)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut p = Self {
            field,
            title: title.to_string(),
            dir: start.clone(),
            typed: String::new(),
            entries: Vec::new(),
            error: None,
        };
        p.go(start);
        p
    }

    fn go(&mut self, dir: PathBuf) {
        match list_dirs(&dir) {
            Ok(entries) => {
                self.entries = entries;
                self.typed = dir.display().to_string();
                self.dir = dir;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Outcome {
        let mut outcome = Outcome::Open;
        let modal = egui::Modal::new(egui::Id::unique("folder-picker")).show(ctx, |ui| {
            ui.set_width(640.0);
            theme::subtitle(ui, &self.title);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.typed)
                        .desired_width(ui.available_width() - 70.0)
                        .hint_text("Type or paste a folder"),
                );
                if theme::button(ui, "Go").clicked()
                    || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.go(PathBuf::from(self.typed.trim()));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if let Some(parent) = self.dir.parent().map(Path::to_path_buf) {
                    if theme::button(ui, "Up").clicked() {
                        self.go(parent);
                    }
                }
                if let Some(h) = home() {
                    if theme::button(ui, "Home").clicked() {
                        self.go(h);
                    }
                }
                for root in roots() {
                    if theme::button(ui, &root.display().to_string()).clicked() {
                        self.go(root);
                    }
                }
            });
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(theme::BAD));
            }
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(10)
                .inner_margin(8)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.entries.is_empty() {
                                theme::muted(ui, "No folders here.");
                            }
                            let mut next = None;
                            for name in &self.entries {
                                let r = ui.add(
                                    egui::Button::selectable(false, format!("\u{1F4C1}  {name}"))
                                        .min_size(vec2(ui.available_width(), 26.0)),
                                );
                                if r.clicked() {
                                    next = Some(self.dir.join(name));
                                }
                            }
                            if let Some(n) = next {
                                self.go(n);
                            }
                        });
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                theme::muted(ui, format!("Choose: {}", self.dir.display()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::big_button(
                        ui,
                        "Use this folder",
                        None,
                        vec2(160.0, 34.0),
                        theme::ButtonStyle::Primary,
                        true,
                    )
                    .clicked()
                    {
                        outcome = Outcome::Chosen(self.dir.clone());
                    }
                    if theme::button(ui, "Cancel").clicked() {
                        outcome = Outcome::Cancelled;
                    }
                });
            });
        });
        if modal.should_close() && matches!(outcome, Outcome::Open) {
            outcome = Outcome::Cancelled;
        }
        outcome
    }
}

fn list_dirs(dir: &Path) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    Ok(v)
}

fn home() -> Option<PathBuf> {
    crate::paths::os_env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Drive letters on Windows; `/` elsewhere.
fn roots() -> Vec<PathBuf> {
    if cfg!(windows) {
        (b'A'..=b'Z')
            .map(|d| PathBuf::from(format!("{}:\\", d as char)))
            .filter(|p| p.is_dir())
            .collect()
    } else {
        vec![PathBuf::from("/")]
    }
}
