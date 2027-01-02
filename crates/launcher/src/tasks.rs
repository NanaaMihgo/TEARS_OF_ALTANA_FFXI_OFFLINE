//! Programs the launcher runs: the game (detached, logged to a file), the
//! checks and the builder (streamed line by line to the window, cancellable).
use crate::builds::{Build, Set};
use crate::launch::Invocation;
use crate::progress::Counts;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Windows: no console window for the programs the launcher starts.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn command(inv: &Invocation) -> Command {
    let mut cmd = Command::new(&inv.program);
    cmd.args(&inv.args).current_dir(&inv.cwd);
    for (k, v) in &inv.env {
        cmd.env(k, v);
    }
    detach(&mut cmd);
    cmd
}

/// Its own process group (Unix) or no console (Windows): the program keeps
/// running when the launcher closes, and a cancel can stop its whole tree.
fn detach(cmd: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

/// Stops a program and everything it started.
pub fn kill_tree(pid: u32) {
    #[cfg(unix)]
    let status = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    #[cfg(windows)]
    let status = {
        use std::os::windows::process::CommandExt;
        Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    };
    #[cfg(not(any(unix, windows)))]
    let status: std::io::Result<std::process::ExitStatus> =
        Err(std::io::ErrorKind::Unsupported.into());
    let _ = status;
}

/// Something running, reported through a channel the window polls.
pub struct Task {
    pub rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    pid: Arc<Mutex<Option<u32>>>,
    pub log: PathBuf,
}

#[derive(Debug)]
pub enum Msg {
    Line(String),
    /// A check begins (name, verdict lines its last report had).
    CheckStart(String, Option<usize>),
    CheckDone(String, Counts, Option<i32>, PathBuf),
    Exit(Option<i32>),
    Error(String),
}

impl Task {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(pid) = *self.pid.lock().unwrap() {
            kill_tree(pid);
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn start(
        log: PathBuf,
        wake: impl Fn() + Send + 'static,
        work: impl FnOnce(&Ctx) -> Result<(), String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let pid = Arc::new(Mutex::new(None));
        let ctx = Ctx {
            tx,
            cancel: cancel.clone(),
            pid: pid.clone(),
            wake: Box::new(wake),
        };
        std::thread::spawn(move || {
            if let Err(e) = work(&ctx) {
                ctx.send(Msg::Error(e));
            }
        });
        Self {
            rx,
            cancel,
            pid,
            log,
        }
    }
}

struct Ctx {
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
    pid: Arc<Mutex<Option<u32>>>,
    wake: Box<dyn Fn() + Send>,
}

impl Ctx {
    fn send(&self, msg: Msg) {
        let _ = self.tx.send(msg);
        (self.wake)();
    }

    /// Runs one program, its output to `log` and (line by line) to `each`.
    fn run(
        &self,
        mut cmd: Command,
        log: &Path,
        mut each: impl FnMut(&str),
    ) -> Result<Option<i32>, String> {
        if let Some(dir) = log.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let mut file = std::fs::File::create(log).map_err(|e| format!("{}: {e}", log.display()))?;
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = start(&mut cmd).map_err(|e| {
            format!(
                "could not start {}: {e}",
                cmd.get_program().to_string_lossy()
            )
        })?;
        *self.pid.lock().unwrap() = Some(child.id());
        if self.cancel.load(Ordering::SeqCst) {
            kill_tree(child.id());
        }
        let (ltx, lrx) = channel::<String>();
        let readers = [
            child
                .stdout
                .take()
                .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        .map(|stream| {
            let ltx = ltx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                    let text = String::from_utf8_lossy(&line)
                        .trim_end_matches('\r')
                        .to_string();
                    if ltx.send(text).is_err() {
                        break;
                    }
                }
            })
        })
        .collect::<Vec<_>>();
        drop(ltx);
        for line in lrx {
            let _ = writeln!(file, "{line}");
            each(&line);
        }
        for r in readers {
            let _ = r.join();
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        *self.pid.lock().unwrap() = None;
        Ok(status.code())
    }
}

/// What the builder is asked to do.
pub struct BuildRequest<'a> {
    pub python: &'a str,
    /// The source tree holding scripts/build-game.py.
    pub source: &'a Path,
    /// The FINAL FANTASY XI folder.
    pub data: &'a Path,
    pub out: &'a Path,
    pub jobs: u32,
    /// TMPDIR for the builder, else the inherited one.
    pub temp: Option<&'a Path>,
    pub phase: Phase,
    /// The areas to build (`--set`); certification must name the build's own.
    pub set: Set,
    /// Leave the catalog and the files made from it for a later run
    /// (`--hold-catalog`): a game may be playing the folder.
    pub hold_catalog: bool,
}

/// Which of the builder's phases a run does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Bake and check the game, which is then playable; scene certification
    /// is left pending (`--defer-certify`).
    Playable,
    /// Only the pending scene certification of a playable build
    /// (`--certify`), in the background; it resumes where a stopped run left
    /// off.
    Certify,
    /// Only the engine, compiled from the source tree into a finished build
    /// (`--only engine`); the game data is kept as it is.
    Engine,
}

/// Engine runs at a time for background certification (`CERTIFY_P`; the
/// builder's own default is 8): fewer, so a game can run beside it.
pub const BACKGROUND_CERTIFY_RUNS: u32 = 4;

/// The builder: `python scripts/build-game.py --data D --out O --jobs N
/// --set S --progress-json` and the phase's option (and `--hold-catalog`),
/// from the source tree.
pub fn builder_command(req: &BuildRequest) -> Command {
    let mut cmd = Command::new(req.python);
    cmd.arg("-u")
        .arg(req.source.join("scripts").join("build-game.py"))
        .arg("--data")
        .arg(req.data)
        .arg("--out")
        .arg(req.out)
        .arg("--jobs")
        .arg(req.jobs.to_string())
        .arg("--set")
        .arg(req.set.arg())
        .arg("--progress-json");
    match req.phase {
        Phase::Playable => cmd.arg("--defer-certify"),
        Phase::Certify => cmd.arg("--certify"),
        Phase::Engine => cmd.args(["--only", "engine"]),
    };
    cmd.current_dir(req.source).env("PYTHONUNBUFFERED", "1");
    if req.hold_catalog {
        cmd.arg("--hold-catalog");
    }
    if req.phase == Phase::Certify {
        cmd.env("CERTIFY_P", BACKGROUND_CERTIFY_RUNS.to_string());
    }
    if let Some(t) = req.temp {
        cmd.env("TMPDIR", t);
    }
    detach(&mut cmd);
    cmd
}

/// Runs the builder (`builder_command`), its lines streamed to the window.
pub fn start_build(req: &BuildRequest, log: PathBuf, wake: impl Fn() + Send + 'static) -> Task {
    let cmd = builder_command(req);
    let log2 = log.clone();
    Task::start(log, wake, move |ctx| {
        let code = ctx.run(cmd, &log2, |l| ctx.send(Msg::Line(l.to_string())))?;
        ctx.send(Msg::Exit(code));
        Ok(())
    })
}

/// One program (the saves check), its lines streamed and kept in `log`.
pub fn start_program(inv: &Invocation, log: PathBuf, wake: impl Fn() + Send + 'static) -> Task {
    let cmd = command(inv);
    let log2 = log.clone();
    Task::start(log, wake, move |ctx| {
        let code = ctx.run(cmd, &log2, |l| ctx.send(Msg::Line(l.to_string())))?;
        ctx.send(Msg::Exit(code));
        Ok(())
    })
}

/// The install digest of `data`, worked out on another thread.
pub fn start_digest(
    data: PathBuf,
    wake: impl Fn() + Send + 'static,
) -> Receiver<Result<String, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(crate::install::digest(&data));
        wake();
    });
    rx
}

/// The build's checks, one after another, each with a fresh empty saves
/// folder; reports go to `reports/<check>.out`.
pub fn start_checks(
    build: Build,
    reports: PathBuf,
    scratch_saves: PathBuf,
    wake: impl Fn() + Send + 'static,
) -> Task {
    let log = reports.clone();
    Task::start(log, wake, move |ctx| {
        let mut worst = Some(0);
        for name in build.check_names() {
            if ctx.cancel.load(Ordering::SeqCst) {
                break;
            }
            let expected = std::fs::read_to_string(
                build.real.join(".build/checks").join(format!("{name}.out")),
            )
            .ok()
            .map(|t| Counts::of(&t).total())
            .filter(|n| *n > 0);
            ctx.send(Msg::CheckStart(name.clone(), expected));
            let _ = std::fs::remove_dir_all(&scratch_saves);
            std::fs::create_dir_all(&scratch_saves)
                .map_err(|e| format!("{}: {e}", scratch_saves.display()))?;
            let inv = build.check(&name, &scratch_saves)?;
            let report = reports.join(format!("{name}.out"));
            let mut counts = Counts::default();
            let code = ctx.run(command(&inv), &report, |l| {
                counts.line(l);
                ctx.send(Msg::Line(l.to_string()));
            })?;
            let _ = std::fs::remove_dir_all(&scratch_saves);
            if code != Some(0) {
                worst = code.or(Some(-1));
            }
            ctx.send(Msg::CheckDone(name, counts, code, report));
        }
        ctx.send(Msg::Exit(worst));
        Ok(())
    })
}

/// The running game.
pub struct Game {
    pub rx: Receiver<Option<i32>>,
    pub log: PathBuf,
    pub build: String,
    pub pid: u32,
}

/// Starts the game detached, its output in `log`; the receiver gets its
/// exit code when it ends.
pub fn start_game(
    inv: &Invocation,
    build: String,
    log: PathBuf,
    wake: impl Fn() + Send + 'static,
) -> Result<Game, String> {
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let out = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = command(inv);
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);
    let child: Child =
        start(&mut cmd).map_err(|e| format!("could not start {}: {e}", inv.program.display()))?;
    let pid = child.id();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut child = child;
        let code = child.wait().ok().and_then(|s| s.code());
        let _ = tx.send(code);
        wake();
    });
    Ok(Game {
        rx,
        log,
        build,
        pid,
    })
}

/// About how much a new build of each set writes (as `build-game.py`'s
/// `DISK_GB`), in GB.
pub fn build_size_gb(set: Set) -> u64 {
    match set {
        Set::Full => 45,
        Set::Starter => 15,
    }
}

/// The free bytes on the disk of `dir` (or of its nearest existing parent),
/// asked of Python, which the builder needs anyway.
pub fn free_bytes(python: &str, dir: &Path) -> Option<u64> {
    let there = dir.ancestors().find(|p| p.exists())?;
    let mut cmd = Command::new(python);
    cmd.args([
        "-c",
        "import shutil, sys; print(shutil.disk_usage(sys.argv[1]).free)",
    ])
    .arg(there)
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    detach(&mut cmd);
    let out = cmd.output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Why a build into `out` should not start, in words for the player: a
/// path with a space (the builder's last phase cannot use one), or too
/// little free space for a new build (`free`, when known). An earlier build
/// in `out` is only updated, so its space is not asked for again.
pub fn build_folder_problem(out: &Path, set: Set, free: Option<u64>) -> Option<String> {
    if out.to_string_lossy().contains(' ') {
        return Some(format!(
            "The build folder {} has a space in its path. Choose a builds folder without spaces: \
             the build's last phase cannot use such a path yet.",
            out.display()
        ));
    }
    let need = build_size_gb(set);
    let free_gb = free? / 1_000_000_000;
    (!out.join(".build").is_dir() && free_gb < need).then(|| {
        format!(
            "Only {free_gb} GB is free for {}; this build needs about {need} GB, plus about 15 GB \
             of temporary space while it runs. Free some space or choose another builds folder.",
            out.display()
        )
    })
}

/// The first words of the engine's usage text, which it prints after the
/// reason when it cannot start (a catalog it cannot read, for example).
const USAGE: &str = "Usage: viewer";

/// The game's log without the engine's usage text: that text is some
/// thousands of words and pushed the reason it follows out of view.
fn without_usage(text: &str) -> Vec<&str> {
    text.lines().take_while(|l| !l.starts_with(USAGE)).collect()
}

/// The last `lines` lines of the game's log, the usage text left out.
pub fn game_tail(path: &Path, lines: usize) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let all = without_usage(&text);
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// The game's own explanation of why it stopped: the last log line it
/// wrote as `ERROR: <sentence>` (no usable graphics device, for example),
/// else what its world or the game itself stopped on (a panic's words, on the
/// line after its place), else the line it wrote before its usage text.
pub fn game_error(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    if let Some(why) = text.lines().rev().find_map(|l| l.strip_prefix("ERROR: ")) {
        return Some(why.trim().to_string());
    }
    let mut lines = text.lines();
    if let Some(at) = lines.find_map(|l| {
        l.strip_prefix("thread '")?
            .split_once(" panicked at ")?
            .1
            .strip_suffix(':')
    }) {
        let words = lines.next().unwrap_or_default().trim();
        return Some(format!("{words} ({at})"));
    }
    if !text.lines().any(|l| l.starts_with(USAGE)) {
        return None;
    }
    without_usage(&text)
        .into_iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
}

/// Start `cmd`. Linux refuses a program file that is still open for writing,
/// which it also is for a moment in every child another thread starts while
/// the file is written (an engine just copied into a build): tried again for
/// two seconds.
fn start(cmd: &mut Command) -> std::io::Result<Child> {
    for _ in 0..40 {
        match cmd.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => return other,
        }
    }
    cmd.spawn()
}

/// Opens a folder in the system file manager.
pub fn open_folder(path: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(path);
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut cmd = Command::new(program);
    cmd.arg(path).stdout(Stdio::null()).stderr(Stdio::null());
    detach(&mut cmd);
    cmd.spawn()
        .map(drop)
        .map_err(|e| format!("could not run {program}: {e}"))
}

/// The source's current commit: a release folder's (its `RELEASE.json`),
/// else the source tree's (`git rev-parse HEAD`).
pub fn source_head(source: &Path) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(source.join("RELEASE.json")) {
        return serde_json::from_str::<serde_json::Value>(&text)
            .ok()?
            .get("commit")?
            .as_str()
            .map(String::from);
    }
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(source).args(["rev-parse", "HEAD"]);
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    detach(&mut cmd);
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::time::{Duration, Instant};

    #[test]
    fn the_builder_runs_one_phase_at_a_time() {
        let req = |phase| BuildRequest {
            python: "python3",
            source: Path::new("/src"),
            data: Path::new("/ffxi"),
            out: Path::new("/builds/game"),
            jobs: 3,
            temp: None,
            phase,
            set: Set::Full,
            hold_catalog: false,
        };
        let args = |cmd: &Command| {
            cmd.get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let env = |cmd: &Command, name: &str| {
            cmd.get_envs()
                .find(|(k, _)| *k == name)
                .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
        };
        let build = builder_command(&req(Phase::Playable));
        let a = args(&build);
        assert!(a.contains(&"--defer-certify".to_string()));
        assert!(!a.contains(&"--certify".to_string()));
        assert_eq!(env(&build, "CERTIFY_P"), None);
        let certify = builder_command(&req(Phase::Certify));
        let a = args(&certify);
        assert_eq!(a[a.len() - 2..], ["--progress-json", "--certify"]);
        assert!(a.windows(2).any(|w| w == ["--out", "/builds/game"]));
        assert_eq!(env(&certify, "CERTIFY_P").as_deref(), Some("4"));
        assert!(a.windows(2).any(|w| w == ["--set", "full"]));
        // An engine-only rebuild runs the engine step alone, and neither
        // defers nor runs certification.
        let engine = builder_command(&req(Phase::Engine));
        let a = args(&engine);
        assert_eq!(a[a.len() - 3..], ["--progress-json", "--only", "engine"]);
        assert!(!a.iter().any(|a| a.contains("certify")));
        assert_eq!(env(&engine, "CERTIFY_P"), None);
        // A starter build certifies as a starter build; a held run says so.
        let starter = builder_command(&BuildRequest {
            set: Set::Starter,
            hold_catalog: true,
            ..req(Phase::Playable)
        });
        let a = args(&starter);
        assert!(a.windows(2).any(|w| w == ["--set", "starter"]));
        assert_eq!(a.last().map(String::as_str), Some("--hold-catalog"));
    }

    /// Collect a task's messages until it exits. The cap only bounds a
    /// failure: the spawned shell can take a while to start when the whole
    /// suite runs at once, and a shorter wait was seen to return empty.
    fn drain(task: &Task) -> Vec<Msg> {
        let mut out = Vec::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            match task.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(m) => {
                    let end = matches!(m, Msg::Exit(_) | Msg::Error(_));
                    out.push(m);
                    if end {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        out
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_still_being_written_is_started_once_it_is_closed() {
        let dir = TestDir::new("busy");
        std::fs::create_dir_all(dir.path()).unwrap();
        let program = dir.path().join("engine");
        std::fs::write(&program, "#!/bin/sh\nexit 7\n").unwrap();
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&program, mode).unwrap();
        let open = std::fs::OpenOptions::new()
            .append(true)
            .open(&program)
            .unwrap();
        let closes = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(open);
        });
        let code = start(&mut Command::new(&program)).unwrap().wait().unwrap();
        assert_eq!(code.code(), Some(7));
        closes.join().unwrap();
    }

    #[test]
    fn checks_stream_count_and_report() {
        let dir = TestDir::new("checks");
        let build = dir.path().join("b");
        std::fs::create_dir_all(&build).unwrap();
        let launch = include_str!("../../../scripts/game-recipe/launch.json");
        std::fs::write(build.join("launch.json"), launch).unwrap();
        std::fs::write(build.join("world.areas"), "FFXI_AREAS_V1\n").unwrap();
        std::fs::write(
            build.join("engine"),
            "#!/bin/sh\n[ -d \"$FFXI_SAVE_DIR\" ] || exit 9\necho \"PASS $1\"\necho GAP g\n\
             [ \"$1\" = --check-content ] && { echo FAIL f >&2; exit 1; }\nexit 0\n",
        )
        .unwrap();
        std::fs::set_permissions(
            build.join("engine"),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let b = Build::inspect(&build).unwrap().unwrap();
        let task = start_checks(b, dir.path().join("reports"), dir.path().join("sv"), || {});
        let msgs = drain(&task);
        let done: Vec<_> = msgs
            .iter()
            .filter_map(|m| match m {
                Msg::CheckDone(n, c, code, _) => Some((n.clone(), *c, *code)),
                _ => None,
            })
            .collect();
        assert_eq!(
            done,
            [
                (
                    "catalog".into(),
                    Counts {
                        pass: 1,
                        gap: 1,
                        fail: 0
                    },
                    Some(0)
                ),
                (
                    "content".into(),
                    Counts {
                        pass: 1,
                        gap: 1,
                        fail: 1
                    },
                    Some(1)
                ),
                (
                    "event-inputs".into(),
                    Counts {
                        pass: 1,
                        gap: 1,
                        fail: 0
                    },
                    Some(0)
                ),
            ]
        );
        assert!(matches!(msgs.last(), Some(Msg::Exit(Some(1)))));
        let report = std::fs::read_to_string(dir.path().join("reports/content.out")).unwrap();
        assert!(report.contains("PASS --check-content") && report.contains("FAIL f"));
        assert!(!dir.path().join("sv").exists());
    }

    #[test]
    fn cancel_stops_the_whole_tree() {
        let dir = TestDir::new("cancel");
        let script = dir.path().join("build-game.py");
        std::fs::create_dir_all(dir.path().join("scripts")).unwrap();
        // A "builder" that starts a child and waits on it.
        std::fs::write(
            dir.path().join("scripts").join("build-game.py"),
            "import subprocess, sys\nprint('  start  a', flush=True)\n\
             subprocess.run(['sleep', '30'])\nprint('  done   a (30 s)')\n",
        )
        .unwrap();
        let _ = script;
        let out = dir.path().join("out");
        let req = BuildRequest {
            python: "python3",
            source: dir.path(),
            data: Path::new("/nonexistent-data"),
            out: &out,
            jobs: 1,
            temp: None,
            phase: Phase::Certify,
            set: Set::Full,
            hold_catalog: false,
        };
        let task = start_build(&req, dir.path().join("build.log"), || {});
        let first = task.rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(
            matches!(first, Msg::Line(ref l) if l == "  start  a"),
            "{first:?}"
        );
        let t = Instant::now();
        task.cancel();
        let msgs = drain(&task);
        assert!(t.elapsed() < Duration::from_secs(10));
        assert!(matches!(msgs.last(), Some(Msg::Exit(_))));
        assert!(!msgs
            .iter()
            .any(|m| matches!(m, Msg::Line(l) if l.contains("done"))));
    }

    #[test]
    fn a_build_folder_with_a_space_or_too_little_room_is_refused() {
        let dir = TestDir::new("folder-check");
        let gb = 1_000_000_000;
        let spaced = dir.path().join("my games/build");
        assert!(build_folder_problem(&spaced, Set::Full, Some(100 * gb))
            .unwrap()
            .contains("space in its path"));
        let out = dir.path().join("build");
        assert!(build_folder_problem(&out, Set::Full, Some(30 * gb))
            .unwrap()
            .contains("Only 30 GB"));
        assert_eq!(
            build_folder_problem(&out, Set::Starter, Some(30 * gb)),
            None
        );
        assert_eq!(build_folder_problem(&out, Set::Full, None), None);
        // An earlier build is updated in place.
        std::fs::create_dir_all(out.join(".build")).unwrap();
        assert_eq!(build_folder_problem(&out, Set::Full, Some(30 * gb)), None);
        assert!(free_bytes("python3", &dir.path().join("not/yet")).is_some_and(|f| f > 0));
    }

    #[test]
    fn the_game_runs_detached_and_reports_its_exit() {
        let dir = TestDir::new("game");
        let inv = Invocation {
            program: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "echo hello; echo 'ERROR: No usable graphics device.' >&2; exit 3".into(),
            ],
            env: vec![],
            cwd: dir.path().to_path_buf(),
        };
        let game = start_game(&inv, "b".into(), dir.path().join("logs/game.log"), || {}).unwrap();
        assert_eq!(
            game.rx.recv_timeout(Duration::from_secs(10)).unwrap(),
            Some(3)
        );
        assert_eq!(
            game_tail(&game.log, 8),
            "hello\nERROR: No usable graphics device."
        );
        assert_eq!(
            game_error(&game.log).as_deref(),
            Some("No usable graphics device.")
        );
    }

    #[test]
    fn a_panic_is_the_games_error() {
        let dir = TestDir::new("panic");
        let log = dir.path().join("game.log");
        std::fs::write(
            &log,
            "[x INFO viewer] hello\n\nthread 'world-host' (812) panicked at crates/a/src/b.rs:12:5:\nno such pose\nnote: run with `RUST_BACKTRACE=1`\n[x WARN viewer::play] host command rejected\n",
        )
        .unwrap();
        assert_eq!(
            game_error(&log).as_deref(),
            Some("no such pose (crates/a/src/b.rs:12:5)")
        );
    }

    #[test]
    fn the_reason_before_the_usage_text_is_the_games_error() {
        let dir = TestDir::new("usage");
        let log = dir.path().join("game.log");
        std::fs::write(
            &log,
            "loading\nOpen area catalog world.areas: not found\nUsage: viewer [--version | ...]\nOptional --connections ...\nPlay controls: ...\n",
        )
        .unwrap();
        assert_eq!(
            game_error(&log).as_deref(),
            Some("Open area catalog world.areas: not found")
        );
        assert_eq!(
            game_tail(&log, 6),
            "loading\nOpen area catalog world.areas: not found"
        );
        // A log without the usage text names no reason of its own.
        std::fs::write(&log, "loading\nthe window closed\n").unwrap();
        assert_eq!(game_error(&log), None);
        assert_eq!(game_tail(&log, 1), "the window closed");
    }
}
