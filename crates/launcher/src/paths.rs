//! Where the launcher keeps its files, and the engine's default saves folder,
//! per operating system. Every function takes the environment as a lookup so
//! the rules can be tested on any platform.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The launcher's folder name under the OS config/state folders.
pub const APP_DIR: &str = "tears-of-altana-offline";

/// A lookup of environment variables (`std::env::var_os` in the app).
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

pub fn os_env(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// The config file: `%APPDATA%\tears-of-altana-offline\launcher.toml` on
/// Windows, `$XDG_CONFIG_HOME/tears-of-altana-offline/launcher.toml`
/// (default `~/.config`) elsewhere.
pub fn config_file(env: Env, windows: bool) -> PathBuf {
    let base = if windows {
        env("APPDATA").map(PathBuf::from)
    } else {
        env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env("HOME").map(|h| Path::new(&h).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
        .join("launcher.toml")
}

/// Logs and check reports: `%LOCALAPPDATA%\tears-of-altana-offline` on
/// Windows, `$XDG_STATE_HOME/tears-of-altana-offline` (default
/// `~/.local/state`) elsewhere.
pub fn state_dir(env: Env, windows: bool) -> PathBuf {
    let base = if windows {
        env("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env("HOME").map(|h| Path::new(&h).join(".local/state")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join(APP_DIR)
}

/// The saves folder the engine uses when `FFXI_SAVE_DIR` is not set; the
/// same order of variables as world-host's `SaveStore::default_root`.
pub fn engine_default_saves(env: Env) -> PathBuf {
    if let Some(root) = env("LOCALAPPDATA") {
        return Path::new(&root).join("ffxi-new-engine").join("saves");
    }
    if let Some(root) = env("XDG_DATA_HOME") {
        return Path::new(&root).join("ffxi-new-engine").join("saves");
    }
    if let Some(root) = env("HOME") {
        return Path::new(&root).join(".local/share/ffxi-new-engine/saves");
    }
    PathBuf::from("user-data").join("saves")
}

/// `path` as an absolute path: a leading `~` is the home folder (`HOME`,
/// or `USERPROFILE` on Windows) and a relative path starts at the current
/// folder. Nothing is read from disk, so the folder need not exist yet.
pub fn absolute(path: &Path, env: Env) -> PathBuf {
    let home = || {
        env("HOME")
            .or_else(|| env("USERPROFILE"))
            .map(PathBuf::from)
    };
    let expanded = match path.strip_prefix("~") {
        Ok(rest) => home().map_or_else(|| path.to_path_buf(), |h| h.join(rest)),
        Err(_) => path.to_path_buf(),
    };
    std::path::absolute(&expanded).unwrap_or(expanded)
}

/// The folder a path names, without symlinks (the engine refuses some files
/// reached through a symlinked folder). On Windows the `\\?\` prefix that
/// `canonicalize` adds to drive paths is removed again.
pub fn real_dir(path: &Path) -> std::io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    Ok(strip_verbatim(real))
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), OsString::from(v)))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn config_and_state_follow_the_platform() {
        let e = env(&[
            ("HOME", "/h"),
            ("APPDATA", "C:/A"),
            ("LOCALAPPDATA", "C:/L"),
        ]);
        assert_eq!(
            config_file(&e, false),
            Path::new("/h/.config/tears-of-altana-offline/launcher.toml")
        );
        assert_eq!(
            config_file(&e, true),
            Path::new("C:/A/tears-of-altana-offline/launcher.toml")
        );
        let x = env(&[
            ("HOME", "/h"),
            ("XDG_CONFIG_HOME", "/c"),
            ("XDG_STATE_HOME", "/s"),
        ]);
        assert_eq!(
            config_file(&x, false),
            Path::new("/c/tears-of-altana-offline/launcher.toml")
        );
        assert_eq!(
            state_dir(&x, false),
            Path::new("/s/tears-of-altana-offline")
        );
        assert_eq!(
            state_dir(&e, false),
            Path::new("/h/.local/state/tears-of-altana-offline")
        );
        assert_eq!(
            state_dir(&e, true),
            Path::new("C:/L/tears-of-altana-offline")
        );
    }

    #[test]
    fn engine_saves_follow_world_host() {
        assert_eq!(
            engine_default_saves(&env(&[("HOME", "/h")])),
            Path::new("/h/.local/share/ffxi-new-engine/saves")
        );
        assert_eq!(
            engine_default_saves(&env(&[("HOME", "/h"), ("XDG_DATA_HOME", "/d")])),
            Path::new("/d/ffxi-new-engine/saves")
        );
        assert_eq!(
            engine_default_saves(&env(&[("XDG_DATA_HOME", "/d"), ("LOCALAPPDATA", "C:/L")])),
            Path::new("C:/L/ffxi-new-engine/saves")
        );
    }

    #[test]
    fn verbatim_drive_prefix_is_removed() {
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\C:\Games\x")),
            PathBuf::from(r"C:\Games\x")
        );
        assert_eq!(
            strip_verbatim(PathBuf::from(r"\\?\UNC\server\share")),
            PathBuf::from(r"\\?\UNC\server\share")
        );
        assert_eq!(strip_verbatim(PathBuf::from("/a/b")), PathBuf::from("/a/b"));
    }
}
