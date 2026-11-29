//! Check that a FINAL FANTASY XI install has the zone files the engine was
//! made against.
//!
//! `check_install <FINAL FANTASY XI>`
//!
//! Every area the engine knows is identified by a hash of its zone DAT
//! (`world_core::landscapes::VERIFIED`). A from-scratch package can only be
//! built from an install whose zone DATs hash to those identities. This
//! prints one line per mismatching or missing zone file and a summary, and
//! exits non-zero when any differ, so the game builder can stop before
//! spending hours baking.
use std::path::Path;
use world_core::{area::fingerprint, landscapes::VERIFIED};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root] = args.as_slice() else {
        eprintln!("usage: check_install <FINAL FANTASY XI>");
        std::process::exit(2);
    };
    let root = Path::new(root);
    let reflection = fingerprint(b"FFXI engine world: upward Y reflection v1");
    let (mut matched, mut differ, mut missing) = (0usize, 0usize, 0usize);
    for landscape in VERIFIED {
        let path = root.join(landscape.source);
        match std::fs::read(&path) {
            Ok(bytes) if fingerprint(&bytes) ^ reflection == landscape.scene => matched += 1,
            Ok(bytes) => {
                differ += 1;
                println!(
                    "DIFFERS area {} {}: identity {:016x}, engine expects {:016x}",
                    landscape.area,
                    landscape.source,
                    fingerprint(&bytes) ^ reflection,
                    landscape.scene
                );
            }
            Err(e) => {
                missing += 1;
                println!("MISSING area {} {}: {e}", landscape.area, landscape.source);
            }
        }
    }
    println!(
        "zone files: {matched} match, {differ} differ, {missing} missing (of {})",
        VERIFIED.len()
    );
    if differ + missing > 0 {
        std::process::exit(1);
    }
}
