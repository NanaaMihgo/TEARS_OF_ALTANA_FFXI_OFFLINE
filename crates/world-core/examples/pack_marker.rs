//! Print a story pack's marker text, the exact bytes the engine expects in
//! the pack's `.rules` file beside the area catalog.
//!
//! `pack_marker lightbringer|rank-ten`
//!
//! Most `.rules` files are copies of `content/campaign/*.txt`; these two are
//! Rust constants, so the game builder asks the engine's own crate for them
//! instead of keeping a second copy that could drift.
use std::io::Write;
use world_core::nation_mission::finale::{lightbringer, rank_ten};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let marker = match args.as_slice() {
        [pack] if pack == "lightbringer" => lightbringer::PACK_MARKER,
        [pack] if pack == "rank-ten" => rank_ten::PACK_MARKER,
        _ => {
            eprintln!("usage: pack_marker lightbringer|rank-ten");
            std::process::exit(2);
        }
    };
    std::io::stdout()
        .write_all(marker.as_bytes())
        .expect("write the marker to stdout");
}
