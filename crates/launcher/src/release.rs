//! Newer releases of the game: "Check for updates" on the Settings screen.
//!
//! A launcher run from a release folder asks the project's releases page
//! for the newest release, and on request downloads it and unpacks it as a
//! new folder beside its own. `scripts/fetch-release.py` does both (the
//! Python the builder already needs: its standard library reads the page,
//! checks the archive against the release's SHA-256 and unpacks it); the
//! launcher runs it and reads its `@update {...}` lines.
//!
//! A release builds with its own scripts and tools
//! (`config::release_source_over`), so the new release is used by starting
//! its launcher: the settings and the builds folder are shared, and Build /
//! update there redoes only the steps the new release changed.
//!
//! Nothing is asked unless the player presses the button.
use crate::launch::Invocation;
use crate::tasks::{Msg, Task};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The prefix of the script's machine-readable lines.
pub const PREFIX: &str = "@update ";

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Latest {
        version: String,
        newer: bool,
        prerelease: bool,
        size: u64,
    },
    Download {
        done: u64,
        total: u64,
    },
    Unpacking,
    Unpacked {
        version: String,
        launcher: PathBuf,
    },
}

pub fn parse(line: &str) -> Option<Event> {
    let v: serde_json::Value = serde_json::from_str(line.strip_prefix(PREFIX)?).ok()?;
    let text = |k: &str| v.get(k)?.as_str().map(str::to_owned);
    let number = |k: &str| v.get(k).and_then(|n| n.as_u64()).unwrap_or(0);
    let flag = |k: &str| v.get(k).and_then(|b| b.as_bool()).unwrap_or(false);
    Some(match v.get("event")?.as_str()? {
        "latest" => Event::Latest {
            version: text("version")?,
            newer: flag("newer"),
            prerelease: flag("prerelease"),
            size: number("size"),
        },
        "download" => Event::Download {
            done: number("done"),
            total: number("total"),
        },
        "unpacking" => Event::Unpacking,
        "unpacked" => Event::Unpacked {
            version: text("version")?,
            launcher: text("launcher")?.into(),
        },
        _ => return None,
    })
}

/// The script's run for a check (`fetch` false) or a download, from the
/// release folder `release`. A download unpacks beside that folder.
pub fn invocation(python: &str, release: &Path, fetch: bool, prerelease: bool) -> Invocation {
    let mut args: Vec<OsString> = vec![release.join("scripts").join("fetch-release.py").into()];
    if fetch {
        args.push("fetch".into());
        args.push("--into".into());
        args.push(release.parent().unwrap_or(release).into());
    } else {
        args.push("check".into());
        args.push("--current".into());
        args.push(env!("CARGO_PKG_VERSION").into());
    }
    if prerelease {
        args.push("--prerelease".into());
    }
    Invocation {
        program: python.into(),
        args,
        env: Vec::new(),
        cwd: release.to_path_buf(),
    }
}

/// `92175110` as `88 MB`.
pub fn size_label(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20))
}

pub enum State {
    Idle,
    Checking(Task),
    UpToDate(String),
    Available {
        version: String,
        size: u64,
        prerelease: bool,
    },
    Downloading {
        task: Task,
        version: String,
        done: u64,
        total: u64,
        unpacking: bool,
    },
    Ready {
        version: String,
        launcher: PathBuf,
    },
    Failed(String),
}

impl State {
    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking(_) | Self::Downloading { .. })
    }

    /// Takes what the running script has said since the last call.
    pub fn poll(&mut self, last_line: &mut Option<String>) {
        let mut next = None;
        match self {
            Self::Checking(task) => {
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => match parse(&l) {
                            Some(Event::Latest {
                                version,
                                newer,
                                prerelease,
                                size,
                            }) => {
                                next = Some(if newer {
                                    Self::Available {
                                        version,
                                        size,
                                        prerelease,
                                    }
                                } else {
                                    Self::UpToDate(version)
                                });
                            }
                            Some(_) => {}
                            None if !l.trim().is_empty() => *last_line = Some(l),
                            None => {}
                        },
                        Msg::Exit(code) if next.is_none() => {
                            next = Some(Self::Failed(failure(code, last_line.take())))
                        }
                        Msg::Error(e) => next = Some(Self::Failed(e)),
                        _ => {}
                    }
                }
            }
            Self::Downloading {
                task,
                version,
                done,
                total,
                unpacking,
            } => {
                while let Ok(msg) = task.rx.try_recv() {
                    match msg {
                        Msg::Line(l) => match parse(&l) {
                            Some(Event::Download { done: d, total: t }) => (*done, *total) = (d, t),
                            Some(Event::Unpacking) => *unpacking = true,
                            Some(Event::Unpacked { version, launcher }) => {
                                next = Some(Self::Ready { version, launcher })
                            }
                            Some(_) => {}
                            None if !l.trim().is_empty() => *last_line = Some(l),
                            None => {}
                        },
                        Msg::Exit(code) if next.is_none() => {
                            next = Some(if task.cancelled() {
                                Self::Available {
                                    version: version.clone(),
                                    size: *total,
                                    prerelease: false,
                                }
                            } else {
                                Self::Failed(failure(code, last_line.take()))
                            })
                        }
                        Msg::Error(e) => next = Some(Self::Failed(e)),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        if let Some(next) = next {
            *self = next;
        }
    }
}

fn failure(code: Option<i32>, last: Option<String>) -> String {
    last.unwrap_or_else(|| match code {
        Some(code) => format!("the update script ended with status {code}"),
        None => "the update script was stopped".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scripts_lines() {
        assert_eq!(
            parse(
                r#"@update {"event": "latest", "version": "0.140.2", "tag": "v0.140.2", "prerelease": false, "newer": true, "asset": "a.tar.gz", "size": 92175110}"#
            ),
            Some(Event::Latest {
                version: "0.140.2".into(),
                newer: true,
                prerelease: false,
                size: 92175110
            })
        );
        assert_eq!(
            parse(r#"@update {"event": "download", "done": 5, "total": 10}"#),
            Some(Event::Download { done: 5, total: 10 })
        );
        assert_eq!(
            parse(r#"@update {"event": "unpacking"}"#),
            Some(Event::Unpacking)
        );
        assert_eq!(
            parse(
                r#"@update {"event": "unpacked", "version": "0.140.2", "folder": "/g/r", "launcher": "/g/r/l", "fresh": true}"#
            ),
            Some(Event::Unpacked {
                version: "0.140.2".into(),
                launcher: "/g/r/l".into()
            })
        );
        assert_eq!(parse("0.140.2 is the newest release"), None);
        assert_eq!(parse(r#"@update {"event": "other"}"#), None);
        assert_eq!(size_label(92175110), "88 MB");
    }

    #[test]
    fn a_download_unpacks_beside_the_release_folder() {
        let release = Path::new("/games/release-1");
        let check = invocation("python3", release, false, false);
        assert_eq!(
            check.args,
            [
                release
                    .join("scripts")
                    .join("fetch-release.py")
                    .into_os_string(),
                "check".into(),
                "--current".into(),
                env!("CARGO_PKG_VERSION").into()
            ]
        );
        let fetch = invocation("python3", release, true, true);
        assert_eq!(
            fetch.args[1..],
            [
                OsString::from("fetch"),
                "--into".into(),
                "/games".into(),
                "--prerelease".into()
            ]
        );
    }
}
