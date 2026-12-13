//! The builds in the builds folder, the current one, and how each starts.
//!
//! A build is a folder with a `launch.json` (scripts/build-game.py), or,
//! before launch.json existed, a folder with `play.sh`, `engine` and
//! `.build/build.json`, or the older layout with `play-wave-e.sh` and
//! `manifest.json`. The last two are started through their own script, which
//! needs a Unix shell.
use crate::launch::{Invocation, LaunchFile};
use crate::paths::real_dir;
use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Launch(LaunchFile),
    /// Started through its own shell script (`play.sh` or `play-wave-e.sh`),
    /// with these `--check-<name>` modes.
    Script {
        script: String,
        checks: Vec<String>,
    },
}

/// The areas a build holds (`scripts/build-game.py --set`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    /// The whole world.
    Full,
    /// The start towns and the areas around them; the others are listed in
    /// `world.pending` until a `--set full` run over the same folder.
    Starter,
}

impl Set {
    pub fn arg(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Starter => "starter",
        }
    }
}

/// The areas `.build/build.json` counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Areas {
    pub built: usize,
    pub pending: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// The folder's name in the builds folder.
    pub name: String,
    /// The folder as listed (possibly a symbolic link).
    pub path: PathBuf,
    /// The folder without symlinks; the engine runs from here.
    pub real: PathBuf,
    pub kind: Kind,
    /// From `.build/build.json`: the game version it was built from
    /// (builders before 0.140 wrote none).
    pub version: Option<String>,
    /// From `.build/build.json`, when the builder wrote one.
    pub source_commit: Option<String>,
    pub source_clean: Option<bool>,
    /// A complete build (`.build/build.json` lists every step, or the legacy
    /// layout); `false` for an interrupted or `--only` build.
    pub finished: bool,
    /// Playable, but scene certification has not finished: build.json says
    /// `"certified": false` (builds from before the phase say nothing and
    /// are certified). Its cutscenes play on the non-strict path until the
    /// builder's `--certify` phase ends and the game starts again.
    pub certification_pending: bool,
    /// From build.json `set`; a build without one holds the whole world.
    pub set: Set,
    /// From build.json `areas`, when the builder wrote it.
    pub areas: Option<Areas>,
}

impl Build {
    /// `Ok(None)` when the folder is not a build.
    pub fn inspect(path: &Path) -> Result<Option<Self>, String> {
        if !path.is_dir() {
            return Ok(None);
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let real = real_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let record = std::fs::read_to_string(real.join(".build/build.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let kind = if let Some(launch) = LaunchFile::read(&real)? {
            Kind::Launch(launch)
        } else if real.join("play.sh").is_file()
            && real.join("engine").is_file()
            && record.is_some()
        {
            Kind::Script {
                script: "play.sh".into(),
                checks: vec!["catalog".into(), "content".into(), "event-inputs".into()],
            }
        } else if real.join("play-wave-e.sh").is_file() && real.join("manifest.json").is_file() {
            Kind::Script {
                script: "play-wave-e.sh".into(),
                checks: vec!["content".into()],
            }
        } else {
            return Ok(None);
        };
        let field = |k: &str| record.as_ref().and_then(|r| r.get(k).cloned());
        let finished = match (&kind, &record) {
            (Kind::Script { script, .. }, _) if script == "play-wave-e.sh" => true,
            (_, Some(_)) => {
                field("steps")
                    .and_then(|s| s.as_array().map(|a| a.len()))
                    .unwrap_or(0)
                    > 0
                    // The builder runs no package checks on Windows (they
                    // start through play.sh), so its record says playable.
                    && (real.join(".build/checks").is_dir()
                        || field("playable") == Some(serde_json::Value::Bool(true)))
            }
            (_, None) => false,
        };
        let certification_pending = field("certified") == Some(serde_json::Value::Bool(false));
        let set = match field("set").as_ref().and_then(|v| v.as_str()) {
            Some("starter") => Set::Starter,
            _ => Set::Full,
        };
        let areas = field("areas").and_then(|a| {
            let n = |k: &str| a.get(k)?.as_u64().map(|n| n as usize);
            Some(Areas {
                built: n("built")?,
                pending: n("pending")?,
            })
        });
        Ok(Some(Self {
            name,
            path: path.to_path_buf(),
            version: field("version").and_then(|v| v.as_str().map(String::from)),
            source_commit: field("source_commit").and_then(|v| v.as_str().map(String::from)),
            source_clean: field("source_clean").and_then(|v| v.as_bool()),
            real,
            kind,
            finished,
            certification_pending,
            set,
            areas,
        }))
    }

    /// The name the saves record as last played with (`saves.last-build`):
    /// the build's real folder name, with `+starter` while it holds the
    /// starter set, so the first Play once the whole world is in place backs
    /// the saves up first, as a new build does.
    pub fn play_identity(&self) -> String {
        let name = self
            .real
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.name.clone());
        match self.set {
            Set::Full => name,
            Set::Starter => format!("{name}{STARTER_SUFFIX}"),
        }
    }

    pub fn check_names(&self) -> Vec<String> {
        match &self.kind {
            Kind::Launch(l) => l.check_names(),
            Kind::Script { checks, .. } => checks.clone(),
        }
    }

    /// Whether this platform can start the build (scripts need a Unix shell).
    pub fn runnable(&self) -> Result<(), String> {
        match &self.kind {
            // The catalog is written last: without it the bake stopped
            // part-way and the engine has no world to open.
            Kind::Launch(l) if l.catalog(&self.real).is_some_and(|c| !c.is_file()) => Err(format!(
                "{} is not finished building (it has no area catalog yet); open Build / update and build it again: finished steps are kept",
                self.name
            )),
            Kind::Launch(_) => Ok(()),
            Kind::Script { script, .. } if cfg!(windows) => Err(format!(
                "{} predates launch.json and starts through {script}, which needs Linux; rebuild it",
                self.name
            )),
            Kind::Script { .. } => Ok(()),
        }
    }

    pub fn play(&self, saves: &Path) -> Result<Invocation, String> {
        self.runnable()?;
        match &self.kind {
            Kind::Launch(l) => l.play(&self.real, saves),
            Kind::Script { script, .. } => Ok(self.script(script, None, saves)),
        }
    }

    pub fn check(&self, name: &str, saves: &Path) -> Result<Invocation, String> {
        self.runnable()?;
        match &self.kind {
            Kind::Launch(l) => l.check(name, &self.real, saves),
            Kind::Script { script, checks } => {
                if !checks.iter().any(|c| c == name) {
                    return Err(format!("{} has no {name} check", self.name));
                }
                Ok(self.script(script, Some(name), saves))
            }
        }
    }

    /// The saves check with `saves` (a copy) as the saves folder; an error
    /// when the build has none (made before it, or an older layout). For a
    /// build made to replace `previous` (the build in use) the copy's saves
    /// first move from `previous`'s areas to this build's when the engine
    /// can (`save_rebase` in its launch file).
    pub fn save_check_after(
        &self,
        saves: &Path,
        previous: Option<&Build>,
    ) -> Result<Invocation, String> {
        self.runnable()?;
        let catalog = previous.and_then(Build::catalog);
        match &self.kind {
            Kind::Launch(l) => l.save_check_after(&self.real, saves, catalog.as_deref()),
            Kind::Script { .. } => None,
        }
        .unwrap_or_else(|| {
            Err(format!(
                "{} has no saves check (it was built before the launcher could check saves)",
                self.name
            ))
        })
    }

    /// The catalog the build plays (`--areas` of its launch file).
    pub fn catalog(&self) -> Option<PathBuf> {
        match &self.kind {
            Kind::Launch(l) => l.catalog(&self.real),
            Kind::Script { .. } => None,
        }
    }

    /// Moving the saves in `saves` from `previous`'s areas to this build's;
    /// `None` when this build's engine cannot or `previous` has no catalog.
    pub fn save_rebase(
        &self,
        saves: &Path,
        previous: &Build,
    ) -> Option<Result<Invocation, String>> {
        if let Err(e) = self.runnable() {
            return Some(Err(e));
        }
        let catalog = previous.catalog()?;
        match &self.kind {
            Kind::Launch(l) => l.save_rebase(&self.real, saves, &catalog),
            Kind::Script { .. } => None,
        }
    }

    /// The install digest the builder recorded for this build: `install` in
    /// `.build/build.json`, else the one every step record agrees on. `None`
    /// for a build made before the builder kept it, or when records differ.
    pub fn recorded_install(&self) -> Option<String> {
        recorded_install(&self.real)
    }

    fn script(&self, script: &str, check: Option<&str>, saves: &Path) -> Invocation {
        Invocation {
            program: self.real.join(script),
            args: check
                .map(|c| vec![OsString::from(format!("--check-{c}"))])
                .unwrap_or_default(),
            env: vec![("FFXI_SAVE_DIR".into(), saves.as_os_str().to_owned())],
            cwd: self.real.clone(),
        }
    }

    /// The build's title art cache, for the launcher's background.
    pub fn title_art(&self) -> Option<PathBuf> {
        let path = match &self.kind {
            Kind::Launch(l) => l.env_path("FFXI_UI_TITLE", &self.real)?,
            Kind::Script { .. } => self.real.join("ui").join("title.art"),
        };
        path.is_file().then_some(path)
    }

    /// The engine file, for "built at" times.
    pub fn engine(&self) -> PathBuf {
        match &self.kind {
            Kind::Launch(l) => self.real.join(&l.engine),
            Kind::Script { .. } => self.real.join("engine"),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match &self.kind {
            Kind::Launch(_) => "launch.json",
            Kind::Script { script, .. } if script == "play.sh" => "play.sh (no launch.json)",
            Kind::Script { .. } => "older package (script)",
        }
    }
}

/// What [`Build::play_identity`] adds for a starter build.
pub const STARTER_SUFFIX: &str = "+starter";

/// Every build in `dir`, in natural name order (v9 before v10); folders that
/// fail to read are returned as errors beside them.
pub fn list(dir: &Path) -> (Vec<Build>, Vec<String>) {
    let mut builds = Vec::new();
    let mut errors = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (builds, vec![format!("cannot read {}", dir.display())]);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        match Build::inspect(&entry.path()) {
            Ok(Some(build)) => builds.push(build),
            Ok(None) => {}
            Err(e) => errors.push(e),
        }
    }
    builds.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    (builds, errors)
}

/// The install digests the step records of the build in `real` keep
/// (`.build/<step>.json`, `install`).
pub fn step_installs(real: &Path) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(real.join(".build")) else {
        return found;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".json") || name == "build.json" {
            continue;
        }
        let install = std::fs::read_to_string(entry.path())
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("install")?.as_str().map(String::from));
        found.extend(install);
    }
    found
}

/// See [`Build::recorded_install`].
pub fn recorded_install(real: &Path) -> Option<String> {
    let record = std::fs::read_to_string(real.join(".build/build.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if let Some(install) = record
        .as_ref()
        .and_then(|r| r.get("install")?.as_str().map(String::from))
    {
        return Some(install);
    }
    let steps = step_installs(real);
    (steps.len() == 1).then(|| steps.into_iter().next().unwrap())
}

/// Compares names with runs of digits as numbers.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        match (a.first(), b.first()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na = a.iter().take_while(|c| c.is_ascii_digit()).count();
                let nb = b.iter().take_while(|c| c.is_ascii_digit()).count();
                let (da, db) = (trim_zeros(&a[..na]), trim_zeros(&b[..nb]));
                let order = da.len().cmp(&db.len()).then(da.cmp(db));
                if order != Ordering::Equal {
                    return order;
                }
                a = &a[na..];
                b = &b[nb..];
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                a = &a[1..];
                b = &b[1..];
            }
        }
    }
}

fn trim_zeros(d: &[u8]) -> &[u8] {
    let n = d.iter().take_while(|c| **c == b'0').count();
    &d[n.min(d.len().saturating_sub(1))..]
}

/// A symbolic link naming the current build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentLink {
    pub link: PathBuf,
    /// The build it points at, when it points at one of `builds`.
    pub build: Option<String>,
}

/// The configured link, else the one link in the parent of `builds_dir`
/// that points at one of the builds.
pub fn current_link(
    builds_dir: &Path,
    configured: Option<&Path>,
    builds: &[Build],
) -> Option<CurrentLink> {
    let target_of = |link: &Path| {
        let real = real_dir(link).ok()?;
        builds
            .iter()
            .find(|b| b.real == real)
            .map(|b| b.name.clone())
    };
    if let Some(link) = configured {
        return std::fs::symlink_metadata(link)
            .ok()
            .filter(|m| m.file_type().is_symlink())
            .map(|_| CurrentLink {
                link: link.to_path_buf(),
                build: target_of(link),
            });
    }
    let parent = builds_dir.parent()?;
    let mut found = Vec::new();
    for entry in std::fs::read_dir(parent).ok()?.flatten() {
        let is_link = entry.file_type().map(|t| t.is_symlink()).unwrap_or(false);
        if is_link {
            if let Some(build) = target_of(&entry.path()) {
                found.push(CurrentLink {
                    link: entry.path(),
                    build: Some(build),
                });
            }
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Points `link` at `target`, replacing it in one step (a new link renamed
/// over the old one).
#[cfg(unix)]
pub fn set_link(link: &Path, target: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", link.display());
    let tmp = link.with_file_name(format!(
        "{}.new",
        link.file_name().unwrap_or_default().to_string_lossy()
    ));
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(target, &tmp).map_err(fail)?;
    std::fs::rename(&tmp, link).map_err(fail)
}

#[cfg(not(unix))]
pub fn set_link(link: &Path, _target: &Path) -> Result<(), String> {
    Err(format!(
        "{}: updating a symbolic link is supported on Linux only",
        link.display()
    ))
}

/// What deleting a build removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Removal {
    /// The build is a link in the builds folder: only the link goes, and
    /// the folder it names stays.
    Link(PathBuf),
    /// The build's folder and everything in it.
    Folder(PathBuf),
}

/// What deleting `build` removes, or why it is refused. Only an entry of
/// `builds_dir` itself is ever removed, and never a folder that holds one
/// of the `kept` folders (the saves, the source tree, the install, the
/// logs, the temporary folder): a build folder must not take them with it.
pub fn removal(
    build: &Build,
    builds_dir: &Path,
    kept: &[(&str, PathBuf)],
) -> Result<Removal, String> {
    let real = |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
    let parent = build
        .path
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", build.path.display()))?;
    if real(parent)? != real(builds_dir)? {
        return Err(format!(
            "{} is not in the builds folder",
            build.path.display()
        ));
    }
    let meta = std::fs::symlink_metadata(&build.path)
        .map_err(|e| format!("{}: {e}", build.path.display()))?;
    if meta.file_type().is_symlink() {
        return Ok(Removal::Link(build.path.clone()));
    }
    if !meta.is_dir() {
        return Err(format!("{} is not a folder", build.path.display()));
    }
    let folder = real(&build.path)?;
    for (what, path) in kept {
        // A folder that does not exist yet cannot be inside the build.
        if let Ok(path) = std::fs::canonicalize(path) {
            if path.starts_with(&folder) {
                return Err(format!(
                    "{} holds {what} ({}); move it out first",
                    build.name,
                    path.display()
                ));
            }
        }
    }
    Ok(Removal::Folder(folder))
}

/// Removes what [`removal`] named. A link inside the folder is removed as
/// a link: what it names stays.
pub fn remove(removal: &Removal) -> Result<(), String> {
    match removal {
        Removal::Link(link) => std::fs::remove_file(link)
            .or_else(|_| std::fs::remove_dir(link))
            .map_err(|e| format!("{}: {e}", link.display())),
        Removal::Folder(folder) => {
            std::fs::remove_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;

    /// Deleting a build removes its folder only: not a folder outside the
    /// builds folder, not one that holds the saves, and of a linked build
    /// only the link.
    #[test]
    fn deleting_a_build_removes_its_folder_and_nothing_else() {
        let dir = TestDir::new("builds-delete");
        let root = dir.path().join("builds");
        launch_build(&root.join("game-v1"));
        launch_build(&root.join("game-v2"));
        let elsewhere = dir.path().join("elsewhere");
        launch_build(&elsewhere);
        let saves = root.join("game-v2/saves");
        fs::create_dir_all(&saves).unwrap();
        let build = |p: &Path| Build::inspect(p).unwrap().unwrap();
        let kept = [
            ("your saves", saves.clone()),
            ("x", dir.path().join("absent")),
        ];

        let outside = removal(&build(&elsewhere), &root, &kept).unwrap_err();
        assert!(outside.contains("not in the builds folder"), "{outside}");
        let holds = removal(&build(&root.join("game-v2")), &root, &kept).unwrap_err();
        assert!(holds.contains("holds your saves"), "{holds}");

        let plan = removal(&build(&root.join("game-v1")), &root, &kept).unwrap();
        assert_eq!(
            plan,
            Removal::Folder(fs::canonicalize(root.join("game-v1")).unwrap())
        );
        remove(&plan).unwrap();
        assert!(!root.join("game-v1").exists());
        assert!(saves.is_dir() && elsewhere.join("launch.json").is_file());

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&elsewhere, root.join("linked")).unwrap();
            let plan = removal(&build(&root.join("linked")), &root, &kept).unwrap();
            assert_eq!(plan, Removal::Link(root.join("linked")));
            remove(&plan).unwrap();
            assert!(fs::symlink_metadata(root.join("linked")).is_err());
            assert!(elsewhere.join("launch.json").is_file(), "the target stays");
        }
    }

    fn launch_build(dir: &Path) {
        fs::create_dir_all(dir.join(".build/checks")).unwrap();
        fs::create_dir_all(dir.join("ui")).unwrap();
        fs::write(dir.join("world.areas"), "FFXI_AREAS_V1\n").unwrap();
        fs::write(
            dir.join("launch.json"),
            include_str!("../../../scripts/game-recipe/launch.json"),
        )
        .unwrap();
        fs::write(
            dir.join(".build/build.json"),
            r#"{"version": "0.140.0", "source_commit": "abc", "source_clean": true, "steps": ["engine"]}"#,
        )
        .unwrap();
    }

    #[test]
    fn a_build_without_its_catalog_does_not_start() {
        let dir = TestDir::new("no-catalog");
        let root = dir.path().join("game");
        launch_build(&root);
        let build = Build::inspect(&root).unwrap().unwrap();
        assert!(build.runnable().is_ok());
        fs::remove_file(root.join("world.areas")).unwrap();
        let why = build.runnable().unwrap_err();
        assert!(why.contains("not finished building"), "{why}");
        assert!(build.play(Path::new("saves")).is_err());
    }

    #[test]
    fn a_record_that_says_playable_is_finished_without_checks() {
        let dir = TestDir::new("playable");
        let root = dir.path().join("game");
        launch_build(&root);
        fs::remove_dir_all(root.join(".build/checks")).unwrap();
        assert!(!Build::inspect(&root).unwrap().unwrap().finished);
        fs::write(
            root.join(".build/build.json"),
            r#"{"steps": ["engine"], "playable": true}"#,
        )
        .unwrap();
        assert!(Build::inspect(&root).unwrap().unwrap().finished);
    }

    #[test]
    fn lists_every_kind_in_natural_order() {
        let dir = TestDir::new("builds");
        let root = dir.path();
        launch_build(&root.join("game-v10"));
        launch_build(&root.join("game-v9"));
        let script = root.join("old-v2");
        fs::create_dir_all(script.join(".build")).unwrap();
        for f in ["play.sh", "engine"] {
            fs::write(script.join(f), "").unwrap();
        }
        fs::write(script.join(".build/build.json"), r#"{"steps": []}"#).unwrap();
        let legacy = root.join("older-v1");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("play-wave-e.sh"), "").unwrap();
        fs::write(legacy.join("manifest.json"), "{}").unwrap();
        fs::create_dir_all(root.join("not-a-build")).unwrap();
        fs::write(root.join("file.txt"), "").unwrap();
        let broken = root.join("broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join("launch.json"), "{").unwrap();

        let (builds, errors) = list(root);
        let names: Vec<_> = builds.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["game-v9", "game-v10", "old-v2", "older-v1"]);
        assert_eq!(errors.len(), 1);
        assert!(matches!(builds[0].kind, Kind::Launch(_)));
        assert_eq!(builds[0].source_commit.as_deref(), Some("abc"));
        assert_eq!(builds[0].version.as_deref(), Some("0.140.0"));
        assert!(builds[0].finished);
        assert!(!builds[0].certification_pending);
        assert!(!builds[2].finished);
        assert_eq!(
            builds[2].check_names(),
            ["catalog", "content", "event-inputs"]
        );
        assert_eq!(builds[3].check_names(), ["content"]);
        assert!(builds[0].title_art().is_none());
        fs::write(root.join("game-v9/ui/title.art"), "").unwrap();
        let (builds, _) = list(root);
        assert_eq!(
            builds[0].title_art(),
            Some(builds[0].real.join("ui").join("title.art"))
        );
        let play = builds[0].play(Path::new("/s")).unwrap();
        assert_eq!(play.program, builds[0].real.join("engine"));
        if cfg!(unix) {
            let check = builds[3].check("content", Path::new("/s")).unwrap();
            assert_eq!(check.program, builds[3].real.join("play-wave-e.sh"));
            assert_eq!(check.args, [OsString::from("--check-content")]);
            assert!(builds[3].check("catalog", Path::new("/s")).is_err());
        } else {
            assert!(builds[3].play(Path::new("/s")).is_err());
        }
    }

    #[test]
    fn certification_pending_comes_from_build_json() {
        let dir = TestDir::new("certify");
        let root = dir.path();
        let record = |name: &str, extra: &str| {
            launch_build(&root.join(name));
            fs::write(
                root.join(name).join(".build/build.json"),
                format!(r#"{{"steps": ["engine", "certify:events/strict-scenes.txt"]{extra}}}"#),
            )
            .unwrap();
        };
        record("pending", r#", "playable": true, "certified": false"#);
        record("certified", r#", "playable": true, "certified": true"#);
        record("before-the-phase", "");
        let (builds, _) = list(root);
        let by = |n: &str| builds.iter().find(|b| b.name == n).unwrap();
        // Pending is still finished (playable), and plays as before.
        assert!(by("pending").finished && by("pending").certification_pending);
        assert!(by("pending").play(Path::new("/s")).is_ok());
        assert!(!by("certified").certification_pending);
        assert!(!by("before-the-phase").certification_pending);
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["v10", "v9", "v100", "v09b", "a", "v9a"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["a", "v9", "v9a", "v09b", "v10", "v100"]);
        assert_eq!(natural_cmp("x-0", "x-00"), Ordering::Equal);
    }

    #[cfg(unix)]
    #[test]
    fn resolves_symlinked_builds_and_the_current_link() {
        let dir = TestDir::new("links");
        let root = dir.path();
        let store = root.join("store");
        launch_build(&store.join("one"));
        launch_build(&store.join("two"));
        let builds_dir = root.join("games/builds");
        fs::create_dir_all(&builds_dir).unwrap();
        std::os::unix::fs::symlink(store.join("one"), builds_dir.join("one")).unwrap();
        std::os::unix::fs::symlink(store.join("two"), builds_dir.join("two")).unwrap();
        let (builds, _) = list(&builds_dir);
        assert_eq!(builds.len(), 2);
        assert_eq!(builds[0].real, real_dir(&store.join("one")).unwrap());
        // The play command runs from the real folder, not through the link.
        let play = builds[0].play(Path::new("/s")).unwrap();
        assert!(play.program.starts_with(&builds[0].real));

        assert_eq!(current_link(&builds_dir, None, &builds), None);
        let link = root.join("games/current");
        std::os::unix::fs::symlink(store.join("one"), &link).unwrap();
        let found = current_link(&builds_dir, None, &builds).unwrap();
        assert_eq!(found.link, link);
        assert_eq!(found.build.as_deref(), Some("one"));
        set_link(&link, &builds[1].real).unwrap();
        let found = current_link(&builds_dir, Some(&link), &builds).unwrap();
        assert_eq!(found.build.as_deref(), Some("two"));
        // Two links to builds: ambiguous unless configured.
        std::os::unix::fs::symlink(store.join("one"), root.join("games/other")).unwrap();
        assert_eq!(current_link(&builds_dir, None, &builds), None);
        assert_eq!(
            current_link(&builds_dir, Some(&root.join("nope")), &builds),
            None
        );
    }
}
