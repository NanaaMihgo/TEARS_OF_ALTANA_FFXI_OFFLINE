//! A build's launch description (`launch.json`, written by
//! scripts/build-game.py from scripts/game-recipe/launch.json) and the
//! command lines made from it.
//!
//! ```json
//! { "format": 1, "engine": "engine", "saves_env": "FFXI_SAVE_DIR",
//!   "env": { "FFXI_CAMPAIGN": "sandoria", "FFXI_ZONE_LINES": "{build}/ui/zone.lines",
//!            "FFXI_BATTLE_EFFECTS": ["{build}/ui/combat.effects", "{build}/ui/battle.effects"] },
//!   "args": ["--areas", "{build}/world.areas"],
//!   "checks": { "content": ["--check-content", "{build}/world.areas"] } }
//! ```
//!
//! A value that begins with `{build}/` is a path inside the build folder; a
//! list is a path list joined with the platform's separator (`:` or `;`, as
//! the engine's `std::env::split_paths` reads it). Anything else is literal.
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "launch.json";
const BUILD: &str = "{build}/";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LaunchFile {
    pub format: u32,
    pub engine: String,
    pub saves_env: String,
    #[serde(default)]
    pub env: BTreeMap<String, EnvValue>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub checks: BTreeMap<String, Vec<String>>,
    /// The engine's arguments that check a copy of the player's saves
    /// against the build (`--check-saves`); absent in builds made before it.
    #[serde(default)]
    pub save_check: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum EnvValue {
    One(String),
    List(Vec<String>),
}

/// One program to run: what, with which arguments and environment, where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Set on top of the launcher's own environment.
    pub env: Vec<(String, OsString)>,
    pub cwd: PathBuf,
}

impl LaunchFile {
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: Self =
            serde_json::from_str(text).map_err(|e| format!("{FILE} is not valid: {e}"))?;
        if file.format != FORMAT {
            return Err(format!(
                "{FILE} has format {}, this launcher reads format {FORMAT}; update the launcher",
                file.format
            ));
        }
        let plain =
            |s: &str| !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':']);
        if !plain(&file.engine) {
            return Err(format!(
                "{FILE}: the engine must be a file name in the build"
            ));
        }
        let name_ok = |s: &str| {
            s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && s.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        };
        if !name_ok(&file.saves_env) {
            return Err(format!("{FILE}: bad saves_env {:?}", file.saves_env));
        }
        // The saves folder is the player's choice; a build may not set it.
        if file.env.contains_key(&file.saves_env) {
            return Err(format!("{FILE}: env may not set {}", file.saves_env));
        }
        if let Some(name) = file.env.keys().find(|k| !name_ok(k)) {
            return Err(format!("{FILE}: bad variable name {name:?}"));
        }
        if let Some(name) = file
            .checks
            .keys()
            .find(|k| k.is_empty() || !k.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        {
            return Err(format!("{FILE}: bad check name {name:?}"));
        }
        // Every value must resolve; a bad path is reported now, not at Play.
        let probe = Path::new("build");
        for value in file.env.values() {
            resolve_env(value, probe)?;
        }
        for arg in file
            .args
            .iter()
            .chain(file.checks.values().flatten())
            .chain(file.save_check.iter().flatten())
        {
            resolve(arg, probe)?;
        }
        Ok(file)
    }

    pub fn read(build: &Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(build.join(FILE)) {
            Ok(text) => Self::parse(&text).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", build.join(FILE).display())),
        }
    }

    /// The engine started to play, for the build folder `root` (already
    /// resolved without symlinks) and the saves folder.
    pub fn play(&self, root: &Path, saves: &Path) -> Result<Invocation, String> {
        self.invocation(&self.args, root, saves)
    }

    /// One check mode (`catalog`, `content`, `event-inputs`).
    pub fn check(&self, name: &str, root: &Path, saves: &Path) -> Result<Invocation, String> {
        let args = self
            .checks
            .get(name)
            .ok_or_else(|| format!("this build has no {name} check"))?;
        self.invocation(args, root, saves)
    }

    /// The saves check, run with `saves` (a copy of the player's saves) as
    /// the saves folder; `None` when the build has none.
    pub fn save_check(&self, root: &Path, saves: &Path) -> Option<Result<Invocation, String>> {
        let args = self.save_check.as_ref()?;
        Some(self.invocation(args, root, saves))
    }

    pub fn check_names(&self) -> Vec<String> {
        self.checks.keys().cloned().collect()
    }

    /// The build file a variable names (`FFXI_UI_TITLE` for the title art).
    pub fn env_path(&self, name: &str, root: &Path) -> Option<PathBuf> {
        match self.env.get(name)? {
            EnvValue::One(v) if v.starts_with(BUILD) => resolve(v, root).ok().map(PathBuf::from),
            _ => None,
        }
    }

    fn invocation(&self, args: &[String], root: &Path, saves: &Path) -> Result<Invocation, String> {
        let mut env = vec![(self.saves_env.clone(), saves.as_os_str().to_owned())];
        for (name, value) in &self.env {
            env.push((name.clone(), resolve_env(value, root)?));
        }
        Ok(Invocation {
            program: root.join(&self.engine),
            args: args
                .iter()
                .map(|a| resolve(a, root))
                .collect::<Result<_, _>>()?,
            env,
            cwd: root.to_path_buf(),
        })
    }
}

/// A value with `{build}/` replaced by the build folder.
pub fn resolve(value: &str, root: &Path) -> Result<OsString, String> {
    let Some(rel) = value.strip_prefix(BUILD) else {
        if value.contains("{build}") {
            return Err(format!("{FILE}: {{build}} must begin the value: {value:?}"));
        }
        return Ok(OsString::from(value));
    };
    let mut path = root.to_path_buf();
    for part in rel.split('/') {
        let ok = matches!(
            Path::new(part).components().next(),
            Some(Component::Normal(_))
        ) && Path::new(part).components().count() == 1
            && !part.contains('\\');
        if !ok {
            return Err(format!("{FILE}: unsupported build path {value:?}"));
        }
        path.push(part);
    }
    Ok(path.into_os_string())
}

fn resolve_env(value: &EnvValue, root: &Path) -> Result<OsString, String> {
    match value {
        EnvValue::One(v) => resolve(v, root),
        EnvValue::List(items) => {
            let paths: Vec<OsString> = items
                .iter()
                .map(|v| resolve(v, root))
                .collect::<Result<_, _>>()?;
            std::env::join_paths(paths).map_err(|e| format!("{FILE}: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "about": "ignored",
      "format": 1, "engine": "engine", "saves_env": "FFXI_SAVE_DIR",
      "env": {"FFXI_CAMPAIGN": "sandoria", "FFXI_ZONE_LINES": "{build}/ui/zone.lines",
              "FFXI_LIST": ["{build}/a.x", "{build}/b/c.x"]},
      "args": ["--areas", "{build}/world.areas"],
      "checks": {"content": ["--check-content", "{build}/world.areas"],
                 "event-inputs": ["--check-event-inputs"]}
    }"#;

    #[test]
    fn resolves_paths_against_the_build() {
        let launch = LaunchFile::parse(SAMPLE).unwrap();
        let root = Path::new("/games/g");
        let saves = Path::new("/saves");
        let play = launch.play(root, saves).unwrap();
        assert_eq!(play.program, root.join("engine"));
        assert_eq!(play.cwd, root);
        assert_eq!(
            play.args,
            vec![OsString::from("--areas"), root.join("world.areas").into()]
        );
        let env: BTreeMap<_, _> = play.env.into_iter().collect();
        assert_eq!(env["FFXI_SAVE_DIR"], OsString::from("/saves"));
        assert_eq!(env["FFXI_CAMPAIGN"], OsString::from("sandoria"));
        assert_eq!(
            env["FFXI_ZONE_LINES"],
            root.join("ui").join("zone.lines").into_os_string()
        );
        let list: Vec<PathBuf> = std::env::split_paths(&env["FFXI_LIST"]).collect();
        assert_eq!(list, vec![root.join("a.x"), root.join("b").join("c.x")]);
        let check = launch.check("content", root, saves).unwrap();
        assert_eq!(check.args[0], OsString::from("--check-content"));
        assert!(launch.check("catalog", root, saves).is_err());
        assert_eq!(launch.check_names(), ["content", "event-inputs"]);
        assert_eq!(
            launch.env_path("FFXI_ZONE_LINES", root),
            Some(root.join("ui").join("zone.lines"))
        );
        assert_eq!(launch.env_path("FFXI_CAMPAIGN", root), None);
    }

    #[test]
    fn refuses_what_it_cannot_run_safely() {
        let with = |from: &str, to: &str| LaunchFile::parse(&SAMPLE.replace(from, to));
        assert!(with("\"format\": 1", "\"format\": 2")
            .unwrap_err()
            .contains("format 2"));
        assert!(with("\"engine\": \"engine\"", "\"engine\": \"../engine\"").is_err());
        assert!(with("\"engine\": \"engine\"", "\"engine\": \"C:engine\"").is_err());
        assert!(with("{build}/ui/zone.lines", "{build}/../zone.lines").is_err());
        assert!(with("{build}/ui/zone.lines", "{build}//zone.lines").is_err());
        assert!(with("{build}/ui/zone.lines", "{build}/ui\\\\x").is_err());
        assert!(with("{build}/ui/zone.lines", "x{build}/zone.lines").is_err());
        assert!(with("\"FFXI_CAMPAIGN\"", "\"ffxi\"").is_err());
        assert!(with("\"event-inputs\"", "\"Event\"").is_err());
        assert!(LaunchFile::parse("{}").is_err());
    }

    #[test]
    fn the_recipe_parses() {
        let recipe = include_str!("../../../scripts/game-recipe/launch.json");
        let launch = LaunchFile::parse(recipe).unwrap();
        assert_eq!(launch.check_names(), ["catalog", "content", "event-inputs"]);
        assert_eq!(launch.saves_env, "FFXI_SAVE_DIR");
        assert!(launch.env.len() > 40);
        assert!(launch.env_path("FFXI_UI_TITLE", Path::new("r")).is_some());
        let root = Path::new("/games/g");
        let save = launch
            .save_check(root, Path::new("/copy"))
            .unwrap()
            .unwrap();
        assert_eq!(save.args[0], OsString::from("--check-saves"));
        assert_eq!(save.args[1], root.join("world.areas").into_os_string());
        assert!(save
            .env
            .contains(&("FFXI_SAVE_DIR".into(), OsString::from("/copy"))));
        // A build from before the saves check has none.
        assert!(LaunchFile::parse(SAMPLE)
            .unwrap()
            .save_check(root, Path::new("/copy"))
            .is_none());
    }

    #[test]
    fn reads_from_a_build_folder() {
        let dir = crate::testdir::TestDir::new("launch");
        assert_eq!(LaunchFile::read(dir.path()).unwrap(), None);
        std::fs::write(dir.path().join(FILE), SAMPLE).unwrap();
        assert!(LaunchFile::read(dir.path()).unwrap().is_some());
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert!(LaunchFile::read(dir.path()).is_err());
    }
}
