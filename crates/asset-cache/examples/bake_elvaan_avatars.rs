//! Exclusive combined optional-avatar producer. Source assets, existing caches,
//! profiles and terrain packages are read-only. Gameplay admission is separate.
//!
//! `bake_elvaan_avatars [--output-root <root>] <owned-root> <existing-hf-registry> <new-output-directory>`
//! The new output directory must lie below the repository's `target/`, or,
//! with `--output-root`, below that existing directory, which must be outside
//! the repository and the owned installation. Every path is absolute.
use asset_cache::{
    avatar,
    character::{AnimatedCharacter, Gesture, Locomotion},
    proof_output::Output,
    rig_probe::{self, Candidate},
    rig_semantics,
};
use std::{
    error::Error,
    ffi::OsString,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use world_core::appearance::{assembly_for, calibration_identity, Appearance};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "bake_elvaan_avatars [--output-root <root>] <owned-root> <existing-hf-registry> <exclusive-output-directory>";
const BODIES: [(Appearance, &str); 3] = [
    (Appearance::HumeFemale, "hume-female"),
    (Appearance::ElvaanMale, "elvaan-male"),
    (Appearance::ElvaanFemale, "elvaan-female"),
];
const STATES: [Locomotion; 5] = [
    Locomotion::Idle,
    Locomotion::Walk,
    Locomotion::Run,
    Locomotion::Rest,
    Locomotion::Downed,
];
struct Arguments {
    owned: PathBuf,
    registry: PathBuf,
    output: PathBuf,
    /// `--output-root`: the directory the output must lie below, instead of
    /// the repository's `target/`.
    root: Option<PathBuf>,
}
fn arguments(args: impl Iterator<Item = OsString>) -> Result<Arguments> {
    let mut args = args.peekable();
    let root = if args.peek().is_some_and(|a| a == "--output-root") {
        args.next();
        Some(PathBuf::from(args.next().ok_or(USAGE)?))
    } else {
        None
    };
    let owned = PathBuf::from(args.next().ok_or(USAGE)?);
    let registry = PathBuf::from(args.next().ok_or(USAGE)?);
    let output = PathBuf::from(args.next().ok_or(USAGE)?);
    if args.next().is_some()
        || [&owned, &registry, &output]
            .into_iter()
            .chain(root.as_ref())
            .any(|p| !p.is_absolute())
    {
        return Err("Every path must be an explicit absolute path; no extra arguments".into());
    }
    Ok(Arguments {
        owned,
        registry,
        output,
        root,
    })
}
fn sha256(bytes: &[u8]) -> Result<String> {
    if bytes.len() > avatar::MAX_CACHE_BYTES {
        return Err("SHA256 input exceeds the artifact bound".into());
    }
    let mut child = Command::new("/usr/bin/sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .ok_or("Missing SHA256 input")?
        .write_all(bytes);
    // Always reap the fixed utility, including a broken input pipe.
    let output = child.wait_with_output()?;
    written?;
    if !output.status.success() || !output.stderr.is_empty() || output.stdout.len() != 68 {
        return Err("SHA256 utility failed".into());
    }
    let text = std::str::from_utf8(&output.stdout)?;
    let hash = text
        .strip_suffix("  -\n")
        .ok_or("Unexpected SHA256 result")?;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Invalid SHA256 result".into());
    }
    Ok(hash.to_owned())
}
fn frames(period: f32) -> Result<[f32; 4]> {
    if !period.is_finite() || period <= 0. {
        return Err("Invalid animation period".into());
    }
    // Four distinct in-cycle times, rather than the aliased loop endpoints.
    let frames = [0., period * 0.19, period * 0.47, period * 0.83];
    if frames.iter().any(|f| !f.is_finite()) || frames.windows(2).any(|p| p[0] >= p[1]) {
        return Err("Animation samples alias or overflow".into());
    }
    Ok(frames)
}
fn parity(
    appearance: Appearance,
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
) -> Result<usize> {
    let expected = assembly_for(appearance).ok_or("Optional body required")?;
    if source.identity()? != expected
        || cached.identity()? != expected
        || source.calibration_identity()? != calibration_identity(appearance)
        || cached.calibration_identity()? != calibration_identity(appearance)
        || source.surface()? != cached.surface()?
    {
        return Err("Source/cache assembly, calibration or surface differs".into());
    }
    let mut samples = 0;
    for state in STATES {
        let period = source.period(state)?;
        if period.to_bits() != cached.period(state)?.to_bits() {
            return Err("Source/cache animation period differs".into());
        }
        for frame in frames(period)? {
            for gesture in [
                None,
                Some((Gesture::Wave, 0.37)),
                Some((Gesture::Bow, 0.61)),
                Some((Gesture::Strike, 0.73)),
            ] {
                if source.mesh_with_gesture(state, frame, gesture)?
                    != cached.mesh_with_gesture(state, frame, gesture)?
                    || source.hand_attachment(state, frame, gesture)?
                        != cached.hand_attachment(state, frame, gesture)?
                {
                    return Err("Source/cache exact posed mesh or hand differs".into());
                }
                samples += 1;
            }
        }
    }
    // Downed remains clamped past the terminal frame; this is separate from
    // the 80 distinct in-cycle mesh/hand samples above.
    let end = source.period(Locomotion::Downed)?;
    let terminal = source.mesh(Locomotion::Downed, end)?;
    if terminal != cached.mesh(Locomotion::Downed, end)?
        || terminal != source.mesh(Locomotion::Downed, end + 100.)?
        || terminal != cached.mesh(Locomotion::Downed, end + 100.)?
        || source.hand_attachment(Locomotion::Downed, end, None)?
            != cached.hand_attachment(Locomotion::Downed, end + 100., None)?
    {
        return Err("Source/cache downed terminal differs or fails to clamp".into());
    }
    Ok(samples)
}
fn registry_text() -> String {
    let mut text = String::from("FFXI_AVATARS_V2\n");
    for (appearance, key) in BODIES {
        text.push_str(&format!(
            "{key}\t{key}.avatar\t{:016x}\t{:016x}\n",
            assembly_for(appearance).expect("closed optional body"),
            calibration_identity(appearance)
        ));
    }
    text
}
fn manifest(files: &[(&str, &[u8])]) -> Result<String> {
    files
        .iter()
        .map(|(name, bytes)| Ok(format!("{}  {name}\n", sha256(bytes)?)))
        .collect::<Result<Vec<_>>>()
        .map(|lines| lines.concat())
}
fn workspace_root() -> Result<PathBuf> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("Missing workspace root")?
        .to_path_buf())
}
/// The directory the output must lie below: the repository's `target/` by
/// default, else an explicit root outside the repository and the install.
fn allowed_root(root: Option<&Path>, owned: &Path) -> Result<PathBuf> {
    let Some(root) = root else {
        return Ok(workspace_root()?.join("target"));
    };
    let root = root.canonicalize()?;
    let repo = workspace_root()?.canonicalize()?;
    if root.starts_with(&repo) || root.starts_with(owned.canonicalize()?) {
        return Err("--output-root must be outside the repository and the owned install".into());
    }
    Ok(root)
}
fn run(owned: &Path, existing: &Path, output: &Path, root: Option<&Path>) -> Result<()> {
    // Registry::read bounds every row and fully decodes before publishing it.
    // The original HF byte vector is retained, rather than re-encoded.
    let hf_registry = avatar::Registry::read(existing)?;
    let hf_bytes = hf_registry.cache_bytes(Appearance::HumeFemale)?.to_vec();
    let hf = hf_registry.character(Appearance::HumeFemale)?;
    if hf.identity()? != assembly_for(Appearance::HumeFemale).unwrap()
        || hf.calibration_identity()? != calibration_identity(Appearance::HumeFemale)
    {
        return Err("Existing HF proof does not match its closed body".into());
    }
    let mut caches = vec![hf_bytes];
    let mut proof = String::from("Combined optional-avatar cache proof v2\nHume female cache copied byte-exact from fully decoded existing registry.\nNew Elvaan source clips are reduced to the ten canonical cache clips; identity, periods, surface and same-pose hand/mesh remain exact.\nSamples: frames=period*[0,0.19,0.47,0.83]; gestures=None,Wave@0.37,Bow@0.61,Strike@0.73; five locomotion states. Downed terminal clamping checked separately.\nAuthored gesture/mainhand calibration; no retail equipment models, left-shield socket, twohand IK, H2H pair, ranged/casting pose or retail75 stat proof. Gameplay race/profile admission and native cached creation/Continue/NPC isolation remain separate gates. No terrain, package, profile or existing-cache writes.\n");
    for (candidate, appearance) in [
        (Candidate::Em99, Appearance::ElvaanMale),
        (Candidate::Ef99, Appearance::ElvaanFemale),
    ] {
        // load_owned enforces all seven pinned source extents and independent
        // SHA256 hashes before and after decoding, then the source assembly audit.
        let source = rig_probe::load_owned(owned, candidate)?;
        let assembly = rig_probe::audit(candidate, &source)?;
        let semantic = rig_semantics::audit(candidate, &source)?;
        let bytes = avatar::encode_for(appearance, &source)?;
        let cached = avatar::decode(&bytes)?;
        // Never call the full-source clip-count audit on the canonical cache.
        let count = parity(appearance, &source, &cached)?;
        if count != 80 {
            return Err("Incomplete exact cache parity samples".into());
        }
        proof.push_str(&format!("{} assembly={:016x} calibration={:016x} source_clips={} canonical_cache_clips=10 exact_mesh_surface_hand_samples={count} semantic_gesture_samples={} semantic_crossfade_samples={}\n", candidate.key(), assembly.identity, semantic.calibration, assembly.clip_count, semantic.gesture_samples, semantic.crossfade_samples));
        for file in rig_probe::files(candidate) {
            proof.push_str(&format!(
                "source {} bytes={} sha256={}\n",
                file.path, file.bytes, file.sha256
            ));
        }
        caches.push(bytes);
    }
    // Complete every decoding/proof operation before creating the output.
    let registry = registry_text();
    let files = [
        ("hume-female.avatar", caches[0].as_slice()),
        ("elvaan-male.avatar", caches[1].as_slice()),
        ("elvaan-female.avatar", caches[2].as_slice()),
        ("avatars.registry", registry.as_bytes()),
        ("proof.txt", proof.as_bytes()),
    ];
    let hashes = manifest(&files)?;
    let writer = Output::create(output, &allowed_root(root, owned)?, owned)?;
    for (name, bytes) in files {
        writer.write(name, bytes)?;
    }
    writer.write("manifest.sha256", hashes.as_bytes())?;
    writer.verify()?;
    avatar::check_metadata(&writer.path().join("avatars.registry"))?;
    let published = avatar::Registry::read(&writer.path().join("avatars.registry"))?;
    for ((appearance, _), bytes) in BODIES.into_iter().zip(&caches) {
        if published.cache_bytes(appearance)? != bytes.as_slice() {
            return Err("Published cache bytes differ from the proven artifacts".into());
        }
    }
    writer.verify()?;
    println!("PASS combined optional avatar registry={:016x}; byte-exact HF; 80 exact mesh/surface/hand samples per Elvaan body; output={}", published.identity(), writer.path().display());
    Ok(())
}
fn main() -> Result<()> {
    let a = arguments(std::env::args_os().skip(1))?;
    run(&a.owned, &a.registry, &a.output, a.root.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elvaan_baker_arguments_are_closed_and_explicit() {
        let parse = |args: &[&str]| arguments(args.iter().map(|s| OsString::from(*s)));
        assert!(parse(&[
            "/owned data",
            "/cache/avatars.registry",
            "/target/new-proof"
        ])
        .is_ok_and(|a| a.root.is_none()));
        assert!(parse(&[
            "--output-root",
            "/build",
            "/owned data",
            "/cache/avatars.registry",
            "/build/avatars"
        ])
        .is_ok_and(|a| a.root.as_deref() == Some(Path::new("/build"))));
        for args in [
            &[][..],
            &["/owned", "/registry"][..],
            &["owned", "/registry", "/target/out"][..],
            &["/owned", "/registry", "out"][..],
            &["/owned", "/registry", "/target/out", "extra"][..],
            &[
                "--output-root",
                "build",
                "/owned",
                "/registry",
                "/build/out",
            ][..],
            &["--output-root", "/build", "/owned", "/registry"][..],
            &[
                "/owned",
                "--output-root",
                "/build",
                "/registry",
                "/build/out",
            ][..],
        ] {
            assert!(parse(args).is_err());
        }
    }
    #[test]
    fn elvaan_baker_samples_are_nonaliased_and_registry_is_closed() {
        assert_eq!(frames(100.).unwrap(), [0., 19., 47., 83.]);
        for period in [0., -1., f32::NAN, f32::INFINITY, f32::from_bits(1)] {
            assert!(frames(period).is_err());
        }
        assert_eq!(registry_text(), "FFXI_AVATARS_V2\nhume-female\thume-female.avatar\t7d70a0043a0ccf8b\t9f735a55a4aa90d3\nelvaan-male\telvaan-male.avatar\td464b5d68fe4aa0a\tf80e7f9392567fa6\nelvaan-female\telvaan-female.avatar\t08d871b1760c4f94\t57155997c591ccb1\n");
    }
    #[test]
    fn elvaan_baker_manifest_has_five_independent_sha_rows() {
        assert_eq!(
            sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let files = [
            ("hume-female.avatar", &b"hf"[..]),
            ("elvaan-male.avatar", &b"em"[..]),
            ("elvaan-female.avatar", &b"ef"[..]),
            ("avatars.registry", &b"registry"[..]),
            ("proof.txt", &b"proof"[..]),
        ];
        let manifest = manifest(&files).unwrap();
        assert_eq!(manifest.lines().count(), 5);
        let mut hashes = std::collections::BTreeSet::new();
        for (line, (name, _)) in manifest.lines().zip(files) {
            let (hash, actual) = line.split_once("  ").unwrap();
            assert_eq!(actual, name);
            assert_eq!(hash.len(), 64);
            assert!(hashes.insert(hash));
        }
    }
    #[test]
    fn elvaan_baker_owned_canonical_roundtrip_parity() {
        let Ok(root) = std::env::var("FFXI_DATA_DIR") else {
            return;
        };
        for (candidate, appearance) in [
            (Candidate::Em99, Appearance::ElvaanMale),
            (Candidate::Ef99, Appearance::ElvaanFemale),
        ] {
            let source = rig_probe::load_owned(Path::new(&root), candidate).unwrap();
            rig_semantics::audit(candidate, &source).unwrap();
            let bytes = avatar::encode_for(appearance, &source).unwrap();
            let cached = avatar::decode(&bytes).unwrap();
            assert_eq!(parity(appearance, &source, &cached).unwrap(), 80);
            let other = if appearance == Appearance::ElvaanMale {
                Appearance::ElvaanFemale
            } else {
                Appearance::ElvaanMale
            };
            assert!(parity(other, &source, &cached).is_err());
        }
    }
}
