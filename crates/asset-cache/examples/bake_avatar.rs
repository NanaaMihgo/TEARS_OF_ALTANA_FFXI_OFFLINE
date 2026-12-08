//! Produce one exclusive optional avatar artifact; never touch profiles/packages.
//!
//! `bake_avatar [--output-root <root>] <owned-root> <new-output-directory>`
//! The new output directory must lie below `$PWD/target`, or, with
//! `--output-root`, below that existing directory, which must be outside the
//! repository and the owned installation.
use asset_cache::character::BodyBinding;
use asset_cache::{
    avatar, body_probe,
    character::{Gesture, Locomotion},
};
use std::{
    error::Error,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use world_core::appearance::{calibration_identity, Appearance, HUME_FEMALE_ASSEMBLY};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HASHES: [&str; 7] = [
    "11bb21d2dbb52f793b30752f75cc92f78e6299c38dc6994b6081208a3bc1ec1f",
    "a5eae6a687dfe417453c8870e531a53ffa1c5bfd3bc27f3c4601b393857e74c9",
    "fc553c5bfe34b4f01f05ce22fcbb9dbf2c527f60b16d8c8805a0e7ceccc19769",
    "61401c985573dabc74d9c440974a952b793976184ef5fd151e3661a9a43d350a",
    "bdc93dfd43e6039e1ad9a0dcec9bcdc1a48113bb3dfcd723b2532b7e1f789754",
    "59344b04ee817903ba4d4f152e6fe80881f25a13ed075ebc7ed0c896bd854e47",
    "5a2a20df547c9b3a5f30ccc479cc5e739639cf9e75d5859c2938539589adee66",
];

fn no_symlinks(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut current = PathBuf::new();
    for part in absolute.components() {
        match asset_cache::local_path::part(&part) {
            asset_cache::local_path::Part::Refuse => {
                return Err("Unsafe avatar output/source path".into())
            }
            asset_cache::local_path::Part::Drive => {
                current.push(part);
                continue;
            }
            asset_cache::local_path::Part::Inspect => {}
        }
        current.push(part);
        if fs::symlink_metadata(&current)?.file_type().is_symlink() {
            return Err("Symlink source/output refused".into());
        }
    }
    Ok(absolute.canonicalize()?)
}
fn same_object(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    if a.file_type() != b.file_type() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    {
        matches!((a.created(), b.created()), (Ok(a), Ok(b)) if a == b)
    }
}
fn verify_handle(file: &fs::File, path: &Path, expected: &fs::Metadata) -> Result<()> {
    if !same_object(expected, &file.metadata()?)
        || no_symlinks(path)? != path
        || !same_object(expected, &fs::symlink_metadata(path)?)
    {
        return Err("Avatar file/directory identity changed".into());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))? != path {
            return Err("Avatar opened descriptor moved outside expected path".into());
        }
    }
    Ok(())
}
fn through_directory(file: &fs::File, path: &Path, name: &std::ffi::OsStr) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let _ = path;
        PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd())).join(name)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = file;
        path.join(name)
    }
}
struct Output {
    path: PathBuf,
    directory: fs::File,
    identity: fs::Metadata,
    parent_path: PathBuf,
    parent: fs::File,
    parent_identity: fs::Metadata,
}
impl Output {
    fn create(path: &Path) -> Result<Self> {
        let parent_path = no_symlinks(path.parent().ok_or("Missing output parent")?)?;
        let parent_identity = fs::metadata(&parent_path)?;
        if !parent_identity.is_dir() {
            return Err("Output parent is not a directory".into());
        }
        let parent = asset_cache::local_path::open_directory(&parent_path)?;
        verify_handle(&parent, &parent_path, &parent_identity)?;
        let name = path.file_name().ok_or("Missing output name")?;
        let pinned = through_directory(&parent, &parent_path, name);
        fs::create_dir(&pinned)?;
        let directory = asset_cache::local_path::open_directory(&pinned)?;
        let identity = directory.metadata()?;
        let output = Self {
            path: parent_path.join(name),
            directory,
            identity,
            parent_path,
            parent,
            parent_identity,
        };
        output.verify()?;
        Ok(output)
    }
    fn verify(&self) -> Result<()> {
        verify_handle(&self.parent, &self.parent_path, &self.parent_identity)?;
        if !self.identity.is_dir() {
            return Err("Output is not a directory".into());
        }
        verify_handle(&self.directory, &self.path, &self.identity)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        if Path::new(name).components().count() != 1
            || !matches!(
                Path::new(name).components().next(),
                Some(Component::Normal(_))
            )
        {
            return Err("Unsafe output filename".into());
        }
        self.verify()?;
        let pinned = through_directory(&self.directory, &self.path, name.as_ref());
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(pinned)?;
        let identity = file.metadata()?;
        let path = self.path.join(name);
        verify_handle(&file, &path, &identity)?;
        self.verify()?;
        file.write_all(bytes)?;
        file.sync_all()?;
        verify_handle(&file, &path, &identity)?;
        self.verify()
    }
}
/// Lowercase hex SHA-256, computed in process (the crate's FIPS-checked
/// implementation) so no platform hashing utility is needed.
fn sha256(bytes: &[u8]) -> Result<String> {
    Ok(asset_cache::external_decode::hex(
        &asset_cache::external_decode::sha256(bytes),
    ))
}
/// Read one body source as the install has it: bounded, unchanged while read,
/// inside the owned root. A size or hash other than the reference client's
/// is a compat line, not an error (a client that revised the body); the
/// decoders and the source/cache checks below validate what was read.
/// Returns the bytes' length and hex SHA-256.
fn prove_source(root: &Path, index: usize) -> Result<(u64, String)> {
    let (relative, expected) = body_probe::FILES[index];
    let path = no_symlinks(&root.join(relative))?;
    if !path.starts_with(root) {
        return Err("Source escaped owned root".into());
    }
    let file = fs::File::open(&path)?;
    let metadata = file.metadata()?;
    let len = metadata.len();
    if !metadata.is_file() || len == 0 || len > 8 * 1024 * 1024 {
        return Err(format!("Source extent out of bounds: {relative}").into());
    }
    verify_handle(&file, &path, &metadata)?;
    let mut bytes = Vec::with_capacity(len as usize + 1);
    (&file).take(len + 1).read_to_end(&mut bytes)?;
    verify_handle(&file, &path, &metadata)?;
    let after = file.metadata()?;
    if after.len() != metadata.len() || after.modified()? != metadata.modified()? {
        return Err(format!("Source changed during read: {relative}").into());
    }
    if bytes.len() as u64 != len {
        return Err(format!("Source changed during read: {relative}").into());
    }
    let hash = sha256(&bytes)?;
    if len != expected || hash != HASHES[index] {
        println!(
            "{}",
            formats::client_profile::compat_line(
                "source file",
                relative,
                formats::client_profile::CompatStatus::Resolved,
                "differs from the reference client's; read as the install has it",
            )
        );
    }
    Ok((len, hash))
}
fn preflight(root: &Path) -> Result<(PathBuf, Vec<(u64, String)>)> {
    let root = no_symlinks(root)?;
    if !root.is_dir() {
        return Err("Owned root must be a directory".into());
    }
    let observed = (0..body_probe::FILES.len())
        .map(|i| prove_source(&root, i))
        .collect::<Result<Vec<_>>>()?;
    Ok((root, observed))
}
const USAGE: &str = "bake_avatar [--output-root <root>] <owned-root> <exclusive-output-directory>";
fn workspace_root() -> Result<PathBuf> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("Missing workspace root")?
        .to_path_buf())
}
/// The directory the output must lie below: `$PWD/target` by default, else an
/// explicit root outside the repository and the owned install.
fn allowed_root(root: Option<&Path>, owned: &Path) -> Result<PathBuf> {
    let Some(root) = root else {
        return no_symlinks(&std::env::current_dir()?.join("target"));
    };
    let root = no_symlinks(root)?;
    if !root.is_dir() {
        return Err("--output-root must be an existing directory".into());
    }
    let repo = workspace_root()?.canonicalize()?;
    if root.starts_with(&repo) || root.starts_with(owned) {
        return Err("--output-root must be outside the repository and the owned install".into());
    }
    Ok(root)
}
fn output_path(output: &Path, owned: &Path, target: &Path) -> Result<PathBuf> {
    if output
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err("Unsafe avatar output path".into());
    }
    let name = output
        .file_name()
        .ok_or("Missing avatar output directory name")?;
    let parent = no_symlinks(
        output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let path = parent.join(name);
    if !parent.starts_with(target) || path.starts_with(owned) {
        return Err(
            "Avatar output must be a new directory under workspace target (or --output-root), outside owned data"
                .into(),
        );
    }
    Ok(path)
}
fn run(root: &Path, output: &Path, output_root: Option<&Path>) -> Result<()> {
    let (root, observed) = preflight(root)?;
    let output = output_path(output, &root, &allowed_root(output_root, &root)?)?;
    if output.exists() || fs::symlink_metadata(&output).is_ok() {
        return Err("Avatar output already exists".into());
    }
    let source = body_probe::load_candidate(&root)?;
    let report = body_probe::audit_candidate(&source)?;
    // Another client's body is kept under the committed key (`avatar`).
    let _ = report.identity;
    source.bind(BodyBinding::Appearance(Appearance::HumeFemale));
    let bytes = avatar::encode(&source)?;
    let cached = avatar::decode(&bytes)?;
    if cached.identity()? != source.identity()?
        || cached.surface()? != source.surface()?
        || cached.calibration_identity()? != source.calibration_identity()?
    {
        return Err("Avatar source/cache identity or surface mismatch".into());
    }
    let mut samples = 0;
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        let period = source.period(state)?;
        if period != cached.period(state)? {
            return Err("Avatar source/cache period mismatch".into());
        }
        for frame in [0., 0.5, period * 0.5, period] {
            for gesture in [
                None,
                Some((Gesture::Wave, 0.5)),
                Some((Gesture::Bow, 0.5)),
                Some((Gesture::Strike, 0.5)),
            ] {
                if source.mesh_with_gesture(state, frame, gesture)?
                    != cached.mesh_with_gesture(state, frame, gesture)?
                    || source.hand_attachment(state, frame, gesture)?
                        != cached.hand_attachment(state, frame, gesture)?
                {
                    return Err("Avatar source/cache posed mesh or hand mismatch".into());
                }
                samples += 1;
            }
        }
    }
    // The loader reads original files separately: re-audit the closed input
    // hashes after decoding before publishing any artifact.
    if preflight(&root)?.1 != observed {
        return Err("Source changed during the bake".into());
    }
    let calibration = calibration_identity(Appearance::HumeFemale);
    let registry = format!("FFXI_AVATARS_V1\nhume-female\thume-female.avatar\t{HUME_FEMALE_ASSEMBLY:016x}\t{calibration:016x}\n");
    let mut notes = format!("Optional Hume female/default avatar artifact v1\nassembly={HUME_FEMALE_ASSEMBLY:016x}\ncalibration={calibration:016x}\nrequired_features=000003ff\nsource_vs_cache_exact_mesh_surface_hand_samples={samples}\nsource_clips=137; canonical_cache_clips=10\nNo terrain/package/profile writes. Stats/collider remain Hume. Authored gestures/mainhand props; no retail gear models, left shield, twohand IK, H2H pair or ranged/casting poses proved by this cache. Native creation/Continue/actor-isolation checks remain separate.\n");
    for ((path, _), (len, hash)) in body_probe::FILES.into_iter().zip(&observed) {
        notes.push_str(&format!("source {path} bytes={len} sha256={hash}\n"));
    }
    let manifest = [
        ("avatars.registry", registry.as_bytes()),
        ("hume-female.avatar", bytes.as_slice()),
        ("proof.txt", notes.as_bytes()),
    ]
    .into_iter()
    .map(|(name, data)| Ok(format!("{}  {name}\n", sha256(data)?)))
    .collect::<Result<Vec<_>>>()?
    .concat();
    let writer = Output::create(&output)?;
    writer.write("hume-female.avatar", &bytes)?;
    writer.write("avatars.registry", registry.as_bytes())?;
    writer.write("proof.txt", notes.as_bytes())?;
    writer.write("manifest.sha256", manifest.as_bytes())?;
    avatar::check_metadata(&output.join("avatars.registry"))?;
    let loaded = avatar::Registry::read(&output.join("avatars.registry"))?;
    if loaded.character(Appearance::HumeFemale)?.identity()? != source.identity()? {
        return Err("Published avatar registry mismatch".into());
    }
    println!("PASS exclusive avatar {} bytes={} assembly={HUME_FEMALE_ASSEMBLY:016x} calibration={calibration:016x}; {samples} exact source/cache mesh/surface/hand samples; registry={:016x}", output.display(), bytes.len(), loaded.identity());
    Ok(())
}
struct Arguments {
    owned: PathBuf,
    output: PathBuf,
    /// `--output-root`: the directory the output must lie below, instead of
    /// `$PWD/target`.
    root: Option<PathBuf>,
}
fn arguments(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Arguments> {
    let mut args = args.peekable();
    let root = if args.peek().is_some_and(|a| a == "--output-root") {
        args.next();
        Some(PathBuf::from(args.next().ok_or(USAGE)?))
    } else {
        None
    };
    let owned = PathBuf::from(args.next().ok_or(USAGE)?);
    let output = PathBuf::from(args.next().ok_or("Missing exclusive output directory")?);
    if args.next().is_some() {
        return Err("Unexpected additional argument".into());
    }
    Ok(Arguments {
        owned,
        output,
        root,
    })
}
fn main() -> Result<()> {
    let a = arguments(std::env::args_os().skip(1))?;
    run(&a.owned, &a.output, a.root.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "bake-avatar-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn avatar_baker_bounds_sources_and_observes_another_clients() {
        let temp = Temp::new();
        let path = temp.0.join(body_probe::FILES[0].0);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, []).unwrap();
        assert!(prove_source(&temp.0, 0)
            .unwrap_err()
            .to_string()
            .contains("extent"));
        // Another client's file (another size and hash) is read as it is;
        // the decoders and source/cache checks judge it.
        fs::write(&path, [7; 4]).unwrap();
        assert_eq!(
            prove_source(&temp.0, 0).unwrap(),
            (4, sha256(&[7; 4]).unwrap())
        );
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(9 * 1024 * 1024)
            .unwrap();
        assert!(prove_source(&temp.0, 0).is_err());
        assert!(!temp.0.join("avatars.registry").exists());
    }
    #[test]
    fn avatar_baker_output_files_are_exclusive_and_preserve_existing_bytes() {
        let temp = Temp::new();
        let path = temp.0.join("output");
        let writer = Output::create(&path).unwrap();
        writer.write("hume-female.avatar", b"preserve").unwrap();
        assert!(writer.write("hume-female.avatar", b"replace").is_err());
        assert!(writer.write("../outside", b"escape").is_err());
        assert!(Output::create(&path).is_err());
        assert_eq!(
            fs::read(path.join("hume-female.avatar")).unwrap(),
            b"preserve"
        );
        let target = no_symlinks(&std::env::current_dir().unwrap().join("target"));
        if let Ok(target) = target {
            assert!(output_path(&temp.0.join("outside"), &temp.0, &target).is_err());
        }
    }
    #[test]
    fn avatar_baker_parses_an_optional_output_root() {
        let parse = |a: &[&str]| arguments(a.iter().map(std::ffi::OsString::from));
        assert!(parse(&["/owned", "/x/target/a1"]).is_ok_and(|a| a.root.is_none()));
        assert!(
            parse(&["--output-root", "/build", "/owned", "/build/a1"]).is_ok_and(|a| a
                .root
                .as_deref()
                == Some(Path::new("/build"))
                && a.owned == Path::new("/owned")
                && a.output == Path::new("/build/a1"))
        );
        assert!(parse(&["--output-root"]).is_err());
        assert!(parse(&["/owned"]).is_err());
        assert!(parse(&["/owned", "/out", "extra"]).is_err());
    }
    #[test]
    fn avatar_baker_output_root_admits_only_paths_below_it() {
        let build = Temp::new();
        let owned = Temp::new();
        let root = allowed_root(Some(&build.0), &no_symlinks(&owned.0).unwrap()).unwrap();
        assert!(output_path(&build.0.join("a1"), &owned.0, &root).is_ok());
        assert!(output_path(&owned.0.join("a1"), &owned.0, &root).is_err());
        assert!(allowed_root(Some(&build.0.join("missing")), &owned.0).is_err());
        assert!(allowed_root(Some(&workspace_root().unwrap()), &owned.0).is_err());
        assert!(allowed_root(Some(&owned.0), &no_symlinks(&owned.0).unwrap()).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn avatar_baker_rejects_source_and_output_symlink_components() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let outside = Temp::new();
        symlink(&outside.0, temp.0.join("ROM")).unwrap();
        assert!(prove_source(&temp.0, 0)
            .unwrap_err()
            .to_string()
            .contains("Symlink"));
        assert!(no_symlinks(&temp.0.join("ROM")).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn avatar_baker_detects_source_handle_rename_before_reading() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let outside = Temp::new();
        let path = temp.0.join("source");
        fs::write(&path, b"original").unwrap();
        let file = fs::File::open(&path).unwrap();
        let identity = file.metadata().unwrap();
        verify_handle(&file, &path, &identity).unwrap();
        fs::rename(&path, outside.0.join("moved")).unwrap();
        fs::write(outside.0.join("replacement"), b"outside").unwrap();
        symlink(outside.0.join("replacement"), &path).unwrap();
        assert!(verify_handle(&file, &path, &identity).is_err());
        assert_eq!(fs::read(outside.0.join("replacement")).unwrap(), b"outside");
    }
    #[cfg(unix)]
    #[test]
    fn avatar_baker_detects_output_directory_and_parent_substitution() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let outside = Temp::new();
        let path = temp.0.join("output");
        let writer = Output::create(&path).unwrap();
        writer.write("retained", b"preserve").unwrap();
        fs::rename(&path, temp.0.join("moved")).unwrap();
        symlink(&outside.0, &path).unwrap();
        assert!(writer.write("redirected", b"refuse").is_err());
        assert!(!outside.0.join("redirected").exists());
        assert_eq!(
            fs::read(temp.0.join("moved/retained")).unwrap(),
            b"preserve"
        );

        let parent = temp.0.join("parent");
        fs::create_dir(&parent).unwrap();
        let writer = Output::create(&parent.join("child")).unwrap();
        fs::rename(&parent, temp.0.join("moved-parent")).unwrap();
        symlink(&outside.0, &parent).unwrap();
        assert!(writer.write("redirected", b"refuse").is_err());
        assert!(!outside.0.join("child").exists());
        assert!(!temp.0.join("moved-parent/child/redirected").exists());
    }
}
