//! Read-only proof for the closed hf_s97 candidate; no cache/profile registration.
use asset_cache::{
    bundle::ExplorationBundle,
    character::{AnimatedCharacter, Gesture, HumeHead, Locomotion},
};
use std::{
    error::Error,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Clone, Copy)]
struct Source {
    path: &'static str,
    bytes: u64,
    sha256: &'static str,
}
// Independent audit gate, intentionally separate from the decoder recipe.
const SOURCES: [Source; 7] = [
    Source {
        path: "ROM/32/58.DAT",
        bytes: 1_678_320,
        sha256: "11bb21d2dbb52f793b30752f75cc92f78e6299c38dc6994b6081208a3bc1ec1f",
    },
    Source {
        path: "ROM/32/59.DAT",
        bytes: 97_168,
        sha256: "a5eae6a687dfe417453c8870e531a53ffa1c5bfd3bc27f3c4601b393857e74c9",
    },
    Source {
        path: "ROM/32/77.DAT",
        bytes: 33_296,
        sha256: "fc553c5bfe34b4f01f05ce22fcbb9dbf2c527f60b16d8c8805a0e7ceccc19769",
    },
    Source {
        path: "ROM/32/111.DAT",
        bytes: 54_992,
        sha256: "61401c985573dabc74d9c440974a952b793976184ef5fd151e3661a9a43d350a",
    },
    Source {
        path: "ROM/33/28.DAT",
        bytes: 17_040,
        sha256: "bdc93dfd43e6039e1ad9a0dcec9bcdc1a48113bb3dfcd723b2532b7e1f789754",
    },
    Source {
        path: "ROM/33/60.DAT",
        bytes: 26_176,
        sha256: "59344b04ee817903ba4d4f152e6fe80881f25a13ed075ebc7ed0c896bd854e47",
    },
    Source {
        path: "ROM/33/92.DAT",
        bytes: 16_384,
        sha256: "5a2a20df547c9b3a5f30ccc479cc5e739639cf9e75d5859c2938539589adee66",
    },
];
fn canonical_root(root: &Path) -> Result<PathBuf> {
    let meta = fs::symlink_metadata(root)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("Owned root must be a real directory".into());
    }
    Ok(root.canonicalize()?)
}
fn prove_source(root: &Path, source: Source) -> Result<()> {
    let mut path = root.to_path_buf();
    for part in Path::new(source.path).components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return Err("Non-relative source recipe".into());
        }
        path.push(part);
        if fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Err(format!("Symlink source component: {}", source.path).into());
        }
    }
    if !path.canonicalize()?.starts_with(root) {
        return Err("Source escaped owned root".into());
    }
    let file = fs::File::open(&path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() != source.bytes {
        return Err(format!("Source extent mismatch: {}", source.path).into());
    }
    let mut bytes = Vec::with_capacity(source.bytes as usize + 1);
    file.take(source.bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != source.bytes {
        return Err(format!("Source changed extent: {}", source.path).into());
    }
    // Fixed executable and stdin avoid shell interpolation, PATH substitution,
    // filename parsing and a second unbounded read by the hash utility.
    let mut child = Command::new("/usr/bin/sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("Missing hash input")?
        .write_all(&bytes)?;
    let output = child.wait_with_output()?;
    let expected = format!("{}  -\n", source.sha256);
    if !output.status.success() || output.stdout != expected.as_bytes() || !output.stderr.is_empty()
    {
        return Err(format!("Source SHA256 mismatch: {}", source.path).into());
    }
    Ok(())
}
fn preflight(root: &Path) -> Result<PathBuf> {
    let root = canonical_root(root)?;
    for source in SOURCES {
        prove_source(&root, source)?;
    }
    Ok(root)
}
fn compare_legacy(root: &Path, path: &Path) -> Result<()> {
    let bundle = ExplorationBundle::read(path)?;
    let cached = &bundle.character;
    let source = if cached.supports_head(HumeHead::Alternate) {
        AnimatedCharacter::load_hume_appearances(root)?
    } else {
        AnimatedCharacter::load_hume(root)?
    };
    let cached_id = cached.identity()?;
    let source_id = source.identity()?;
    if cached.has_body_states() == source.has_body_states() {
        if cached_id != source_id {
            return Err("Frozen Hume identity changed".into());
        }
        println!("legacy exact character identity: {cached_id:016x}");
    } else {
        println!("legacy pre-body clip set: identity comparison unavailable (cache {cached_id:016x}, source {source_id:016x}); checking supported states only");
    }
    for head in [HumeHead::Default, HumeHead::Alternate] {
        if cached.supports_head(head)
            && cached.surface_for_head(head)? != source.surface_for_head(head)?
        {
            return Err(format!("Frozen Hume surface differs: {head:?}").into());
        }
    }
    let mut samples = 0;
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        if !cached.has_body_states() && matches!(state, Locomotion::Rest | Locomotion::Downed) {
            continue;
        }
        let period = cached.period(state)?;
        if period != source.period(state)? {
            return Err("Frozen Hume period changed".into());
        }
        for frame in [0., period / 2., period] {
            for gesture in [
                None,
                Some((Gesture::Wave, 0.5)),
                Some((Gesture::Bow, 0.5)),
                Some((Gesture::Strike, 0.5)),
            ] {
                if cached.mesh_with_gesture(state, frame, gesture)?
                    != source.mesh_with_gesture(state, frame, gesture)?
                    || cached.hand_attachment(state, frame, gesture)?
                        != source.hand_attachment(state, frame, gesture)?
                {
                    return Err(format!(
                        "Frozen Hume sample changed: {state:?}/{frame}/{gesture:?}"
                    )
                    .into());
                }
                samples += 1;
            }
        }
    }
    println!("legacy exact mesh/surface/hand comparison: {samples} samples; cache read only");
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = args
        .next()
        .ok_or("audit_body_candidate <owned-root> [frozen-legacy-bundle]")?;
    let legacy = args.next();
    if args.next().is_some() {
        return Err("Unexpected additional argument".into());
    }
    let root = preflight(Path::new(&root))?;
    for source in SOURCES {
        println!(
            "source {} bytes={} sha256={}",
            source.path, source.bytes, source.sha256
        );
    }
    let candidate = asset_cache::body_probe::load_candidate(&root)?;
    let report = asset_cache::body_probe::audit_candidate(&candidate)?;
    println!("{report:#?}");
    if let Some(path) = legacy {
        compare_legacy(&root, Path::new(&path))?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static ID: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "body-proof-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn first(root: &Path, bytes: usize) {
        let path = root.join(SOURCES[0].path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }
    #[test]
    fn body_preflight_rejects_truncated_before_hash() {
        let temp = Temp::new();
        first(&temp.0, 8);
        let root = canonical_root(&temp.0).unwrap();
        assert!(prove_source(&root, SOURCES[0])
            .unwrap_err()
            .to_string()
            .contains("extent"));
    }
    #[test]
    fn body_preflight_rejects_exact_size_wrong_hash() {
        let temp = Temp::new();
        first(&temp.0, SOURCES[0].bytes as usize);
        let root = canonical_root(&temp.0).unwrap();
        assert!(prove_source(&root, SOURCES[0])
            .unwrap_err()
            .to_string()
            .contains("SHA256"));
    }
    #[cfg(unix)]
    #[test]
    fn body_preflight_rejects_symlink_root_and_component() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let outside = Temp::new();
        symlink(&outside.0, temp.0.join("linked")).unwrap();
        assert!(canonical_root(&temp.0.join("linked")).is_err());
        symlink(&outside.0, temp.0.join("ROM")).unwrap();
        assert!(prove_source(&canonical_root(&temp.0).unwrap(), SOURCES[0])
            .unwrap_err()
            .to_string()
            .contains("Symlink"));
    }
}
