//! `--check-saves <catalog>`: whether every character in the saves folder
//! (`FFXI_SAVE_DIR`) continues in this build, headless.
//!
//! The launcher runs it on a COPY of the player's saves in a new folder of its
//! own before it switches to a build made from a patched install: saves
//! record area identities (the scene of the zone file a character stands in,
//! its population), and a build from a patched install can change them. For
//! each character on the roster it does what the title's Continue does: read
//! the character's journal, find the saved world in this build's catalog,
//! load that area, connect a host client as the play front end does (with
//! the `--avatars` body registry's presentation capabilities, the race
//! policy and `FFXI_CAMPAIGN`), select the character and Continue. The
//! folder it is given may be changed by that (a selection, a journal
//! migration); that is why it must be a copy. One `PASS save <name>: ...` or
//! `FAIL save <name>: <why>` line per character; the exit status is 0 when
//! none failed, 1 otherwise. With `--previous <catalog>` (the build in use)
//! it first moves the saves from that build's areas to this build's where
//! only the install changed them (`save_rebase`), as `--rebase-saves` does.
use std::path::Path;
use std::sync::Arc;
use world_core::WorldSelection;
use world_host::save::SaveStore;
use world_host::transport::Client;

type Avatars = Arc<asset_cache::avatar::Registry>;

pub fn run(
    catalog: &Path,
    previous: Option<&Path>,
    graph: Arc<world_host::connections::Graph>,
    avatars: Avatars,
) -> Result<bool, String> {
    if std::env::var_os("FFXI_SAVE_DIR").is_none() {
        return Err("--check-saves needs FFXI_SAVE_DIR (a copy of the saves folder)".into());
    }
    let root = SaveStore::default_root();
    // `--previous`: first move the saves from the previous build's areas to
    // this build's where only the install changed them (`save_rebase`).
    let mut rebased = true;
    if let Some(previous) = previous {
        let (before, after) = (
            crate::save_rebase::read(previous)?,
            crate::save_rebase::read(catalog)?,
        );
        let (ok, lines) = crate::save_rebase::rebase(&root, &before, &after);
        lines.iter().for_each(|l| println!("{l}"));
        rebased = ok;
    }
    let choices = crate::area_catalog::read(catalog)?;
    // What the engine does when it starts on the catalog: saved areas an
    // in-place rebuild changed move from their kept copies.
    if crate::save_rebase::kept_dir(catalog).is_dir() {
        let current = crate::save_rebase::built(choices.clone())?;
        let (ok, lines) = crate::save_rebase::rebase_kept(&root, catalog, &current);
        lines.iter().for_each(|l| println!("{l}"));
        rebased &= ok;
    }
    // What the title does before a character is listed: saved records that
    // predate the move of an area's camps are moved, then those that predate
    // an area's field spawns are grown.
    for line in viewer::camp_relocation::upgrade(&root, &choices)
        .into_iter()
        .chain(viewer::field_growth::upgrade(&root, &choices))
    {
        println!("{line}");
    }
    let (ok, lines) = check(&root, choices, graph, avatars);
    lines.iter().for_each(|l| println!("{l}"));
    Ok(ok && rebased)
}

/// The verdict lines for the saves in `root` against the catalog `choices`,
/// and whether every character continues.
pub fn check(
    root: &Path,
    choices: Vec<crate::world_menu::Choice>,
    graph: Arc<world_host::connections::Graph>,
    avatars: Avatars,
) -> (bool, Vec<String>) {
    let mut out = Vec::new();
    let ok = check_into(root, choices, graph, avatars, &mut out);
    (ok, out)
}

fn check_into(
    root: &Path,
    choices: Vec<crate::world_menu::Choice>,
    graph: Arc<world_host::connections::Graph>,
    avatars: Avatars,
    out: &mut Vec<String>,
) -> bool {
    let root = root.to_path_buf();
    let menu = crate::world_menu::Menu::new(choices);
    let entry = world_host::identity::CharacterEntry::load(&root);
    if let Some(error) = &entry.view().error {
        if entry.view().profiles.is_empty() && root.join("characters.roster").exists() {
            out.push(format!(
                "FAIL save roster: the character roster cannot be read: {error}"
            ));
            return false;
        }
    }
    let profiles = entry.view().profiles.clone();
    drop(entry);
    out.push(format!(
        "save-check: {} character(s) in {}",
        profiles.len(),
        root.display()
    ));
    if profiles.is_empty() {
        out.push("PASS saves: no characters yet".into());
        return true;
    }
    let mut all = true;
    for (index, profile) in profiles.iter().enumerate() {
        match check_one(&root, &menu, &graph, &avatars, index, profile) {
            Ok(Checked::Continues(note)) => out.push(format!("PASS save {}: {note}", profile.name)),
            // Saved in an area a smaller first build has not built yet: not
            // a failure; the character continues once the build is finished.
            Ok(Checked::Pending(message)) => {
                out.push(format!("PENDING save {}: {message}", profile.name))
            }
            Err(why) => {
                all = false;
                out.push(format!("FAIL save {}: {why}", profile.name));
            }
        }
    }
    all
}

/// A character that is not refused.
enum Checked {
    Continues(String),
    /// Its saved area is pending (`world.pending`): the message names it.
    Pending(String),
}

fn check_one(
    root: &Path,
    menu: &crate::world_menu::Menu,
    graph: &Arc<world_host::connections::Graph>,
    avatars: &Avatars,
    index: usize,
    profile: &world_host::identity::Profile,
) -> Result<Checked, String> {
    let Some(journal) = world_host::journal::Store::new(root, profile)?.load()? else {
        return Ok(Checked::Continues("no journey yet (starts fresh)".into()));
    };
    let selection: WorldSelection = journal.active().world_selection()?;
    if let Err(crate::world_menu::Unlinked::Pending(message)) = menu.link(selection.scene) {
        return Ok(Checked::Pending(message));
    }
    let saved = menu
        .selection(selection)
        .map_err(|e| format!("its saved area is not in this build ({e})"))?;
    let choice = &menu.choices[saved.index];
    let paths = choice
        .area_paths()
        .ok_or("its saved area has no area content in this build")?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
    let content = crate::area_scene::Content::read_selected(
        &paths,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        selection,
    )?;
    let authority = content.authority(&bundle.terrain, bundle.zone)?;
    // As the play front end connects (`PlayState::connect_shared_presented_
    // selected`): the body registry's presentation capabilities, the race
    // policy and the campaign, then the roster selection and Continue.
    let caps = avatars
        .capabilities(bundle.zone, &bundle.character)
        .map_err(|e| e.to_string())?;
    let campaign = match std::env::var("FFXI_CAMPAIGN") {
        Ok(name) => Some(world_core::campaign::Campaign::parse(&name)?),
        Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err("FFXI_CAMPAIGN must be UTF-8.".into()),
    };
    let race =
        if authority.state().attributes_available && authority.state().race_attributes_available {
            Some(world_core::race_attributes::Readiness::from_source(
                bundle.zone,
                if authority.state().race_attribute_revision == 2 {
                    world_core::race_attributes::SOURCE_V2
                } else {
                    world_core::race_attributes::SOURCE
                },
            )?)
        } else {
            None
        };
    let mut client = Client::shared_with_campaign_admitted_selected(
        authority,
        root.to_path_buf(),
        SaveStore::new(root, bundle.zone),
        graph.clone(),
        false,
        campaign,
        Some(caps),
        race,
        selection,
    )?;
    client.select_character(index)?;
    client.continue_saved()?;
    Ok(Checked::Continues(format!("continues in {}", choice.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_menu::Choice;

    struct Dir(std::path::PathBuf);
    impl Dir {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "ffxi-save-check-{label}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A catalog row whose bundle header names `zone` (enough for the
    /// catalog lookup; the bundle itself does not load).
    fn choice(dir: &Path, zone: u64) -> Choice {
        let mut header = Vec::from(*b"FFXIBAKE");
        header.extend(4u32.to_le_bytes());
        header.extend(zone.to_le_bytes());
        let path = dir.join(format!("{zone}.bin"));
        std::fs::write(&path, &header).unwrap();
        Choice {
            name: format!("Area {zone}"),
            path: path.to_string_lossy().into_owned(),
            area: None,
        }
    }

    fn graph() -> Arc<world_host::connections::Graph> {
        Arc::new(world_host::connections::Graph::default())
    }

    fn avatars() -> Avatars {
        Arc::new(asset_cache::avatar::Registry::default())
    }

    fn one_character(root: &Path) -> world_host::identity::Profile {
        let store = world_host::roster::Store::new(root);
        let empty = store.load().unwrap();
        let one = empty.roster().create("Lion".into()).unwrap();
        store.commit(&empty, &one).unwrap();
        world_host::identity::CharacterEntry::load(root)
            .view()
            .profiles[0]
            .clone()
    }

    #[test]
    fn no_characters_and_a_character_without_a_journey_continue() {
        let saves = Dir::new("empty");
        let (ok, lines) = check(&saves.0, Vec::new(), graph(), avatars());
        assert!(ok, "{lines:?}");
        assert_eq!(lines.last().unwrap(), "PASS saves: no characters yet");
        one_character(&saves.0);
        let (ok, lines) = check(&saves.0, Vec::new(), graph(), avatars());
        assert!(ok, "{lines:?}");
        assert_eq!(lines[1], "PASS save Lion: no journey yet (starts fresh)");
    }

    #[test]
    fn a_journey_in_an_area_this_build_lacks_is_refused() {
        let saves = Dir::new("journey");
        let profile = one_character(&saves.0);
        let mut mesh = engine::mesh::MeshData::new();
        for tri in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [1.; 3]);
        }
        let saved = crate::play::PlayState::new(&mesh).unwrap().snapshot(43);
        let journal = world_host::journal::Journal::new(&profile, saved).unwrap();
        world_host::journal::Store::new(&saves.0, &profile)
            .unwrap()
            .commit(None, &journal)
            .unwrap();
        // A build whose area has another identity (a patched zone file).
        let build = Dir::new("build");
        let (ok, lines) = check(&saves.0, vec![choice(&build.0, 42)], graph(), avatars());
        assert!(!ok);
        assert!(
            lines[1].starts_with("FAIL save Lion: its saved area is not in this build"),
            "{lines:?}"
        );
        // The same identity, but the build cannot load the area.
        let (ok, lines) = check(&saves.0, vec![choice(&build.0, 43)], graph(), avatars());
        assert!(!ok);
        assert!(lines[1].starts_with("FAIL save Lion: "), "{lines:?}");
    }

    #[test]
    fn a_journey_in_a_pending_area_is_pending_not_refused() {
        let saves = Dir::new("pending");
        let profile = one_character(&saves.0);
        let mut mesh = engine::mesh::MeshData::new();
        for tri in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [1.; 3]);
        }
        let waiting = world_core::landscapes::VERIFIED[1];
        let saved = crate::play::PlayState::new(&mesh)
            .unwrap()
            .snapshot(waiting.scene);
        let journal = world_host::journal::Journal::new(&profile, saved).unwrap();
        world_host::journal::Store::new(&saves.0, &profile)
            .unwrap()
            .commit(None, &journal)
            .unwrap();
        let build = Dir::new("pending-build");
        let mut row = choice(&build.0, 42);
        // Without world.pending: refused, as before.
        let (ok, lines) = check(&saves.0, vec![row.clone()], graph(), avatars());
        assert!(!ok);
        assert!(lines[1].starts_with("FAIL save Lion: "), "{lines:?}");
        let mut paths = viewer::area_scene::Paths::parse(vec![
            row.path.clone(),
            "unread.area".into(),
            "-".into(),
            "unread.presentation".into(),
        ])
        .unwrap();
        paths.pending = Arc::new(
            viewer::pending_areas::Pending::parse(
                format!(
                    "{}\nValley\t{}\n",
                    viewer::pending_areas::HEADER,
                    waiting.area
                )
                .as_bytes(),
            )
            .unwrap(),
        );
        row.area = Some(paths);
        let (ok, lines) = check(&saves.0, vec![row], graph(), avatars());
        assert!(ok, "{lines:?}");
        assert_eq!(
            lines[1],
            "PENDING save Lion: Valley is still being built. It will open after the build finishes and you restart the game."
        );
        assert_eq!(
            world_host::journal::Store::new(&saves.0, &profile)
                .unwrap()
                .load()
                .unwrap()
                .unwrap(),
            journal
        );
    }

    #[test]
    fn a_damaged_roster_is_refused() {
        let saves = Dir::new("roster");
        std::fs::write(saves.0.join("characters.roster"), b"junk").unwrap();
        let (ok, lines) = check(&saves.0, Vec::new(), graph(), avatars());
        assert!(!ok);
        assert!(lines[0].starts_with("FAIL save roster:"), "{lines:?}");
    }
}
