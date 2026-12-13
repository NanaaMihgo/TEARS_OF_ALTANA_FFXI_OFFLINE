//! The component rule shared by the path walks that refuse `.`, `..` and
//! symlinked components: a Windows absolute path starts with a drive prefix
//! (`C:` or `\\?\C:`), which is accepted but names no file of its own to
//! inspect; any other prefix (a UNC share or device path) is refused. Also
//! how such a walk opens a directory it holds.
use std::fs::File;
use std::path::{Component, Path, Prefix};

/// How a checked walk treats one component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// `.`, `..` or a non-drive prefix: the path is refused.
    Refuse,
    /// A local drive prefix: kept, not inspected.
    Drive,
    /// The root or a name: inspected (symlinks refused).
    Inspect,
}

pub fn part(component: &Component) -> Part {
    match component {
        Component::ParentDir | Component::CurDir => Part::Refuse,
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => Part::Drive,
            _ => Part::Refuse,
        },
        Component::RootDir | Component::Normal(_) => Part::Inspect,
    }
}

/// The source tree this program was compiled from, when it is on this
/// machine: a development build. A released tool runs on a player's
/// machine, where that folder does not exist, and there is none.
pub fn source_tree() -> Option<std::path::PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .ok()
}

/// Whether `path` (canonical) lies in the source tree this program was
/// compiled from. The bake tools refuse to write game data there; away
/// from the source tree there is nothing to refuse.
pub fn in_source_tree(path: impl AsRef<Path>) -> bool {
    source_tree().is_some_and(|tree| path.as_ref().starts_with(tree))
}

/// Opens a directory to hold while checking and writing below it. Windows
/// needs FILE_FLAG_BACKUP_SEMANTICS to open a directory at all; sharing read
/// and write but not delete keeps the held directory (and so its ancestors)
/// from being renamed or removed until it is closed.
pub fn open_directory(path: &Path) -> std::io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_WRITE: u32 = 0x2;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }
    #[cfg(not(windows))]
    {
        File::open(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn dots_are_refused_and_names_inspected() {
        let parts: Vec<Part> = Path::new("/a/./b/../c")
            .components()
            .map(|c| part(&c))
            .collect();
        // `components` drops interior `.`; `..` stays.
        assert_eq!(
            parts,
            [
                Part::Inspect,
                Part::Inspect,
                Part::Inspect,
                Part::Refuse,
                Part::Inspect
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn only_local_drive_prefixes_are_accepted() {
        let first = |p: &str| part(&Path::new(p).components().next().unwrap());
        assert_eq!(first(r"C:\Games"), Part::Drive);
        assert_eq!(first(r"\\?\C:\Games"), Part::Drive);
        assert_eq!(first(r"\\server\share\Games"), Part::Refuse);
        assert_eq!(first(r"\\.\pipe\x"), Part::Refuse);
    }
}
