//! re732: the equipment screen's keys, pointer and view when the owned
//! `equip` window is drawn.
//!
//! The cursor walks the owned 4x4 slot grid along the record's own nav
//! links (move sound 0001); confirm on a slot opens the candidate list (an
//! owned `inventor` beside the grid: the empty choice, then every owned item
//! the slot takes, sound 0002); confirm on a candidate equips it through the
//! existing `Command::EquipSlot` path and returns to the grid (0002, or the
//! error sound 0004 with the host's reason when refused); cancel backs out
//! (0003). O opens the item list, Z storage, H the details window, I closes.
use super::*;
use asset_cache::ui_sounds::UiSound;
use ui::field::{ItemInfo, ItemRow, ItemScreen, ItemStage, ItemView, ITEM_ROWS};

/// The slot of each `equip` element 1..=16 (the record's own order: the
/// grid filled column by column; help strings 243..258 name them).
pub(crate) const EQUIP_SLOTS: [Slot; 16] = [
    Slot::Main,
    Slot::Head,
    Slot::Body,
    Slot::Back,
    Slot::Sub,
    Slot::Neck,
    Slot::Hands,
    Slot::Waist,
    Slot::Range,
    Slot::EarLeft,
    Slot::RingLeft,
    Slot::Legs,
    Slot::Ammo,
    Slot::EarRight,
    Slot::RingRight,
    Slot::Feet,
];

fn element(slot: Slot) -> usize {
    EQUIP_SLOTS.iter().position(|s| *s == slot).unwrap() + 1
}

impl PlayState {
    fn owned_gear_equip(&mut self) {
        let item = self.gear_selected();
        if let Some(reason) = (!self.online())
            .then_some("Connection unavailable")
            .or_else(|| self.gear_blocker(self.gear_slot, item))
        {
            self.set_notice(Some(reason.into()));
            self.ui_sound(UiSound::Error);
            return;
        }
        if self.gear_bag().equipped(self.gear_slot) == item {
            self.gear_list = false;
            self.ui_sound(UiSound::Confirm);
            return;
        }
        let changed = self.gear_equip(self.gear_slot, item);
        self.set_notice(Some(self.gear_changed_notice(changed)));
        if changed {
            self.gear_list = false;
        }
        self.ui_sound(if changed {
            UiSound::Confirm
        } else {
            UiSound::Error
        });
    }

    pub(super) fn owned_gear_key(&mut self, key: KeyCode) -> KeyAction {
        let enter = matches!(key, KeyCode::Enter | KeyCode::NumpadEnter);
        match key {
            KeyCode::KeyI => {
                self.close_gear();
                self.ui_sound(UiSound::Cancel);
                return KeyAction::Handled;
            }
            KeyCode::KeyP => {
                self.toggle_pause();
                return KeyAction::Handled;
            }
            _ => {}
        }
        if self.gear_list {
            let choices = self.gear_choices();
            let at = choices
                .iter()
                .position(|i| *i == self.gear_selected())
                .unwrap_or(0);
            let last = choices.len().saturating_sub(1);
            let next = match key {
                KeyCode::ArrowUp => Some(at.saturating_sub(1)),
                KeyCode::ArrowDown => Some((at + 1).min(last)),
                KeyCode::PageUp => Some(at.saturating_sub(ITEM_ROWS)),
                KeyCode::PageDown => Some((at + ITEM_ROWS).min(last)),
                KeyCode::Home => Some(0),
                KeyCode::End => Some(last),
                _ => None,
            };
            if let Some(next) = next {
                if next != at && !choices.is_empty() {
                    self.equipment_choice = choices[next];
                    self.notice = None;
                    self.item_focus_tick = self.clock.ticks();
                    self.ui_sound(UiSound::Cursor);
                }
            } else if enter {
                self.owned_gear_equip();
            } else if key == KeyCode::Escape {
                self.gear_list = false;
                self.equipment_choice = self.gear_bag().equipped(self.gear_slot);
                self.ui_sound(UiSound::Cancel);
            }
            return KeyAction::Handled;
        }
        let dir = match key {
            KeyCode::ArrowUp => Some(ui::layout::Dir::Up),
            KeyCode::ArrowDown => Some(ui::layout::Dir::Down),
            KeyCode::ArrowLeft => Some(ui::layout::Dir::Left),
            KeyCode::ArrowRight => Some(ui::layout::Dir::Right),
            _ => None,
        };
        if let Some(dir) = dir {
            let from = element(self.gear_slot);
            let to = self.hud_record("equip").map_or(from, |m| m.step(from, dir));
            if to != from && (1..=16).contains(&to) {
                self.select_gear_slot(EQUIP_SLOTS[to - 1]);
                self.item_focus_tick = self.clock.ticks();
                self.ui_sound(UiSound::Cursor);
            }
            return KeyAction::Handled;
        }
        match key {
            _ if enter => {
                self.gear_list = true;
                self.equipment_choice = self.gear_bag().equipped(self.gear_slot);
                self.notice = None;
                self.item_focus_tick = self.clock.ticks();
                self.ui_sound(UiSound::Confirm);
            }
            KeyCode::Escape => {
                self.close_gear();
                self.ui_sound(UiSound::Cancel);
            }
            // re875: a companion's screen has no item list or storage.
            KeyCode::KeyO | KeyCode::KeyZ if self.companion_gear.is_some() => {}
            KeyCode::KeyO => {
                self.ui_sound(UiSound::Confirm);
                self.open_items();
            }
            KeyCode::KeyZ => self.open_storage(),
            KeyCode::KeyH => self.gear_help_open = true,
            _ => {}
        }
        KeyAction::Handled
    }

    pub(super) fn owned_gear_hit(&mut self, hit: ui::game::Hit) -> bool {
        use ui::game::Hit;
        match hit {
            Hit::GearSlot(id) => {
                let Ok(slot) = Slot::decode(id) else {
                    return false;
                };
                if self.gear_slot == slot && !self.gear_list {
                    self.owned_gear_key(KeyCode::Enter);
                } else {
                    self.gear_list = false;
                    self.select_gear_slot(slot);
                    self.item_focus_tick = self.clock.ticks();
                    self.ui_sound(UiSound::Cursor);
                }
                true
            }
            Hit::ChooseWeapon(id) if self.gear_list => {
                let item = id.and_then(|id| Item::decode(id).ok());
                if !self.gear_choices().contains(&item) {
                    return false;
                }
                if self.gear_selected() == item {
                    self.owned_gear_key(KeyCode::Enter);
                } else {
                    self.equipment_choice = item;
                    self.notice = None;
                    self.item_focus_tick = self.clock.ticks();
                    self.ui_sound(UiSound::Cursor);
                }
                true
            }
            _ => false,
        }
    }

    /// The owned equipment windows' view.
    pub(in super::super) fn gear_view(&self) -> ItemView {
        use ui::game::{Hit, Modal};
        let Modal::Equipment {
            details, defense, ..
        } = self.gear_modal()
        else {
            unreachable!("gear_modal is the equipment screen")
        };
        let slots = EQUIP_SLOTS
            .iter()
            .map(|s| {
                (
                    self.gear_bag().equipped(*s).map(|i| i as u32),
                    Hit::GearSlot(*s as u8),
                )
            })
            .collect();
        let choices = if self.gear_list {
            self.gear_choices()
        } else {
            Vec::new()
        };
        let selected_item = self.gear_selected();
        let selected = choices
            .iter()
            .position(|i| *i == selected_item)
            .unwrap_or(0);
        let rows = choices
            .iter()
            .map(|&c| ItemRow {
                item: c.map(|i| i as u32),
                label: c.map_or_else(String::new, |i| i.label().into()),
                count: c.map_or(0, |i| self.gear_count(i)),
                equipped: c.is_some() && self.gear_bag().equipped(self.gear_slot) == c,
                dim: self.gear_blocker(self.gear_slot, c).is_some(),
                choose: Hit::ChooseWeapon(c.map(|i| i as u32)),
            })
            .collect();
        let shown = if self.gear_list {
            selected_item
        } else {
            self.gear_bag().equipped(self.gear_slot)
        };
        let element = element(self.gear_slot);
        let help = if self.gear_list {
            self.hud_help("inventor", 0)
        } else {
            self.hud_help("equip", element)
        };
        // re875: a character companion's screen says whose it is first.
        let help = match self.gear_owner() {
            Some(owner) => Some(match help {
                Some(h) => format!("{owner}: {h}"),
                None => owner,
            }),
            None => help,
        };
        let notice = self
            .gear_list
            .then(|| self.gear_blocker(self.gear_slot, selected_item))
            .flatten()
            .map(str::to_owned);
        let now = self.clock.ticks();
        let numbers = self.gear_numbers();
        ItemView {
            screen: ItemScreen::Equipment,
            bag: self
                .gear_owner()
                .map_or_else(|| "Equipment".into(), |o| format!("Equipment: {o}")),
            used: self.gear_bag().used(),
            capacity: self.gear_bag().capacity(),
            rows,
            selected,
            top: selected.saturating_sub(ITEM_ROWS - 1),
            stage: if self.gear_list {
                ItemStage::Choose
            } else {
                ItemStage::Browse
            },
            info: shown.map(|i| ItemInfo {
                item: Some(i as u32),
                label: i.label().into(),
                lines: details,
                note: self.enchantment_note(i as u16),
            }),
            slots,
            slot: element,
            stats: (numbers.attack(), Some(numbers.defense().unwrap_or(defense))),
            combat: numbers.combat(),
            resists: numbers.resists(),
            sheet: if self.companion_gear.is_none() && self.career.main().is_some() {
                const LABELS: [&str; 9] =
                    ["HP", "MP", "STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
                LABELS
                    .into_iter()
                    .zip(numbers.own)
                    .map(|(label, (own, bonus))| (label, own, bonus))
                    .collect()
            } else {
                Vec::new()
            },
            help,
            notice,
            hotkeys: if self.gear_list {
                String::new()
            } else if self.companion_gear.is_some() {
                "H Details".into()
            } else {
                "O Items  Z Storage  H Details".into()
            },
            frame: ((now / 4) % 6) as usize,
            focus_ticks: now
                .saturating_sub(self.item_focus_tick)
                .min(u64::from(u32::MAX)) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equip_elements_cover_every_slot_once_in_the_record_order() {
        let mut seen: Vec<_> = EQUIP_SLOTS.iter().map(|s| *s as u8).collect();
        seen.sort();
        assert_eq!(seen, (0..16).collect::<Vec<u8>>());
        // Column 1 of the grid: Main, Head, Body, Back (help 243..246).
        assert_eq!(element(Slot::Main), 1);
        assert_eq!(element(Slot::Back), 4);
        assert_eq!(element(Slot::Sub), 5);
        assert_eq!(element(Slot::Feet), 16);
    }

    /// The numbers are the host's; a piece looked at but not worn yet moves
    /// them, and worn it is what they say.
    #[test]
    fn the_equipment_numbers_are_the_hosts_and_follow_a_piece_tried_on() {
        use world_core::jobs::Job;
        let (mut play, scene, _) = super::super::super::tests::martial_ui_fixture(Job::Samurai);
        let mut saved = play.snapshot(scene);
        assert!(saved.data_mut().inventory.add(Item::BronzeHarness, 1));
        play.restore(saved, scene).unwrap();
        play.set_field_art(Some(super::super::super::items::owned::tests::item_art()));
        if play.paused {
            play.toggle_pause();
        }
        play.key(KeyCode::KeyI, false);
        play.gear_slot = Slot::Body;
        let v = play.field_hud("T").items;
        let v = v.unwrap_or_else(|| panic!("{:?}", play.game_modal()));
        let bare = play.combat_sheet().unwrap();
        assert_eq!(v.combat[0], ("Attack", i32::from(bare.attack), 0));
        assert_eq!(v.combat[1], ("Defense", i32::from(bare.defense), 0));
        assert_eq!(v.combat[5], ("Evasion", i32::from(bare.evasion), 0));
        assert_eq!((v.combat.len(), v.resists.len()), (6, 8));
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        let v = play.field_hud("T").items.unwrap();
        let (name, tried, gain) = v.combat[1];
        assert_eq!(name, "Defense");
        assert!(gain > 0 && tried == i32::from(bare.defense) + gain);
        play.key(KeyCode::Enter, false);
        assert_eq!(
            play.inventory.equipped(Slot::Body),
            Some(Item::BronzeHarness)
        );
        let v = play.field_hud("T").items.unwrap();
        assert_eq!(v.combat[1], ("Defense", tried, 0));
        assert_eq!(play.combat_sheet().unwrap().defense as i32, tried);
    }
    #[test]
    fn owned_equipment_grid_walks_the_nav_opens_candidates_equips_and_backs_out() {
        use ui::field::ItemStage;
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let mut play = super::super::super::tests::menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let saved = saved.data_mut();
            saved.inventory.enable_loadout(saved.career, saved.journey)
        }
        .unwrap();
        assert!(saved.inventory.add(Item::BronzeHarness, 1));
        play.restore(saved, 42).unwrap();
        play.set_field_art(Some(super::super::super::items::owned::tests::item_art()));
        play.key(KeyCode::KeyI, false);
        let v = play.field_hud("T").items.unwrap();
        assert_eq!(v.screen, ui::field::ItemScreen::Equipment);
        assert_eq!((v.slot, v.stage.clone()), (1, ItemStage::Browse));
        assert_eq!(v.slots.len(), 16);
        assert_eq!(v.slots[0].1, ui::game::Hit::GearSlot(Slot::Main as u8));
        play.take_ui_sounds();
        // Main -> Head (down the column) -> Body; Left at the edge stays.
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowLeft, false);
        assert_eq!(play.gear_slot, Slot::Body);
        assert_eq!(play.take_ui_sounds(), [UiSound::Cursor, UiSound::Cursor]);
        // Right moves across the row: Body -> Hands.
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(play.gear_slot, Slot::Hands);
        play.key(KeyCode::ArrowLeft, false);
        assert_eq!(play.gear_slot, Slot::Body);
        // Confirm opens the candidates: the empty choice, then the harness.
        play.key(KeyCode::Enter, false);
        let v = play.field_hud("T").items.unwrap();
        assert_eq!(v.stage, ItemStage::Choose);
        assert_eq!(
            v.rows.iter().map(|r| r.item).collect::<Vec<_>>(),
            [None, Some(Item::BronzeHarness as u32)]
        );
        play.key(KeyCode::ArrowDown, false);
        play.take_ui_sounds();
        play.key(KeyCode::Enter, false);
        assert_eq!(
            play.inventory.equipped(Slot::Body),
            Some(Item::BronzeHarness)
        );
        assert_eq!(play.take_ui_sounds(), [UiSound::Confirm]);
        let v = play.field_hud("T").items.unwrap();
        assert_eq!(v.stage, ItemStage::Browse, "back on the grid");
        assert_eq!(v.slots[2].0, Some(Item::BronzeHarness as u32));
        // Pointer: another slot selects, the focused slot opens; cancel backs out.
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::GearSlot(Slot::Head as u8)));
        assert_eq!(play.gear_slot, Slot::Head);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::GearSlot(Slot::Head as u8)));
        assert!(play.gear_list);
        play.key(KeyCode::Escape, false);
        assert!(!play.gear_list && play.inventory_open);
        play.key(KeyCode::Escape, false);
        assert!(!play.inventory_open);
        assert!(play.field_hud("T").items.is_none());
    }
}
