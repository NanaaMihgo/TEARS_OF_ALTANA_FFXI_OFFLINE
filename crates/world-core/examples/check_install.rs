//! Check that a FINAL FANTASY XI install is one the engine can build from,
//! and report how it differs from the one the engine was made against.
//!
//! `check_install <FINAL FANTASY XI>`
//!
//! First the install's structure (`formats::client_profile`): the base and
//! the eight expansion table pairs with at least the minimum client's slots,
//! an area-name table with at least its rows, and the zone file of every
//! area the engine knows (`world_core::landscapes::VERIFIED`) resolving to
//! a file. An install below that is too old: one sentence says what is
//! missing and the exit status is 1, so the game builder stops before
//! baking.
//!
//! Then a report, never a refusal: one `compat` line per table pair, the
//! area-name table and each known zone file
//! (`compat\t<feature>\t<key>\t<status>\t<detail>`, collected by the builder
//! into DIR/.build/compat.tsv), and an `install-digest\t<hex>` line
//! (`formats::client_profile::install_digest`, the digest the builder's
//! step records keep and the launcher compares). A zone file whose fingerprint differs from
//! the engine's is `resolved`: its bundle bakes under the area's own key
//! (`landscapes::zone_key`) and its geometry is checked as it bakes
//! (`Definition::validate_scene`). A
//! summary line ends the output; the exit status is 0.
use formats::client_profile::{compat_line, install_digest, ClientProfile, CompatStatus};
use std::path::Path;
use world_core::{area::fingerprint, landscapes::VERIFIED};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root] = args.as_slice() else {
        eprintln!("usage: check_install <FINAL FANTASY XI>");
        std::process::exit(2);
    };
    let root = Path::new(root);
    let zone_slots: Vec<usize> = VERIFIED
        .iter()
        .map(|l| formats::ftable::zone_slot(u32::from(l.area)))
        .collect();
    let profile = match ClientProfile::read_requiring(root, &zone_slots) {
        Ok(profile) => profile,
        Err(too_old) => {
            println!("TOO OLD {too_old}");
            std::process::exit(1);
        }
    };
    let later = profile.later_than_minimum();
    for line in profile.install_lines() {
        println!("{line}");
    }
    match install_digest(root, &profile) {
        Ok(digest) => println!("install-digest\t{digest}"),
        Err(e) => {
            println!("TOO OLD the install's tables could not be read ({e}).");
            std::process::exit(1);
        }
    }
    let reflection = fingerprint(b"FFXI engine world: upward Y reflection v1");
    let (mut matched, mut differ, mut missing) = (0usize, 0usize, 0usize);
    for landscape in VERIFIED {
        let key = landscape.area.to_string();
        let path = root.join(landscape.source);
        let line = match std::fs::read(&path) {
            Ok(bytes) if fingerprint(&bytes) ^ reflection == landscape.scene => {
                matched += 1;
                compat_line("zone", &key, CompatStatus::Ok, landscape.source)
            }
            Ok(bytes) => {
                differ += 1;
                compat_line(
                    "zone",
                    &key,
                    CompatStatus::Resolved,
                    &format!(
                        "{}: identity {:016x}, the engine's {:016x}; baked under the area's key, its geometry checked as baked",
                        landscape.source,
                        fingerprint(&bytes) ^ reflection,
                        landscape.scene
                    ),
                )
            }
            Err(e) => {
                missing += 1;
                compat_line(
                    "zone",
                    &key,
                    CompatStatus::Off,
                    &format!("{}: {e}", landscape.source),
                )
            }
        };
        println!("{line}");
    }
    println!(
        "install: {} slots, {} area-name rows{}; zone files: {matched} match, {differ} differ, {missing} missing (of {})",
        profile.slot_count(),
        profile.area_rows,
        if later {
            " (a later client than the minimum)"
        } else {
            ""
        },
        VERIFIED.len()
    );
}
