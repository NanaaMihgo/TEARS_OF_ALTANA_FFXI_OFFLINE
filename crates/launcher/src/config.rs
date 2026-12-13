//! The launcher's settings: a small TOML file in the OS config folder
//! (see `paths::config_file`), written on the first run.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
// Unknown keys are ignored: a file written by a newer launcher must still load.
#[serde(default)]
pub struct Config {
    /// The folder holding the built games, one folder each.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builds_dir: Option<PathBuf>,
    /// The build that Play and Check use (a folder name in `builds_dir`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_build: Option<String>,
    /// A symbolic link that names the current build, kept in step with
    /// `current_build`. Without it the launcher uses a link in the parent of
    /// `builds_dir` that points at one of the builds, when there is exactly one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_link: Option<PathBuf>,
    /// The source tree (with scripts/build-game.py) that builds the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_dir: Option<PathBuf>,
    /// The FINAL FANTASY XI folder of the install the game is built from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<PathBuf>,
    /// The folder name a new build gets in `builds_dir`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_name: Option<String>,
    /// Saves and settings (FFXI_SAVE_DIR); default: the engine's own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saves_dir: Option<PathBuf>,
    /// Logs and check reports; default: the OS state folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_dir: Option<PathBuf>,
    /// Temporary space for the builder (TMPDIR); default: the system's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temp_dir: Option<PathBuf>,
    /// The Python 3 command; default `python3` (`python` on Windows).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub python: Option<String>,
    /// Builder steps run at once (default 2; the large ones use 3-5 GB each).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs: Option<u32>,
    /// After a client update, rebuild into a new build folder on its own
    /// (default on); off: the launcher only offers it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_rebuild: Option<bool>,
    /// After a first build of the start towns (`--set starter`), build the
    /// rest of the world into the same folder in the background (default on).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complete_in_background: Option<bool>,
    /// Start the game with the tester's `/debug` chat commands on
    /// (`FFXI_DEBUG_GRANTS=1`; default off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_commands: Option<bool>,
    /// "Check for updates" also looks at test releases (default off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_releases: Option<bool>,
}

pub const DEFAULT_BUILD_NAME: &str = "tears-of-altana";

/// The release folder the launcher runs from, when it is one: the folder of
/// its executable holding `RELEASE.json` and `scripts/build-game.py`
/// (scripts/stage-release.py lays it out).
pub fn release_source() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    release_folder(exe.parent()?)
}

/// `dir` when it is a release folder (see [`release_source`]).
pub fn release_folder(dir: &Path) -> Option<PathBuf> {
    (dir.join("RELEASE.json").is_file() && dir.join("scripts/build-game.py").is_file())
        .then(|| dir.to_path_buf())
}

/// The source folder a launcher run from the release folder `own` builds
/// from, given the saved one: itself, unless the saved folder is a source
/// tree the player chose. A saved release folder (this one before it was
/// moved, or an earlier release) and a folder without the builder give way:
/// a release always builds with its own scripts and tools.
pub fn release_source_over(saved: Option<&Path>, own: &Path) -> PathBuf {
    match saved {
        Some(dir)
            if release_folder(dir).is_none() && dir.join("scripts/build-game.py").is_file() =>
        {
            dir.to_path_buf()
        }
        _ => own.to_path_buf(),
    }
}

impl Config {
    /// `Ok(None)` when the file does not exist yet (the first run).
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text)
                .map(Some)
                .map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    #[cfg(test)]
    pub fn to_toml(&self) -> String {
        self.toml().expect("the config serializes")
    }

    /// The file's text; an error for a folder whose name is not UTF-8
    /// (the file cannot hold it).
    fn toml(&self) -> Result<String, String> {
        let body = toml::to_string(self).map_err(|e| {
            format!("the settings cannot be written ({e}); use folders with UTF-8 names")
        })?;
        Ok(format!(
            "# Tears of Altana Offline launcher settings (edited by the launcher).\n{body}"
        ))
    }

    /// Writes the file whole (a temporary file renamed over it).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let tmp = path.with_extension("toml.new");
        std::fs::write(&tmp, self.toml()?).map_err(fail)?;
        std::fs::rename(&tmp, path).map_err(fail)
    }

    /// Makes every folder absolute and expands a leading `~`. The game runs
    /// from its build folder and the builder from the source tree, so a
    /// relative folder would name a different place for each of them.
    pub fn resolve_paths(&mut self, env: crate::paths::Env) {
        for path in [
            &mut self.builds_dir,
            &mut self.current_link,
            &mut self.source_dir,
            &mut self.data_dir,
            &mut self.saves_dir,
            &mut self.log_dir,
            &mut self.temp_dir,
        ]
        .into_iter()
        .flatten()
        {
            *path = crate::paths::absolute(path, env);
        }
    }

    pub fn jobs(&self) -> u32 {
        self.jobs.unwrap_or(2).clamp(1, 64)
    }

    pub fn auto_rebuild(&self) -> bool {
        self.auto_rebuild.unwrap_or(false)
    }

    pub fn complete_in_background(&self) -> bool {
        self.complete_in_background.unwrap_or(true)
    }

    pub fn debug_commands(&self) -> bool {
        self.debug_commands.unwrap_or(false)
    }

    pub fn python(&self) -> String {
        self.python
            .clone()
            .unwrap_or_else(|| if cfg!(windows) { "python" } else { "python3" }.to_string())
    }

    pub fn build_name(&self) -> String {
        self.build_name
            .clone()
            .filter(|n| valid_build_name(n))
            .unwrap_or_else(|| DEFAULT_BUILD_NAME.to_string())
    }
}

/// A folder name for a new build: letters, digits, `.`, `-`, `_`.
pub fn valid_build_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with RELEASE.json and the builder is a release folder; a
    /// folder without either is not, and the source head comes from
    /// RELEASE.json.
    #[test]
    fn a_release_folder_is_its_own_source() {
        let dir = crate::testdir::TestDir::new("release-folder");
        assert_eq!(release_folder(dir.path()), None);
        std::fs::create_dir_all(dir.path().join("scripts")).unwrap();
        std::fs::write(dir.path().join("scripts/build-game.py"), "").unwrap();
        assert_eq!(release_folder(dir.path()), None);
        std::fs::write(
            dir.path().join("RELEASE.json"),
            r#"{"format": 1, "version": "0.140.0", "commit": "abc123", "clean": true}"#,
        )
        .unwrap();
        assert_eq!(release_folder(dir.path()), Some(dir.path().to_path_buf()));
        // A launcher run from a release builds from it: over nothing saved,
        // a folder that is gone and another release; not over a chosen tree.
        let own = dir.path();
        let tree = crate::testdir::TestDir::new("release-folder-tree");
        std::fs::create_dir_all(tree.path().join("scripts")).unwrap();
        std::fs::write(tree.path().join("scripts/build-game.py"), "").unwrap();
        assert_eq!(release_source_over(None, own), own);
        assert_eq!(release_source_over(Some(&own.join("gone")), own), own);
        assert_eq!(release_source_over(Some(tree.path()), own), tree.path());
        std::fs::write(tree.path().join("RELEASE.json"), "{}").unwrap();
        assert_eq!(release_source_over(Some(tree.path()), own), own);
        assert_eq!(
            crate::tasks::source_head(dir.path()).as_deref(),
            Some("abc123")
        );
    }

    #[test]
    fn round_trips_and_omits_unset_values() {
        let config = Config {
            builds_dir: Some("/games/builds".into()),
            current_build: Some("game-2".into()),
            jobs: Some(3),
            ..Config::default()
        };
        let text = config.to_toml();
        assert!(text.contains("builds_dir = \"/games/builds\""));
        assert!(!text.contains("saves_dir"));
        assert_eq!(Config::parse(&text).unwrap(), config);
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert_eq!(Config::parse("bogus = 1").unwrap(), Config::default());
        assert_eq!(config.jobs(), 3);
        assert_eq!(Config::default().jobs(), 2);
        assert_eq!(Config::default().build_name(), DEFAULT_BUILD_NAME);
        assert!(!Config::default().auto_rebuild());
        let on = Config::parse("auto_rebuild = true").unwrap();
        assert!(on.auto_rebuild());
        assert!(on.to_toml().contains("auto_rebuild = true"));
        let off = Config::parse("auto_rebuild = false").unwrap();
        assert!(!off.auto_rebuild());
        assert!(off.to_toml().contains("auto_rebuild = false"));
        assert!(Config::default().complete_in_background());
        let off = Config::parse("complete_in_background = false").unwrap();
        assert!(!off.complete_in_background());
        assert!(off.to_toml().contains("complete_in_background = false"));
        assert!(!Config::default().debug_commands());
        assert!(!Config::default().to_toml().contains("debug_commands"));
        let on = Config::parse("debug_commands = true").unwrap();
        assert!(on.debug_commands());
        assert!(on.to_toml().contains("debug_commands = true"));
    }

    #[test]
    fn missing_file_is_the_first_run_and_save_creates_it() {
        let dir = crate::testdir::TestDir::new("config");
        let path = dir.path().join("sub/launcher.toml");
        assert_eq!(Config::load(&path).unwrap(), None);
        let config = Config {
            python: Some("py".into()),
            ..Config::default()
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), Some(config));
        std::fs::write(&path, "jobs = \"x\"").unwrap();
        assert!(Config::load(&path).is_err());
    }

    #[test]
    fn folders_become_absolute_and_a_tilde_is_the_home_folder() {
        let home = std::env::current_dir().unwrap().join("home");
        let env = |name: &str| (name == "HOME").then(|| home.clone().into_os_string());
        let mut config = Config {
            saves_dir: Some("~/saves".into()),
            builds_dir: Some("builds".into()),
            data_dir: Some(home.join("data")),
            ..Config::default()
        };
        config.resolve_paths(&env);
        assert_eq!(config.saves_dir, Some(home.join("saves")));
        assert_eq!(
            config.builds_dir,
            Some(std::env::current_dir().unwrap().join("builds"))
        );
        assert_eq!(config.data_dir, Some(home.join("data")));
    }

    #[test]
    fn build_names() {
        assert!(valid_build_name("tears-of-altana_2.1"));
        for bad in ["", ".", "..", "a/b", "a b", "a\\b"] {
            assert!(!valid_build_name(bad), "{bad}");
        }
    }
}
