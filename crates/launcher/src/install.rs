//! The FINAL FANTASY XI folder the player chose: whether the engine can build
//! from it, and its install digest. Only the chosen folder is read, and only
//! its structure (`formats::client_profile`); the launcher never searches the
//! disk for installs.
use formats::client_profile::{install_digest, ClientProfile};
use std::path::Path;

/// What the chosen folder is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// At or above the minimum client; `later` when it holds more than it.
    Supported { later: bool },
    /// An install older than the minimum client: the profile's sentence.
    TooOld(String),
    /// Not an install's top folder at all.
    NotInstall,
}

impl Verdict {
    pub fn of(folder: &Path) -> Self {
        if !folder.join("FTABLE.DAT").is_file() {
            return Self::NotInstall;
        }
        match ClientProfile::read(folder) {
            Ok(p) => Self::Supported {
                later: p.later_than_minimum(),
            },
            Err(too_old) => Self::TooOld(too_old.0),
        }
    }

    pub fn supported(&self) -> bool {
        matches!(self, Self::Supported { .. })
    }

    /// The one line the launcher shows under the folder.
    pub fn line(&self) -> String {
        match self {
            Self::Supported { .. } => "Supported".into(),
            Self::TooOld(sentence) => format!(
                "Too old: {}; update it through PlayOnline",
                sentence.trim_end_matches('.')
            ),
            Self::NotInstall => NOT_INSTALL.into(),
        }
    }
}

pub const NOT_INSTALL: &str = "This is not a FINAL FANTASY XI install. Choose the folder that holds ROM, ROM2 to ROM9 and FTABLE.DAT (its name is FINAL FANTASY XI, inside PlayOnline's SquareEnix folder).";

/// The install digest of the chosen folder, as the builder records it
/// (`formats::client_profile::install_digest`).
pub fn digest(folder: &Path) -> Result<String, String> {
    let profile = ClientProfile::read(folder).map_err(|e| e.0)?;
    install_digest(folder, &profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;

    #[test]
    fn a_folder_that_is_not_an_install_says_what_to_choose() {
        let dir = TestDir::new("not-install");
        assert_eq!(Verdict::of(dir.path()), Verdict::NotInstall);
        assert!(Verdict::of(dir.path()).line().contains("ROM2 to ROM9"));
        // Tables, but nothing else: an install too old (or broken) to use.
        std::fs::write(dir.path().join("FTABLE.DAT"), [0u8; 4]).unwrap();
        std::fs::write(dir.path().join("VTABLE.DAT"), [0u8; 2]).unwrap();
        let v = Verdict::of(dir.path());
        assert!(matches!(v, Verdict::TooOld(_)), "{v:?}");
        let line = v.line();
        assert!(line.starts_with("Too old: "), "{line}");
        assert!(line.ends_with("; update it through PlayOnline"), "{line}");
        assert!(digest(dir.path()).is_err());
    }

    #[test]
    fn wording() {
        assert_eq!(Verdict::Supported { later: true }.line(), "Supported");
        assert_eq!(
            Verdict::TooOld("The install has no ROM9 expansion tables.".into()).line(),
            "Too old: The install has no ROM9 expansion tables; update it through PlayOnline"
        );
    }

    /// The launcher's digest and the builder's (scripts/build-game.py,
    /// `install_digest`) agree on the same files and report rows. Skips
    /// without Python 3.
    #[test]
    fn the_digest_agrees_with_the_builder() {
        let dir = TestDir::new("digest");
        let root = dir.path();
        std::fs::create_dir_all(root.join("ROM2")).unwrap();
        std::fs::create_dir_all(root.join("ROM9")).unwrap();
        std::fs::write(root.join("FTABLE.DAT"), b"\x01\x02\x03").unwrap();
        std::fs::write(root.join("VTABLE.DAT"), b"\x01").unwrap();
        std::fs::write(root.join("ROM2/FTABLE2.DAT"), vec![7u8; 5000]).unwrap();
        std::fs::write(root.join("ROM9/VTABLE9.DAT"), b"").unwrap();
        let rows = vec![
            "install\tROM\tresolved\t109401 slots (2 owned); minimum 102961".to_string(),
            "install\tarea-names\tresolved\t300 rows; minimum 298".to_string(),
        ];
        let ours = formats::client_profile::digest_of(root, &rows).unwrap();
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/build-game.py");
        let code = "import importlib.util, sys, types\n\
                    from pathlib import Path\n\
                    spec = importlib.util.spec_from_file_location('bg', sys.argv[1])\n\
                    bg = importlib.util.module_from_spec(spec); spec.loader.exec_module(bg)\n\
                    ctx = types.SimpleNamespace(data=Path(sys.argv[2]))\n\
                    print(bg.install_digest(ctx, sys.argv[3:]))\n";
        let python = if cfg!(windows) { "python" } else { "python3" };
        let out = match std::process::Command::new(python)
            .arg("-c")
            .arg(code)
            .arg(&script)
            .arg(root)
            .args(&rows)
            .output()
        {
            Ok(out) => out,
            Err(e) => {
                eprintln!("SKIPPING: {python} not available ({e})");
                return;
            }
        };
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), ours);
    }

    /// Gated on the owned install: it is supported and has a digest.
    #[test]
    fn the_owned_install_is_supported() {
        let Some(dir) = std::env::var_os("FFXI_DATA_DIR") else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = Path::new(&dir);
        assert!(Verdict::of(root).supported());
        assert_eq!(digest(root).unwrap().len(), 64);
    }
}
