//! A smaller first build, and the rest of the world in the background.
//!
//! When the builds folder holds no build yet, the launcher's first build is
//! the starter set (`scripts/build-game.py --set starter`): the three
//! nations' start towns and the areas around them. Once it is playable the
//! player can Play, and (setting `complete_in_background`, on by default)
//! the launcher builds the full set into the SAME folder in the background,
//! in two runs:
//!
//! 1. [`Stage::Bake`]: `--set full --defer-certify --hold-catalog`. Every
//!    area is baked; the catalog and the files made from it (world.areas,
//!    world.pending, ui/zone.lines, ui/title.scenery,
//!    events/scenes.providers) and build.json stay the starter's, because a
//!    game may be running from the folder and the engine reads
//!    scenes.providers again at each certified cutscene. One step at a time
//!    while a game runs.
//! 2. [`Stage::Finish`]: `--set full --defer-certify`, only while no game
//!    runs: the held steps, the package checks and build.json (now the full
//!    set). Play waits until it ends.
//!
//! Then the full set's scene certification runs as for any build
//! (`certify.rs`); a starter build's own certification (start towns only)
//! is skipped while the rest is wanted, since the full set replaces it.
//! The saves record a starter build as played under its own name
//! ([`Build::play_identity`]), so the first Play on the whole world backs
//! them up first. Client-update rebuilds always build the full set
//! (`update.rs`), and a starter build never becomes current over a full one.
use crate::builds::{Build, Set};
use crate::progress::BuildProgress;
use crate::tasks::{Msg, Phase, Task};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What the launcher says when the rest of the world is baked while the game
/// runs.
pub const READY_RESTART: &str = "The whole world is ready; restart the game to travel everywhere.";

/// Which run of the rest of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Every area of the full set, the catalog held back.
    Bake,
    /// The held catalog, the checks and the record; no game may run.
    Finish,
}

/// The builder options of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunSpec {
    pub set: Set,
    pub phase: Phase,
    pub hold_catalog: bool,
    pub jobs: u32,
}

/// The options of `stage`: one step at a time while a game runs.
pub fn spec(stage: Stage, game_running: bool, configured_jobs: u32) -> RunSpec {
    RunSpec {
        set: Set::Full,
        phase: Phase::Playable,
        hold_catalog: stage == Stage::Bake,
        jobs: if game_running { 1 } else { configured_jobs },
    }
}

/// The set of a build made with Build / update into `out`: the starter set
/// when the builds folder holds no other build and `out` holds no finished
/// one (the first build, or its resumption); otherwise the full set.
pub fn first_set(builds: &[Build], out: &Path) -> Set {
    let is_out = |b: &Build| b.path == out || b.real == out;
    let others = builds.iter().any(|b| !is_out(b));
    let finished = builds.iter().any(|b| is_out(b) && b.finished);
    if others || finished {
        Set::Full
    } else {
        Set::Starter
    }
}

/// Whether `candidate` may become the current build: never a starter build
/// while a finished full build exists beside it.
pub fn may_become_current(candidate: &Build, builds: &[Build]) -> bool {
    candidate.set == Set::Full
        || !builds
            .iter()
            .any(|b| b.name != candidate.name && b.finished && b.set == Set::Full)
}

/// One run of the builder for the rest of the world.
pub struct Run {
    pub build: String,
    pub stage: Stage,
    pub task: Task,
    pub progress: BuildProgress,
    pub last: Option<String>,
    pub started: Instant,
    pub jobs: u32,
}

impl Run {
    pub fn new(build: String, stage: Stage, task: Task, jobs: u32) -> Self {
        Self {
            build,
            stage,
            task,
            progress: BuildProgress::default(),
            last: None,
            started: Instant::now(),
            jobs,
        }
    }
}

/// What follows a run being stopped, once it has exited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Pause,
    /// Start again (with the job count that fits now).
    Restart,
}

pub enum Rest {
    Idle,
    Running(Run),
    /// Stopped; waiting for the builder to exit, so that two builders never
    /// work on one folder.
    Stopping {
        run: Run,
        then: Then,
    },
    /// Every area is baked; the catalog waits until no game runs.
    Held {
        build: String,
    },
    /// Paused by the player until Resume or the next launch.
    Paused {
        build: String,
    },
    /// Did not finish; not retried until the next launch.
    Failed {
        build: String,
        log: PathBuf,
    },
}

/// A run that ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// Every area is baked; the catalog is held ([`Rest::Held`]).
    Baked { build: String },
    /// The whole world is in place and checked.
    Finished { build: String },
    Failed {
        build: String,
        log: PathBuf,
        error: Option<String>,
    },
}

impl Rest {
    /// The build this state is about, if any.
    pub fn build(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Running(run) | Self::Stopping { run, .. } => Some(&run.build),
            Self::Held { build } | Self::Paused { build } | Self::Failed { build, .. } => {
                Some(build)
            }
        }
    }

    /// A builder of the rest is running (or still exiting).
    pub fn active(&self) -> bool {
        matches!(self, Self::Running(_) | Self::Stopping { .. })
    }

    /// Takes in what the run reported; the run that ended, if one did.
    pub fn poll(&mut self) -> Option<Ended> {
        let (run, exit) = match self {
            Self::Running(run) | Self::Stopping { run, .. } => {
                let mut exit = None;
                while let Ok(msg) = run.task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => {
                            run.progress.line(&l);
                            if !l.starts_with(crate::progress::JSON_PREFIX) && !l.trim().is_empty()
                            {
                                run.last = Some(l);
                            }
                        }
                        Msg::Exit(code) => exit = Some((code == Some(0), None)),
                        Msg::Error(e) => exit = Some((false, Some(e))),
                        _ => {}
                    }
                }
                (run, exit)
            }
            _ => return None,
        };
        let (ok, error) = exit?;
        let build = run.build.clone();
        let ok = ok && run.progress.finished == Some(true);
        let (stage, log) = (run.stage, run.task.log.clone());
        let state = std::mem::replace(self, Self::Idle);
        if let Self::Stopping { then, .. } = state {
            if then == Then::Pause {
                *self = Self::Paused { build };
            }
            return None;
        }
        Some(match (ok, stage) {
            (true, Stage::Bake) => {
                *self = Self::Held {
                    build: build.clone(),
                };
                Ended::Baked { build }
            }
            (true, Stage::Finish) => Ended::Finished { build },
            (false, _) => {
                *self = Self::Failed {
                    build: build.clone(),
                    log: log.clone(),
                };
                Ended::Failed { build, log, error }
            }
        })
    }

    /// Pause: the run stops; the steps it finished are kept.
    pub fn pause(&mut self) {
        self.stop_then(Then::Pause);
    }

    /// Resume a paused run (it starts again when due).
    pub fn resume(&mut self) {
        match self {
            Self::Paused { .. } => *self = Self::Idle,
            Self::Stopping { then, .. } => *then = Then::Restart,
            _ => {}
        }
    }

    /// While a game runs a baking run uses one step at a time: one started
    /// with more stops and starts again (the steps in progress are redone).
    pub fn lower(&mut self, game_running: bool) {
        if let Self::Running(run) = self {
            if game_running && run.stage == Stage::Bake && run.jobs > 1 {
                self.stop_then(Then::Restart);
            }
        }
    }

    fn stop_then(&mut self, then: Then) {
        if let Self::Running(_) = self {
            let Self::Running(run) = std::mem::replace(self, Self::Idle) else {
                unreachable!()
            };
            run.task.cancel();
            *self = Self::Stopping { run, then };
        }
    }

    /// Stops any run (closing the launcher, or another build needs the
    /// folder); it starts again, and resumes, when due.
    pub fn stop(&mut self) {
        if let Self::Running(run) | Self::Stopping { run, .. } = self {
            run.task.cancel();
        }
        *self = Self::Idle;
    }

    /// Play waits while the catalog is being put in place.
    pub fn blocks_play(&self) -> bool {
        match self {
            Self::Running(run) | Self::Stopping { run, .. } => run.stage == Stage::Finish,
            _ => false,
        }
    }
}

/// Whether the rest of the world should start baking for `current`: nothing
/// about it is running, held, paused or failed; it is a playable starter
/// build that can start here; the player wants the rest (`wanted`); the
/// launcher is not building or checking (`busy`); and the source tree and
/// the install are known (`configured`).
pub fn due(
    state: &Rest,
    current: Option<&Build>,
    busy: bool,
    configured: bool,
    wanted: bool,
) -> bool {
    matches!(state, Rest::Idle)
        && wanted
        && !busy
        && configured
        && current.is_some_and(|b| b.set == Set::Starter && b.finished && b.runnable().is_ok())
}

/// The held catalog goes in once no game runs: the build to finish.
pub fn finish_due(state: &Rest, game_running: bool) -> Option<&str> {
    match state {
        Rest::Held { build } if !game_running => Some(build),
        _ => None,
    }
}

/// "N of M areas" for the rest of the world: from the running bake's plan,
/// else from the build's record (built of built + pending).
pub fn areas(state: &Rest, build: &Build) -> Option<(usize, usize)> {
    if let Rest::Running(run) | Rest::Stopping { run, .. } = state {
        if run.build == build.name {
            if let Some(total) = run.progress.areas_total.filter(|t| *t > 0) {
                return Some((run.progress.areas_done.min(total), total));
            }
        }
    }
    build
        .areas
        .map(|a| (a.built, a.built + a.pending))
        .filter(|(_, total)| *total > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::{Areas, Kind};

    fn build(name: &str, set: Set, finished: bool) -> Build {
        Build {
            name: name.into(),
            path: Path::new("/b").join(name),
            real: Path::new("/b").join(name),
            kind: Kind::Script {
                script: "play.sh".into(),
                checks: vec![],
            },
            version: None,
            source_commit: None,
            source_clean: None,
            finished,
            certification_pending: true,
            set,
            areas: Some(Areas {
                built: 40,
                pending: 260,
            }),
        }
    }

    #[test]
    fn the_first_build_is_the_starter_set() {
        let out = Path::new("/b/game");
        assert_eq!(first_set(&[], out), Set::Starter);
        // Its resumption too; once finished, Build / update builds the full set.
        assert_eq!(
            first_set(&[build("game", Set::Starter, false)], out),
            Set::Starter
        );
        assert_eq!(
            first_set(&[build("game", Set::Starter, true)], out),
            Set::Full
        );
        // Any other build: the full set.
        assert_eq!(first_set(&[build("old", Set::Full, true)], out), Set::Full);
        assert_eq!(first_set(&[build("old", Set::Full, false)], out), Set::Full);
    }

    #[test]
    fn a_starter_build_never_replaces_a_full_one() {
        let starter = build("game", Set::Starter, true);
        let full = build("other", Set::Full, true);
        assert!(may_become_current(&starter, std::slice::from_ref(&starter)));
        assert!(!may_become_current(
            &starter,
            &[starter.clone(), full.clone()]
        ));
        assert!(may_become_current(&full, &[starter.clone(), full.clone()]));
        // An unfinished full build does not count.
        let partial = build("other", Set::Full, false);
        assert!(may_become_current(&starter, &[starter.clone(), partial]));
    }

    #[test]
    fn runs_and_when_they_are_due() {
        let starter = build("game", Set::Starter, true);
        let ok = cfg!(unix); // a play.sh build cannot start on Windows
        assert_eq!(due(&Rest::Idle, Some(&starter), false, true, true), ok);
        assert!(!due(&Rest::Idle, Some(&starter), false, true, false));
        assert!(!due(&Rest::Idle, Some(&starter), true, true, true));
        assert!(!due(&Rest::Idle, Some(&starter), false, false, true));
        assert!(!due(
            &Rest::Idle,
            Some(&build("game", Set::Full, true)),
            false,
            true,
            true
        ));
        assert!(!due(
            &Rest::Idle,
            Some(&build("game", Set::Starter, false)),
            false,
            true,
            true
        ));
        let paused = Rest::Paused {
            build: "game".into(),
        };
        assert!(!due(&paused, Some(&starter), false, true, true));
        // The bake holds the catalog and takes one step at a time while a game runs.
        assert_eq!(
            spec(Stage::Bake, true, 3),
            RunSpec {
                set: Set::Full,
                phase: Phase::Playable,
                hold_catalog: true,
                jobs: 1
            }
        );
        assert_eq!(spec(Stage::Bake, false, 3).jobs, 3);
        assert!(!spec(Stage::Finish, false, 3).hold_catalog);
        // The held catalog goes in only once the game has closed.
        let held = Rest::Held {
            build: "game".into(),
        };
        assert_eq!(finish_due(&held, true), None);
        assert_eq!(finish_due(&held, false), Some("game"));
        assert_eq!(finish_due(&Rest::Idle, false), None);
        // Areas from the record until a run's plan says more.
        assert_eq!(areas(&Rest::Idle, &starter), Some((40, 300)));
        assert!(READY_RESTART.contains("restart the game"));
    }
}

/// The whole flow against a fake builder that records how it was called.
#[cfg(all(test, unix))]
mod flow {
    use super::*;
    use crate::saves::Saves;
    use crate::tasks::{self, BuildRequest};
    use crate::testdir::TestDir;
    use std::time::{Duration, SystemTime};

    const FAKE: &str = r#"import json, sys, time
from pathlib import Path
a = sys.argv[1:]
opt = lambda k: a[a.index(k) + 1]
out, set_ = Path(opt('--out')), opt('--set')
src = Path(__file__).resolve().parents[1]
with open(src / 'calls.txt', 'a') as f:
    f.write(' '.join(a[a.index('--jobs'):]) + '\n')
hold = '--hold-catalog' in a
ev = lambda e, **k: print('@progress ' + json.dumps({'event': e, **k}), flush=True)
areas = ['world:a.area', 'world:b.area', 'world:c.area'] if set_ == 'full' else ['world:a.area']
ev('plan', steps=['world:rigs'] + areas, **({'held': ['world:areas']} if hold else {}))
print('  start  world:rigs', flush=True)
if (src / 'slow').exists():
    time.sleep(30)
for s in areas:
    ev('done', step=s, result='1 s')
state = out / '.build'
(state / 'checks').mkdir(parents=True, exist_ok=True)
(out / 'launch.json').write_text((src / 'launch.json').read_text())
if hold:
    ev('finished', ok=True, partial=True, held=['world:areas'])
    sys.exit(0)
built = len(areas)
(out / 'world.areas').write_text('FFXI_AREAS_V1\n')
(state / 'build.json').write_text(json.dumps({
    'steps': ['engine'], 'set': set_, 'playable': True, 'certified': False,
    'areas': {'built': built, 'pending': 3 - built}}))
ev('finished', ok=True, checks=True, certified=False)
"#;

    struct Fake {
        dir: TestDir,
    }

    impl Fake {
        fn new(label: &str) -> Self {
            let dir = TestDir::new(label);
            let scripts = dir.path().join("src/scripts");
            std::fs::create_dir_all(&scripts).unwrap();
            std::fs::write(scripts.join("build-game.py"), FAKE).unwrap();
            std::fs::write(
                dir.path().join("src/launch.json"),
                include_str!("../../../scripts/game-recipe/launch.json"),
            )
            .unwrap();
            std::fs::create_dir_all(dir.path().join("builds")).unwrap();
            Self { dir }
        }

        fn out(&self) -> PathBuf {
            self.dir.path().join("builds/game")
        }

        fn builds(&self) -> Vec<Build> {
            crate::builds::list(&self.dir.path().join("builds")).0
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.dir.path().join("src/calls.txt"))
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }

        fn start(&self, set: Set, spec: Option<RunSpec>, log: &str) -> Task {
            let source = self.dir.path().join("src");
            let out = self.out();
            let spec = spec.unwrap_or(RunSpec {
                set,
                phase: Phase::Playable,
                hold_catalog: false,
                jobs: 2,
            });
            let req = BuildRequest {
                python: "python3",
                source: &source,
                data: Path::new("/nonexistent-data"),
                out: &out,
                jobs: spec.jobs,
                temp: None,
                phase: spec.phase,
                set: spec.set,
                hold_catalog: spec.hold_catalog,
            };
            tasks::start_build(&req, self.dir.path().join(log), || {})
        }

        fn rest(&self, stage: Stage, game_running: bool, log: &str) -> Rest {
            let spec = spec(stage, game_running, 2);
            let task = self.start(Set::Full, Some(spec), log);
            Rest::Running(Run::new("game".into(), stage, task, spec.jobs))
        }
    }

    /// Polls until a run ends (or a stopped one has exited).
    fn settle(rest: &mut Rest) -> Option<Ended> {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            if let Some(ended) = rest.poll() {
                return Some(ended);
            }
            if !rest.active() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the fake builder did not end");
    }

    /// Polls until the run has started its first step.
    fn started(rest: &mut Rest) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            assert_eq!(rest.poll(), None);
            if let Rest::Running(run) = rest {
                if run.last.as_deref() == Some("  start  world:rigs") {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the fake builder did not start");
    }

    fn wait(task: &Task) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            if let Ok(Msg::Exit(_) | Msg::Error(_)) =
                task.rx.recv_timeout(Duration::from_millis(100))
            {
                return;
            }
        }
        panic!("the fake builder did not end");
    }

    #[test]
    fn first_build_runs_starter_then_the_full_set_with_the_catalog_held() {
        let fake = Fake::new("rest-flow");
        // The first build: the starter set, in the foreground.
        let set = first_set(&fake.builds(), &fake.out());
        assert_eq!(set, Set::Starter);
        wait(&fake.start(set, None, "starter.log"));
        let builds = fake.builds();
        let starter = builds.iter().find(|b| b.name == "game").unwrap().clone();
        assert_eq!(starter.set, Set::Starter);
        assert!(starter.finished);
        assert_eq!(areas(&Rest::Idle, &starter), Some((1, 3)));
        // Its own certification waits for the full set.
        assert!(!crate::certify::due(
            &crate::certify::Certify::Idle,
            Some(&starter),
            false,
            true,
            true
        ));
        // The rest, while the game runs: catalog held, one step at a time.
        assert!(due(&Rest::Idle, Some(&starter), false, true, true));
        let mut rest = fake.rest(Stage::Bake, true, "bake.log");
        assert_eq!(
            settle(&mut rest),
            Some(Ended::Baked {
                build: "game".into()
            })
        );
        assert!(matches!(rest, Rest::Held { .. }));
        // Still the starter's record: the running game keeps its catalog.
        let still = fake
            .builds()
            .into_iter()
            .find(|b| b.name == "game")
            .unwrap();
        assert_eq!(still.set, Set::Starter);
        // Held while the game runs; finished once it has closed.
        assert_eq!(finish_due(&rest, true), None);
        assert_eq!(finish_due(&rest, false), Some("game"));
        let mut rest = fake.rest(Stage::Finish, false, "finish.log");
        assert!(rest.blocks_play());
        assert_eq!(
            settle(&mut rest),
            Some(Ended::Finished {
                build: "game".into()
            })
        );
        assert!(!rest.blocks_play());
        let full = fake
            .builds()
            .into_iter()
            .find(|b| b.name == "game")
            .unwrap();
        assert_eq!(full.set, Set::Full);
        assert_eq!(
            full.areas,
            Some(Areas {
                built: 3,
                pending: 0
            })
        );
        // Nothing more for the rest; the full set's certification is next.
        assert!(!due(&Rest::Idle, Some(&full), false, true, true));
        assert!(crate::certify::due(
            &crate::certify::Certify::Idle,
            Some(&full),
            false,
            true,
            true
        ));
        // Build / update on it now builds the full set.
        assert_eq!(first_set(&fake.builds(), &fake.out()), Set::Full);
        assert_eq!(
            fake.calls(),
            [
                "--jobs 2 --set starter --progress-json --defer-certify",
                "--jobs 1 --set full --progress-json --defer-certify --hold-catalog",
                "--jobs 2 --set full --progress-json --defer-certify",
            ]
        );
    }

    use crate::builds::Areas;

    #[test]
    fn pause_resume_and_fewer_jobs_while_a_game_runs() {
        let fake = Fake::new("rest-pause");
        wait(&fake.start(Set::Starter, None, "starter.log"));
        std::fs::write(fake.dir.path().join("src/slow"), "").unwrap();
        // Started with no game: two steps at a time.
        let mut rest = fake.rest(Stage::Bake, false, "bake.log");
        let Rest::Running(run) = &rest else { panic!() };
        assert_eq!(run.jobs, 2);
        started(&mut rest);
        // The game starts: the run stops and is due again (with one step).
        rest.lower(false);
        assert!(matches!(rest, Rest::Running(_)));
        rest.lower(true);
        assert!(matches!(
            rest,
            Rest::Stopping {
                then: Then::Restart,
                ..
            }
        ));
        assert_eq!(settle(&mut rest), None);
        assert!(matches!(rest, Rest::Idle));
        // Pause: stopped, kept paused; Resume makes it due again.
        let mut rest = fake.rest(Stage::Bake, true, "bake2.log");
        started(&mut rest);
        let t = std::time::Instant::now();
        rest.pause();
        assert_eq!(settle(&mut rest), None);
        assert!(t.elapsed() < Duration::from_secs(20));
        assert!(matches!(rest, Rest::Paused { .. }));
        let starter = fake
            .builds()
            .into_iter()
            .find(|b| b.name == "game")
            .unwrap();
        assert!(!due(&rest, Some(&starter), false, true, true));
        rest.resume();
        assert!(matches!(rest, Rest::Idle));
        assert!(due(&rest, Some(&starter), false, true, true));
        // A stopped run's steps are kept by the builder; the record is the starter's.
        assert_eq!(starter.set, Set::Starter);
        let calls = fake.calls();
        assert_eq!(calls.len(), 3);
        assert!(calls[2].starts_with("--jobs 1 --set full"));
    }

    #[test]
    fn saves_are_backed_up_before_the_first_play_on_the_whole_world() {
        let fake = Fake::new("rest-saves");
        wait(&fake.start(Set::Starter, None, "starter.log"));
        let saves = Saves::new(fake.dir.path().join("saves/ffxi"));
        let at = |s| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let starter = fake
            .builds()
            .into_iter()
            .find(|b| b.name == "game")
            .unwrap();
        assert_eq!(starter.play_identity(), "game+starter");
        // A new player: nothing to back up; then a character is saved.
        assert_eq!(
            saves
                .prepare_for_play(&starter.play_identity(), at(10))
                .unwrap(),
            None
        );
        std::fs::write(saves.dir.join("characters.roster"), "x").unwrap();
        assert_eq!(
            saves
                .prepare_for_play(&starter.play_identity(), at(20))
                .unwrap(),
            None
        );
        wait(&fake.start(Set::Full, None, "full.log"));
        let full = fake
            .builds()
            .into_iter()
            .find(|b| b.name == "game")
            .unwrap();
        assert_eq!(full.play_identity(), "game");
        assert!(saves.needs_backup(&full.play_identity()));
        let made = saves
            .prepare_for_play(&full.play_identity(), at(30))
            .unwrap()
            .unwrap();
        assert!(made.join("characters.roster").is_file());
        assert_eq!(saves.last_build().as_deref(), Some("game"));
    }
}
