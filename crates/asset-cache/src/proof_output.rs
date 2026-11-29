//! Exclusive output for read-only asset proof tools (Linux and Windows). This
//! does not publish caches, profiles, or gameplay capabilities. All roots are
//! explicit absolute paths.
//!
//! Linux pins each held directory through `/proc/self/fd`. Windows holds each
//! directory open without delete sharing, so it cannot be renamed, replaced
//! or removed while held, and names files below its held path.
use std::{
    ffi::OsStr,
    fs::{self, File, Metadata, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
const MAX_NAME: usize = 128;

fn safe_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > MAX_NAME
        || matches!(name, "." | "..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || Path::new(name).components().count() != 1
        || !matches!(
            Path::new(name).components().next(),
            Some(Component::Normal(_))
        )
    {
        return Err("Proof output requires one bounded ASCII filename".into());
    }
    Ok(())
}
fn no_symlinks(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err("Proof roots and output must be explicit absolute paths".into());
    }
    let mut current = PathBuf::new();
    for part in path.components() {
        match crate::local_path::part(&part) {
            crate::local_path::Part::Refuse => return Err("Unsafe proof output path".into()),
            crate::local_path::Part::Drive => {
                current.push(part);
                continue;
            }
            crate::local_path::Part::Inspect => {}
        }
        current.push(part);
        if fs::symlink_metadata(&current)
            .map_err(|e| format!("Inspect proof path: {e}"))?
            .file_type()
            .is_symlink()
        {
            return Err("Symlink proof path refused".into());
        }
    }
    path.canonicalize()
        .map_err(|e| format!("Resolve proof path: {e}"))
}
fn same_object(a: &Metadata, b: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.file_type() == b.file_type() && a.dev() == b.dev() && a.ino() == b.ino()
    }
    // Windows: the held directories cannot be renamed or replaced (see
    // `open_directory`); a file is the same object when its type and creation
    // time match.
    #[cfg(windows)]
    {
        a.file_type() == b.file_type()
            && matches!((a.created(), b.created()), (Ok(x), Ok(y)) if x == y)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (a, b);
        false
    }
}
fn verify_file(file: &File, path: &Path, expected: &Metadata) -> Result<()> {
    if !same_object(expected, &file.metadata().map_err(|e| e.to_string())?)
        || no_symlinks(path)? != path
        || !same_object(
            expected,
            &fs::symlink_metadata(path).map_err(|e| e.to_string())?,
        )
    {
        return Err("Proof file/directory identity changed".into());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
            .map_err(|e| e.to_string())?
            != path
        {
            return Err("Proof descriptor moved outside its expected path".into());
        }
    }
    Ok(())
}
fn pinned_path(directory: &Directory, name: &OsStr) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        PathBuf::from(format!("/proc/self/fd/{}", directory.file.as_raw_fd())).join(name)
    }
    // The held directory cannot move (see `open_directory`), so its path is pinned.
    #[cfg(windows)]
    {
        directory.path.join(name)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (directory, name);
        PathBuf::new() // Creation fails closed on platforms without the pinned API.
    }
}
/// Makes a held directory's new entries durable. Windows cannot flush a
/// directory opened for reading and journals the entry itself (NTFS).
fn sync_directory(directory: &File) -> std::io::Result<()> {
    if cfg!(windows) {
        Ok(())
    } else {
        directory.sync_all()
    }
}
struct Directory {
    path: PathBuf,
    file: File,
    identity: Metadata,
}
impl Directory {
    fn open(path: &Path) -> Result<Self> {
        let path = no_symlinks(path)?;
        let expected = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if !expected.is_dir() {
            return Err("Proof root/parent is not a directory".into());
        }
        let file = crate::local_path::open_directory(&path)
            .map_err(|e| format!("Open proof directory: {e}"))?;
        verify_file(&file, &path, &expected)?;
        Ok(Self {
            path,
            file,
            identity: expected,
        })
    }
    fn verify(&self) -> Result<()> {
        verify_file(&self.file, &self.path, &self.identity)
    }
}

/// An exclusively created proof directory beneath an explicit allowed root.
/// Existing files are never truncated. Renamed or substituted roots/parents/
/// directories are rejected before writing through their pinned descriptors.
pub struct Output {
    allowed: Directory,
    owned: Directory,
    parent: Directory,
    directory: Directory,
}
impl Output {
    pub fn create(output: &Path, allowed_root: &Path, owned_root: &Path) -> Result<Self> {
        if !cfg!(any(target_os = "linux", windows)) {
            return Err("Pinned proof output currently requires Linux or Windows".into());
        }
        if !output.is_absolute() {
            return Err("Proof output must be an explicit absolute path".into());
        }
        let name = output
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or("Missing proof output filename")?;
        safe_name(name)?;
        let allowed = Directory::open(allowed_root)?;
        let owned = Directory::open(owned_root)?;
        let parent = Directory::open(output.parent().ok_or("Missing proof output parent")?)?;
        let path = parent.path.join(name);
        if !path.starts_with(&allowed.path) || path == allowed.path || path.starts_with(&owned.path)
        {
            return Err("Proof output must be below allowed root and outside owned root".into());
        }
        allowed.verify()?;
        owned.verify()?;
        parent.verify()?;
        let pinned = pinned_path(&parent, name.as_ref());
        fs::create_dir(&pinned).map_err(|e| format!("Create exclusive proof output: {e}"))?;
        // Open through the held parent, then prove that this is still the newly
        // visible directory before any proof bytes can be published.
        let expected = fs::symlink_metadata(&pinned).map_err(|e| e.to_string())?;
        if !expected.is_dir() || expected.file_type().is_symlink() {
            return Err("Created proof output was substituted".into());
        }
        let file = crate::local_path::open_directory(&pinned).map_err(|e| e.to_string())?;
        let output = Self {
            allowed,
            owned,
            parent,
            directory: Directory {
                path,
                file,
                identity: expected,
            },
        };
        output.verify()?;
        sync_directory(&output.parent.file).map_err(|e| format!("Sync proof parent: {e}"))?;
        Ok(output)
    }
    pub fn path(&self) -> &Path {
        &self.directory.path
    }
    pub fn verify(&self) -> Result<()> {
        self.allowed.verify()?;
        self.owned.verify()?;
        self.parent.verify()?;
        if !self.directory.path.starts_with(&self.allowed.path)
            || self.directory.path.starts_with(&self.owned.path)
        {
            return Err("Proof output boundary changed".into());
        }
        self.directory.verify()
    }
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        safe_name(name)?;
        self.verify()?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(pinned_path(&self.directory, name.as_ref()))
            .map_err(|e| format!("Create exclusive proof file: {e}"))?;
        let identity = file.metadata().map_err(|e| e.to_string())?;
        if !identity.is_file() {
            return Err("Proof output is not a regular file".into());
        }
        let path = self.directory.path.join(name);
        verify_file(&file, &path, &identity)?;
        self.verify()?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("Write proof file: {e}"))?;
        verify_file(&file, &path, &identity)?;
        self.verify()?;
        sync_directory(&self.directory.file).map_err(|e| format!("Sync proof output: {e}"))
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static ID: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "ffxi-proof-output-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn dir(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir(&path).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn proof_output_exclusive_files_and_explicit_boundaries() {
        let temp = Temp::new();
        let allowed = temp.dir("allowed");
        let owned = temp.dir("owned");
        let writer = Output::create(&allowed.join("new"), &allowed, &owned).unwrap();
        assert_eq!(writer.path(), allowed.canonicalize().unwrap().join("new"));
        writer.write("frame-001.png", b"original").unwrap();
        assert!(writer.write("frame-001.png", b"replacement").is_err());
        assert_eq!(
            fs::read(writer.path().join("frame-001.png")).unwrap(),
            b"original"
        );
        assert!(Output::create(writer.path(), &allowed, &owned).is_err());
        assert!(Output::create(&owned.join("new"), &allowed, &owned).is_err());
        assert!(!owned.join("new").exists());
        assert!(Output::create(&temp.0.join("escape"), &allowed, &owned).is_err());
        assert!(!temp.0.join("escape").exists());
        assert!(Output::create(Path::new("relative"), &allowed, &owned).is_err());
        for name in [
            "",
            ".",
            "..",
            "../owned",
            "/absolute",
            "a/b",
            "a\\b",
            "bad\nname",
        ] {
            assert!(writer.write(name, b"refuse").is_err());
        }
        assert!(writer.write(&"a".repeat(MAX_NAME + 1), b"refuse").is_err());
        writer.verify().unwrap();
        let under_allowed = temp.dir("nested-owned");
        assert!(Output::create(&under_allowed.join("new"), &temp.0, &under_allowed).is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn proof_output_refuses_symlink_components_and_existing_file() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let allowed = temp.dir("allowed");
        let owned = temp.dir("owned");
        let outside = temp.dir("outside");
        symlink(&outside, allowed.join("link")).unwrap();
        assert!(Output::create(&allowed.join("link/new"), &allowed, &owned).is_err());
        assert!(!outside.join("new").exists());
        assert!(Output::create(&allowed.join("new"), &allowed.join("link"), &owned).is_err());
        fs::write(allowed.join("file"), b"retained").unwrap();
        assert!(Output::create(&allowed.join("file"), &allowed, &owned).is_err());
        assert_eq!(fs::read(allowed.join("file")).unwrap(), b"retained");
        let writer = Output::create(&allowed.join("new"), &allowed, &owned).unwrap();
        fs::write(outside.join("target"), b"retained").unwrap();
        symlink(outside.join("target"), writer.path().join("frame.png")).unwrap();
        assert!(writer.write("frame.png", b"refuse").is_err());
        assert_eq!(fs::read(outside.join("target")).unwrap(), b"retained");
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn proof_output_detects_directory_and_parent_substitution() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let allowed = temp.dir("allowed");
        let owned = temp.dir("owned");
        let outside = temp.dir("outside");
        let writer = Output::create(&allowed.join("new"), &allowed, &owned).unwrap();
        writer.write("retained", b"original").unwrap();
        fs::rename(writer.path(), allowed.join("moved")).unwrap();
        symlink(&outside, writer.path()).unwrap();
        assert!(writer.verify().is_err());
        assert!(writer.write("redirected", b"refuse").is_err());
        assert!(!outside.join("redirected").exists());
        assert_eq!(
            fs::read(allowed.join("moved/retained")).unwrap(),
            b"original"
        );
        let parent = allowed.join("parent");
        fs::create_dir(&parent).unwrap();
        let writer = Output::create(&parent.join("child"), &allowed, &owned).unwrap();
        fs::rename(&parent, allowed.join("moved-parent")).unwrap();
        symlink(&outside, &parent).unwrap();
        assert!(writer.write("redirected", b"refuse").is_err());
        assert!(!outside.join("child").exists());
        assert!(!allowed.join("moved-parent/child/redirected").exists());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn proof_output_detects_allowed_and_owned_root_substitution() {
        let temp = Temp::new();
        let allowed = temp.dir("allowed");
        let owned = temp.dir("owned");
        let writer = Output::create(&allowed.join("new"), &allowed, &owned).unwrap();
        fs::rename(&owned, temp.0.join("moved-owned")).unwrap();
        fs::create_dir(&owned).unwrap();
        assert!(writer.verify().is_err());
        assert!(writer.write("refused", b"refuse").is_err());
        assert!(!writer.path().join("refused").exists());
        let writer = Output::create(&allowed.join("second"), &allowed, &owned).unwrap();
        fs::rename(&allowed, temp.0.join("moved-allowed")).unwrap();
        fs::create_dir(&allowed).unwrap();
        assert!(writer.verify().is_err());
        assert!(writer.write("refused", b"refuse").is_err());
        assert!(!temp.0.join("moved-allowed/second/refused").exists());
    }
    /// Windows: what Linux detects after the fact cannot happen, since the
    /// held output, parent and roots refuse to be renamed while held.
    #[cfg(windows)]
    #[test]
    fn proof_output_held_directories_cannot_be_moved() {
        let temp = Temp::new();
        let allowed = temp.dir("allowed");
        let owned = temp.dir("owned");
        let parent = allowed.join("parent");
        fs::create_dir(&parent).unwrap();
        let writer = Output::create(&parent.join("child"), &allowed, &owned).unwrap();
        writer.write("retained", b"original").unwrap();
        assert!(fs::rename(writer.path(), parent.join("moved")).is_err());
        assert!(fs::rename(&parent, allowed.join("moved-parent")).is_err());
        assert!(fs::rename(&owned, temp.0.join("moved-owned")).is_err());
        assert!(fs::rename(&allowed, temp.0.join("moved-allowed")).is_err());
        writer.write("second", b"still pinned").unwrap();
        writer.verify().unwrap();
        drop(writer);
        fs::rename(&owned, temp.0.join("moved-owned")).unwrap();
    }
}
