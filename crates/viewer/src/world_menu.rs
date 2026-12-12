//! Authored world selection; paths are explicit private bundles, never retail zone tables.
pub use viewer::catalog_choice::Choice;
use winit::keyboard::KeyCode;
pub fn parse(args: Vec<String>) -> Result<Vec<Choice>, String> {
    if args.len() < 4 || args.len() > 16 || !args.len().is_multiple_of(2) {
        return Err("Worlds need 2–8 pairs: <name> <private bundle>.".into());
    }
    let mut names = std::collections::HashSet::new();
    let mut paths = std::collections::HashSet::new();
    let mut choices = Vec::new();
    for pair in args.as_chunks::<2>().0 {
        let name = &pair[0];
        let path = &pair[1];
        if name.trim().is_empty()
            || name.len() > 32
            || name.chars().any(char::is_control)
            || path.is_empty()
            || !names.insert(name.clone())
            || !paths.insert(path.clone())
        {
            return Err("World names/paths must be nonempty and unique; names are bounded to 32 bytes without controls.".into());
        }
        choices.push(Choice {
            name: name.clone(),
            path: path.clone(),
            area: None,
        });
    }
    Ok(choices)
}
/// The choice named `wanted` (letters and digits compared, case ignored),
/// else the first whose name holds it.
pub fn find(choices: &[Choice], wanted: &str) -> Option<usize> {
    let key = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = key(wanted);
    if wanted.is_empty() {
        return None;
    }
    choices
        .iter()
        .position(|c| key(&c.name) == wanted)
        .or_else(|| choices.iter().position(|c| key(&c.name).contains(&wanted)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedWorld {
    pub index: usize,
    pub selection: world_core::WorldSelection,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Stay,
    Close,
    Select(usize),
}
pub struct Menu {
    pub choices: Vec<Choice>,
    pub current: usize,
    pub selected: usize,
    pub open: bool,
    pub error: Option<String>,
    /// The catalog's areas not built yet (`world.pending`).
    pub pending: std::sync::Arc<viewer::pending_areas::Pending>,
}
/// Why a linked destination has no catalog row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlinked {
    /// The area is pending: a smaller first build has not built it yet.
    /// The message names it (`Pending::travel_message`).
    Pending(String),
    Missing,
    Duplicate,
}
impl From<Unlinked> for String {
    fn from(error: Unlinked) -> Self {
        match error {
            Unlinked::Pending(message) => message,
            Unlinked::Missing => "Linked destination is missing from this catalog.".into(),
            Unlinked::Duplicate => "Linked destination has multiple catalog entries.".into(),
        }
    }
}
impl Menu {
    pub fn modal(
        &self,
        journey: bool,
        progress: Option<String>,
        cancellable: bool,
    ) -> ui::game::Modal {
        ui::game::Modal::Travel {
            destinations: self
                .choices
                .iter()
                .map(|choice| choice.name.clone())
                .collect(),
            current: self.current,
            selected: self.selected,
            journey,
            progress,
            cancellable,
            error: self.error.clone(),
        }
    }
    /// Bind pointer input to the complete painted catalog and loading state.
    pub fn pointer(
        &mut self,
        shown: &ui::game::Modal,
        current: &ui::game::Modal,
        hit: ui::game::Hit,
    ) -> Input {
        if shown != current {
            return Input::Stay;
        }
        let ui::game::Modal::Travel {
            progress,
            cancellable,
            ..
        } = current
        else {
            return Input::Stay;
        };
        match hit {
            ui::game::Hit::TravelClose if progress.is_none() || *cancellable => Input::Close,
            ui::game::Hit::TravelChoose(index)
                if progress.is_none() && index < self.choices.len() =>
            {
                self.selected = index;
                self.error = None;
                Input::Stay
            }
            ui::game::Hit::TravelOpen if progress.is_none() => Input::Select(self.selected),
            _ => Input::Stay,
        }
    }
    pub fn linked_index(&self, zone: u64) -> Result<usize, String> {
        self.link(zone).map_err(String::from)
    }
    /// The catalog row of the linked `zone`; a pending area is its own error,
    /// so travel to it (or Continue into it) is refused with its message.
    pub fn link(&self, zone: u64) -> Result<usize, Unlinked> {
        let matching: Vec<_> = self
            .choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                (asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(&c.path))
                    .ok()
                    == Some(zone))
                .then_some(i)
            })
            .collect();
        match matching.as_slice() {
            [index] => Ok(*index),
            [] => Err(match self.pending.scene(zone) {
                Some(area) => {
                    Unlinked::Pending(viewer::pending_areas::Pending::travel_message(area))
                }
                None => Unlinked::Missing,
            }),
            _ => Err(Unlinked::Duplicate),
        }
    }
    pub fn saved_world(
        &self,
        root: &std::path::Path,
        profile: &world_host::identity::Profile,
    ) -> Result<Option<SavedWorld>, String> {
        let Some(journal) = world_host::journal::Store::new(root, profile)?.load()? else {
            return Ok(None);
        };
        self.selection(journal.active().world_selection()?)
            .map(Some)
    }
    pub fn selection(&self, selection: world_core::WorldSelection) -> Result<SavedWorld, String> {
        selection.validate()?;
        Ok(SavedWorld {
            index: self.linked_index(selection.scene)?,
            selection,
        })
    }
    #[cfg(test)]
    pub fn saved_index(
        &self,
        root: &std::path::Path,
        profile: &world_host::identity::Profile,
    ) -> Result<Option<usize>, String> {
        self.saved_world(root, profile)
            .map(|saved| saved.map(|saved| saved.index))
    }
    pub fn new(choices: Vec<Choice>) -> Self {
        let pending = choices
            .iter()
            .find_map(|c| c.area.as_ref())
            .map(|p| p.pending.clone())
            .unwrap_or_default();
        Self {
            pending,
            choices,
            current: 0,
            selected: 0,
            open: true,
            error: None,
        }
    }
    pub fn reopen(&mut self) {
        self.open = true;
        self.selected = self.current;
        self.error = None;
    }
    pub fn key(&mut self, key: Option<KeyCode>, repeat: bool) -> Input {
        if repeat {
            return Input::Stay;
        }
        match key {
            Some(KeyCode::ArrowUp) => {
                self.selected = self.selected.saturating_sub(1);
                self.error = None;
            }
            Some(KeyCode::ArrowDown) => {
                self.selected = (self.selected + 1).min(self.choices.len() - 1);
                self.error = None;
            }
            Some(KeyCode::Enter) => return Input::Select(self.selected),
            Some(KeyCode::Home) => {
                self.selected = 0;
                self.error = None;
            }
            Some(KeyCode::End) => {
                self.selected = self.choices.len() - 1;
                self.error = None;
            }
            Some(KeyCode::Escape | KeyCode::F10) => return Input::Close,
            _ => {}
        }
        Input::Stay
    }
    pub fn committed(&mut self, index: usize) {
        self.current = index;
        self.selected = index;
        self.open = false;
        self.error = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_area_is_found_by_its_name_or_a_part_of_it() {
        let choices: Vec<Choice> = ["North Fields", "North Fields [S]", "Old Town", "Port Town"]
            .into_iter()
            .map(|name| Choice {
                name: name.into(),
                path: format!("{name}.bin"),
                area: None,
            })
            .collect();
        // An exact name wins over an earlier partial one; case, spaces and
        // punctuation do not matter.
        assert_eq!(find(&choices, "north fields"), Some(0));
        assert_eq!(find(&choices, "NorthFields[S]"), Some(1));
        assert_eq!(find(&choices, "old"), Some(2));
        assert_eq!(find(&choices, "town"), Some(2), "the first that holds it");
        assert_eq!(find(&choices, "port"), Some(3));
        assert_eq!(find(&choices, "south"), None);
        assert_eq!(find(&choices, "  "), None);
    }
    #[test]
    fn saved_world_lookup_uses_committed_active_record_and_rejects_missing_aliases() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-catalog-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let profile = world_host::identity::Profile::new("Explorer".into()).unwrap();
        let mut paths = Vec::new();
        for zone in [42u64, 43] {
            let mut header = Vec::from(*b"FFXIBAKE");
            header.extend(4u32.to_le_bytes());
            header.extend(zone.to_le_bytes());
            let path = root.join(format!("{zone}.bin"));
            std::fs::write(&path, &header).unwrap();
            assert_eq!(
                asset_cache::bundle::ExplorationBundle::zone_hint(&path).unwrap(),
                zone
            );
            assert!(
                asset_cache::bundle::ExplorationBundle::read(&path).is_err(),
                "hint must not bypass full validation"
            );
            paths.push(path.to_string_lossy().into_owned());
        }
        let mut menu = Menu::new(
            parse(vec![
                "First".into(),
                paths[0].clone(),
                "Second".into(),
                paths[1].clone(),
            ])
            .unwrap(),
        );
        assert_eq!(menu.saved_index(&root, &profile).unwrap(), None);
        let mut mesh = engine::mesh::MeshData::new();
        for tri in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [1.; 3]);
        }
        let saved = crate::play::PlayState::new(&mesh).unwrap().snapshot(43);
        let journal = world_host::journal::Journal::new(&profile, saved).unwrap();
        let store = world_host::journal::Store::new(&root, &profile).unwrap();
        store.commit(None, &journal).unwrap();
        assert_eq!(menu.saved_index(&root, &profile).unwrap(), Some(1));
        assert_eq!(menu.linked_index(43).unwrap(), 1);
        menu.choices[0].path = paths[1].clone();
        assert!(menu.linked_index(43).unwrap_err().contains("multiple"));
        assert!(menu
            .saved_index(&root, &profile)
            .unwrap_err()
            .contains("multiple"));
        std::fs::write(&paths[1], b"broken").unwrap();
        assert!(menu.linked_index(43).unwrap_err().contains("missing"));
        assert!(menu
            .saved_index(&root, &profile)
            .unwrap_err()
            .contains("missing"));
        assert_eq!(store.load().unwrap().unwrap(), journal);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn puppetmaster_selection_uses_one_ordinary_terrain_row_and_keeps_attempt_identity() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-selected-world-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("horlais.bin");
        let mut header = Vec::from(*b"FFXIBAKE");
        header.extend(4u32.to_le_bytes());
        header.extend(world_core::puppetmaster_trial_instance::SCENE.to_le_bytes());
        std::fs::write(&path, header).unwrap();
        let menu = Menu::new(vec![Choice {
            name: "Horlais Peak".into(),
            path: path.to_string_lossy().into_owned(),
            area: None,
        }]);
        let attempt = world_core::puppetmaster_trial::progress::Attempt {
            number: 1,
            scene: world_core::puppetmaster_trial_instance::SCENE,
            population: world_core::puppetmaster_trial_instance::derived_population(),
            owner: world_core::puppetmaster_trial::MENTOR_ACTOR,
        };
        let ordinary = menu
            .selection(world_core::WorldSelection::ordinary(attempt.scene))
            .unwrap();
        let first = menu
            .selection(world_core::WorldSelection::puppetmaster(attempt).unwrap())
            .unwrap();
        let second = menu
            .selection(
                world_core::WorldSelection::puppetmaster(
                    world_core::puppetmaster_trial::progress::Attempt {
                        number: 2,
                        ..attempt
                    },
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!((ordinary.index, first.index, second.index), (0, 0, 0));
        assert_ne!(ordinary.selection, first.selection);
        assert_ne!(first.selection, second.selection);
        assert_eq!(menu.choices.len(), 1, "instances never add a terrain alias");
        assert!(
            asset_cache::bundle::ExplorationBundle::read(&path).is_err(),
            "metadata lookup is not a geometry proof"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_pending_destination_is_refused_by_name_and_continue_leaves_the_save() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-pending-world-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let built = world_core::landscapes::VERIFIED[0];
        let waiting = world_core::landscapes::VERIFIED[1];
        let path = root.join("built.bin");
        let mut header = Vec::from(*b"FFXIBAKE");
        header.extend(4u32.to_le_bytes());
        header.extend(built.scene.to_le_bytes());
        std::fs::write(&path, &header).unwrap();
        let mut menu = Menu::new(
            parse(vec![
                "Built".into(),
                path.to_string_lossy().into_owned(),
                "Built again".into(),
                root.join("other.bin").to_string_lossy().into_owned(),
            ])
            .unwrap(),
        );
        // Without world.pending: unchanged.
        assert!(menu.pending.is_empty());
        assert_eq!(menu.link(waiting.scene), Err(Unlinked::Missing));
        assert_eq!(
            menu.linked_index(waiting.scene).unwrap_err(),
            "Linked destination is missing from this catalog."
        );
        menu.pending = std::sync::Arc::new(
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
        let message = "Valley is still being built. It will open after the build finishes and you restart the game.";
        assert_eq!(menu.link(built.scene), Ok(0));
        assert_eq!(
            menu.link(waiting.scene),
            Err(Unlinked::Pending(message.into()))
        );
        assert_eq!(menu.linked_index(waiting.scene).unwrap_err(), message);
        // An area neither built nor pending is still missing.
        assert_eq!(
            menu.link(world_core::landscapes::VERIFIED[2].scene),
            Err(Unlinked::Missing)
        );
        // Continue on a character saved in the pending area: the same
        // message, and the save is untouched.
        let profile = world_host::identity::Profile::new("Explorer".into()).unwrap();
        let mut mesh = engine::mesh::MeshData::new();
        for tri in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [1.; 3]);
        }
        let saved = crate::play::PlayState::new(&mesh)
            .unwrap()
            .snapshot(waiting.scene);
        let journal = world_host::journal::Journal::new(&profile, saved).unwrap();
        let store = world_host::journal::Store::new(&root, &profile).unwrap();
        store.commit(None, &journal).unwrap();
        let before = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (e.file_name(), std::fs::read(e.path()).ok())
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(menu.saved_world(&root, &profile).unwrap_err(), message);
        let after = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (e.file_name(), std::fs::read(e.path()).ok())
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(before, after);
        assert_eq!(store.load().unwrap().unwrap(), journal);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn choices() -> Vec<Choice> {
        parse(vec![
            "Forest".into(),
            "/private/one.bin".into(),
            "Hill".into(),
            "/private/two.bin".into(),
        ])
        .unwrap()
    }
    #[test]
    fn pointer_binds_selection_catalog_error_and_loading_state() {
        use ui::game::Hit;
        let mut menu = Menu::new(choices());
        let shown = menu.modal(true, None, false);
        assert_eq!(
            menu.pointer(&shown, &shown, Hit::TravelChoose(1)),
            Input::Stay
        );
        assert_eq!(menu.selected, 1);
        let current = menu.modal(true, None, false);
        assert_eq!(menu.pointer(&shown, &current, Hit::TravelOpen), Input::Stay);
        assert_eq!(
            menu.pointer(&current, &current, Hit::TravelOpen),
            Input::Select(1)
        );
        assert_eq!(
            menu.pointer(&current, &current, Hit::TravelChoose(2)),
            Input::Stay
        );
        assert_eq!(menu.selected, 1);
        let loading = menu.modal(true, Some("Reading area".into()), true);
        assert_eq!(
            menu.pointer(&current, &loading, Hit::TravelOpen),
            Input::Stay
        );
        assert_eq!(
            menu.pointer(&loading, &loading, Hit::TravelOpen),
            Input::Stay
        );
        assert_eq!(
            menu.pointer(&loading, &loading, Hit::TravelChoose(0)),
            Input::Stay
        );
        assert_eq!(
            menu.pointer(&loading, &loading, Hit::TravelClose),
            Input::Close
        );
        let arriving = menu.modal(true, Some("Arriving".into()), false);
        assert_eq!(
            menu.pointer(&arriving, &arriving, Hit::TravelClose),
            Input::Stay
        );
        menu.error = Some("Destination unavailable".into());
        assert_eq!(
            menu.pointer(&current, &menu.modal(true, None, false), Hit::TravelOpen),
            Input::Stay
        );
        menu.key(Some(KeyCode::Home), false);
        assert_eq!(menu.selected, 0);
        menu.key(Some(KeyCode::End), false);
        assert_eq!(menu.selected, 1);
    }
    #[test]
    fn bounds_repeats_retry_and_cancel_keep_loaded_world() {
        let mut menu = Menu::new(choices());
        menu.key(Some(KeyCode::ArrowUp), false);
        assert_eq!(menu.selected, 0);
        menu.key(Some(KeyCode::ArrowDown), true);
        assert_eq!(menu.selected, 0);
        for _ in 0..8 {
            menu.key(Some(KeyCode::ArrowDown), false);
        }
        assert_eq!(menu.key(Some(KeyCode::Enter), false), Input::Select(1));
        menu.error = Some("bad cache".into());
        assert_eq!(menu.current, 0);
        assert!(
            matches!(menu.modal(true, None, false), ui::game::Modal::Travel { error: Some(error), .. } if error == "bad cache")
        );
        assert_eq!(menu.key(Some(KeyCode::Escape), false), Input::Close);
        menu.committed(0);
        menu.reopen();
        assert_eq!(menu.selected, 0);
        assert!(menu.error.is_none());
        menu.committed(1);
        menu.reopen();
        assert_eq!(menu.selected, 1);
    }
    #[test]
    fn catalog_rejects_ambiguous_or_unbounded_input() {
        assert!(parse(Vec::new()).is_err());
        assert!(parse(vec!["only".into(), "one".into()]).is_err());
        for name in ["", "  ", "bad\nname"] {
            assert!(parse(vec![
                name.into(),
                "one".into(),
                "second".into(),
                "two".into()
            ])
            .is_err());
        }
        assert!(parse(vec![
            "same".into(),
            "one".into(),
            "same".into(),
            "two".into()
        ])
        .is_err());
        assert!(parse(vec![
            "first".into(),
            "one".into(),
            "second".into(),
            "one".into()
        ])
        .is_err());
        assert!(parse(vec![
            "a".repeat(33),
            "one".into(),
            "second".into(),
            "two".into()
        ])
        .is_err());
        assert!(parse((0..18).map(|i| i.to_string()).collect()).is_err());
    }
}
