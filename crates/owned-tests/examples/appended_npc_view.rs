//! Make a view of an install that is not the reference install, to run the
//! owned tests against (`docs/DEVELOPMENT.md`, Owned-data tests).
//!
//! `appended_npc_view <install> <new folder>`
//!
//! The new folder links every file of the install, except Norg's entity-name
//! table, which is a copy with one row appended (as a patch adding an NPC
//! there would). With `FFXI_DATA_DIR` at the folder, reference tests skip and
//! contract tests run. Linux only (symbolic links). Refuses an existing
//! folder; never writes to the install. Delete the folder when done.
#[cfg(unix)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [install, view] = args.as_slice() else {
        eprintln!("usage: appended_npc_view <install> <new folder>");
        std::process::exit(2);
    };
    let (install, view) = (std::path::Path::new(install), std::path::Path::new(view));
    if view.exists() {
        eprintln!("{} exists; give a new folder", view.display());
        std::process::exit(1);
    }
    match owned_tests::appended_npc_view(install, view) {
        Ok(rel) => {
            println!("view {} (appended a row to {rel})", view.display());
            match owned_tests::reference_check(view) {
                Ok(()) => println!("reference install: yes"),
                Err(why) => println!("reference install: no ({why})"),
            }
        }
        Err(e) => {
            eprintln!("appended_npc_view: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(unix))]
fn main() {
    eprintln!("appended_npc_view needs symbolic links (Linux)");
    std::process::exit(1);
}
