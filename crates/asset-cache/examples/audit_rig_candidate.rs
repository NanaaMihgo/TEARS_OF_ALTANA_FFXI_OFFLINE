//! Read-only audit of closed source cohorts; no gameplay body registration.
use asset_cache::rig_probe::{self, Candidate};
use std::{ffi::OsString, path::PathBuf};

const USAGE: &str = "audit_rig_candidate <em_s99|ef_s99|mit_raw108|gal_raw107|tar_raw93|tar_althead_raw93> <owned-root>";

fn arguments(mut args: impl Iterator<Item = OsString>) -> Result<(Candidate, PathBuf), String> {
    let key = args.next().ok_or(USAGE)?;
    let root = args.next().ok_or(USAGE)?;
    if args.next().is_some() || root.is_empty() {
        return Err(USAGE.into());
    }
    let key = key.to_str().ok_or("Candidate key must be ASCII")?;
    Ok((Candidate::parse(key)?, root.into()))
}

fn main() -> Result<(), String> {
    let (candidate, root) = arguments(std::env::args_os().skip(1))?;
    let character = rig_probe::load_owned(&root, candidate)?;
    let report = rig_probe::audit(candidate, &character)?;
    println!(
        "PASS closed owned source assembly audit: {}",
        candidate.key()
    );
    for source in rig_probe::files(candidate) {
        println!(
            "source {} bytes={} sha256={}",
            source.path, source.bytes, source.sha256
        );
    }
    print_report(candidate, &report);
    println!("Read-only numerical/source proof. Native five-state rendering, visual body labels, semantic hand/gesture calibration, equipment models and manual acceptance remain unverified. No public appearance/capability, avatar registry, terrain bundle or profile writes.");
    Ok(())
}

fn print_report(candidate: Candidate, report: &rig_probe::Report) {
    println!(
        "candidate={} decoded_identity={:016x} raw_bone_frame={:016x}",
        candidate.key(),
        report.identity,
        report.bone_frame
    );
    println!(
        "bones={} parts={} clips={} images={} source_vertices={} posed_vertices={} triangles={}",
        report.bone_count,
        report.part_count,
        report.clip_count,
        report.image_count,
        report.source_vertex_count,
        report.vertex_count,
        report.triangle_count
    );
    println!("bind_bounds={:?} numerical_pose_samples={} downed_terminal_clamped={} sparse_seam_pair_diagnostics={}",
        report.bind_bounds, report.samples.len(), report.downed_terminal_clamped, report.seams.len());
    println!("Sparse point-distance seam diagnostics do not prove watertight anatomy. Raw bone-frame fingerprint is not a semantic calibration/admission identity.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<(Candidate, PathBuf), String> {
        arguments(args.iter().map(|s| OsString::from(*s)))
    }

    #[test]
    fn rig_audit_arguments_require_exact_closed_key_and_owned_root() {
        for (key, expected) in [("em_s99", Candidate::Em99), ("ef_s99", Candidate::Ef99)] {
            let (candidate, root) = parse(&[key, "/owned path/FFXI"]).unwrap();
            assert_eq!(candidate, expected);
            assert_eq!(candidate.key(), key);
            assert_eq!(root, PathBuf::from("/owned path/FFXI"));
        }
        for args in [
            &[][..],
            &["em_s99"][..],
            &["em_s99", ""][..],
            &["em_s99", "/owned", "extra"][..],
            &["elvaan", "/owned"][..],
            &["hf_s97", "/owned"][..],
            &["EM_S99", "/owned"][..],
            &["../em_s99", "/owned"][..],
        ] {
            assert!(parse(args).is_err(), "accepted {args:?}");
        }
    }

    #[test]
    fn rig_audit_source_cohorts_keep_seven_exact_paths_extents_and_independent_skeleton_hashes() {
        for (candidate, expected, total, skeleton_hash) in [
            (
                Candidate::Em99,
                [
                    ("ROM/37/31.DAT", 2_016_880),
                    ("ROM/37/32.DAT", 111_952),
                    ("ROM/37/48.DAT", 36_256),
                    ("ROM/37/83.DAT", 57_120),
                    ("ROM/37/127.DAT", 17_040),
                    ("ROM/38/30.DAT", 24_176),
                    ("ROM/38/61.DAT", 16_464),
                ],
                2_279_888,
                "ef4b0c39af5abfcc23d15fb550855c7e9fcfd04c98608037e9b026c48b2d930f",
            ),
            (
                Candidate::Ef99,
                [
                    ("ROM/42/4.DAT", 1_841_056),
                    ("ROM/42/5.DAT", 89_072),
                    ("ROM/42/21.DAT", 31_616),
                    ("ROM/42/56.DAT", 57_104),
                    ("ROM/42/100.DAT", 16_688),
                    ("ROM/43/3.DAT", 24_352),
                    ("ROM/43/34.DAT", 17_392),
                ],
                2_077_280,
                "c60619b9246babe8c72ffa683956a8b075a1e2448cdf1dd59a8bccc3dad36cca",
            ),
        ] {
            let sources = rig_probe::files(candidate);
            assert!(sources.iter().map(|s| (s.path, s.bytes)).eq(expected));
            assert_eq!(sources[0].sha256, skeleton_hash);
            assert_eq!(sources.iter().map(|s| s.bytes).sum::<u64>(), total);
            let mut paths = std::collections::BTreeSet::new();
            let mut hashes = std::collections::BTreeSet::new();
            for source in sources {
                assert!(paths.insert(source.path));
                assert!(hashes.insert(source.sha256));
                assert_eq!(source.sha256.len(), 64);
                assert!(source
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
                assert!(source.bytes <= 8 * 1024 * 1024);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn rig_audit_preserves_non_utf8_root_and_rejects_non_utf8_candidate_key() {
        use std::os::unix::ffi::OsStringExt;
        let root = OsString::from_vec(vec![b'/', b'o', 0xff]);
        let (_, parsed) = arguments([OsString::from("em_s99"), root.clone()].into_iter()).unwrap();
        assert_eq!(parsed.as_os_str(), root.as_os_str());
        assert!(arguments([OsString::from_vec(vec![0xff]), root].into_iter()).is_err());
    }

    #[test]
    fn mg_a_audit_arguments_accept_only_exact_new_keys() {
        for (key, expected) in [
            ("mit_raw108", Candidate::MithraRaw108),
            ("gal_raw107", Candidate::GalkaRaw107),
            ("tar_raw93", Candidate::TaruRaw93),
            ("tar_althead_raw93", Candidate::TaruAlternateHeadRaw93),
        ] {
            let (candidate, root) = parse(&[key, "/owned path/FFXI"]).unwrap();
            assert_eq!(candidate, expected);
            assert_eq!(candidate.key(), key);
            assert_eq!(root, PathBuf::from("/owned path/FFXI"));
            for args in [vec![key], vec![key, ""], vec![key, "/owned", "extra"]] {
                assert!(parse(&args).is_err(), "accepted {args:?}");
            }
            assert!(USAGE.contains(key));
        }
        for key in [
            "mithra",
            "galka",
            "mit",
            "gal",
            "mit_raw107",
            "gal_raw108",
            "MIT_RAW108",
            "GAL_RAW107",
            "../mit_raw108",
            "gal_raw107/",
        ] {
            assert!(parse(&[key, "/owned"]).is_err(), "accepted {key}");
        }
    }

    #[test]
    fn mg_a_audit_fourteen_manifest_rows_match_independent_closed_evidence() {
        let expected = [
            (
                Candidate::MithraRaw108,
                [
                    (
                        "ROM/51/89.DAT",
                        1_921_856,
                        "f71c0c2962e17d11f8301ddfe9b4d637473fbad91a0e913576a7ecc0f686cbd0",
                    ),
                    (
                        "ROM/51/90.DAT",
                        123_744,
                        "db0f892605bf7018e72dc45380080641ec608b415497bbf6ad27fb44e82de53d",
                    ),
                    (
                        "ROM/51/94.DAT",
                        32_208,
                        "241dcc6c3d970a69beb0d7010248a4caa44df8fb68f60662d7c6b9e26cfa9799",
                    ),
                    (
                        "ROM/52/13.DAT",
                        52_944,
                        "1e24e20fb5b90729584fb365cc47f2baec403214f9d39b6aa941b8e41035027d",
                    ),
                    (
                        "ROM/52/57.DAT",
                        17_296,
                        "290557ba94ab58a3271a691cdf3c274ce3c7527bdeeb5a703747fdde24707c9f",
                    ),
                    (
                        "ROM/52/88.DAT",
                        26_544,
                        "73edc23d1cb0dfd017f7b9e25949ee695166fd2a6870211eccd3db7f4c3ea419",
                    ),
                    (
                        "ROM/52/119.DAT",
                        16_096,
                        "a8bf05289157262f4ce422483e378c3ce7d9c11601573a6090a5b8584967df35",
                    ),
                ],
                2_190_688,
            ),
            (
                Candidate::GalkaRaw107,
                [
                    (
                        "ROM/56/59.DAT",
                        2_059_024,
                        "ba540b64a62cf82acec80b68c7a25de7ff69d0456dd2a57b4c4a0455dd03d53b",
                    ),
                    (
                        "ROM/56/60.DAT",
                        135_584,
                        "e0b2a038f3ebc6c9bcaaf71b1a7f20c5d2899187568610dcba54d4f699961cb5",
                    ),
                    (
                        "ROM/56/64.DAT",
                        30_160,
                        "2c71dc61524da15fb0faa5fd272d640e90494d0aacb00624311e47ffc35a2a09",
                    ),
                    (
                        "ROM/56/111.DAT",
                        62_640,
                        "465dd95946d15d24d93d3e968d5050d96f12a24cf9eded7bca509dd32a70deaa",
                    ),
                    (
                        "ROM/57/27.DAT",
                        16_480,
                        "31c5f80e0bb1123eab5c24868cca47daa44725544115abcfd8ba8247cb503386",
                    ),
                    (
                        "ROM/57/58.DAT",
                        27_328,
                        "9677872628724e63378796a1d6c2ec16c5ae5bb8dc07b8625e4c3bfecbb795a6",
                    ),
                    (
                        "ROM/57/89.DAT",
                        16_848,
                        "a3119ccbca9bf146a71c4034e80fc676434e107ab6d575701a97bdd287aaed21",
                    ),
                ],
                2_348_064,
            ),
        ];
        let mut unique_paths = std::collections::BTreeSet::new();
        let mut unique_hashes = std::collections::BTreeSet::new();
        let mut total_bytes = 0;
        for (candidate, rows, cohort_bytes) in expected {
            let actual = rig_probe::files(candidate);
            assert_eq!(actual.len(), 7);
            for (actual, (path, bytes, sha256)) in actual.iter().zip(rows) {
                assert_eq!(
                    (actual.path, actual.bytes, actual.sha256),
                    (path, bytes, sha256)
                );
                assert!(unique_paths.insert(actual.path));
                assert!(unique_hashes.insert(actual.sha256));
            }
            assert_eq!(actual.iter().map(|s| s.bytes).sum::<u64>(), cohort_bytes);
            total_bytes += cohort_bytes;
        }
        assert_eq!(unique_paths.len(), 14);
        assert_eq!(unique_hashes.len(), 14);
        assert_eq!(total_bytes, 4_538_752);
    }
}
