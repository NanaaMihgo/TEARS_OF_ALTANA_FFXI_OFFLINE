//! Read-only closed rig gesture/hand proof; never registers a gameplay body.
use asset_cache::{
    rig_probe::{self, Candidate},
    rig_semantics,
};
use std::{ffi::OsString, path::PathBuf};

const USAGE: &str = "audit_rig_semantics <em_s99|ef_s99> <owned-root>";

fn arguments(mut args: impl Iterator<Item = OsString>) -> Result<(Candidate, PathBuf), String> {
    let key = args.next().ok_or(USAGE)?;
    let root = args.next().ok_or(USAGE)?;
    if args.next().is_some() || root.is_empty() {
        return Err(USAGE.into());
    }
    let key = key
        .to_str()
        .ok_or("Candidate key must be em_s99 or ef_s99")?;
    let candidate = Candidate::parse(key)?;
    match candidate {
        Candidate::Em99 | Candidate::Ef99 => Ok((candidate, root.into())),
        Candidate::MithraRaw108
        | Candidate::GalkaRaw107
        | Candidate::TaruRaw93
        | Candidate::TaruAlternateHeadRaw93 => Err(format!(
            "No semantic calibration for proof-only candidate {}",
            candidate.key()
        )),
    }
}

fn main() -> Result<(), String> {
    let (candidate, root) = arguments(std::env::args_os().skip(1))?;
    let character = rig_probe::load_owned(&root, candidate)?;
    let report = rig_semantics::audit(candidate, &character)?;
    println!("PASS closed rig semantic audit: {}", candidate.key());
    for source in rig_probe::files(candidate) {
        println!(
            "source {} bytes={} sha256={}",
            source.path, source.bytes, source.sha256
        );
    }
    println!(
        "candidate={} assembly={:016x} authored_calibration={:016x}",
        candidate.key(),
        report.identity,
        report.calibration
    );
    println!("bones={} posed_vertices={} triangles={} locomotion_samples={} gesture_samples={} crossfade_samples={}",
        report.bone_count, report.vertex_count, report.triangle_count, report.locomotion_samples,
        report.gesture_samples, report.crossfade_samples);
    println!(
        "max_normal_error={} max_sampled_hand_step={} feet_unchanged={} gesture_endpoints_exact={}",
        report.max_normal_error, report.max_hand_step, report.feet_unchanged, report.endpoint_exact
    );
    println!("Numerical proof of the closed authored gesture and positive-X hand-frame policy only. Sampled continuity/foot invariants do not prove watertight anatomy, actor left/right naming, retail animations or equipment models. Production prop/native visual inspection and manual acceptance remain separate. No public Appearance/capability, registry/cache, terrain or profile writes.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<(Candidate, PathBuf), String> {
        arguments(args.iter().map(|s| OsString::from(*s)))
    }

    #[test]
    fn mg_a_semantic_cli_refuses_raw_candidates_before_owned_loading() {
        // Parsing cannot inspect this path. Refuse the known key before main can
        // call load_owned, regardless of whether a caller supplies an owned root.
        for key in ["mit_raw108", "gal_raw107"] {
            let candidate = Candidate::parse(key).unwrap();
            assert_eq!(candidate.key(), key);
            for root in ["/nonexistent/semantic-root", "/owned path/FFXI"] {
                assert_eq!(
                    parse(&[key, root]).unwrap_err(),
                    format!("No semantic calibration for proof-only candidate {key}")
                );
            }
        }
    }

    #[test]
    fn rig_semantic_cli_requires_exact_two_arguments_and_preserves_root() {
        for (key, expected) in [("em_s99", Candidate::Em99), ("ef_s99", Candidate::Ef99)] {
            let (candidate, root) = parse(&[key, "/owned path/FFXI"]).unwrap();
            assert_eq!(candidate, expected);
            assert_eq!(root, PathBuf::from("/owned path/FFXI"));
        }
        for args in [
            &[][..],
            &["em_s99"][..],
            &["em_s99", ""][..],
            &["em_s99", "/owned", "extra"][..],
        ] {
            assert!(parse(args).is_err(), "accepted {args:?}");
        }
    }

    #[test]
    fn rig_semantic_cli_rejects_unproven_cohorts_and_count_or_label_aliases() {
        for key in [
            "hm_s94",
            "hf_s97",
            "mit_108",
            "gal_107",
            "tar_93",
            "tf_s93",
            "99",
            "elv_",
            "Elvaan",
            "EM_S99",
            "../em_s99",
            "em_s99,ef_s99",
            "",
        ] {
            assert!(
                parse(&[key, "/owned"]).is_err(),
                "accepted unsupported cohort {key:?}"
            );
        }
        assert_eq!(Candidate::parse("em_s99").unwrap().key(), "em_s99");
        assert_eq!(Candidate::parse("ef_s99").unwrap().key(), "ef_s99");
    }

    #[cfg(unix)]
    #[test]
    fn rig_semantic_cli_keeps_os_root_bytes_but_requires_ascii_closed_key() {
        use std::os::unix::ffi::OsStringExt;
        let root = OsString::from_vec(vec![b'/', b'o', 0xff]);
        let (_, parsed) = arguments([OsString::from("ef_s99"), root.clone()].into_iter()).unwrap();
        assert_eq!(parsed.as_os_str(), root.as_os_str());
        assert!(arguments([OsString::from_vec(vec![0xff]), root].into_iter()).is_err());
    }
}
