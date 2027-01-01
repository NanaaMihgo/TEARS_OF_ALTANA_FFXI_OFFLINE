//! The Treasure Pool window (the action menus' Treasure entry, or
//! `/treasure`): what waits there because the bag was full, and for how
//! long. ENGINE layout, the trade window's style. It only shows: the host
//! moves an item to the bag by itself as soon as there is room
//! (`world_core::field_drops::Treasure`).
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};

fn left(ticks: u64) -> String {
    let seconds = ticks.div_ceil(60);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl PlayState {
    pub(super) fn open_treasure(&mut self) {
        self.notice = None;
        self.treasure_menu = Some(0);
    }
    fn treasure_rows(&self) -> Vec<ServiceChoice> {
        let now = self.clock.ticks();
        self.treasure
            .held
            .iter()
            .enumerate()
            .map(|(i, h)| ServiceChoice {
                item: None,
                id: i as u8,
                label: format!("{}   {}", h.item.label(), left(h.until.saturating_sub(now))),
                blocker: None,
            })
            .collect()
    }
    pub(super) fn treasure_modal(&self) -> Option<Modal> {
        let selected = self.treasure_menu?;
        let rows = self.treasure_rows();
        let line = if rows.is_empty() {
            "Nothing waits here. What your bag has no room for comes here."
        } else {
            "Drop, sell or store something: these then go to your bag. Leaving the area loses them."
        };
        Some(Modal::Warp {
            title: "Treasure Pool".into(),
            lines: vec![
                line.into(),
                format!(
                    "Inventory {} / {}",
                    self.inventory.used(),
                    self.inventory.capacity()
                ),
            ],
            selected: selected.min(rows.len().saturating_sub(1) as u16),
            rows,
        })
    }
    pub(super) fn treasure_key(&mut self, key: KeyCode) -> KeyAction {
        let last = self.treasure.held.len().saturating_sub(1) as u16;
        let at = self.treasure_menu.unwrap_or(0).min(last);
        match key {
            KeyCode::Escape => self.treasure_menu = None,
            KeyCode::ArrowUp | KeyCode::KeyW => self.treasure_menu = Some(at.saturating_sub(1)),
            KeyCode::ArrowDown | KeyCode::KeyS => self.treasure_menu = Some((at + 1).min(last)),
            // To the bag, to make room.
            KeyCode::KeyI => {
                self.treasure_menu = None;
                return self.key(KeyCode::KeyI, false);
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn treasure_hit(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id) => {
                self.treasure_menu = Some(u16::from(id));
                true
            }
            Hit::PassageClose => {
                self.treasure_menu = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{campaign_authority, campaign_play};
    use super::*;
    use world_core::{inventory::Item, jobs::Job};

    #[test]
    fn the_treasure_window_opens_empty_and_closes() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_treasure();
        let Some(Modal::Warp { title, rows, .. }) = play.game_modal() else {
            panic!("the window is open");
        };
        assert_eq!(title, "Treasure Pool");
        assert!(rows.is_empty());
        assert_eq!(left(world_core::field_drops::POOL_TICKS), "10:00");
        assert_eq!(left(61), "0:02");
        play.key(KeyCode::Escape, false);
        assert!(play.treasure_menu.is_none());
    }

    /// Use on a crystal in the item list opens Synthesis with it placed.
    #[test]
    fn using_a_crystal_opens_synthesis_with_it() {
        let mut play = campaign_play(Job::Warrior, |cp| {
            assert!(cp.inventory.add(Item::WindCrystal, 12));
        });
        play.inventory_open = true;
        play.choose_item(super::items::Entry::Bag(Item::WindCrystal));
        let Modal::Items { use_blocker, .. } = play.items_modal() else {
            panic!("the item list");
        };
        assert_eq!(use_blocker, None);
        play.use_selected_item();
        assert!(!play.inventory_open);
        let menu = play.synthesis_menu.expect("Synthesis is open");
        assert_eq!(menu.crystal, Some(Item::WindCrystal as u16));
        assert_eq!(play.inventory.count(Item::WindCrystal), 12, "none spent");
    }

    #[test]
    fn autosave_waits_for_its_time_and_keeps_the_camera_lock() {
        let root = std::env::temp_dir().join(format!("ffxi-autosave-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = campaign_play(Job::Warrior, |_| {});
        if play.paused {
            play.toggle_pause();
        }
        play.autosave_from = Some(play.clock.ticks());
        play.set_autosave(0);
        play.autosave(&store);
        assert!(!play.saving(), "off");
        play.set_autosave(5);
        play.autosave(&store);
        assert!(!play.saving(), "not yet");
        play.autosave_every = 1;
        play.autosave_from = play.clock.ticks().checked_sub(1);
        assert!(play.autosave_from.is_some(), "the fixture's clock runs");
        play.camera_lock = Some(7);
        play.autosave(&store);
        assert!(play.saving(), "due");
        assert_eq!(play.camera_lock, Some(7));
        assert_eq!(play.autosave_from, Some(play.clock.ticks()));
        play.wait_for_save();
        assert!(!play.saving());
        std::fs::remove_dir_all(root).unwrap();
    }
    /// Continue from the title: the character's clock is hours past the
    /// title's, and its world is frozen until its first frame shows.
    #[test]
    fn a_journey_just_continued_is_not_overdue_for_an_autosave() {
        let root = std::env::temp_dir().join(format!("ffxi-continue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::save::SaveStore::new(&root, 42);
        let hours = 5 * 60 * 60 * 60;
        let played = campaign_authority(121, Job::Warrior, |cp| {
            cp.clock = world_core::clock::WorldClock::decode(hours).unwrap();
        });
        let mut client = Client::fixture(played, root.clone(), store.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        let camera = crate::save::Camera {
            yaw: 0.,
            pitch: 0.,
            distance: 5.,
        };
        client.save(&store, camera).unwrap();
        drop(client);

        let title = campaign_authority(121, Job::Warrior, |_| {});
        let client = Client::fixture(title, root.clone(), store.clone()).unwrap();
        let mut play = PlayState::from_client(client, Some(store.clone()));
        play.enroll_presentation_restore().unwrap();
        play.set_autosave(5);
        play.autosave(&store);
        play.authority.continue_saved().unwrap();
        assert!(play.clock.ticks() >= hours, "the character's own clock");
        let epoch = play.pending_presentation_restore().expect("frozen");
        play.autosave(&store);
        assert!(!play.saving(), "not in the frame that shows the world");

        // A save asked for in that frame is refused; it does not stop the
        // game, and the world is released once it is answered.
        play.begin_save(&store, false, false).unwrap();
        let mut runtime = crate::presentation_runtime::Runtime::default();
        runtime.restore_submitted(&mut play, None, true).unwrap();
        assert_eq!(play.pending_presentation_restore(), Some(epoch));
        play.wait_for_save();
        play.finish_presentation_restore(epoch).unwrap();

        play.autosave(&store);
        assert!(!play.saving(), "the time counts from the entry");
        assert_eq!(play.autosave_from, Some(play.clock.ticks()));
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
}
