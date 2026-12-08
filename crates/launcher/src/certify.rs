//! Scene certification in the background.
//!
//! The builder makes a build playable before it certifies the scenes
//! (`scripts/build-game.py --defer-certify`); build.json then says
//! `"certified": false`. While the launcher is open it runs the remaining
//! phase (`--certify`) for the current build in the background, with the
//! build task machinery. The player can pause it; it starts again at the next
//! launch, and the builder keeps the scenes already judged, so it resumes.
//! The game reads the certified list when it starts, so a game started after
//! certification ends uses it.
use crate::builds::{Build, Set};
use crate::tasks::Task;
use std::path::PathBuf;
use std::time::Instant;

/// What the launcher says about a build whose certification is pending.
pub const PENDING: &str =
    "Cutscenes are still being checked; they play now, checked versions arrive after a restart.";

pub enum Certify {
    Idle,
    Running {
        build: String,
        task: Task,
        last: Option<String>,
        started: Instant,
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

impl Certify {
    /// The build this state is about, if any.
    pub fn build(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Running { build, .. } | Self::Paused { build } | Self::Failed { build, .. } => {
                Some(build)
            }
        }
    }
}

/// Whether background certification should start now for `current`:
/// nothing about it is running, paused or failed, the build is playable
/// with certification pending and can start here, the launcher is not
/// building or checking (`busy`), and the source tree and the install are
/// known (`configured`). A starter build is not certified while the rest of
/// the world is wanted (`rest_wanted`, `rest.rs`): the full set built over it
/// replaces the start towns' certification with its own.
pub fn due(
    state: &Certify,
    current: Option<&Build>,
    busy: bool,
    configured: bool,
    rest_wanted: bool,
) -> bool {
    matches!(state, Certify::Idle)
        && !busy
        && configured
        && current.is_some_and(|b| {
            b.finished
                && b.certification_pending
                && b.runnable().is_ok()
                && !(b.set == Set::Starter && rest_wanted)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::Kind;
    use std::path::Path;

    fn build(finished: bool, pending: bool) -> Build {
        Build {
            name: "game".into(),
            path: "/b/game".into(),
            real: "/b/game".into(),
            kind: Kind::Script {
                script: "play.sh".into(),
                checks: vec![],
            },
            version: None,
            source_commit: None,
            source_clean: None,
            finished,
            certification_pending: pending,
            set: crate::builds::Set::Full,
            areas: None,
        }
    }

    #[test]
    fn starts_only_for_a_playable_pending_build_when_nothing_else_runs() {
        let pending = build(true, true);
        let ok = cfg!(unix); // a play.sh build cannot start on Windows
        assert_eq!(due(&Certify::Idle, Some(&pending), false, true, true), ok);
        assert!(!due(
            &Certify::Idle,
            Some(&build(true, false)),
            false,
            true,
            true
        ));
        assert!(!due(
            &Certify::Idle,
            Some(&build(false, true)),
            false,
            true,
            true
        ));
        assert!(!due(&Certify::Idle, None, false, true, true));
        assert!(!due(&Certify::Idle, Some(&pending), true, true, true));
        assert!(!due(&Certify::Idle, Some(&pending), false, false, true));
        let paused = Certify::Paused {
            build: "game".into(),
        };
        assert!(!due(&paused, Some(&pending), false, true, true));
        assert_eq!(paused.build(), Some("game"));
        let failed = Certify::Failed {
            build: "game".into(),
            log: Path::new("/l/certify.log").into(),
        };
        assert!(!due(&failed, Some(&pending), false, true, true));
        assert!(PENDING.contains("play now") && PENDING.contains("after a restart"));
        // A starter build: certified only when the rest of the world is not wanted.
        let starter = Build {
            set: Set::Starter,
            ..pending.clone()
        };
        assert!(!due(&Certify::Idle, Some(&starter), false, true, true));
        assert_eq!(due(&Certify::Idle, Some(&starter), false, true, false), ok);
    }
}
