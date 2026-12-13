//! Client updates never stop play. At start the launcher compares the
//! install digest of the FINAL FANTASY XI folder (`install::digest`) with the
//! one the current build was made from (`Build::recorded_install`). When the
//! install changed, the current build stays playable; the launcher rebuilds
//! into a NEW build folder in the background (or resumes the one it began),
//! checks it, checks a copy of the player's saves against it
//! (`--check-saves`), and only when every step passed and every save is
//! accepted makes it the current build, backing the saves up first. These are
//! the decisions; `app.rs` runs them.
use crate::builds::{step_installs, Build, Set};
use crate::progress::Counts;
use std::path::{Path, PathBuf};

/// The install compared with the current build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallState {
    /// Nothing to compare (no build, no recorded digest, the folder unreadable).
    Unknown(String),
    Same,
    Changed {
        recorded: String,
        now: String,
    },
}

pub fn compare(recorded: Option<&str>, now: Result<&str, &str>) -> InstallState {
    match (recorded, now) {
        (_, Err(e)) => InstallState::Unknown(format!("the install could not be read: {e}")),
        (None, Ok(_)) => InstallState::Unknown(
            "the current build does not record which install it was made from (built before the launcher could tell)".into(),
        ),
        (Some(r), Ok(n)) if r == n => InstallState::Same,
        (Some(r), Ok(n)) => InstallState::Changed {
            recorded: r.into(),
            now: n.into(),
        },
    }
}

/// What to do about a changed install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Nothing,
    /// A finished build for this install exists: check it and the saves.
    Verify(String),
    /// Build into `out`; `resume` when an unfinished build for this install is
    /// already there.
    Rebuild {
        out: PathBuf,
        resume: bool,
    },
}

pub fn plan(
    state: &InstallState,
    current: &str,
    builds: &[Build],
    builds_dir: &Path,
    base: &str,
) -> Plan {
    let InstallState::Changed { now, .. } = state else {
        return Plan::Nothing;
    };
    let others = builds.iter().filter(|b| b.name != current);
    let mut resume = None;
    for b in others {
        // A starter build (the start towns only) never replaces the build in use.
        if b.finished && b.set == Set::Full && b.recorded_install().as_deref() == Some(now.as_str())
        {
            return Plan::Verify(b.name.clone());
        }
        // An unfinished build, or a starter build, for this install: the full
        // set is built over it (the steps the two share are kept).
        let partial = !b.finished || b.set == Set::Starter;
        if partial && resume.is_none() && step_installs(&b.real).contains(now) {
            resume = Some(b.path.clone());
        }
    }
    if let Some(out) = resume {
        return Plan::Rebuild { out, resume: true };
    }
    let name = next_name(base, |n| builds_dir.join(n).exists());
    Plan::Rebuild {
        out: builds_dir.join(name),
        resume: false,
    }
}

/// `base-2`, `base-3`, ...: the first name `taken` does not claim.
pub fn next_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|n| !taken(n))
        .unwrap()
}

/// Whether the builder's own run of the checks passed: `None` when it did not
/// run them (on Windows it cannot yet), so the launcher runs them itself.
pub fn builder_checks(seen: &[(String, Counts)], names: &[String]) -> Option<bool> {
    if seen.is_empty() {
        return None;
    }
    Some(
        names
            .iter()
            .all(|n| seen.iter().any(|(c, counts)| c == n && counts.fail == 0)),
    )
}

/// What the saves check said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavesVerdict {
    /// Every character continues (the number checked).
    Accepted(usize),
    /// These characters do not (their FAIL lines).
    Refused(Vec<String>),
    /// The check could not say.
    Unavailable(String),
}

pub fn saves_verdict(exit: Option<i32>, lines: &[String]) -> SavesVerdict {
    let fails: Vec<String> = lines
        .iter()
        .filter(|l| l.starts_with("FAIL save"))
        .cloned()
        .collect();
    let passed = lines.iter().filter(|l| l.starts_with("PASS save ")).count();
    match exit {
        Some(0) if fails.is_empty() => SavesVerdict::Accepted(passed),
        Some(1) if !fails.is_empty() => SavesVerdict::Refused(fails),
        _ => SavesVerdict::Unavailable(
            lines
                .iter()
                .rev()
                .find(|l| l.starts_with("FAIL"))
                .cloned()
                .unwrap_or_else(|| format!("the check ended with {exit:?}")),
        ),
    }
}

/// A copy of the saves folder in `scratch/saves`, for the saves check;
/// `scratch` must be a new folder, outside the saves. The player's folder is
/// only read. Returns the copy.
pub fn copy_saves(saves: &Path, scratch: &Path) -> Result<PathBuf, String> {
    if scratch.starts_with(saves) {
        return Err("the saves check's folder must be outside the saves folder".into());
    }
    if scratch.exists() {
        return Err(format!("{} already exists", scratch.display()));
    }
    let copy = scratch.join("saves");
    if saves.is_dir() {
        crate::saves::copy_tree(saves, &copy)?;
    } else {
        std::fs::create_dir_all(&copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    }
    Ok(copy)
}

pub const SAVES_NEED_UPGRADE: &str = "A client update changed some areas; your saves need an upgrade that isn't available yet. Keep playing on the current build.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Switch,
    Keep(String),
}

pub fn decide(built: bool, checks: bool, saves: &SavesVerdict) -> Decision {
    if !built {
        return Decision::Keep(
            "The rebuild for the updated install did not finish. Keep playing on the current build; the rebuild resumes next time.".into(),
        );
    }
    if !checks {
        return Decision::Keep(
            "The build for the updated install did not pass its checks. Keep playing on the current build.".into(),
        );
    }
    match saves {
        SavesVerdict::Accepted(_) => Decision::Switch,
        SavesVerdict::Refused(_) => Decision::Keep(SAVES_NEED_UPGRADE.into()),
        SavesVerdict::Unavailable(why) => Decision::Keep(format!(
            "Your saves could not be checked against the build for the updated install ({why}). Keep playing on the current build."
        )),
    }
}

/// Whether making `chosen` current (the Builds page's Make current) has to
/// move the saves first: the two builds were made from different installs
/// (their recorded install digests differ). A build that does not record
/// its install (made before the builder kept it) is switched as before.
pub fn chosen_moves_saves(current: Option<&str>, chosen: Option<&str>) -> bool {
    matches!((current, chosen), (Some(c), Some(n)) if c != n)
}

/// What the saves check of a copy says about a build the player chose on
/// the Builds page that was made from another install than the build in use.
pub fn decide_chosen(name: &str, saves: &SavesVerdict) -> Decision {
    match saves {
        SavesVerdict::Accepted(_) => Decision::Switch,
        SavesVerdict::Refused(fails) => Decision::Keep(format!(
            "{name} was made from another FINAL FANTASY XI install than the build in use, and {} of your saves would not load in it, so it was not made current. The build in use still plays them.",
            fails.len()
        )),
        SavesVerdict::Unavailable(why) => Decision::Keep(format!(
            "{name} was made from another FINAL FANTASY XI install than the build in use, and your saves could not be checked against it ({why}), so it was not made current."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;

    fn build(dir: &Path, finished: bool, step_install: &str, record_install: Option<&str>) {
        fs::create_dir_all(dir.join(".build/checks")).unwrap();
        fs::write(dir.join("world.areas"), "FFXI_AREAS_V1\n").unwrap();
        fs::write(
            dir.join("launch.json"),
            include_str!("../../../scripts/game-recipe/launch.json"),
        )
        .unwrap();
        fs::write(
            dir.join(".build/engine.json"),
            format!(r#"{{"key": "k", "install": "{step_install}"}}"#),
        )
        .unwrap();
        if finished {
            let install =
                record_install.map_or(String::new(), |i| format!(r#", "install": "{i}""#));
            fs::write(
                dir.join(".build/build.json"),
                format!(r#"{{"steps": ["engine"]{install}}}"#),
            )
            .unwrap();
        }
    }

    fn changed(now: &str) -> InstallState {
        InstallState::Changed {
            recorded: "old".into(),
            now: now.into(),
        }
    }

    #[test]
    fn compares_the_install_with_the_current_build() {
        assert_eq!(compare(Some("a"), Ok("a")), InstallState::Same);
        assert_eq!(compare(Some("a"), Ok("b")), changed_from("a", "b"));
        assert!(matches!(compare(None, Ok("b")), InstallState::Unknown(_)));
        assert!(matches!(
            compare(Some("a"), Err("gone")),
            InstallState::Unknown(_)
        ));
    }

    fn changed_from(r: &str, n: &str) -> InstallState {
        InstallState::Changed {
            recorded: r.into(),
            now: n.into(),
        }
    }

    #[test]
    fn plans_a_new_folder_a_resume_or_a_verify() {
        let dir = TestDir::new("plan");
        let root = dir.path();
        build(&root.join("game"), true, "old", Some("old"));
        let (builds, _) = crate::builds::list(root);
        assert_eq!(builds[0].recorded_install().as_deref(), Some("old"));
        // Same install: nothing.
        assert_eq!(
            plan(&InstallState::Same, "game", &builds, root, "game"),
            Plan::Nothing
        );
        // Changed: a new folder beside the current one.
        assert_eq!(
            plan(&changed("new"), "game", &builds, root, "game"),
            Plan::Rebuild {
                out: root.join("game-2"),
                resume: false
            }
        );
        // An unfinished build for this install: resume it.
        build(&root.join("game-2"), false, "new", None);
        let (builds, _) = crate::builds::list(root);
        assert_eq!(
            plan(&changed("new"), "game", &builds, root, "game"),
            Plan::Rebuild {
                out: root.join("game-2"),
                resume: true
            }
        );
        // An unfinished build for another install is left alone.
        assert_eq!(
            plan(&changed("newer"), "game", &builds, root, "game"),
            Plan::Rebuild {
                out: root.join("game-3"),
                resume: false
            }
        );
        // A finished one for this install (its steps' records agree): verify it.
        build(&root.join("game-2"), true, "new", None);
        let (builds, _) = crate::builds::list(root);
        assert_eq!(builds[1].recorded_install().as_deref(), Some("new"));
        assert_eq!(
            plan(&changed("new"), "game", &builds, root, "game"),
            Plan::Verify("game-2".into())
        );
        // A starter build for this install never becomes current: the full
        // set is built over it.
        fs::write(
            root.join("game-2/.build/build.json"),
            r#"{"steps": ["engine"], "install": "new", "set": "starter"}"#,
        )
        .unwrap();
        let (builds, _) = crate::builds::list(root);
        assert_eq!(builds[1].set, Set::Starter);
        assert_eq!(
            plan(&changed("new"), "game", &builds, root, "game"),
            Plan::Rebuild {
                out: root.join("game-2"),
                resume: true
            }
        );
    }

    #[test]
    fn names_and_builder_checks() {
        assert_eq!(next_name("g", |n| n == "g-2" || n == "g-3"), "g-4");
        let names: Vec<String> = vec!["catalog".into(), "content".into()];
        let ok = Counts {
            pass: 3,
            gap: 1,
            fail: 0,
        };
        let bad = Counts { fail: 1, ..ok };
        assert_eq!(builder_checks(&[], &names), None);
        assert_eq!(
            builder_checks(&[("catalog".into(), ok), ("content".into(), ok)], &names),
            Some(true)
        );
        assert_eq!(
            builder_checks(&[("catalog".into(), ok), ("content".into(), bad)], &names),
            Some(false)
        );
        assert_eq!(
            builder_checks(&[("catalog".into(), ok)], &names),
            Some(false)
        );
    }

    #[test]
    fn reads_the_saves_check() {
        let lines = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            saves_verdict(
                Some(0),
                &lines(&["save-check: 2", "PASS save A: x", "PASS save B: y"])
            ),
            SavesVerdict::Accepted(2)
        );
        assert_eq!(
            saves_verdict(Some(0), &lines(&["PASS saves: no characters yet"])),
            SavesVerdict::Accepted(0)
        );
        assert_eq!(
            saves_verdict(Some(1), &lines(&["PASS save A: x", "FAIL save B: gone"])),
            SavesVerdict::Refused(lines(&["FAIL save B: gone"]))
        );
        assert!(matches!(
            saves_verdict(Some(2), &lines(&["FAIL saves: no catalog"])),
            SavesVerdict::Unavailable(w) if w == "FAIL saves: no catalog"
        ));
        assert!(matches!(
            saves_verdict(None, &[]),
            SavesVerdict::Unavailable(_)
        ));
        // Exit 0 with a FAIL line is not trusted.
        assert!(matches!(
            saves_verdict(Some(0), &lines(&["FAIL save B: gone"])),
            SavesVerdict::Unavailable(_)
        ));
    }

    #[test]
    fn the_saves_check_works_on_a_copy() {
        let dir = TestDir::new("copy");
        let saves = dir.path().join("saves");
        fs::create_dir_all(saves.join("sub")).unwrap();
        fs::write(saves.join("characters.roster"), b"r").unwrap();
        fs::write(saves.join("sub/x"), b"x").unwrap();
        let scratch = dir.path().join("check");
        let copy = copy_saves(&saves, &scratch).unwrap();
        assert_eq!(copy, scratch.join("saves"));
        assert_eq!(fs::read(copy.join("sub/x")).unwrap(), b"x");
        // A new folder only, and never inside the saves.
        assert!(copy_saves(&saves, &scratch).is_err());
        assert!(copy_saves(&saves, &saves.join("check")).is_err());
        assert!(!saves.join("check").exists());
        // No saves yet: an empty copy.
        let none = copy_saves(&dir.path().join("none"), &dir.path().join("c2")).unwrap();
        assert!(none.is_dir());
    }

    /// The whole saves check through a build's launch.json, with a stand-in
    /// engine that refuses one character, writes into the folder it was
    /// given and must never see the player's own.
    #[cfg(unix)]
    #[test]
    fn a_refused_save_keeps_the_current_build_and_the_saves_untouched() {
        let dir = TestDir::new("saves-run");
        let saves = dir.path().join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("characters.roster"), b"player").unwrap();
        let b = dir.path().join("builds/new");
        build(&b, true, "new", Some("new"));
        fs::write(
            b.join("engine"),
            "#!/bin/sh\n[ \"$1\" = --check-saves ] || exit 9\n\
             [ -f \"$FFXI_SAVE_DIR/characters.roster\" ] || exit 8\n\
             echo touched > \"$FFXI_SAVE_DIR/characters.roster\"\n\
             echo 'PASS save A: continues'\necho 'FAIL save B: its saved area is not in this build'\nexit 1\n",
        )
        .unwrap();
        fs::set_permissions(
            b.join("engine"),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let build = Build::inspect(&b).unwrap().unwrap();
        let scratch = dir.path().join("scratch");
        let copy = copy_saves(&saves, &scratch).unwrap();
        let inv = build.save_check_after(&copy, None).unwrap();
        let task = crate::tasks::start_program(&inv, dir.path().join("log"), || {});
        let mut lines = Vec::new();
        let mut code = None;
        while let Ok(msg) = task.rx.recv_timeout(std::time::Duration::from_secs(60)) {
            match msg {
                crate::tasks::Msg::Line(l) => lines.push(l),
                crate::tasks::Msg::Exit(c) => {
                    code = c;
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        let verdict = saves_verdict(code, &lines);
        assert_eq!(
            decide(true, true, &verdict),
            Decision::Keep(SAVES_NEED_UPGRADE.into())
        );
        assert_eq!(
            fs::read(saves.join("characters.roster")).unwrap(),
            b"player"
        );
        assert_eq!(
            fs::read(copy.join("characters.roster")).unwrap(),
            b"touched\n"
        );
    }

    #[test]
    fn switches_only_when_everything_passed() {
        let ok = SavesVerdict::Accepted(1);
        assert_eq!(decide(true, true, &ok), Decision::Switch);
        assert!(
            matches!(decide(false, true, &ok), Decision::Keep(m) if m.contains("did not finish"))
        );
        assert!(matches!(decide(true, false, &ok), Decision::Keep(m) if m.contains("checks")));
        assert_eq!(
            decide(
                true,
                true,
                &SavesVerdict::Refused(vec!["FAIL save A: x".into()])
            ),
            Decision::Keep(SAVES_NEED_UPGRADE.into())
        );
        assert!(matches!(
            decide(true, true, &SavesVerdict::Unavailable("no check".into())),
            Decision::Keep(m) if m.contains("could not be checked")
        ));
    }

    #[test]
    fn a_chosen_build_from_another_install_moves_the_saves_first() {
        assert!(chosen_moves_saves(Some("a"), Some("b")));
        assert!(!chosen_moves_saves(Some("a"), Some("a")));
        // A build that does not record its install switches as before.
        assert!(!chosen_moves_saves(None, Some("b")));
        assert!(!chosen_moves_saves(Some("a"), None));
        assert_eq!(
            decide_chosen("new", &SavesVerdict::Accepted(2)),
            Decision::Switch
        );
        assert!(matches!(
            decide_chosen("new", &SavesVerdict::Refused(vec!["FAIL save A: x".into()])),
            Decision::Keep(m) if m.contains("1 of your saves would not load") && m.contains("not made current")
        ));
        assert!(matches!(
            decide_chosen("new", &SavesVerdict::Unavailable("no check".into())),
            Decision::Keep(m) if m.contains("could not be checked")
        ));
    }
}
