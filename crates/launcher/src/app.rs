//! The launcher window.
use crate::builds::{self, Build, CurrentLink, Set};
use crate::certify::{self, Certify};
use crate::compat::Report;
use crate::config::{self, Config};
use crate::install::Verdict;
use crate::paths;
use crate::picker::{self, Picker};
use crate::progress::{BuildProgress, Counts};
use crate::rest::{self, Rest, Stage};
use crate::saves::{Characters, Saves};
use crate::tasks::{self, Game, Msg, Task};
use crate::theme::{self, ButtonStyle};
use crate::update::{self, Decision, InstallState, Plan};
use eframe::egui::{self, vec2, Align, Color32, Layout, Pos2, Rect, RichText, TextureHandle};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Play,
    Build,
    Builds,
    Saves,
    Settings,
}

impl Screen {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "play" => Self::Play,
            "build" => Self::Build,
            "builds" => Self::Builds,
            "saves" => Self::Saves,
            "settings" => Self::Settings,
            _ => return None,
        })
    }
}

/// A folder setting the picker can fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Builds,
    Data,
    Source,
    Saves,
    Logs,
    Temp,
}

/// Debug and test options from the command line.
#[derive(Default)]
pub struct Debug {
    pub screenshot: Option<PathBuf>,
    /// `check`, `play` or `build`: pressed once the window is up.
    pub action: Option<String>,
    /// Seconds a debug `play` lets the game run before stopping it.
    pub stop_game_after: Option<f32>,
    /// Take the screenshot this many seconds after start, busy or not.
    pub screenshot_at: Option<f32>,
    pub first_run: bool,
}

enum Running {
    Check {
        build: String,
        task: Task,
        rows: Vec<CheckRow>,
        lines: VecDeque<String>,
    },
    Build {
        task: Task,
        out: PathBuf,
        progress: BuildProgress,
        lines: VecDeque<String>,
        started: Instant,
    },
}

#[derive(Clone)]
struct CheckRow {
    name: String,
    counts: Counts,
    expected: Option<usize>,
    exit: Option<Option<i32>>,
    report: Option<PathBuf>,
}

/// What the last check or build ended with.
#[derive(Clone)]
enum Outcome {
    Checked {
        build: String,
        rows: Vec<CheckRow>,
        reports: PathBuf,
        cancelled: bool,
        error: Option<String>,
    },
    Built {
        out: PathBuf,
        ok: bool,
        cancelled: bool,
        progress: BuildProgress,
        log: PathBuf,
        error: Option<String>,
    },
}

enum GameState {
    Running(Game, Instant),
    Ended {
        build: String,
        code: Option<i32>,
        log: PathBuf,
    },
}

/// A client update, from noticing it to switching builds (`update.rs`).
enum Update {
    Idle,
    /// Working out the install digest.
    Measuring(std::sync::mpsc::Receiver<Result<String, String>>),
    /// The comparison, with nothing running (a change waits for the player
    /// when automatic rebuilds are off).
    Known(InstallState),
    Building {
        task: Task,
        out: PathBuf,
        progress: BuildProgress,
        last: Option<String>,
        started: Instant,
    },
    Checking {
        build: String,
        task: Task,
        done: usize,
        ok: bool,
    },
    /// Built and checked; the saves check waits for the game to close.
    WaitingForGame {
        build: String,
    },
    CheckingSaves {
        build: String,
        task: Task,
        lines: Vec<String>,
        scratch: PathBuf,
    },
    /// The saves move from the build in use to the new build's areas
    /// (`--rebase-saves`) before it becomes current.
    MovingSaves {
        build: String,
        task: Task,
        lines: Vec<String>,
        backup: Option<PathBuf>,
    },
    Done {
        tone: Tone,
        text: String,
        details: Vec<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Good,
    Warn,
    Bad,
}

pub struct App {
    config_path: PathBuf,
    config: Config,
    draft: Config,
    first_run: bool,
    screen: Screen,
    builds: Vec<Build>,
    build_errors: Vec<String>,
    link: Option<CurrentLink>,
    head: Option<String>,
    logo: TextureHandle,
    art: Option<(PathBuf, Option<TextureHandle>)>,
    running: Option<Running>,
    outcome: Option<Outcome>,
    game: Option<GameState>,
    notice: Option<(Tone, String)>,
    picker: Option<Picker>,
    characters: Option<Characters>,
    update: Update,
    /// The build the player chose on the Builds page whose switch runs the
    /// saves check and move first (made from another install).
    chosen: Option<String>,
    /// The build whose Delete was pressed and waits for the confirmation.
    delete_ask: Option<String>,
    /// A build being deleted, and the result when the removal ends.
    deleting: Option<(String, std::sync::mpsc::Receiver<Result<(), String>>)>,
    /// Scene certification of the current build, in the background.
    certify: Certify,
    /// "Check for updates" (Settings).
    release: crate::release::State,
    release_line: Option<String>,
    /// The rest of the world over a starter build, in the background.
    rest: Rest,
    /// Build the rest of the world (`complete_in_background`, or asked for).
    rest_wanted: bool,
    /// The chosen FINAL FANTASY XI folder's verdict (only that folder is read).
    install_verdict: Option<(PathBuf, Verdict)>,
    /// The current build's gap report, and whether its rows show.
    compat: Option<(PathBuf, Option<Report>)>,
    compat_details: bool,
    /// Compare the install with the current build again on the next frame.
    measure_pending: bool,
    debug: Debug,
    frames: u32,
    /// The folder fields' width this frame, from the page width.
    field_width: f32,
    /// Scroll the check results into view on the next frame.
    reveal_results: bool,
    idle_frames: u32,
    started: Instant,
    shot_requested: bool,
    action_done: bool,
}

const MAX_LINES: usize = 400;
/// Widest folder field; narrower when the window is (see `App::field_width`).
const FIELD_WIDTH: f32 = 440.0;

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config_path: PathBuf,
        config: Option<Config>,
        load_error: Option<String>,
        screen: Screen,
        debug: Debug,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        let logo = crate::logo::texture(&cc.egui_ctx);
        let first_run = config.is_none() || debug.first_run;
        let mut config = config.unwrap_or_default();
        // A release folder builds from itself: its scripts sit beside the
        // launcher (no source tree to choose). A saved release folder gives
        // way to this one (the release was moved, or this is a newer one).
        if let Some(own) = crate::config::release_source() {
            config.source_dir = Some(crate::config::release_source_over(
                config.source_dir.as_deref(),
                &own,
            ));
        }
        let rest_wanted = config.complete_in_background();
        let mut app = Self {
            config_path,
            draft: config.clone(),
            config,
            first_run,
            screen,
            builds: Vec::new(),
            build_errors: Vec::new(),
            link: None,
            head: None,
            logo,
            art: None,
            running: None,
            outcome: None,
            game: None,
            notice: load_error.map(|e| (Tone::Bad, format!("The settings could not be read: {e}"))),
            picker: None,
            characters: None,
            update: Update::Idle,
            chosen: None,
            delete_ask: None,
            deleting: None,
            certify: Certify::Idle,
            release: crate::release::State::Idle,
            release_line: None,
            rest: Rest::Idle,
            rest_wanted,
            install_verdict: None,
            compat: None,
            compat_details: false,
            measure_pending: false,
            debug,
            frames: 0,
            field_width: FIELD_WIDTH,
            reveal_results: false,
            idle_frames: 0,
            started: Instant::now(),
            shot_requested: false,
            action_done: false,
        };
        if app.first_run && app.draft.saves_dir.is_none() {
            app.draft.saves_dir = Some(paths::engine_default_saves(&paths::os_env));
        }
        app.refresh();
        if !app.first_run {
            app.measure_install(&cc.egui_ctx);
        }
        app
    }

    // ------------------------------------------------------------------
    // State

    fn refresh(&mut self) {
        let (builds, errors) = match &self.config.builds_dir {
            Some(dir) => builds::list(dir),
            None => (Vec::new(), Vec::new()),
        };
        self.builds = builds;
        self.build_errors = errors;
        self.link = self.config.builds_dir.as_deref().and_then(|dir| {
            builds::current_link(dir, self.config.current_link.as_deref(), &self.builds)
        });
        self.head = self
            .config
            .source_dir
            .as_deref()
            .and_then(tasks::source_head);
        self.characters = Some(self.saves().characters());
        self.compat = self
            .current()
            .map(|b| (b.real.clone(), Report::read(&b.real)));
    }

    fn saves(&self) -> Saves {
        Saves::new(
            self.config
                .saves_dir
                .clone()
                .unwrap_or_else(|| paths::engine_default_saves(&paths::os_env)),
        )
    }

    fn log_dir(&self) -> PathBuf {
        self.config
            .log_dir
            .clone()
            .unwrap_or_else(|| paths::state_dir(&paths::os_env, cfg!(windows)))
    }

    /// The configured build, else the one the link names, else the newest
    /// (the newest full build before a starter build).
    fn current(&self) -> Option<&Build> {
        let by_name = |n: &str| self.builds.iter().find(|b| b.name == n);
        self.config
            .current_build
            .as_deref()
            .and_then(by_name)
            .or_else(|| self.link.as_ref()?.build.as_deref().and_then(by_name))
            .or_else(|| self.builds.iter().rev().find(|b| b.set == Set::Full))
            .or_else(|| self.builds.last())
    }

    fn save_config(&mut self) {
        match self.config.save(&self.config_path) {
            Ok(()) => {}
            Err(e) => self.notice = Some((Tone::Bad, format!("Settings not saved: {e}"))),
        }
    }

    fn select_build(&mut self, name: &str) {
        if let Some(build) = self.builds.iter().find(|b| b.name == name) {
            if !rest::may_become_current(build, &self.builds) {
                self.notice = Some((
                    Tone::Warn,
                    format!("{name} holds only the start towns; it does not replace a build of the whole world. Build / update it to finish it first."),
                ));
                return;
            }
        }
        self.config.current_build = Some(name.to_string());
        self.draft.current_build = self.config.current_build.clone();
        self.save_config();
        let mut note = format!("{name} is now the current build. Your saves stay where they are.");
        if let (Some(link), Some(build)) = (
            self.link.clone(),
            self.builds.iter().find(|b| b.name == name),
        ) {
            if link.build.as_deref() != Some(name) {
                match builds::set_link(&link.link, &build.real) {
                    Ok(()) => note.push_str(&format!(" {} points at it too.", link.link.display())),
                    Err(e) => {
                        self.notice =
                            Some((Tone::Warn, format!("{note} The link was not updated: {e}")));
                        self.refresh();
                        return;
                    }
                }
            }
        }
        if let Some(last) = self.saves().last_build() {
            let last = last
                .strip_suffix(builds::STARTER_SUFFIX)
                .unwrap_or(&last)
                .to_string();
            let older = builds::natural_cmp(name, &last) == std::cmp::Ordering::Less;
            if older && last != name {
                note.push_str(&format!(
                    " It sorts before {last}, which last played your saves: if that build upgraded them, {name} may refuse them (backups are kept)."
                ));
            }
        }
        self.notice = Some((Tone::Good, note));
        self.refresh();
    }

    fn wake(ctx: &egui::Context) -> impl Fn() + Send + 'static {
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    }

    // ------------------------------------------------------------------
    // Client updates (update.rs has the decisions)

    fn game_running(&self) -> bool {
        matches!(self.game, Some(GameState::Running(..)))
    }

    /// The saves are being moved to another build's areas: the game must
    /// not start on them until the move ends and the build is switched.
    fn moving_saves(&self) -> bool {
        matches!(self.update, Update::MovingSaves { .. })
    }

    /// An update is measuring, building, checking or waiting to check saves.
    fn update_busy(&self) -> bool {
        matches!(
            self.update,
            Update::Measuring(_)
                | Update::Building { .. }
                | Update::Checking { .. }
                | Update::WaitingForGame { .. }
                | Update::CheckingSaves { .. }
                | Update::MovingSaves { .. }
        )
    }

    /// Compares the chosen install with the current build, in the background.
    fn measure_install(&mut self, ctx: &egui::Context) {
        if self.update_busy() {
            return;
        }
        let (Some(data), Some(_)) = (self.config.data_dir.clone(), self.current()) else {
            self.update = Update::Idle;
            return;
        };
        self.update = Update::Measuring(tasks::start_digest(data, Self::wake(ctx)));
    }

    fn update_done(&mut self, tone: Tone, text: impl Into<String>, details: Vec<String>) {
        self.update = Update::Done {
            tone,
            text: text.into(),
            details,
        };
    }

    /// What a changed install leads to: verify a build made for it, or
    /// rebuild (on its own unless the player turned that off, or `asked`).
    fn act_on_change(&mut self, ctx: &egui::Context, state: InstallState, asked: bool) {
        let (Some(current), Some(dir)) = (
            self.current().map(|b| b.name.clone()),
            self.config.builds_dir.clone(),
        ) else {
            self.update = Update::Known(state);
            return;
        };
        let base = self.config.build_name();
        match update::plan(&state, &current, &self.builds, &dir, &base) {
            Plan::Nothing => self.update = Update::Known(state),
            Plan::Verify(name) => self.update_checks(ctx, &name),
            Plan::Rebuild { out, .. } if asked || self.config.auto_rebuild() => {
                self.update_build(ctx, out, state)
            }
            Plan::Rebuild { .. } => self.update = Update::Known(state),
        }
    }

    fn update_build(&mut self, ctx: &egui::Context, out: PathBuf, state: InstallState) {
        let (Some(source), Some(data)) =
            (self.config.source_dir.clone(), self.config.data_dir.clone())
        else {
            self.update = Update::Known(state);
            return;
        };
        if !source.join("scripts").join("build-game.py").is_file() || self.running.is_some() {
            self.update = Update::Known(state);
            return;
        }
        let log = self.log_dir().join(format!(
            "update-build-{}.log",
            crate::saves::utc_stamp(SystemTime::now())
        ));
        self.stop_certify();
        self.rest.stop();
        let python = self.config.python();
        // A client-update rebuild is always of the whole world.
        let req = tasks::BuildRequest {
            python: &python,
            source: &source,
            data: &data,
            out: &out,
            jobs: self.config.jobs(),
            temp: self.config.temp_dir.as_deref(),
            phase: tasks::Phase::Playable,
            set: Set::Full,
            hold_catalog: false,
        };
        self.update = Update::Building {
            task: tasks::start_build(&req, log, Self::wake(ctx)),
            out,
            progress: BuildProgress::default(),
            last: None,
            started: Instant::now(),
        };
    }

    /// The launcher's own run of a new build's checks.
    fn update_checks(&mut self, ctx: &egui::Context, name: &str) {
        let Some(build) = self.builds.iter().find(|b| b.name == name).cloned() else {
            self.update_done(Tone::Warn, format!("The build {name} is gone."), Vec::new());
            return;
        };
        let reports = self.log_dir().join("checks").join(&build.name);
        let scratch = self
            .log_dir()
            .join(format!("check-saves-update-{}", std::process::id()));
        self.update = Update::Checking {
            build: build.name.clone(),
            task: tasks::start_checks(build, reports, scratch, Self::wake(ctx)),
            done: 0,
            ok: true,
        };
    }

    /// Checks a copy of the player's saves against `name`, once no game runs.
    fn update_saves(&mut self, ctx: &egui::Context, name: String) {
        if self.game_running() {
            self.update = Update::WaitingForGame { build: name };
            return;
        }
        let Some(build) = self.builds.iter().find(|b| b.name == name).cloned() else {
            self.update_done(Tone::Warn, format!("The build {name} is gone."), Vec::new());
            return;
        };
        let scratch = self.log_dir().join("save-check").join(format!(
            "{}-{}",
            crate::saves::utc_stamp(SystemTime::now()),
            std::process::id()
        ));
        let log = self.log_dir().join(format!("save-check-{name}.log"));
        let previous = self.current().filter(|b| b.name != name).cloned();
        let started = update::copy_saves(&self.saves().dir, &scratch)
            .and_then(|copy| build.save_check_after(&copy, previous.as_ref()))
            .map(|inv| tasks::start_program(&inv, log, Self::wake(ctx)));
        match started {
            Ok(task) => {
                self.update = Update::CheckingSaves {
                    build: name,
                    task,
                    lines: Vec::new(),
                    scratch,
                }
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&scratch);
                let decision = self.saves_decision(&name, &update::SavesVerdict::Unavailable(e));
                self.finish_update(ctx, &name, decision, Vec::new());
            }
        }
    }

    /// Whether `name`'s switch was asked for on the Builds page (a build
    /// made from another install), not by a client update.
    fn is_chosen(&self, name: &str) -> bool {
        self.chosen.as_deref() == Some(name)
    }

    /// What the saves check of `name` leads to.
    fn saves_decision(&self, name: &str, verdict: &update::SavesVerdict) -> Decision {
        if self.is_chosen(name) {
            update::decide_chosen(name, verdict)
        } else {
            update::decide(true, true, verdict)
        }
    }

    /// The end of a switch: a chosen build's outcome is a notice on the
    /// Builds page, a client update's the update panel's.
    fn switch_done(&mut self, name: &str, tone: Tone, text: String, details: Vec<String>) {
        if self.is_chosen(name) {
            self.chosen = None;
            self.update = Update::Idle;
            let mut text = text;
            for d in details.iter().take(3) {
                text.push_str(&format!("\n{}", elide(d, 160)));
            }
            self.notice = Some((tone, text));
        } else {
            self.update_done(tone, text, details);
        }
    }

    /// Make current on the Builds page. A build made from another install
    /// than the build in use takes the client update's path: a copy of the
    /// saves is checked against it (`--check-saves --previous`), the saves
    /// are backed up and moved to its areas (`--rebase-saves`), and only then
    /// is it current; if any save would be refused nothing changes.
    fn choose_build(&mut self, ctx: &egui::Context, name: &str) {
        let Some(build) = self.builds.iter().find(|b| b.name == name) else {
            return;
        };
        let current = self.current().filter(|c| c.name != name);
        let moves = update::chosen_moves_saves(
            current.and_then(Build::recorded_install).as_deref(),
            build.recorded_install().as_deref(),
        );
        if !moves || !rest::may_become_current(build, &self.builds) {
            // select_build says why a starter build cannot replace a full one.
            self.select_build(name);
            return;
        }
        if self.update_busy() || self.game_running() {
            self.notice = Some((
                Tone::Warn,
                format!("{name} was made from another FINAL FANTASY XI install, so your saves are checked and moved before it becomes current. Close the game and wait for the client update work to finish first."),
            ));
            return;
        }
        self.chosen = Some(name.to_string());
        self.notice = None;
        self.update_saves(ctx, name.to_string());
    }

    fn finish_update(
        &mut self,
        ctx: &egui::Context,
        name: &str,
        decision: Decision,
        details: Vec<String>,
    ) {
        match decision {
            Decision::Keep(text) => self.switch_done(name, Tone::Warn, text, details),
            Decision::Switch => self.switch_after_update(ctx, name),
        }
    }

    /// Makes the build for the updated install current, as the Builds page
    /// does, with the saves backed up first (the verified copy Play makes).
    fn switch_after_update(&mut self, ctx: &egui::Context, name: &str) {
        let Some(build) = self.builds.iter().find(|b| b.name == name).cloned() else {
            return;
        };
        let backup = match self
            .saves()
            .prepare_for_play(&build.play_identity(), SystemTime::now())
        {
            Ok(b) => b,
            Err(e) => {
                let what = self.switch_subject(name);
                self.switch_done(
                    name,
                    Tone::Bad,
                    format!("{what} is ready, but your saves could not be backed up ({e}); nothing was switched."),
                    Vec::new(),
                );
                return;
            }
        };
        // Where only the install changed an area, the saves move from the
        // build in use to the new build's areas first (`--rebase-saves`:
        // every journal backed up, none changed unless all can move).
        let previous = self.current().filter(|b| b.name != name).cloned();
        if let Some(inv) = previous
            .as_ref()
            .and_then(|p| build.save_rebase(&self.saves().dir, p))
        {
            let log = self.log_dir().join(format!("save-rebase-{name}.log"));
            match inv {
                Ok(inv) => {
                    self.update = Update::MovingSaves {
                        build: name.to_string(),
                        task: tasks::start_program(&inv, log, Self::wake(ctx)),
                        lines: Vec::new(),
                        backup,
                    };
                }
                Err(e) => {
                    let what = self.switch_subject(name);
                    self.switch_done(
                        name,
                        Tone::Bad,
                        format!("{what} is ready, but your saves could not be moved to it ({e}); nothing was switched."),
                        Vec::new(),
                    )
                }
            }
            return;
        }
        self.switched_after_update(name, backup);
    }

    fn switched_after_update(&mut self, name: &str, backup: Option<PathBuf>) {
        self.select_build(name);
        let mut text = if self.is_chosen(name) {
            format!(
                "{name} is now the current build. It was made from another FINAL FANTASY XI install than the build you used, so your saves were checked against it and moved to its areas first."
            )
        } else {
            format!(
                "Your FINAL FANTASY XI install was updated, so the launcher built {name} from it, checked it and checked your saves against it. {name} is now the current build."
            )
        };
        if let Some(b) = backup {
            text.push_str(&format!(
                " Your saves were backed up first: {}",
                b.display()
            ));
        }
        self.switch_done(name, Tone::Good, text, Vec::new());
    }

    /// How a switch's messages name the build.
    fn switch_subject(&self, name: &str) -> String {
        if self.is_chosen(name) {
            name.to_string()
        } else {
            "The build for the updated install".into()
        }
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        let state = std::mem::replace(&mut self.update, Update::Idle);
        match state {
            Update::Measuring(rx) => match rx.try_recv() {
                Ok(now) => {
                    let recorded = self.current().and_then(Build::recorded_install);
                    let state = match &now {
                        Ok(n) => update::compare(recorded.as_deref(), Ok(n)),
                        Err(e) => update::compare(recorded.as_deref(), Err(e)),
                    };
                    if matches!(state, InstallState::Changed { .. }) {
                        self.act_on_change(ctx, state, false);
                    } else {
                        self.update = Update::Known(state);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => self.update = Update::Measuring(rx),
                Err(_) => {}
            },
            Update::Building {
                task,
                out,
                mut progress,
                mut last,
                started,
            } => {
                let mut exit = None;
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => {
                            progress.line(&l);
                            if !l.starts_with(crate::progress::JSON_PREFIX) {
                                last = Some(l);
                            }
                        }
                        Msg::Exit(code) => exit = Some(code),
                        Msg::Error(e) => {
                            last = Some(e);
                            exit = Some(None);
                        }
                        _ => {}
                    }
                }
                match exit {
                    None => {
                        self.update = Update::Building {
                            task,
                            out,
                            progress,
                            last,
                            started,
                        }
                    }
                    Some(code) => self.update_built(ctx, &task, &out, &progress, code, last),
                }
            }
            Update::Checking {
                build,
                task,
                mut done,
                mut ok,
            } => {
                let mut exit = None;
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::CheckDone(_, counts, code, _) => {
                            done += 1;
                            ok &= code == Some(0) && counts.fail == 0;
                        }
                        Msg::Exit(_) => exit = Some(true),
                        Msg::Error(_) => exit = Some(false),
                        _ => {}
                    }
                }
                let Some(finished) = exit else {
                    self.update = Update::Checking {
                        build,
                        task,
                        done,
                        ok,
                    };
                    return;
                };
                let names = self
                    .builds
                    .iter()
                    .find(|b| b.name == build)
                    .map_or(0, |b| b.check_names().len());
                if finished && ok && !task.cancelled() && done == names && names > 0 {
                    self.update_saves(ctx, build);
                } else {
                    let decision = update::decide(true, false, &update::SavesVerdict::Accepted(0));
                    self.finish_update(ctx, &build, decision, Vec::new());
                }
            }
            Update::WaitingForGame { build } => {
                if self.game_running() {
                    self.update = Update::WaitingForGame { build };
                } else {
                    self.update_saves(ctx, build);
                }
            }
            Update::CheckingSaves {
                build,
                task,
                mut lines,
                scratch,
            } => {
                let mut exit = None;
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => lines.push(l),
                        Msg::Exit(code) => exit = Some(code),
                        Msg::Error(e) => {
                            lines.push(format!("FAIL saves: {e}"));
                            exit = Some(None);
                        }
                        _ => {}
                    }
                }
                let Some(code) = exit else {
                    self.update = Update::CheckingSaves {
                        build,
                        task,
                        lines,
                        scratch,
                    };
                    return;
                };
                let _ = std::fs::remove_dir_all(&scratch);
                let verdict = update::saves_verdict(code, &lines);
                let decision = self.saves_decision(&build, &verdict);
                if decision == Decision::Switch && self.game_running() {
                    // Played meanwhile: check the saves again once it closes.
                    self.update = Update::WaitingForGame { build };
                    return;
                }
                let details = match verdict {
                    update::SavesVerdict::Refused(fails) => fails,
                    _ => Vec::new(),
                };
                self.finish_update(ctx, &build, decision, details);
            }
            Update::MovingSaves {
                build,
                task,
                mut lines,
                backup,
            } => {
                let mut exit = None;
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => lines.push(l),
                        Msg::Exit(code) => exit = Some(code),
                        Msg::Error(e) => {
                            lines.push(format!("FAIL rebase: {e}"));
                            exit = Some(None);
                        }
                        _ => {}
                    }
                }
                let Some(code) = exit else {
                    self.update = Update::MovingSaves {
                        build,
                        task,
                        lines,
                        backup,
                    };
                    return;
                };
                if code == Some(0) {
                    self.switched_after_update(&build, backup);
                } else {
                    let fails = lines
                        .into_iter()
                        .filter(|l| l.starts_with("FAIL"))
                        .collect();
                    let text = if self.is_chosen(&build) {
                        format!("Your saves could not be moved to {build}'s areas, so it was not made current; the build in use still plays them.")
                    } else {
                        format!("{build} (made from the updated install) is ready, but your saves could not be moved to its areas, so it was not made current; the build in use still plays them.")
                    };
                    self.switch_done(&build, Tone::Bad, text, fails);
                }
            }
            other => self.update = other,
        }
    }

    fn update_built(
        &mut self,
        ctx: &egui::Context,
        task: &Task,
        out: &Path,
        progress: &BuildProgress,
        code: Option<i32>,
        last: Option<String>,
    ) {
        self.refresh();
        if task.cancelled() {
            self.update_done(
                Tone::Warn,
                "The rebuild for the updated install was stopped; it resumes the next time the launcher starts. Keep playing on the current build.",
                Vec::new(),
            );
            return;
        }
        let name = out
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let names = self
            .builds
            .iter()
            .find(|b| b.name == name)
            .map(Build::check_names);
        let accepted = update::SavesVerdict::Accepted(0);
        match (code == Some(0), names) {
            (true, Some(names)) => match update::builder_checks(&progress.checks, &names) {
                Some(true) => self.update_saves(ctx, name),
                Some(false) => self.finish_update(
                    ctx,
                    &name,
                    update::decide(true, false, &accepted),
                    Vec::new(),
                ),
                None => self.update_checks(ctx, &name),
            },
            _ => self.finish_update(
                ctx,
                &name,
                update::decide(false, false, &accepted),
                last.into_iter().collect(),
            ),
        }
    }

    // ------------------------------------------------------------------
    // Actions

    fn play(&mut self, ctx: &egui::Context) {
        let Some(build) = self.current().cloned() else {
            return;
        };
        if self.rest.blocks_play() || self.moving_saves() {
            return;
        }
        let saves = self.saves();
        let identity = build.play_identity();
        let result = (|| {
            // The command first: nothing is backed up or recorded for a
            // build that cannot start.
            let inv = build
                .play(&saves.dir)?
                .with_debug_commands(self.config.debug_commands());
            let backup = saves.prepare_for_play(&identity, SystemTime::now())?;
            let game = tasks::start_game(
                &inv,
                build.name.clone(),
                self.log_dir().join("last-game.log"),
                Self::wake(ctx),
            )?;
            Ok::<_, String>((game, backup))
        })();
        match result {
            Ok((game, backup)) => {
                self.notice = backup.map(|b| {
                    (
                        Tone::Good,
                        format!(
                            "Your saves were backed up first (this build had not played them yet): {}",
                            b.display()
                        ),
                    )
                });
                self.game = Some(GameState::Running(game, Instant::now()));
                self.characters = Some(saves.characters());
            }
            Err(e) => self.notice = Some((Tone::Bad, format!("The game was not started: {e}"))),
        }
    }

    fn check(&mut self, ctx: &egui::Context) {
        let Some(build) = self.current().cloned() else {
            return;
        };
        if let Err(e) = build.runnable() {
            self.notice = Some((Tone::Bad, e));
            return;
        }
        let reports = self.log_dir().join("checks").join(&build.name);
        let scratch = self
            .log_dir()
            .join(format!("check-saves-{}", std::process::id()));
        let name = build.name.clone();
        let task = tasks::start_checks(build, reports, scratch, Self::wake(ctx));
        self.outcome = None;
        self.running = Some(Running::Check {
            build: name,
            task,
            rows: Vec::new(),
            lines: VecDeque::new(),
        });
    }

    fn build_out(&self) -> Option<PathBuf> {
        Some(
            self.config
                .builds_dir
                .as_ref()?
                .join(self.config.build_name()),
        )
    }

    /// The finished build the Build page names, which an engine-only
    /// rebuild may update.
    fn engine_target(&self) -> Option<&Build> {
        let out = self.build_out()?;
        self.builds.iter().find(|b| b.path == out && b.finished)
    }

    /// Compiles the engine from the source tree into the finished build the
    /// page names (`--only engine`): a minute or two instead of a whole
    /// build, for trying engine changes. The game data stays as it is.
    fn rebuild_engine(&mut self, ctx: &egui::Context) {
        let (Some(source), Some(data), Some(build)) = (
            self.config.source_dir.clone(),
            self.config.data_dir.clone(),
            self.engine_target().cloned(),
        ) else {
            self.notice = Some((
                Tone::Warn,
                "An engine-only rebuild updates a finished build: name one under Build name."
                    .into(),
            ));
            return;
        };
        let log = self.log_dir().join(format!(
            "engine-{}.log",
            crate::saves::utc_stamp(SystemTime::now())
        ));
        let python = self.config.python();
        self.stop_certify();
        self.rest.stop();
        let req = tasks::BuildRequest {
            python: &python,
            source: &source,
            data: &data,
            out: &build.real,
            jobs: self.config.jobs(),
            temp: self.config.temp_dir.as_deref(),
            phase: tasks::Phase::Engine,
            set: build.set,
            hold_catalog: false,
        };
        let task = tasks::start_build(&req, log, Self::wake(ctx));
        self.outcome = None;
        self.running = Some(Running::Build {
            task,
            out: build.path,
            progress: BuildProgress::default(),
            lines: VecDeque::new(),
            started: Instant::now(),
        });
    }

    fn build(&mut self, ctx: &egui::Context) {
        let (Some(source), Some(data), Some(out)) = (
            self.config.source_dir.clone(),
            self.config.data_dir.clone(),
            self.build_out(),
        ) else {
            self.notice = Some((
                Tone::Warn,
                "Choose the source tree, the FINAL FANTASY XI folder and the builds folder first."
                    .into(),
            ));
            return;
        };
        let log = self.log_dir().join(format!(
            "build-{}.log",
            crate::saves::utc_stamp(SystemTime::now())
        ));
        // The first build is the start towns (`rest.rs`); the rest of the
        // world follows in the background.
        let set = rest::first_set(&self.builds, &out);
        let python = self.config.python();
        if let Some(problem) =
            tasks::build_folder_problem(&out, set, tasks::free_bytes(&python, &out))
        {
            self.notice = Some((Tone::Warn, problem));
            return;
        }
        // One builder per build folder: background certification and the
        // rest of the world stop (they start again, and resume, once nothing
        // else is building).
        self.stop_certify();
        self.rest.stop();
        let req = tasks::BuildRequest {
            python: &python,
            source: &source,
            data: &data,
            out: &out,
            jobs: self.config.jobs(),
            temp: self.config.temp_dir.as_deref(),
            phase: tasks::Phase::Playable,
            set,
            hold_catalog: false,
        };
        let task = tasks::start_build(&req, log, Self::wake(ctx));
        self.outcome = None;
        self.running = Some(Running::Build {
            task,
            out,
            progress: BuildProgress::default(),
            lines: VecDeque::new(),
            started: Instant::now(),
        });
    }

    /// Takes in what the running programs reported.
    fn poll(&mut self) {
        if let Some(GameState::Running(game, _)) = &self.game {
            if let Ok(code) = game.rx.try_recv() {
                let ended = GameState::Ended {
                    build: game.build.clone(),
                    code,
                    log: game.log.clone(),
                };
                self.game = Some(ended);
                self.characters = Some(self.saves().characters());
            }
        }
        let mut finished = None;
        match &mut self.running {
            Some(Running::Check {
                build,
                task,
                rows,
                lines,
            }) => {
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => {
                            if let Some(row) = rows.last_mut().filter(|r| r.exit.is_none()) {
                                row.counts.line(&l);
                            }
                            push(lines, l);
                        }
                        Msg::CheckStart(name, expected) => rows.push(CheckRow {
                            name,
                            counts: Counts::default(),
                            expected,
                            exit: None,
                            report: None,
                        }),
                        Msg::CheckDone(name, counts, code, report) => {
                            if let Some(row) = rows.iter_mut().find(|r| r.name == name) {
                                row.counts = counts;
                                row.exit = Some(code);
                                row.report = Some(report);
                            }
                        }
                        Msg::Exit(_) | Msg::Error(_) => {
                            let error = match msg {
                                Msg::Error(e) => Some(e),
                                _ => None,
                            };
                            finished = Some(Outcome::Checked {
                                build: build.clone(),
                                rows: rows.clone(),
                                reports: task.log.clone(),
                                cancelled: task.cancelled(),
                                error,
                            });
                        }
                    }
                }
            }
            Some(Running::Build {
                task,
                out,
                progress,
                lines,
                ..
            }) => {
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => {
                            progress.line(&l);
                            if !l.starts_with(crate::progress::JSON_PREFIX) {
                                push(lines, l);
                            }
                        }
                        Msg::Exit(code) => {
                            finished = Some(Outcome::Built {
                                out: out.clone(),
                                ok: code == Some(0),
                                cancelled: task.cancelled(),
                                progress: progress.clone(),
                                log: task.log.clone(),
                                // A build that stopped before any step
                                // failed (the builder refused the folders,
                                // or a program is missing) says why in its
                                // last line.
                                error: (code != Some(0)
                                    && !task.cancelled()
                                    && progress.failed.is_empty())
                                .then(|| lines.iter().rev().find(|l| !l.trim().is_empty()).cloned())
                                .flatten(),
                            })
                        }
                        Msg::Error(e) => {
                            finished = Some(Outcome::Built {
                                out: out.clone(),
                                ok: false,
                                cancelled: task.cancelled(),
                                progress: progress.clone(),
                                log: task.log.clone(),
                                error: Some(e),
                            })
                        }
                        _ => {}
                    }
                }
            }
            None => {}
        }
        if let Some(outcome) = finished {
            self.running = None;
            self.reveal_results = matches!(outcome, Outcome::Checked { .. });
            self.outcome = Some(outcome);
            self.refresh();
        }
    }

    // ------------------------------------------------------------------
    // Background certification (`certify.rs`)

    fn stop_certify(&mut self) {
        if let Certify::Running { task, .. } = &self.certify {
            task.cancel();
        }
        self.certify = Certify::Idle;
    }

    /// Whether `name` may be deleted now: not the current build, nothing
    /// running in the foreground, no game, no client update, and no
    /// background work on that build.
    fn may_delete(&self, name: &str) -> bool {
        self.current().map(|b| b.name.as_str()) != Some(name)
            && self.running.is_none()
            && !self.game_running()
            && !self.update_busy()
            && self.deleting.is_none()
            && self.chosen.as_deref() != Some(name)
            && self.certify.build() != Some(name)
            && self.rest.build() != Some(name)
    }

    /// Deletes the build `name` (confirmed on the Builds page), in the
    /// background: a whole game is tens of gigabytes.
    fn delete_build(&mut self, ctx: &egui::Context, name: &str) {
        if !self.may_delete(name) {
            return;
        }
        let (Some(build), Some(dir)) = (
            self.builds.iter().find(|b| b.name == name),
            self.config.builds_dir.as_ref(),
        ) else {
            return;
        };
        let mut kept = vec![
            ("your saves folder", self.saves().dir),
            ("the logs folder", self.log_dir()),
            ("the settings file", self.config_path.clone()),
        ];
        for (what, path) in [
            ("the source tree", &self.config.source_dir),
            ("your FINAL FANTASY XI folder", &self.config.data_dir),
            ("the temporary folder", &self.config.temp_dir),
        ] {
            kept.extend(path.clone().map(|p| (what, p)));
        }
        match builds::removal(build, dir, &kept) {
            Ok(removal) => {
                let (tx, rx) = std::sync::mpsc::channel();
                let wake = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(builds::remove(&removal));
                    wake.request_repaint();
                });
                self.deleting = Some((name.to_string(), rx));
            }
            Err(e) => self.notice = Some((Tone::Bad, format!("{name} was not deleted: {e}."))),
        }
    }

    fn poll_delete(&mut self) {
        let Some((name, rx)) = &self.deleting else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("the removal stopped".into()),
        };
        let name = name.clone();
        self.deleting = None;
        self.refresh();
        self.notice = Some(match result {
            Ok(()) => (
                Tone::Good,
                format!("{name} was deleted. Your saves were not touched."),
            ),
            Err(e) => (
                Tone::Bad,
                format!("{name} could not be deleted whole ({e}); what is left of it is still in the builds folder."),
            ),
        });
    }

    /// Takes in what background certification reported, and starts it when
    /// the current build needs it and nothing else is building.
    fn poll_certify(&mut self, ctx: &egui::Context) {
        let mut ended = None;
        if let Certify::Running {
            build, task, last, ..
        } = &mut self.certify
        {
            while let Ok(msg) = task.rx.try_recv() {
                match msg {
                    Msg::Line(l) => {
                        if !l.starts_with(crate::progress::JSON_PREFIX) && !l.trim().is_empty() {
                            *last = Some(l);
                        }
                    }
                    Msg::Exit(code) => {
                        ended = Some((build.clone(), code == Some(0), task.log.clone(), None))
                    }
                    Msg::Error(e) => {
                        ended = Some((build.clone(), false, task.log.clone(), Some(e)))
                    }
                    _ => {}
                }
            }
        }
        if let Some((build, ok, log, error)) = ended {
            self.refresh();
            // A run that ended well but left the build pending is not started
            // again and again: it counts as failed until the next launch.
            let ok = ok
                && !self
                    .builds
                    .iter()
                    .any(|b| b.name == build && b.certification_pending);
            self.certify = if ok {
                Certify::Idle
            } else {
                Certify::Failed {
                    build: build.clone(),
                    log,
                }
            };
            self.notice = Some(if ok {
                (
                    Tone::Good,
                    format!("The cutscenes of {build} are checked: the checked versions play from the next start of the game."),
                )
            } else {
                (
                    Tone::Warn,
                    format!(
                        "Checking the cutscenes of {build} did not finish{}; they keep playing as they are. It is tried again the next time the launcher starts.",
                        error.map(|e| format!(" ({e})")).unwrap_or_default()
                    ),
                )
            });
        }
        let busy = self.foreground_busy() || self.rest.active();
        let configured = self.builder_configured();
        if certify::due(
            &self.certify,
            self.current(),
            busy,
            configured,
            self.rest_wanted,
        ) {
            self.start_certify(ctx);
        }
    }

    /// The launcher is building or checking in the foreground, or rebuilding
    /// for a client update.
    fn foreground_busy(&self) -> bool {
        self.first_run
            || self.running.is_some()
            || matches!(
                self.update,
                Update::Building { .. } | Update::Checking { .. }
            )
    }

    /// The source tree and the install are known.
    fn builder_configured(&self) -> bool {
        self.config
            .source_dir
            .as_ref()
            .is_some_and(|s| s.join("scripts").join("build-game.py").is_file())
            && self.config.data_dir.is_some()
    }

    fn start_certify(&mut self, ctx: &egui::Context) {
        let (Some(build), Some(source), Some(data)) = (
            self.current().cloned(),
            self.config.source_dir.clone(),
            self.config.data_dir.clone(),
        ) else {
            return;
        };
        let log = self.log_dir().join(format!(
            "certify-{}.log",
            crate::saves::utc_stamp(SystemTime::now())
        ));
        let python = self.config.python();
        let req = tasks::BuildRequest {
            python: &python,
            source: &source,
            data: &data,
            out: &build.real,
            jobs: self.config.jobs(),
            temp: self.config.temp_dir.as_deref(),
            phase: tasks::Phase::Certify,
            set: build.set,
            hold_catalog: false,
        };
        self.certify = Certify::Running {
            build: build.name,
            task: tasks::start_build(&req, log, Self::wake(ctx)),
            last: None,
            started: Instant::now(),
        };
    }

    /// The current build's pending certification, in plain words.
    fn certify_view(&mut self, ui: &mut egui::Ui) {
        let Some(build) = self.current().filter(|b| b.certification_pending).cloned() else {
            return;
        };
        let mine = self.certify.build() == Some(build.name.as_str());
        let waiting = self.running.is_some()
            || matches!(
                self.update,
                Update::Building { .. } | Update::Checking { .. }
            );
        let mut action = None;
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::subtitle(ui, "Cutscenes");
            ui.add(egui::Label::new(certify::PENDING).wrap());
            match &self.certify {
                Certify::Running { started, last, .. } if mine => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        let e = started.elapsed().as_secs();
                        ui.label(format!("Checking in the background · {}:{:02}", e / 60, e % 60));
                    });
                    if let Some(l) = last {
                        theme::muted(ui, elide(l, 140));
                    }
                    if theme::button(ui, "Pause")
                        .on_hover_text("It resumes the next time the launcher starts, or with Resume; scenes already checked are kept")
                        .clicked()
                    {
                        action = Some(false);
                    }
                }
                Certify::Paused { .. } if mine => {
                    theme::muted(ui, "Paused. It resumes the next time the launcher starts.");
                    if theme::button(ui, "Resume").clicked() {
                        action = Some(true);
                    }
                }
                Certify::Failed { log, .. } if mine => {
                    ui.label(RichText::new("The check did not finish; it is tried again the next time the launcher starts.").color(theme::WARN));
                    path_label(ui, log);
                }
                _ if build.set == Set::Starter && self.rest_wanted => {
                    theme::muted(ui, "They are checked once the rest of the world is built.");
                }
                _ if waiting => {
                    theme::muted(ui, "It continues when the launcher has finished what it is doing.");
                }
                _ => {
                    theme::muted(ui, "To check them, choose the source tree and the FINAL FANTASY XI folder on the Build / update page.");
                }
            }
        });
        match action {
            Some(false) => {
                if let Certify::Running { task, build, .. } = &self.certify {
                    task.cancel();
                    self.certify = Certify::Paused {
                        build: build.clone(),
                    };
                }
            }
            Some(true) => self.certify = Certify::Idle,
            None => {}
        }
    }

    // ------------------------------------------------------------------
    // The rest of the world over a starter build (`rest.rs`)

    /// Takes in what the rest of the world reported, lowers it while a game
    /// runs, puts the held catalog in place once no game runs, and starts it
    /// when the current build is a starter build.
    fn poll_rest(&mut self, ctx: &egui::Context) {
        let game_running = self.game_running();
        self.rest.lower(game_running);
        match self.rest.poll() {
            Some(rest::Ended::Baked { .. }) if game_running => {
                self.notice = Some((Tone::Good, rest::READY_RESTART.into()));
            }
            Some(rest::Ended::Baked { .. }) => {}
            Some(rest::Ended::Finished { build }) => {
                self.refresh();
                let still_starter = self
                    .builds
                    .iter()
                    .any(|b| b.name == build && b.set == Set::Starter);
                if still_starter {
                    // Ended well but left the starter's record: not started
                    // again and again; it counts as failed until the next launch.
                    self.rest = Rest::Failed {
                        build: build.clone(),
                        log: self.log_dir(),
                    };
                    self.notice = Some((
                        Tone::Warn,
                        format!("Building the rest of the world for {build} ended, but the build still holds only the start towns; it is tried again the next time the launcher starts."),
                    ));
                } else {
                    self.notice = Some((
                        Tone::Good,
                        format!("The whole world of {build} is built and checked: Play travels everywhere. Your saves are backed up before the first game on it."),
                    ));
                }
            }
            Some(rest::Ended::Failed { build, error, .. }) => {
                self.refresh();
                self.notice = Some((
                    Tone::Warn,
                    format!(
                        "Building the rest of the world for {build} did not finish{}; the start towns stay playable. It is tried again the next time the launcher starts.",
                        error.map(|e| format!(" ({e})")).unwrap_or_default()
                    ),
                ));
            }
            None => {}
        }
        let busy = self.foreground_busy() || matches!(self.certify, Certify::Running { .. });
        if busy || !self.builder_configured() {
            return;
        }
        if let Some(name) = rest::finish_due(&self.rest, game_running).map(String::from) {
            match self.builds.iter().find(|b| b.name == name).cloned() {
                Some(build) => self.start_rest(ctx, build, Stage::Finish),
                None => self.rest = Rest::Idle,
            }
            return;
        }
        if rest::due(&self.rest, self.current(), busy, true, self.rest_wanted) {
            if let Some(build) = self.current().cloned() {
                self.start_rest(ctx, build, Stage::Bake);
            }
        }
    }

    fn start_rest(&mut self, ctx: &egui::Context, build: Build, stage: Stage) {
        let (Some(source), Some(data)) =
            (self.config.source_dir.clone(), self.config.data_dir.clone())
        else {
            return;
        };
        if self.certify.build() == Some(build.name.as_str()) {
            self.stop_certify();
        }
        let spec = rest::spec(stage, self.game_running(), self.config.jobs());
        let log = self.log_dir().join(format!(
            "rest-of-world-{}.log",
            crate::saves::utc_stamp(SystemTime::now())
        ));
        let python = self.config.python();
        let req = tasks::BuildRequest {
            python: &python,
            source: &source,
            data: &data,
            out: &build.real,
            jobs: spec.jobs,
            temp: self.config.temp_dir.as_deref(),
            phase: spec.phase,
            set: spec.set,
            hold_catalog: spec.hold_catalog,
        };
        let task = tasks::start_build(&req, log, Self::wake(ctx));
        self.rest = Rest::Running(rest::Run::new(build.name, stage, task, spec.jobs));
    }

    /// The rest of the world over the current starter build, in plain words.
    fn rest_view(&mut self, ui: &mut egui::Ui) {
        let Some(build) = self.current().cloned() else {
            return;
        };
        let mine = self.rest.build() == Some(build.name.as_str());
        if build.set != Set::Starter && !mine {
            return;
        }
        #[derive(Clone, Copy)]
        enum Action {
            Pause,
            Resume,
            Want,
        }
        let mut action = None;
        let areas = rest::areas(&self.rest, &build);
        let areas_line = areas.map(|(n, m)| format!("Rest of the world: {n} of {m} areas"));
        let waiting = self.foreground_busy() || matches!(self.certify, Certify::Running { .. });
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::subtitle(ui, "Rest of the world");
            match &self.rest {
                Rest::Running(run) if mine && run.stage == Stage::Bake => {
                    let fraction = areas.map(|(n, m)| n as f32 / m.max(1) as f32);
                    theme::progress(ui, fraction, areas_line.as_deref().unwrap_or("Rest of the world: preparing…"));
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        let e = run.started.elapsed().as_secs();
                        let mut text = format!("Building in the background · {}:{:02}", e / 60, e % 60);
                        if run.jobs == 1 {
                            text.push_str(" · one step at a time while the game runs");
                        }
                        ui.label(text);
                    });
                    ui.add(egui::Label::new("Play now: the start towns are ready. An area still being built says so when you travel there; it opens after the build finishes and you restart the game.").wrap());
                    if let Some(l) = &run.last {
                        theme::muted(ui, elide(l, 140));
                    }
                    if theme::button(ui, "Pause")
                        .on_hover_text("It resumes the next time the launcher starts, or with Resume; areas already built are kept")
                        .clicked()
                    {
                        action = Some(Action::Pause);
                    }
                }
                Rest::Running(run) | Rest::Stopping { run, .. } if mine && run.stage == Stage::Finish => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        let text = match &run.progress.checking {
                            Some(check) => format!("Checking the whole world: {check}"),
                            None => "Putting the new areas in place…".to_string(),
                        };
                        ui.label(text);
                    });
                    theme::muted(ui, "Play waits until this is done.");
                }
                Rest::Stopping { then: rest::Then::Restart, .. } if mine => {
                    theme::muted(ui, "Starting again with one step at a time while the game runs…");
                }
                Rest::Stopping { .. } if mine => {
                    theme::muted(ui, "Pausing…");
                }
                Rest::Held { .. } if mine => {
                    ui.label(RichText::new(rest::READY_RESTART).color(theme::GOOD));
                    theme::muted(ui, "When you close the game, the launcher puts the new areas in place and checks them; Play waits until that is done.");
                }
                Rest::Paused { .. } if mine => {
                    if let Some(l) = &areas_line {
                        ui.label(l);
                    }
                    theme::muted(ui, "Paused. It resumes the next time the launcher starts.");
                    if theme::button(ui, "Resume").clicked() {
                        action = Some(Action::Resume);
                    }
                }
                Rest::Failed { log, .. } if mine => {
                    ui.label(RichText::new("Building the rest of the world did not finish; the start towns stay playable. It is tried again the next time the launcher starts.").color(theme::WARN));
                    path_label(ui, log);
                }
                _ if !self.rest_wanted => {
                    if let Some(l) = &areas_line {
                        ui.label(l);
                    }
                    theme::muted(ui, "This build holds the start towns and the areas around them. The rest of the world is built in the background when you ask for it.");
                    if theme::button(ui, "Build the rest of the world").clicked() {
                        action = Some(Action::Want);
                    }
                }
                _ if waiting => {
                    if let Some(l) = &areas_line {
                        ui.label(l);
                    }
                    theme::muted(ui, "It continues when the launcher has finished what it is doing.");
                }
                _ => {
                    if let Some(l) = &areas_line {
                        ui.label(l);
                    }
                    theme::muted(ui, "To build it, choose the source tree and the FINAL FANTASY XI folder on the Build / update page.");
                }
            }
        });
        match action {
            Some(Action::Pause) => self.rest.pause(),
            Some(Action::Resume) => self.rest.resume(),
            Some(Action::Want) => {
                self.rest_wanted = true;
                if self.certify.build() == Some(build.name.as_str()) {
                    self.stop_certify();
                }
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------
    // Drawing

    fn background(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let painter = ui.painter().clone();
        // The current build's own title art, loaded once per build.
        let want = self.current().and_then(Build::title_art);
        if self.art.as_ref().map(|a| &a.0) != want.as_ref() {
            self.art = want.map(|path| {
                let tex = crate::title_art::read(&path).ok().map(|rgba| {
                    ui.ctx().load_texture(
                        "title-art",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [crate::title_art::WIDTH, crate::title_art::SHOWN],
                            &rgba,
                        ),
                        egui::TextureOptions::LINEAR,
                    )
                });
                (path, tex)
            });
        }
        let art = self.art.as_ref().and_then(|a| a.1.as_ref());
        theme::gradient_v(
            &painter,
            rect,
            Color32::from_rgb(14, 28, 58),
            Color32::from_rgb(4, 6, 14),
        );
        if let Some(tex) = art {
            // Across the window's top, keeping the picture's shape (it is
            // the title art above the game's logo, fading at its foot into
            // the gradient).
            let img = vec2(
                crate::title_art::WIDTH as f32,
                crate::title_art::SHOWN as f32,
            );
            let scale = (rect.width() / img.x).max(rect.height() * 0.62 / img.y);
            let size = img * scale;
            let r =
                Rect::from_min_size(Pos2::new(rect.center().x - size.x / 2.0, rect.top()), size);
            painter.image(
                tex.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_gray(185),
            );
            // Dimmed, most on the left where the panels are.
            theme::gradient_v(
                &painter,
                rect,
                Color32::from_rgba_unmultiplied(4, 8, 18, 90),
                Color32::from_rgba_unmultiplied(4, 6, 14, 185),
            );
        } else {
            // A soft crystal glow on the plain gradient.
            theme::glow(
                &painter,
                Pos2::new(rect.right() - 280.0, rect.top() + 170.0),
                420.0,
                Color32::from_rgba_unmultiplied(90, 150, 255, 46),
            );
            theme::glow(
                &painter,
                Pos2::new(rect.left() + 200.0, rect.bottom() + 40.0),
                520.0,
                Color32::from_rgba_unmultiplied(226, 188, 110, 18),
            );
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 96.0), egui::Sense::hover());
        let logo_w = rect.width() - 8.0;
        let logo_h = logo_w * crate::logo::HEIGHT as f32 / crate::logo::WIDTH as f32;
        ui.painter().image(
            self.logo.id(),
            Rect::from_center_size(rect.center(), vec2(logo_w, logo_h)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        ui.add_space(12.0);
        let busy = self.running.is_some();
        for (screen, label, hint) in [
            (Screen::Play, "Play", "Start or check the game"),
            (
                Screen::Build,
                "Build / update",
                "Make the game from your install",
            ),
            (Screen::Builds, "Builds", "Choose the build to play"),
            (Screen::Saves, "Saves", "Characters and backups"),
            (Screen::Settings, "Settings", "Folders and options"),
        ] {
            if theme::nav_item(ui, label, hint, self.screen == screen).clicked() {
                self.screen = screen;
                self.draft = self.config.clone();
                if !busy {
                    self.refresh();
                }
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            theme::muted(ui, format!("Launcher {}", env!("CARGO_PKG_VERSION")));
            if let Some(b) = self.current() {
                ui.label(RichText::new(&b.name).color(theme::GOLD_LIGHT).strong());
                theme::muted(ui, "Current build");
            }
        });
    }

    fn notice(&mut self, ui: &mut egui::Ui) {
        let Some((tone, text)) = self.notice.clone() else {
            return;
        };
        let color = match tone {
            Tone::Good => theme::GOOD,
            Tone::Warn => theme::WARN,
            Tone::Bad => theme::BAD,
        };
        egui::Frame::new()
            .fill(color.gamma_multiply(0.12))
            .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.6)))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new(&text).color(color)).wrap());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("\u{00D7}")
                            .on_hover_text("Dismiss")
                            .clicked()
                        {
                            self.notice = None;
                        }
                    });
                });
            });
        ui.add_space(8.0);
    }

    fn source_status(&self, build: &Build) -> Option<(Tone, String)> {
        let head = self.head.as_deref()?;
        let built = build.source_commit.as_deref()?;
        Some(if built == head {
            if build.source_clean == Some(false) {
                (
                    Tone::Warn,
                    format!("Built from {} with uncommitted changes.", short(built)),
                )
            } else {
                (
                    Tone::Good,
                    format!("Up to date with the source ({}).", short(head)),
                )
            }
        } else {
            (
                Tone::Warn,
                format!(
                    "The source changed since this build ({} \u{2192} {}). Build / update brings it up to date.",
                    short(built),
                    short(head)
                ),
            )
        })
    }

    fn screen_play(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // The logo, large, over the art (smaller while check results show).
        let showing_checks = matches!(self.running, Some(Running::Check { .. }))
            || matches!(self.outcome, Some(Outcome::Checked { .. }));
        let w = ui
            .available_width()
            .min(if showing_checks { 400.0 } else { 560.0 });
        let h = w * crate::logo::HEIGHT as f32 / crate::logo::WIDTH as f32;
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(w, h))));
        });
        ui.add_space(14.0);
        self.notice(ui);
        let current = self.current().cloned();
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(build) = current else {
                theme::subtitle(ui, "No game built yet");
                theme::muted(
                    ui,
                    "Build the game from your FINAL FANTASY XI install (Build / update), or choose the folder that holds your builds in Settings.",
                );
                ui.add_space(8.0);
                if theme::big_button(ui, "Build the game", None, vec2(220.0, 46.0), ButtonStyle::Primary, self.running.is_none()).clicked() {
                    self.screen = Screen::Build;
                }
                return;
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    theme::muted(ui, "CURRENT BUILD");
                    ui.label(RichText::new(&build.name).font(theme::heading(26.0)).color(theme::GOLD_LIGHT));
                    ui.horizontal(|ui| {
                        theme::pill(ui, build.kind_label(), theme::CRYSTAL);
                        if !build.finished {
                            theme::pill(ui, "partial build", theme::WARN);
                        } else if build.set == Set::Starter {
                            theme::pill(ui, "start towns", theme::CRYSTAL);
                        } else if build.certification_pending {
                            theme::pill(ui, "cutscenes being checked", theme::CRYSTAL);
                        }
                    });
                    if let Some((tone, text)) = self.source_status(&build) {
                        ui.label(RichText::new(text).color(tone_color(tone)));
                    }
                    if let Err(e) = build.runnable() {
                        ui.label(RichText::new(e).color(theme::BAD));
                    }
                });
            });
            ui.add_space(16.0);
            let idle = self.running.is_none();
            let game_running = matches!(self.game, Some(GameState::Running(..)));
            let can_run = build.runnable().is_ok();
            let rest_blocks = self.rest.blocks_play() || self.moving_saves();
            ui.horizontal(|ui| {
                let label = if game_running { "Playing…" } else { "Play" };
                if theme::big_button(
                    ui,
                    label,
                    Some("Start the game"),
                    vec2(240.0, 72.0),
                    ButtonStyle::Primary,
                    idle && !game_running && can_run && !rest_blocks,
                )
                .clicked()
                {
                    self.play(ctx);
                }
                ui.add_space(8.0);
                if theme::big_button(
                    ui,
                    "Check",
                    Some("Verify this build (a few minutes)"),
                    vec2(240.0, 72.0),
                    ButtonStyle::Secondary,
                    // Not while the catalog is being put in place or the
                    // saves are being moved: the check would read them
                    // half done.
                    idle && can_run && !rest_blocks,
                )
                .clicked()
                {
                    self.check(ctx);
                }
            });
            let saves = self.saves();
            ui.add_space(6.0);
            let who = match &self.characters {
                Some(Characters::Names(n)) if !n.is_empty() => n.join(", "),
                _ => "no characters yet".to_string(),
            };
            theme::muted(ui, format!("Saves: {} ({who})", saves.dir.display()));
            if saves.needs_backup(&build.play_identity()) && !game_running {
                ui.add_space(6.0);
                let last = saves.last_build();
                let text = match last.as_deref() {
                    Some(l) if l == format!("{}{}", build.play_identity(), builds::STARTER_SUFFIX) => {
                        "Your saves were last played with the start towns only; Play backs them up first, before the first game on the whole world.".to_string()
                    }
                    _ => format!(
                        "Your saves were last played with {}; Play backs them up first.",
                        last.unwrap_or_else(|| "another build".into())
                    ),
                };
                theme::muted(ui, text);
            }
            if rest_blocks {
                ui.add_space(6.0);
                theme::muted(ui, "Play waits while the rest of the world is put in place (see below).");
            }
            self.game_status(ui);
        });
        self.update_view(ui, ctx);
        self.rest_view(ui);
        self.certify_view(ui);
        self.compat_view(ui);
        ui.add_space(12.0);
        self.check_view(ui);
    }

    /// The client-update panel; nothing when the install matches the build.
    fn update_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut action = None;
        if matches!(
            self.update,
            Update::Idle
                | Update::Measuring(_)
                | Update::Known(InstallState::Same | InstallState::Unknown(_))
        ) || self.chosen.is_some()
        {
            // A switch chosen on the Builds page shows there.
            return;
        }
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::subtitle(ui, "Client update");
            match &self.update {
                Update::Known(InstallState::Changed { .. }) => {
                    ui.label("Your FINAL FANTASY XI install changed since this build was made (a client update). Keep playing on the current build; a build made from the updated install can be made beside it.");
                    let ready = self.config.source_dir.as_ref().is_some_and(|s| s.join("scripts").join("build-game.py").is_file());
                    if !ready {
                        theme::muted(ui, "To rebuild, choose the source tree on the Build / update page.");
                    }
                    if theme::big_button(ui, "Rebuild for the update", None, vec2(230.0, 38.0), ButtonStyle::Primary, ready && self.running.is_none()).clicked() {
                        action = Some(true);
                    }
                }
                Update::Building { progress, last, started, .. } => {
                    ui.label("Your FINAL FANTASY XI install changed (a client update). A new build is being made from it in the background; keep playing on the current build meanwhile.");
                    let e = started.elapsed().as_secs();
                    let text = format!("{} of {} steps · {}:{:02}", progress.finished_steps, progress.total.map_or("?".into(), |t| t.to_string()), e / 60, e % 60);
                    theme::progress(ui, progress.fraction(), &text);
                    if let Some(l) = last {
                        theme::muted(ui, elide(l, 140));
                    }
                    if theme::button(ui, "Stop the rebuild").on_hover_text("It resumes the next time the launcher starts").clicked() {
                        action = Some(false);
                    }
                }
                Update::Checking { build, .. } => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        ui.label(format!("Checking {build}, the build made from the updated install…"));
                    });
                }
                Update::WaitingForGame { build } => {
                    ui.label(format!("{build} (made from the updated install) is built and checked. Your saves are checked against it when the game closes; then it becomes the current build if they all load."));
                }
                Update::CheckingSaves { build, .. } => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        ui.label(format!("Checking a copy of your saves against {build}…"));
                    });
                }
                Update::MovingSaves { build, .. } => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                        ui.label(format!("Moving your saves to {build}…"));
                    });
                }
                Update::Done { tone, text, details } => {
                    ui.add(egui::Label::new(RichText::new(text).color(tone_color(*tone))).wrap());
                    for d in details.iter().take(8) {
                        theme::muted(ui, elide(d, 160));
                    }
                }
                _ => {}
            }
        });
        match action {
            Some(true) => {
                if let Update::Known(state) = std::mem::replace(&mut self.update, Update::Idle) {
                    self.act_on_change(ctx, state, true);
                }
            }
            Some(false) => {
                if let Update::Building { task, .. } = &self.update {
                    task.cancel();
                }
            }
            None => {}
        }
    }

    /// The current build's gap report in plain words (`compat.rs`).
    fn compat_view(&mut self, ui: &mut egui::Ui) {
        let Some((_, Some(report))) = &self.compat else {
            return;
        };
        let summary = report.summary();
        let gaps = report.gaps();
        let mut toggle = false;
        let mut copy = None;
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::subtitle(ui, "What your install gave this build");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "Copy report")
                        .on_hover_text(
                            "Copies .build/compat.tsv to the clipboard; nothing is sent anywhere",
                        )
                        .clicked()
                    {
                        copy = Some(report.text.clone());
                    }
                    if !gaps.is_empty() {
                        let label = if self.compat_details {
                            "Hide details"
                        } else {
                            "Details"
                        };
                        if theme::button(ui, label).clicked() {
                            toggle = true;
                        }
                    }
                });
            });
            for line in &summary {
                ui.add(egui::Label::new(line).wrap());
            }
            if self.compat_details {
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for r in &gaps {
                            ui.label(
                                RichText::new(format!(
                                    "{} {} {}: {}",
                                    r.feature,
                                    r.key,
                                    r.status,
                                    elide(&r.detail, 140)
                                ))
                                .monospace()
                                .size(12.5)
                                .color(theme::MUTED),
                            );
                        }
                    });
                path_label(ui, &report.path);
            }
        });
        if toggle {
            self.compat_details = !self.compat_details;
        }
        if let Some(text) = copy {
            ui.ctx().copy_text(text);
            self.notice = Some((Tone::Good, "The report is on the clipboard.".into()));
        }
    }

    fn game_status(&mut self, ui: &mut egui::Ui) {
        let mut stop = false;
        match &self.game {
            Some(GameState::Running(game, since)) => {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                    let secs = since.elapsed().as_secs();
                    ui.label(
                        RichText::new(format!(
                            "{} is running ({}:{:02})",
                            game.build,
                            secs / 60,
                            secs % 60
                        ))
                        .color(theme::CRYSTAL),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, "Stop the game")
                            .on_hover_text("Ends the game at once, without saving")
                            .clicked()
                        {
                            stop = true;
                        }
                    });
                });
                theme::muted(ui, "Its output goes to:");
                path_label(ui, &game.log);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(500));
            }
            Some(GameState::Ended { build, code, log }) => {
                ui.add_space(10.0);
                if *code == Some(0) {
                    ui.label(RichText::new(format!("{build} closed normally.")).color(theme::GOOD));
                } else {
                    let code = code.map_or("a signal".to_string(), |c| format!("code {c}"));
                    ui.label(
                        RichText::new(format!("The game stopped with an error ({code})."))
                            .color(theme::BAD),
                    );
                    if let Some(why) = tasks::game_error(log) {
                        ui.label(RichText::new(why).strong().color(theme::BAD));
                    }
                    egui::Frame::new()
                        .fill(ui.visuals().extreme_bg_color)
                        .corner_radius(8)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let tail = tasks::game_tail(log, 6);
                            let short: Vec<String> = tail.lines().map(|l| elide(l, 150)).collect();
                            ui.add(
                                egui::Label::new(
                                    RichText::new(short.join("\n"))
                                        .monospace()
                                        .color(theme::MUTED),
                                )
                                .wrap(),
                            );
                        });
                    ui.horizontal(|ui| {
                        theme::muted(ui, "Last lines above; the full log is in the logs folder.");
                        if theme::button(ui, "Open logs").clicked() {
                            let _ = tasks::open_folder(log.parent().unwrap_or(Path::new(".")));
                        }
                    });
                }
            }
            None => {}
        }
        if stop {
            if let Some(GameState::Running(game, _)) = &self.game {
                tasks::kill_tree(game.pid);
            }
        }
    }

    fn check_view(&mut self, ui: &mut egui::Ui) {
        let (rows, title, running, lines) = match (&self.running, &self.outcome) {
            (
                Some(Running::Check {
                    build, rows, lines, ..
                }),
                _,
            ) => (
                rows.clone(),
                format!("Checking {build}…"),
                true,
                Some(lines.clone()),
            ),
            (_, Some(Outcome::Checked { build, rows, .. })) => {
                (rows.clone(), format!("Check of {build}"), false, None)
            }
            _ => return,
        };
        let mut cancel = false;
        let panel = theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::subtitle(ui, &title);
                if running {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::big_button(
                            ui,
                            "Cancel",
                            None,
                            vec2(100.0, 32.0),
                            ButtonStyle::Danger,
                            true,
                        )
                        .clicked()
                        {
                            cancel = true;
                        }
                    });
                }
            });
            let mut total = Counts::default();
            rows.iter().for_each(|r| total.add(r.counts));
            if let Some(Outcome::Checked {
                reports,
                cancelled,
                error,
                ..
            }) = &self.outcome
            {
                if !running {
                    ui.add_space(2.0);
                    let ok = !cancelled
                        && error.is_none()
                        && rows
                            .iter()
                            .all(|r| r.exit == Some(Some(0)) && r.counts.fail == 0);
                    let (color, head) = if *cancelled {
                        (theme::WARN, "Cancelled.".to_string())
                    } else if ok {
                        (theme::GOOD, "This build looks good.".to_string())
                    } else {
                        (theme::BAD, "This build has problems.".to_string())
                    };
                    ui.label(
                        RichText::new(format!("{head} In all: {}.", total.summary()))
                            .color(color)
                            .font(theme::heading(17.0)),
                    );
                    if let Some(e) = error {
                        ui.label(RichText::new(e).color(theme::BAD));
                    }
                    ui.horizontal(|ui| {
                        theme::muted(ui, "Reports:");
                        if theme::button(ui, "Open reports").clicked() {
                            let _ = tasks::open_folder(reports);
                        }
                    });
                    path_label(ui, reports);
                }
            }
            for row in &rows {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(110.0, 24.0), egui::Sense::hover());
                    ui.painter().text(
                        r.left_center(),
                        egui::Align2::LEFT_CENTER,
                        &row.name,
                        theme::heading(16.0),
                        theme::TEXT,
                    );
                    let text = row.counts.summary();
                    match row.exit {
                        None => {
                            let f = row.expected.map(|e| row.counts.total() as f32 / e as f32);
                            theme::progress(ui, f, &text);
                        }
                        Some(code) => {
                            let ok = code == Some(0) && row.counts.fail == 0;
                            let color = if ok { theme::GOOD } else { theme::BAD };
                            theme::status_icon(ui, ok);
                            ui.label(RichText::new(text).color(color));
                            if !ok {
                                ui.label(
                                    RichText::new(format!(
                                        "(exit {})",
                                        code.map_or("?".into(), |c| c.to_string())
                                    ))
                                    .color(theme::BAD),
                                );
                            }
                        }
                    }
                });
            }
            if let Some(lines) = lines {
                if let Some(last) = lines.back() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(elide(last, 140))
                            .monospace()
                            .color(theme::MUTED),
                    );
                }
            }
        });
        // A check that just ended scrolls its results into view once.
        if std::mem::take(&mut self.reveal_results) {
            ui.scroll_to_rect(panel.response.rect, Some(Align::Min));
        }
        if cancel {
            if let Some(Running::Check { task, .. }) = &self.running {
                task.cancel();
            }
        }
    }

    fn screen_build(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.notice(ui);
        // Not while the game runs: an update replaces the files it reads.
        let idle = self.running.is_none() && !self.game_running() && !self.update_busy();
        let mut check_update = false;
        // While building (and after), the progress comes first.
        let progress_first = matches!(self.running, Some(Running::Build { .. }))
            || matches!(self.outcome, Some(Outcome::Built { .. }));
        if progress_first {
            self.build_progress(ui);
            ui.add_space(12.0);
        }
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::muted(ui, "The builder bakes everything the game runs from out of your own FINAL FANTASY XI install. It needs Rust, Python 3 and ffmpeg, about 45 GB for the game and 15 GB of temporary space. Running it again resumes or updates: finished steps whose inputs did not change are kept.");
            ui.add_space(10.0);
            egui::Grid::new("build-form").num_columns(3).spacing([12.0, 10.0]).show(ui, |ui| {
                self.path_row(ui, "FINAL FANTASY XI folder", Field::Data, idle);
                self.path_row(ui, "Builds folder", Field::Builds, idle);
                ui.label("Build name");
                let mut name = self.config.build_name();
                ui.add_enabled_ui(idle, |ui| {
                    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(260.0)).changed()
                        && config::valid_build_name(&name)
                    {
                        self.config.build_name = Some(name.clone());
                        self.draft.build_name = Some(name);
                        self.save_config();
                    }
                });
                ui.label("");
                ui.end_row();
                self.path_row(ui, "Source tree", Field::Source, idle);
                ui.label("Steps at once");
                let mut jobs = self.config.jobs();
                ui.add_enabled_ui(idle, |ui| {
                    if ui.add(egui::Slider::new(&mut jobs, 1..=8)).on_hover_text("Each large step uses 3-5 GB of memory").changed() {
                        self.config.jobs = Some(jobs);
                        self.draft.jobs = Some(jobs);
                        self.save_config();
                    }
                });
                ui.label("");
                ui.end_row();
            });
            ui.add_space(6.0);
            if let Some(out) = self.build_out() {
                let existing = self.builds.iter().find(|b| b.path == out);
                let what = match existing {
                    Some(b) if b.finished && b.set == Set::Starter => "builds the rest of the world into it",
                    Some(b) if b.finished => "updates the existing build",
                    Some(_) => "resumes the unfinished build",
                    None if out.exists() => "continues in the existing folder",
                    None => "makes a new build",
                };
                theme::muted(ui, format!("Output: {} ({what})", out.display()));
                if rest::first_set(&self.builds, &out) == Set::Starter {
                    theme::muted(ui, "Your first build: the start towns and the areas around them first (about 15 GB), playable when they are done; then the rest of the world in the background, into the same folder.");
                }
                if let Some(b) = existing {
                    if let Some((tone, text)) = self.source_status(b) {
                        ui.label(RichText::new(text).color(tone_color(tone)));
                    }
                }
            }
            if let Some(head) = &self.head {
                theme::muted(ui, format!("Source at {}", short(head)));
            } else if self.config.source_dir.is_some() {
                ui.label(RichText::new("The source tree is not a git checkout (or git is missing); the launcher cannot tell whether builds are current.").color(theme::WARN));
            }
            ui.add_space(10.0);
            let ready = self.config.source_dir.as_ref().is_some_and(|s| s.join("scripts/build-game.py").is_file())
                && self.config.data_dir.as_ref().is_some_and(|d| d.is_dir())
                && self.config.builds_dir.is_some();
            ui.horizontal(|ui| {
                let label = match &self.outcome {
                    Some(Outcome::Built { ok: false, .. }) => "Resume build",
                    _ => "Build / update",
                };
                if theme::big_button(ui, label, None, vec2(220.0, 48.0), ButtonStyle::Primary, idle && ready).clicked() {
                    self.build(ctx);
                }
                let engine = ready && self.engine_target().is_some();
                if theme::big_button(ui, "Rebuild engine only", None, vec2(200.0, 48.0), ButtonStyle::Secondary, idle && engine)
                    .on_hover_text("Compile the engine from the source tree into this finished build, keeping its game data: a minute or two, for trying engine changes. The game must be closed.")
                    .clicked()
                {
                    self.rebuild_engine(ctx);
                }
                if !ready && idle {
                    theme::muted(ui, "Choose the three folders above (the source tree must hold scripts/build-game.py).");
                }
            });
            ui.add_space(6.0);
            if self.update_busy() {
                theme::muted(ui, "A rebuild for a client update is under way; the Play page shows it.");
            } else {
                let mut auto = self.config.auto_rebuild();
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut auto, "After a client update, rebuild on its own").on_hover_text("When the FINAL FANTASY XI install changes, make a new build beside the current one; the current build stays playable, and the new one becomes current only if your saves load in it").changed() {
                        self.config.auto_rebuild = Some(auto);
                        self.draft.auto_rebuild = Some(auto);
                        self.save_config();
                    }
                    if theme::button(ui, "Check for a client update").clicked() {
                        check_update = true;
                    }
                });
                let mut rest = self.config.complete_in_background();
                if ui.checkbox(&mut rest, "After a first build of the start towns, build the rest of the world in the background").on_hover_text("The start towns are playable first; the other areas are built into the same folder while you play, one step at a time while the game runs, and open when you restart the game").changed() {
                    self.config.complete_in_background = Some(rest);
                    self.draft.complete_in_background = Some(rest);
                    self.rest_wanted = rest;
                    if !rest {
                        self.rest.pause();
                    }
                    self.save_config();
                }
                if let Update::Known(InstallState::Unknown(why)) = &self.update {
                    theme::muted(ui, format!("Client updates: {why}."));
                } else if let Update::Known(InstallState::Same) = &self.update {
                    theme::muted(ui, "The current build was made from the install as it is now.");
                }
            }
        });
        if check_update {
            self.update = Update::Idle;
            self.measure_install(ctx);
        }
        if !progress_first {
            ui.add_space(12.0);
            self.build_progress(ui);
        }
    }

    fn build_progress(&mut self, ui: &mut egui::Ui) {
        let mut cancel = false;
        let (progress, lines, running, elapsed) = match (&self.running, &self.outcome) {
            (
                Some(Running::Build {
                    progress,
                    lines,
                    started,
                    ..
                }),
                _,
            ) => (progress.clone(), Some(lines), true, Some(started.elapsed())),
            (_, Some(Outcome::Built { progress, .. })) => (progress.clone(), None, false, None),
            _ => return,
        };
        let lines = lines.cloned();
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::subtitle(ui, if running { "Building…" } else { "Last build" });
                if running {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::big_button(ui, "Cancel", None, vec2(100.0, 32.0), ButtonStyle::Danger, true).clicked() {
                            cancel = true;
                        }
                    });
                }
            });
            let total = progress.total.map_or("?".to_string(), |t| t.to_string());
            let mut text = format!("{} of {} steps", progress.finished_steps, total);
            if progress.up_to_date > 0 {
                text.push_str(&format!(" ({} already up to date)", progress.up_to_date));
            }
            if let Some(e) = elapsed {
                text.push_str(&format!(" · {}:{:02}", e.as_secs() / 60, e.as_secs() % 60));
            }
            if let Some(check) = &progress.checking {
                text = format!("Checking the finished game: {check}");
            } else if running && progress.total.is_none() {
                text = "Preparing: building the tools and checking the install…".into();
            }
            theme::progress(ui, if progress.checking.is_some() { None } else { progress.fraction() }, &text);
            if !progress.running.is_empty() {
                theme::muted(ui, format!("Now: {}", progress.running.join(", ")));
            }
            for (step, error) in progress.failed.iter().take(6) {
                ui.horizontal(|ui| {
                    theme::status_icon(ui, false);
                    ui.label(RichText::new(format!("{step}: {error}")).color(theme::BAD));
                });
            }
            for (check, counts) in &progress.checks {
                ui.label(format!("{check}: {}", counts.summary()));
            }
            if let Some(Outcome::Built { out, ok, cancelled, log, error, .. }) = &self.outcome {
                if !running {
                    let (color, text) = if *cancelled {
                        (theme::WARN, "Cancelled. Build / update resumes where it stopped.".to_string())
                    } else if *ok {
                        (theme::GOOD, format!("Done: {} is ready to play.", out.display()))
                    } else {
                        (theme::BAD, "The build did not finish. Fix the cause shown in the log, then resume: finished steps are kept.".to_string())
                    };
                    ui.label(RichText::new(text).color(color).font(theme::heading(17.0)));
                    if let Some(e) = error {
                        ui.label(RichText::new(e).color(theme::BAD));
                    }
                    ui.horizontal(|ui| {
                        theme::muted(ui, "Log:");
                        if theme::button(ui, "Open logs").clicked() {
                            let _ = tasks::open_folder(log.parent().unwrap_or(Path::new(".")));
                        }
                    });
                    path_label(ui, log);
                }
            }
            if let Some(lines) = lines {
                ui.add_space(6.0);
                egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(8).inner_margin(10).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(220.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
                        for l in lines.iter() {
                            ui.label(RichText::new(l).monospace().size(12.5).color(theme::MUTED));
                        }
                    });
                });
            }
        });
        if cancel {
            if let Some(Running::Build { task, .. }) = &self.running {
                task.cancel();
            }
        }
    }

    fn screen_builds(&mut self, ui: &mut egui::Ui) {
        self.notice(ui);
        if let Some(name) = &self.chosen {
            let doing = match &self.update {
                Update::MovingSaves { .. } => format!("Moving your saves to {name}…"),
                Update::WaitingForGame { .. } => {
                    format!("Your saves are checked against {name} when the game closes.")
                }
                _ => format!(
                    "{name} was made from another FINAL FANTASY XI install: checking a copy of your saves against it…"
                ),
            };
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                ui.label(doing);
            });
            ui.add_space(6.0);
        }
        let current = self.current().map(|b| b.name.clone());
        let idle = self.running.is_none() && !self.game_running() && !self.update_busy();
        let mut choose = None;
        // Delete: asked on the card, confirmed there, then done.
        let mut ask = None;
        let mut delete = None;
        let mut cancel_delete = false;
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &self.config.builds_dir {
                Some(dir) => theme::muted(
                    ui,
                    format!(
                        "In {}. Every build plays from the same saves folder.",
                        dir.display()
                    ),
                ),
                None => theme::muted(ui, "Choose the builds folder in Settings."),
            };
            if let Some(link) = &self.link {
                theme::muted(
                    ui,
                    format!(
                        "Kept in step: the link {} ({}).",
                        link.link.display(),
                        link.build
                            .as_deref()
                            .map_or("points elsewhere".to_string(), |b| format!("now {b}"))
                    ),
                );
            }
            for e in &self.build_errors {
                ui.label(RichText::new(e).color(theme::WARN));
            }
            ui.add_space(8.0);
            if self.builds.is_empty() {
                theme::muted(ui, "No builds here yet.");
            }
            {
                {
                    for build in self.builds.iter().rev() {
                        let is_current = current.as_deref() == Some(build.name.as_str());
                        theme::card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let left = (ui.available_width() - 290.0).max(200.0);
                                ui.vertical(|ui| {
                                    ui.set_width(left);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&build.name)
                                                .font(theme::heading(19.0))
                                                .color(if is_current {
                                                    theme::GOLD_LIGHT
                                                } else {
                                                    theme::TEXT
                                                }),
                                        );
                                        if is_current {
                                            theme::pill(ui, "current", theme::GOLD);
                                        }
                                        theme::pill(ui, build.kind_label(), theme::CRYSTAL);
                                        if !build.finished {
                                            theme::pill(ui, "partial", theme::WARN);
                                        } else if build.certification_pending {
                                            theme::pill(
                                                ui,
                                                "cutscenes being checked",
                                                theme::CRYSTAL,
                                            );
                                        }
                                    });
                                    let mut facts = Vec::new();
                                    if let Some(v) = &build.version {
                                        facts.push(format!("version {v}"));
                                    }
                                    if let Some(c) = &build.source_commit {
                                        facts.push(format!("source {}", short(c)));
                                    }
                                    if let Ok(t) =
                                        std::fs::metadata(build.engine()).and_then(|m| m.modified())
                                    {
                                        facts.push(format!("engine of {}", readable_utc(t)));
                                    }
                                    if build.path != build.real {
                                        facts.push("linked from another folder".into());
                                    }
                                    theme::muted(ui, facts.join(" · "))
                                        .on_hover_text(build.real.display().to_string());
                                    if let Some((tone, text)) = self.source_status(build) {
                                        ui.label(
                                            RichText::new(text).color(tone_color(tone)).size(14.0),
                                        );
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !is_current
                                        && theme::big_button(
                                            ui,
                                            "Make current",
                                            None,
                                            vec2(130.0, 34.0),
                                            ButtonStyle::Primary,
                                            idle,
                                        )
                                        .clicked()
                                    {
                                        choose = Some(build.name.clone());
                                    }
                                    if theme::button(ui, "Open folder").clicked() {
                                        let _ = tasks::open_folder(&build.real);
                                    }
                                    let can = self.may_delete(&build.name);
                                    let why = if is_current {
                                        "The current build is not deleted: make another build current first"
                                    } else if can {
                                        "Remove this build's folder for good; saves are not touched"
                                    } else {
                                        "Not while a build, a check, the game or a deletion runs"
                                    };
                                    if ui
                                        .add_enabled(can, egui::Button::new("Delete"))
                                        .on_hover_text(why)
                                        .on_disabled_hover_text(why)
                                        .clicked()
                                    {
                                        ask = Some(build.name.clone());
                                    }
                                });
                            });
                            if self.deleting.as_ref().is_some_and(|(n, _)| *n == build.name) {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Spinner::new().color(theme::CRYSTAL));
                                    ui.label(format!("Deleting {}…", build.name));
                                });
                            } else if self.delete_ask.as_deref() == Some(build.name.as_str()) {
                                ui.add_space(4.0);
                                let what = if build.path != build.real {
                                    format!(
                                        "Delete {}? Only the link {} is removed; the folder it names stays.",
                                        build.name,
                                        build.path.display()
                                    )
                                } else {
                                    format!(
                                        "Delete {}? The whole folder {} is removed for good and cannot be brought back. Your saves are not in it and are not touched.",
                                        build.name,
                                        build.real.display()
                                    )
                                };
                                ui.add(egui::Label::new(RichText::new(what).color(theme::WARN)).wrap());
                                ui.horizontal(|ui| {
                                    if theme::big_button(
                                        ui,
                                        "Delete for good",
                                        None,
                                        vec2(150.0, 32.0),
                                        ButtonStyle::Danger,
                                        self.may_delete(&build.name),
                                    )
                                    .clicked()
                                    {
                                        delete = Some(build.name.clone());
                                    }
                                    if theme::button(ui, "Keep it").clicked() {
                                        cancel_delete = true;
                                    }
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
            }
        });
        if let Some(name) = choose {
            self.choose_build(ui.ctx(), &name);
        }
        if ask.is_some() {
            self.delete_ask = ask;
        }
        if cancel_delete {
            self.delete_ask = None;
        }
        if let Some(name) = delete {
            self.delete_ask = None;
            self.delete_build(ui.ctx(), &name);
        }
    }

    fn screen_saves(&mut self, ui: &mut egui::Ui) {
        self.notice(ui);
        let saves = self.saves();
        let mut backup = false;
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::subtitle(ui, "Saves folder");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "Open").clicked() {
                        let _ = tasks::open_folder(&saves.dir);
                    }
                });
            });
            path_label(ui, &saves.dir);
            theme::muted(ui, "Saves and settings for every build. Before the first Play of a build these saves were not last played with, the launcher copies the whole folder to a backup.");
            ui.add_space(6.0);
            match saves.last_build() {
                Some(b) => ui.label(format!("Last played with {b}.")),
                None => theme::muted(ui, "Not played with a build yet."),
            };
            ui.add_space(10.0);
            theme::subtitle(ui, "Characters");
            match self.characters.as_ref() {
                Some(Characters::Names(names)) => {
                    ui.horizontal_wrapped(|ui| {
                        for n in names {
                            theme::card().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                                ui.label(RichText::new(n).font(theme::heading(17.0)).color(theme::GOLD_LIGHT));
                            });
                        }
                    });
                }
                Some(Characters::Files(files)) if files.is_empty() => {
                    theme::muted(ui, "No characters yet: create one on the game's title screen.");
                }
                Some(Characters::Files(files)) => {
                    theme::muted(ui, format!("No character roster; {} files: {}", files.len(), elide(&files.join(", "), 300)));
                }
                Some(Characters::Unreadable(e)) => {
                    ui.label(RichText::new(format!("The roster could not be read ({e}); the game will say more.")).color(theme::WARN));
                }
                None => {}
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                theme::subtitle(ui, "Backups");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "Open backups").clicked() {
                        let _ = tasks::open_folder(&saves.backups_dir());
                    }
                    if theme::big_button(ui, "Back up now", None, vec2(140.0, 32.0), ButtonStyle::Primary, !saves.is_empty()).clicked() {
                        backup = true;
                    }
                });
            });
            let list = saves.backups();
            if list.is_empty() {
                theme::muted(ui, "None yet. They go to:");
                path_label(ui, &saves.backups_dir());
            } else {
                theme::muted(ui, format!("{} in this folder, newest first:", list.len()));
                path_label(ui, &saves.backups_dir());
                for name in list.iter().take(8) {
                    ui.label(RichText::new(name).monospace());
                }
            }
        });
        if backup {
            self.notice = Some(match saves.backup("manual", SystemTime::now()) {
                Ok(p) => (
                    Tone::Good,
                    format!("Backed up and verified: {}", p.display()),
                ),
                Err(e) => (Tone::Bad, e),
            });
        }
    }

    fn path_row(&mut self, ui: &mut egui::Ui, label: &str, field: Field, enabled: bool) {
        ui.label(label);
        let value = self.draft_field(field).clone();
        let mut text = value
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let hint = match field {
            Field::Saves => paths::engine_default_saves(&paths::os_env)
                .display()
                .to_string(),
            Field::Logs => paths::state_dir(&paths::os_env, cfg!(windows))
                .display()
                .to_string(),
            Field::Temp => "the system's".into(),
            _ => "not set".into(),
        };
        let edit = ui
            .add_enabled_ui(enabled, |ui| {
                ui.add_sized(
                    [self.field_width, 30.0],
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(hint)
                        .align(egui::Align2::LEFT_CENTER),
                )
            })
            .inner
            .on_hover_text(
                value
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            );
        if edit.changed() {
            *self.draft_field(field) =
                (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()));
        }
        // Outside Settings a folder takes effect when its field is left, not
        // on each keystroke: a half-typed path is never saved or listed.
        if edit.lost_focus() && self.screen != Screen::Settings && !self.first_run {
            self.commit_field(field);
        }
        if theme::button_enabled(ui, "Browse…", enabled).clicked() {
            self.picker = Some(Picker::new(
                field,
                &format!("Choose the {}", label.to_lowercase()),
                value.as_deref(),
            ));
        }
        ui.end_row();
        if field == Field::Data {
            self.install_line(ui, value.as_deref());
        }
    }

    /// Under the FINAL FANTASY XI folder: whether the engine can build from
    /// it. Only the chosen folder is read, once per choice.
    fn install_line(&mut self, ui: &mut egui::Ui, folder: Option<&Path>) {
        let Some(folder) = folder.filter(|f| f.is_dir()) else {
            return;
        };
        if self.install_verdict.as_ref().map(|v| v.0.as_path()) != Some(folder) {
            self.install_verdict = Some((folder.to_path_buf(), Verdict::of(folder)));
        }
        let verdict = &self.install_verdict.as_ref().unwrap().1;
        let color = if verdict.supported() {
            theme::GOOD
        } else {
            theme::WARN
        };
        ui.label("");
        ui.add(egui::Label::new(RichText::new(verdict.line()).color(color)).wrap());
        ui.label("");
        ui.end_row();
    }

    fn draft_field(&mut self, field: Field) -> &mut Option<PathBuf> {
        match field {
            Field::Builds => &mut self.draft.builds_dir,
            Field::Data => &mut self.draft.data_dir,
            Field::Source => &mut self.draft.source_dir,
            Field::Saves => &mut self.draft.saves_dir,
            Field::Logs => &mut self.draft.log_dir,
            Field::Temp => &mut self.draft.temp_dir,
        }
    }

    /// Saves one folder field, leaving unsaved edits to the others alone.
    fn commit_field(&mut self, field: Field) {
        let mut one = Config::default();
        std::mem::swap(&mut one, &mut self.draft);
        one.resolve_paths(&paths::os_env);
        self.draft = one;
        let value = self.draft_field(field).clone();
        let slot = match field {
            Field::Builds => &mut self.config.builds_dir,
            Field::Data => &mut self.config.data_dir,
            Field::Source => &mut self.config.source_dir,
            Field::Saves => &mut self.config.saves_dir,
            Field::Logs => &mut self.config.log_dir,
            Field::Temp => &mut self.config.temp_dir,
        };
        if *slot == value {
            return;
        }
        *slot = value;
        self.save_config();
        self.refresh();
        if field == Field::Data {
            self.measure_pending = true;
        }
    }

    fn commit_draft(&mut self) {
        self.draft.resolve_paths(&paths::os_env);
        self.config = self.draft.clone();
        self.save_config();
        self.refresh();
    }

    /// Settings, "Updates": look for a newer release, download it beside
    /// this one and start its launcher (`crate::release`).
    fn updates_panel(&mut self, ui: &mut egui::Ui) {
        use crate::release::State;
        theme::subtitle(ui, "Updates");
        theme::muted(
            ui,
            format!("This is version {}.", env!("CARGO_PKG_VERSION")),
        );
        let Some(own) = crate::config::release_source() else {
            theme::muted(ui, "This launcher runs from a source tree, which is updated with git. A launcher from a release archive can look for newer releases here.");
            return;
        };
        ui.add_space(4.0);
        let mut start = None;
        let mut restart = None;
        let mut cancel = false;
        match &self.release {
            State::Idle => {}
            State::Checking(_) => {
                theme::muted(ui, "Looking for a newer release...");
            }
            State::UpToDate(version) => {
                ui.label(
                    RichText::new(format!("You have the newest release ({version})."))
                        .color(theme::GOOD),
                );
            }
            State::Available {
                version,
                size,
                prerelease,
            } => {
                let kind = if *prerelease { " (a test release)" } else { "" };
                ui.label(
                    RichText::new(format!("Version {version}{kind} is available."))
                        .color(theme::GOLD_LIGHT),
                );
                theme::muted(ui, "It is downloaded and unpacked as a new folder beside this one. Your builds, saves and settings stay where they are.");
                if theme::button(
                    ui,
                    &format!("Download {version} ({})", crate::release::size_label(*size)),
                )
                .clicked()
                {
                    start = Some((true, version.clone()));
                }
            }
            State::Downloading {
                version,
                done,
                total,
                unpacking,
                ..
            } => {
                let text = if *unpacking {
                    format!("Unpacking {version}...")
                } else if *total > 0 {
                    format!(
                        "Downloading {version}: {} of {}",
                        crate::release::size_label(*done),
                        crate::release::size_label(*total)
                    )
                } else {
                    format!("Downloading {version}...")
                };
                let fraction = if *total > 0 {
                    *done as f32 / *total as f32
                } else {
                    0.0
                };
                ui.add(egui::ProgressBar::new(fraction).text(text));
                if theme::button(ui, "Cancel").clicked() {
                    cancel = true;
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(300));
            }
            State::Ready { version, launcher } => {
                ui.label(RichText::new(format!("Version {version} is ready.")).color(theme::GOOD));
                theme::muted(ui, format!("It is in {}. Its launcher uses the same builds, saves and settings; press Build / update there to bring your game up to date (only the steps that changed are redone).", launcher.parent().unwrap_or(launcher).display()));
                let idle = self.running.is_none() && self.game.is_none();
                if theme::button_enabled(
                    ui,
                    &format!("Close this launcher and open {version}"),
                    idle,
                )
                .clicked()
                {
                    restart = Some(launcher.clone());
                }
                if !idle {
                    theme::muted(ui, "Wait for the running build or game to end first.");
                }
            }
            State::Failed(why) => {
                ui.label(
                    RichText::new(format!("The update did not work: {why}")).color(theme::WARN),
                );
            }
        }
        if !self.release.busy() && !matches!(self.release, State::Ready { .. }) {
            ui.horizontal(|ui| {
                if theme::button(ui, "Check for updates").clicked() {
                    start = Some((false, String::new()));
                }
                let mut tests = self.config.test_releases.unwrap_or(false);
                if ui.checkbox(&mut tests, "Include test releases").on_hover_text("Also look at releases marked as pre-release on the releases page: fixes that are still being tried out.").changed() {
                    self.config.test_releases = tests.then_some(true);
                    self.draft.test_releases = self.config.test_releases;
                    self.save_config();
                }
            });
            theme::muted(ui, "Asks the project's releases page on GitHub. Nothing is asked until you press the button.");
        }
        if cancel {
            if let State::Downloading { task, .. } = &self.release {
                task.cancel();
            }
        }
        if let Some((fetch, version)) = start {
            let inv = crate::release::invocation(
                &self.config.python(),
                &own,
                fetch,
                self.config.test_releases.unwrap_or(false),
            );
            let log = self.log_dir().join(if fetch {
                "update-download.log"
            } else {
                "update-check.log"
            });
            let ctx = ui.ctx().clone();
            let task = tasks::start_program(&inv, log, move || ctx.request_repaint());
            self.release_line = None;
            self.release = if fetch {
                State::Downloading {
                    task,
                    version,
                    done: 0,
                    total: 0,
                    unpacking: false,
                }
            } else {
                State::Checking(task)
            };
        }
        if let Some(launcher) = restart {
            let mut cmd = std::process::Command::new(&launcher);
            cmd.current_dir(launcher.parent().unwrap_or(Path::new(".")));
            match cmd.spawn() {
                Ok(_) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => {
                    self.release =
                        State::Failed(format!("could not start {}: {e}", launcher.display()))
                }
            }
        }
    }

    fn screen_settings(&mut self, ui: &mut egui::Ui) {
        self.notice(ui);
        let idle = self.running.is_none();
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("settings").num_columns(3).spacing([12.0, 10.0]).show(ui, |ui| {
                self.path_row(ui, "Builds folder", Field::Builds, idle);
                self.path_row(ui, "FINAL FANTASY XI folder", Field::Data, idle);
                self.path_row(ui, "Source tree", Field::Source, idle);
                self.path_row(ui, "Saves folder", Field::Saves, idle);
                self.path_row(ui, "Logs and reports", Field::Logs, idle);
                self.path_row(ui, "Temporary space", Field::Temp, idle);
                ui.label("Python command");
                let mut py = self.draft.python.clone().unwrap_or_default();
                if ui
                    .add_sized(
                        [self.field_width, 30.0],
                        egui::TextEdit::singleline(&mut py)
                            .hint_text(Config::default().python())
                            .align(egui::Align2::LEFT_CENTER),
                    )
                    .changed()
                {
                    self.draft.python = (!py.trim().is_empty()).then(|| py.trim().to_string());
                }
                ui.label("");
                ui.end_row();
            });
            ui.add_space(6.0);
            theme::muted(ui, "Changing the saves folder does not move any saves: the game simply uses the new folder.");
            ui.add_space(6.0);
            let mut debug = self.config.debug_commands();
            if ui.checkbox(&mut debug, "Debug commands for testers (/debug in chat)").on_hover_text("Starts the game with the /debug chat commands on: licence, Trust, gil, level, items, a chocobo, and travel to an area or a person. They change the character you are playing, for good. Off unless you turn it on; it takes effect the next time you press Play.").changed() {
                self.config.debug_commands = Some(debug);
                self.draft.debug_commands = Some(debug);
                self.save_config();
            }
            ui.add_space(10.0);
            let changed = self.draft != self.config;
            ui.horizontal(|ui| {
                if theme::big_button(ui, "Save settings", None, vec2(160.0, 38.0), ButtonStyle::Primary, changed && idle).clicked() {
                    self.commit_draft();
                    self.notice = Some((Tone::Good, "Settings saved.".into()));
                }
                if theme::button_enabled(ui, "Revert", changed).clicked() {
                    self.draft = self.config.clone();
                }
            });
        });
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.updates_panel(ui);
        });
        ui.add_space(12.0);
        theme::panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::subtitle(ui, "Folders");
            let saves = self.saves();
            let field_width = self.field_width;
            let rows = [
                ("Settings file", self.config_path.clone()),
                ("Saves", saves.dir.clone()),
                ("Logs and check reports", self.log_dir()),
            ];
            egui::Grid::new("folders")
                .num_columns(3)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    for (label, path) in rows {
                        ui.label(label);
                        ui.add_sized(
                            [field_width, 24.0],
                            egui::Label::new(
                                RichText::new(path.display().to_string()).color(theme::MUTED),
                            )
                            .truncate(),
                        )
                        .on_hover_text(path.display().to_string());
                        let dir = if path.extension().is_some() {
                            path.parent().map(Path::to_path_buf).unwrap_or(path)
                        } else {
                            path
                        };
                        if theme::button(ui, "Open").clicked() {
                            if let Err(e) = tasks::open_folder(&dir) {
                                self.notice = Some((Tone::Bad, e));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn first_run_screen(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width().min(420.0);
        let h = w * crate::logo::HEIGHT as f32 / crate::logo::WIDTH as f32;
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(w, h))));
        });
        ui.add_space(18.0);
        let width = ui.available_width().min(820.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - width) / 2.0);
            ui.vertical(|ui| {
            ui.set_width(width);
            theme::panel().show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::title(ui, "Welcome");
                ui.label("The launcher plays, checks and builds Tears of Altana Offline. Tell it where things are; everything can be changed later in Settings.");
                ui.add_space(10.0);
                egui::Grid::new("first-run").num_columns(3).spacing([12.0, 10.0]).show(ui, |ui| {
                    self.path_row(ui, "Builds folder", Field::Builds, true);
                    self.path_row(ui, "FINAL FANTASY XI folder", Field::Data, true);
                    self.path_row(ui, "Source tree", Field::Source, true);
                    self.path_row(ui, "Saves folder", Field::Saves, true);
                });
                ui.add_space(4.0);
                theme::muted(ui, "Builds folder: where built games live, one folder each (yours or new). FINAL FANTASY XI folder and source tree: only needed to build. Saves: the engine's usual folder unless you keep them elsewhere.");
                ui.add_space(12.0);
                if theme::big_button(ui, "Continue", None, vec2(180.0, 44.0), ButtonStyle::Primary, true).clicked() {
                    self.first_run = false;
                    self.measure_pending = true;
                    self.commit_draft();
                    if self.builds.is_empty() {
                        self.screen = Screen::Build;
                    }
                }
                ui.add_space(4.0);
                theme::muted(ui, "The settings are kept in:");
                path_label(ui, &self.config_path);
            });
            });
        });
    }

    fn debug_hooks(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        if let (Some(action), false) = (self.debug.action.clone(), self.action_done) {
            if self.frames == 3 {
                self.action_done = true;
                match action.as_str() {
                    "check" => self.check(ctx),
                    "play" => self.play(ctx),
                    "build" => self.build(ctx),
                    _ => {}
                }
            }
        }
        if let (Some(secs), Some(GameState::Running(game, since))) =
            (self.debug.stop_game_after, &self.game)
        {
            if since.elapsed().as_secs_f32() > secs {
                tasks::kill_tree(game.pid);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        let Some(path) = self.debug.screenshot.clone() else {
            return;
        };
        let busy = self.running.is_some()
            || (self.debug.stop_game_after.is_some()
                && matches!(self.game, Some(GameState::Running(..))));
        let waiting_for_action = self.debug.action.is_some() && !self.action_done;
        let due = match self.debug.screenshot_at {
            Some(at) => self.started.elapsed().as_secs_f32() >= at,
            // A few idle frames first, so scrolling and layout settle.
            None => {
                if busy || waiting_for_action {
                    self.idle_frames = 0;
                } else {
                    self.idle_frames += 1;
                }
                self.frames >= 6 && self.idle_frames >= 4
            }
        };
        if due && !self.shot_requested {
            self.shot_requested = true;
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                if let Err(e) = crate::logo::write_png(&path, &image) {
                    eprintln!("screenshot: {e}");
                } else {
                    eprintln!("screenshot written to {}", path.display());
                }
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl eframe::App for App {
    /// Closing the window stops a running check or build (a build resumes
    /// next time); a running game keeps running.
    fn on_exit(&mut self) {
        match &self.running {
            Some(Running::Check { task, .. }) | Some(Running::Build { task, .. }) => task.cancel(),
            None => {}
        }
        // Background certification and the rest of the world resume next time.
        self.stop_certify();
        self.rest.stop();
        // An update's rebuild resumes next time; a saves check is dropped
        // with its copy.
        match &self.update {
            Update::Building { task, .. } | Update::Checking { task, .. } => task.cancel(),
            Update::CheckingSaves { task, scratch, .. } => {
                task.cancel();
                let _ = std::fs::remove_dir_all(scratch);
            }
            _ => {}
        }
        // A move of the saves is never cut short: it is waited for (it is
        // brief and all or nothing), and the build it moved them to becomes
        // current, so the saves and the build in use still match next time.
        if let Update::MovingSaves { build, task, .. } =
            std::mem::replace(&mut self.update, Update::Idle)
        {
            let moved = loop {
                match task.rx.recv() {
                    Ok(Msg::Exit(code)) => break code == Some(0),
                    Ok(Msg::Error(_)) | Err(_) => break false,
                    Ok(_) => {}
                }
            };
            if moved {
                self.select_build(&build);
            }
        }
        // A debug `--action play --stop-game-after` never leaves the game running.
        if let (Some(_), Some(GameState::Running(game, _))) =
            (self.debug.stop_game_after, &self.game)
        {
            tasks::kill_tree(game.pid);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();
        if std::mem::take(&mut self.measure_pending) {
            self.measure_install(&ctx);
        }
        self.poll_update(&ctx);
        self.poll_certify(&ctx);
        self.release.poll(&mut self.release_line);
        self.poll_delete();
        self.poll_rest(&ctx);
        if self.rest.active() || matches!(self.rest, Rest::Held { .. }) {
            ctx.request_repaint_after(std::time::Duration::from_millis(1000));
        }
        if matches!(self.certify, Certify::Running { .. }) {
            ctx.request_repaint_after(std::time::Duration::from_millis(1000));
        }
        if matches!(
            self.update,
            Update::Building { .. } | Update::Checking { .. } | Update::WaitingForGame { .. }
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if self.running.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.background(ui);
        let full = ui.max_rect();
        if self.first_run {
            // Panel margins, the label column and the Browse button.
            self.field_width =
                (full.width().min(820.0) - 48.0 - 44.0 - 330.0).clamp(150.0, FIELD_WIDTH);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink(24.0)));
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(&mut child, |ui| {
                    self.first_run_screen(ui);
                    ui.add_space(12.0);
                });
        } else {
            let side = Rect::from_min_size(
                full.min + vec2(18.0, 18.0),
                vec2(236.0, full.height() - 36.0),
            );
            let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side));
            theme::panel()
                .inner_margin(egui::Margin::same(14))
                .show(&mut side_ui, |ui| {
                    ui.set_min_height(side.height() - 30.0);
                    self.sidebar(ui);
                });
            let main = Rect::from_min_max(
                Pos2::new(side.right() + 22.0, full.top() + 18.0),
                full.max - vec2(22.0, 18.0),
            );
            self.field_width = (main.width() - 16.0 - 44.0 - 330.0).clamp(150.0, FIELD_WIDTH);
            let mut main_ui = ui.new_child(egui::UiBuilder::new().max_rect(main));
            // The page title stays put; the page body scrolls, with a
            // visible scroll bar, whenever it is taller than the window.
            let title = match self.screen {
                Screen::Play => None,
                Screen::Build => Some("Build / update the game"),
                Screen::Builds => Some("Builds"),
                Screen::Saves => Some("Saves"),
                Screen::Settings => Some("Settings"),
            };
            if let Some(t) = title {
                theme::title(&mut main_ui, t);
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(&mut main_ui, |ui| {
                    // Room for the scroll bar beside the panels.
                    ui.set_max_width(ui.available_width() - 16.0);
                    match self.screen {
                        Screen::Play => self.screen_play(ui, &ctx),
                        Screen::Build => self.screen_build(ui, &ctx),
                        Screen::Builds => self.screen_builds(ui),
                        Screen::Saves => self.screen_saves(ui),
                        Screen::Settings => self.screen_settings(ui),
                    }
                    ui.add_space(12.0);
                });
        }
        if let Some(picker) = &mut self.picker {
            match picker.show(&ctx) {
                picker::Outcome::Open => {}
                picker::Outcome::Cancelled => self.picker = None,
                picker::Outcome::Chosen(path) => {
                    let field = picker.field;
                    self.picker = None;
                    *self.draft_field(field) = Some(path);
                    if self.screen != Screen::Settings && !self.first_run {
                        self.commit_field(field);
                    }
                }
            }
        }
        self.debug_hooks(&ctx);
    }
}

/// A long path on its own line, wrapped, in the muted colour.
fn path_label(ui: &mut egui::Ui, path: &Path) {
    ui.add(
        egui::Label::new(
            RichText::new(path.display().to_string())
                .color(theme::MUTED)
                .size(14.0),
        )
        .wrap(),
    );
}

/// `2026-11-28 22:11 UTC`.
fn readable_utc(t: SystemTime) -> String {
    let s = crate::saves::utc_stamp(t);
    format!(
        "{}-{}-{} {}:{} UTC",
        &s[0..4],
        &s[4..6],
        &s[6..8],
        &s[9..11],
        &s[11..13]
    )
}

fn push(lines: &mut VecDeque<String>, line: String) {
    if lines.len() == MAX_LINES {
        lines.pop_front();
    }
    lines.push_back(line);
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(10)]
}

fn tone_color(t: Tone) -> Color32 {
    match t {
        Tone::Good => theme::GOOD,
        Tone::Warn => theme::WARN,
        Tone::Bad => theme::BAD,
    }
}

fn elide(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}
