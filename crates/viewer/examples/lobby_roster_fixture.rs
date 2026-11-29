//! A scratch character-select roster for lobby captures (re886): adds
//! characters of each race, several jobs and nations and a 24-letter name to
//! a NEW or copied scratch save directory. Never point it at real saves.
//!
//! lobby_roster_fixture <SCRATCH_SAVE_DIR>
use std::path::Path;
use viewer::frontend::{appearance_for, look_for};
use world_core::{campaign::Campaign, jobs::Job};
use world_host::{
    identity::{CharacterEntry, Profile},
    roster::Store,
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [dir] = args.as_slice() else {
        return Err("lobby_roster_fixture SCRATCH_SAVE_DIR".into());
    };
    let root = Path::new(dir);
    let real = root
        .components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("saves" | "saves-backups")));
    let path = root.to_string_lossy();
    if real || !(path.contains("scratch") || path.contains("temp")) {
        return Err("use a scratch or temp directory (never real saves)".into());
    }
    // The roster store directly: the fixture is a picture of a roster, not a
    // host-admitted creation (non-Hume entry needs a staged host).
    let store = Store::new(root);
    let mut loaded = store.load()?;
    let have = loaded.roster().profiles().len();
    // (name, race row, face, hair, size, job, nation)
    let wanted: [(&str, usize, usize, usize, usize, Job, Campaign); 6] = [
        ("Kupipi", 5, 2, 0, 0, Job::WhiteMage, Campaign::Windurst),
        ("Volker", 7, 1, 1, 2, Job::Warrior, Campaign::Bastok),
        ("Shantotto", 4, 3, 1, 1, Job::BlackMage, Campaign::Windurst),
        ("Prishe", 6, 0, 0, 1, Job::Monk, Campaign::SanDoria),
        (
            "Mithrandelleswynthariona",
            3,
            4,
            0,
            2,
            Job::RedMage,
            Campaign::SanDoria,
        ),
        ("Curilla", 3, 5, 1, 1, Job::Thief, Campaign::SanDoria),
    ];
    for (name, race, face, hair, size, job, nation) in
        wanted.into_iter().take(8usize.saturating_sub(have))
    {
        let appearance = appearance_for(race, face, hair).ok_or("no appearance")?;
        let look = look_for(face, hair, size).ok_or("no look")?;
        let profile =
            Profile::with_look(name.into(), appearance, look, Some(job))?.with_nation(nation);
        let candidate = loaded.roster().create_profile(profile)?;
        loaded = store.commit(&loaded, &candidate)?;
    }
    println!(
        "roster in {}: {} characters",
        root.display(),
        CharacterEntry::load(root).view().profiles.len()
    );
    Ok(())
}
