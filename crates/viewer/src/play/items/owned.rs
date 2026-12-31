//! re732: the item list's keys, pointer and view when the owned item
//! windows are drawn (`ui::field::ItemView`).
//!
//! As the original client (HUD study §5 and the owned records): the cursor
//! walks the list (move sound 0001, no sound at an edge); confirm opens the
//! item command menu `iuse` (Use / Drop, sound 0002); Drop on a stack opens
//! the count spinner `itemctrl`, then the yes/no menu; cancel backs out one
//! window (sound 0003) and closes the list from the top; a disabled entry
//! answers with the error sound 0004. The sort menu `itmsortw` opens with S
//! or Numpad - (the menu key) or the counter: Auto orders the list by the
//! owned item id (engine-authored order, presentation only: the bag's
//! stored order and the save are unchanged); Manual needs a host command
//! the engine does not have and answers with the error sound.
//!
//! Every action is the existing one: Use is `use_selected_item`, Drop the
//! existing discard confirmation, U collects, O returns to the equipment
//! screen, I closes, P pauses.
use super::*;
use asset_cache::ui_sounds::UiSound;
use ui::field::{ItemInfo, ItemRow, ItemScreen, ItemStage, ItemView, ITEM_ROWS};

impl PlayState {
    fn owned_menu(&mut self) -> &mut Menu {
        self.items.as_mut().unwrap()
    }
    /// The first visible row that keeps `index` on screen.
    fn owned_top(top: usize, index: usize) -> usize {
        if index < top {
            index
        } else if index >= top + ITEM_ROWS {
            index + 1 - ITEM_ROWS
        } else {
            top
        }
    }
    fn owned_select(&mut self, index: usize) {
        let choices = self.item_choices();
        let Some(&item) = choices.get(index) else {
            return;
        };
        let top = Self::owned_top(self.items.map_or(0, |m| m.top), index);
        self.choose_item(item);
        self.owned_menu().top = top;
    }
    fn owned_close(&mut self) {
        self.inventory_open = false;
        self.items = None;
    }
    /// Drop: the count spinner for a stack, else the yes/no menu.
    fn owned_drop(&mut self) {
        let Some(item) = self.selected_entry() else {
            self.ui_sound(UiSound::Error);
            return;
        };
        let owned = self.entry_count(item);
        if let Some(reason) = (!self.online())
            .then_some("Connection unavailable")
            .or_else(|| self.entry_discard_blocker(item, 1, owned))
        {
            self.set_notice(Some(reason.into()));
            self.ui_sound(UiSound::Error);
            return;
        }
        self.ui_sound(UiSound::Confirm);
        let m = self.owned_menu();
        m.quantity = 1;
        if owned > 1 {
            m.stage = Stage::Quantity;
        } else {
            m.stage = Stage::Browse;
            self.begin_discard();
        }
    }
    fn owned_use(&mut self) {
        let Some(item) = self.selected_entry() else {
            self.ui_sound(UiSound::Error);
            return;
        };
        let blocker = (!self.online())
            .then_some("Connection unavailable")
            .or_else(|| self.entry_use_blocker(item))
            .or_else(|| {
                (!self.entry_starts_synthesis(item)
                    && item.bag().is_some_and(|i| self.item_command(i).is_none()))
                .then_some("No use action for this item")
            });
        if let Some(reason) = blocker {
            self.set_notice(Some(reason.into()));
            self.ui_sound(UiSound::Error);
            return;
        }
        self.ui_sound(UiSound::Confirm);
        if let Some(m) = self.items.as_mut() {
            m.stage = Stage::Browse;
        }
        self.use_selected_item();
    }

    pub(super) fn owned_items_key(&mut self, key: KeyCode) -> KeyAction {
        let menu = self.items.unwrap();
        let enter = matches!(key, KeyCode::Enter | KeyCode::NumpadEnter);
        match key {
            KeyCode::KeyI => {
                self.ui_sound(UiSound::Cancel);
                self.owned_close();
                return KeyAction::Handled;
            }
            KeyCode::KeyP => {
                self.toggle_pause();
                return KeyAction::Handled;
            }
            _ => {}
        }
        if menu.confirmation.is_some() {
            match key {
                KeyCode::Escape => {
                    self.owned_menu().confirmation = None;
                    self.ui_sound(UiSound::Cancel);
                }
                KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown => {
                    let m = self.owned_menu();
                    m.yes = !m.yes;
                    self.ui_sound(UiSound::Cursor);
                }
                _ if enter => {
                    self.ui_sound(if menu.yes {
                        UiSound::Confirm
                    } else {
                        UiSound::Cancel
                    });
                    self.confirm_discard();
                    if let Some(m) = self.items.as_mut() {
                        m.confirmation = None;
                        m.stage = Stage::Browse;
                    }
                    // The list may have lost the dropped stack.
                    let n = self.item_choices().len();
                    if let Some(m) = self.items.as_mut() {
                        m.top = m.top.min(n.saturating_sub(ITEM_ROWS));
                    }
                }
                _ => {}
            }
            return KeyAction::Handled;
        }
        match menu.stage {
            Stage::Browse => {
                let choices = self.item_choices();
                let at = choices
                    .iter()
                    .position(|i| Some(*i) == self.selected_entry())
                    .unwrap_or(0);
                let last = choices.len().saturating_sub(1);
                let next = match key {
                    KeyCode::ArrowUp => Some(at.saturating_sub(1)),
                    KeyCode::ArrowDown => Some((at + 1).min(last)),
                    KeyCode::PageUp | KeyCode::ArrowLeft => Some(at.saturating_sub(ITEM_ROWS)),
                    KeyCode::PageDown | KeyCode::ArrowRight => Some((at + ITEM_ROWS).min(last)),
                    KeyCode::Home => Some(0),
                    KeyCode::End => Some(last),
                    _ => None,
                };
                if let Some(next) = next {
                    if !choices.is_empty() && next != at {
                        self.owned_select(next);
                        self.ui_sound(UiSound::Cursor);
                    }
                    return KeyAction::Handled;
                }
                match key {
                    _ if enter => {
                        if choices.is_empty() {
                            self.ui_sound(UiSound::Error);
                        } else {
                            self.owned_menu().stage = Stage::Command(1);
                            self.item_focus_tick = self.clock.ticks();
                            self.ui_sound(UiSound::Confirm);
                        }
                    }
                    KeyCode::Escape => {
                        self.ui_sound(UiSound::Cancel);
                        self.owned_close();
                    }
                    KeyCode::KeyO => {
                        self.ui_sound(UiSound::Cancel);
                        self.items = None;
                    }
                    KeyCode::Delete => self.owned_drop(),
                    KeyCode::KeyS | KeyCode::NumpadSubtract => {
                        self.owned_menu().stage = Stage::Sort(1);
                        self.item_focus_tick = self.clock.ticks();
                        self.ui_sound(UiSound::Confirm);
                    }
                    KeyCode::KeyU => {
                        let before = self.loot.pending() + self.kazham.pending_count();
                        let changed = self.command(Command::CollectLoot);
                        self.set_notice(Some(if changed {
                            format!(
                                "Collected {} pending items. F5 saves.",
                                before - (self.loot.pending() + self.kazham.pending_count())
                            )
                        } else {
                            self.loot_collection_blocker()
                                .unwrap_or("Collection rejected")
                                .into()
                        }));
                        self.ui_sound(if changed {
                            UiSound::Confirm
                        } else {
                            UiSound::Error
                        });
                    }
                    _ => {}
                }
            }
            Stage::Command(focus) => match key {
                KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    self.owned_menu().stage = Stage::Command(3 - focus);
                    self.item_focus_tick = self.clock.ticks();
                    self.ui_sound(UiSound::Cursor);
                }
                _ if enter => {
                    if focus == 1 {
                        self.owned_use();
                    } else {
                        self.owned_drop();
                    }
                }
                KeyCode::Escape => {
                    self.owned_menu().stage = Stage::Browse;
                    self.ui_sound(UiSound::Cancel);
                }
                KeyCode::Delete => self.owned_drop(),
                _ => {}
            },
            Stage::Quantity => {
                let max = self
                    .selected_entry()
                    .map_or(1, |i| self.entry_count(i))
                    .max(1);
                let q = menu.quantity;
                let next = match key {
                    KeyCode::ArrowRight | KeyCode::ArrowUp => Some(q.saturating_add(1).min(max)),
                    KeyCode::ArrowLeft | KeyCode::ArrowDown => Some(q.saturating_sub(1).max(1)),
                    KeyCode::Home => Some(1),
                    KeyCode::End => Some(max),
                    _ => None,
                };
                if let Some(next) = next {
                    if next != q {
                        self.owned_menu().quantity = next;
                        self.ui_sound(UiSound::Cursor);
                    }
                } else if enter {
                    self.owned_menu().stage = Stage::Browse;
                    self.begin_discard();
                    let opened = self.items.is_some_and(|m| m.confirmation.is_some());
                    self.ui_sound(if opened {
                        UiSound::Confirm
                    } else {
                        UiSound::Error
                    });
                } else if key == KeyCode::Escape {
                    self.owned_menu().stage = Stage::Command(2);
                    self.ui_sound(UiSound::Cancel);
                }
            }
            Stage::Sort(focus) => match key {
                KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    self.owned_menu().stage = Stage::Sort(3 - focus);
                    self.item_focus_tick = self.clock.ticks();
                    self.ui_sound(UiSound::Cursor);
                }
                _ if enter && focus == 1 => {
                    let item = self.selected_entry();
                    self.item_sorted = true;
                    self.owned_menu().stage = Stage::Browse;
                    // Keep the cursor on the same item in the new order.
                    if let Some(at) =
                        item.and_then(|i| self.item_choices().iter().position(|c| *c == i))
                    {
                        self.owned_select(at);
                    }
                    self.ui_sound(UiSound::Confirm);
                }
                _ if enter => {
                    self.set_notice(Some("Manual sorting is not available.".into()));
                    self.ui_sound(UiSound::Error);
                }
                KeyCode::Escape | KeyCode::KeyS | KeyCode::NumpadSubtract => {
                    self.owned_menu().stage = Stage::Browse;
                    self.ui_sound(UiSound::Cancel);
                }
                _ => {}
            },
        }
        KeyAction::Handled
    }

    pub(super) fn owned_items_hit(
        &mut self,
        hit: ui::game::Hit,
        choices: &[ui::game::ItemChoice],
    ) -> bool {
        use ui::game::Hit;
        let menu = self.items.unwrap();
        let key = |k| Some(k);
        let press = match (hit, menu.stage, menu.confirmation.is_some()) {
            (Hit::ItemConfirmDiscard, _, true) => {
                self.owned_menu().yes = true;
                key(KeyCode::Enter)
            }
            (Hit::ItemCancelDiscard, _, true) => {
                self.owned_menu().yes = false;
                key(KeyCode::Enter)
            }
            (_, _, true) => None,
            (Hit::ChooseItem(id), Stage::Browse | Stage::Command(_) | Stage::Sort(_), _)
                if choices.iter().any(|c| c.id == id) =>
            {
                if menu.stage == Stage::Browse
                    && self.selected_entry().map(Entry::choice) == Some(id)
                {
                    key(KeyCode::Enter)
                } else {
                    let at = self.item_choices().iter().position(|i| i.choice() == id);
                    if let Some(at) = at {
                        self.owned_select(at);
                        self.ui_sound(UiSound::Cursor);
                    }
                    return at.is_some();
                }
            }
            (Hit::ItemCommand(f @ 1..=2), Stage::Command(_), _) => {
                self.owned_menu().stage = Stage::Command(usize::from(f));
                key(KeyCode::Enter)
            }
            (Hit::ItemSort(0), Stage::Browse, _) => key(KeyCode::KeyS),
            (Hit::ItemSort(f @ 1..=2), Stage::Sort(_), _) => {
                self.owned_menu().stage = Stage::Sort(usize::from(f));
                key(KeyCode::Enter)
            }
            (Hit::ItemQuantity(up), Stage::Quantity, _) => key(if up {
                KeyCode::ArrowRight
            } else {
                KeyCode::ArrowLeft
            }),
            // re834: the Modern stepper's Min/Max, OK and Cancel.
            (Hit::ItemQuantityLimit(up), Stage::Quantity, _) => {
                key(if up { KeyCode::End } else { KeyCode::Home })
            }
            (Hit::ItemQuantityConfirm, Stage::Quantity, _) => key(KeyCode::Enter),
            (Hit::ItemQuantityCancel, Stage::Quantity, _) => key(KeyCode::Escape),
            _ => None,
        };
        match press {
            Some(k) => self.owned_items_key(k) == KeyAction::Handled,
            None => false,
        }
    }

    /// The owned item windows' view of the open item list.
    pub(in super::super) fn items_view(&self) -> ItemView {
        use ui::game::{Hit, Modal};
        let menu = self.items.unwrap();
        let Modal::Items {
            details,
            label,
            use_blocker,
            discard_blocker,
            pending,
            ..
        } = self.items_modal()
        else {
            unreachable!("items_modal is the item list")
        };
        let choices = self.item_choices();
        let selected_item = self.selected_entry();
        let selected = choices
            .iter()
            .position(|i| Some(*i) == selected_item)
            .unwrap_or(0);
        let top = Self::owned_top(menu.top.min(choices.len().saturating_sub(1)), selected);
        let rows = choices
            .iter()
            .map(|&i| ItemRow {
                item: Some(i.item_id()),
                label: i.label(),
                count: self.entry_count(i),
                equipped: i
                    .bag()
                    .is_some_and(|b| self.inventory.equipped_count(b) > i.piece()),
                dim: false,
                choose: Hit::ChooseItem(i.choice()),
            })
            .collect();
        let owned = selected_item.map_or(0, |i| self.entry_count(i));
        let (stage, help, blocker) = match (menu.confirmation, menu.stage) {
            (Some(c), _) => {
                let question = format!("Drop {} x{}?", c.item.label(), c.count);
                (
                    ItemStage::Confirm {
                        question: question.clone(),
                        yes: menu.yes,
                    },
                    Some(question),
                    None,
                )
            }
            (None, Stage::Browse) => (ItemStage::Browse, self.hud_help("inventor", 0), None),
            (None, Stage::Command(f)) => {
                let mut disabled = Vec::new();
                if use_blocker.is_some() {
                    disabled.push(1);
                }
                if discard_blocker.is_some() {
                    disabled.push(2);
                }
                (
                    ItemStage::Command { focus: f, disabled },
                    self.hud_help("iuse", f),
                    if f == 1 { use_blocker } else { discard_blocker },
                )
            }
            (None, Stage::Quantity) => (
                ItemStage::Quantity {
                    count: menu.quantity.min(owned).max(1),
                    max: owned,
                },
                self.hud_help("itemctrl", 0),
                None,
            ),
            (None, Stage::Sort(f)) => (
                ItemStage::Sort { focus: f },
                self.hud_help("itmsortw", f),
                None,
            ),
        };
        let mut hotkeys = vec!["S Sort", "O Equipment"];
        let collect = format!("U Collect ({pending})");
        if pending > 0 {
            hotkeys.push(&collect);
        }
        let now = self.clock.ticks();
        ItemView {
            screen: ItemScreen::Items,
            bag: "Inventory".into(),
            used: self.inventory.used(),
            capacity: self.inventory.capacity(),
            rows,
            selected,
            top,
            stage,
            info: selected_item.map(|i| {
                let note = self.enchantment_note(i.item_id() as u16);
                ItemInfo {
                    item: Some(i.item_id()),
                    label,
                    lines: details
                        .into_iter()
                        .filter(|l| Some(l) != note.as_ref())
                        .collect(),
                    note,
                }
            }),
            slots: Vec::new(),
            slot: 1,
            stats: (None, None),
            sheet: Vec::new(),
            combat: Vec::new(),
            resists: Vec::new(),
            help,
            notice: blocker,
            hotkeys: if menu.stage == Stage::Browse && menu.confirmation.is_none() {
                hotkeys.join("  ")
            } else {
                String::new()
            },
            frame: ((now / 4) % 6) as usize,
            focus_ticks: now
                .saturating_sub(self.item_focus_tick)
                .min(u64::from(u32::MAX)) as u32,
        }
    }
}

#[cfg(test)]
pub(in crate::play) mod tests {
    use super::*;
    use ui::field::ItemStage;

    #[test]
    fn list_top_follows_the_cursor_like_the_original_list() {
        assert_eq!(PlayState::owned_top(0, 0), 0);
        assert_eq!(PlayState::owned_top(0, 9), 0);
        assert_eq!(PlayState::owned_top(0, 10), 1);
        assert_eq!(PlayState::owned_top(5, 3), 3);
        assert_eq!(PlayState::owned_top(5, 14), 5);
        assert_eq!(PlayState::owned_top(5, 29), 20);
    }

    /// The synthetic HUD plus the item windows: `inventor` (ten rows),
    /// `equip` (the 4x4 grid, column by column), `iuse`, `itmsortw`,
    /// `itemctrl` and `yesno`, with the owned records' nav shapes.
    pub(in crate::play) fn item_art() -> Arc<ui::field::FieldArt> {
        use ui::layout::{Element, Menu};
        let mut art = (*super::super::super::tests::field_art()).clone();
        let el = |x: i16, y: i16, w: i16, h: i16, nav: [u8; 12]| Element {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav,
            refs: vec![],
        };
        let column = |n: u8| {
            (1..=n)
                .map(|i| {
                    let up = if i == 1 { 1 } else { i - 1 };
                    let down = if i == n { n } else { i + 1 };
                    el(
                        16,
                        6 + 18 * i16::from(i),
                        132,
                        16,
                        [0, up, down, up, down, i, i, 1, 0, 2, 2, 0],
                    )
                })
                .collect::<Vec<_>>()
        };
        let grid = (1..=16u8)
            .map(|e| {
                let (col, row) = ((e - 1) / 4, (e - 1) % 4);
                let up = if row > 0 { e - 1 } else { e };
                let down = if row < 3 { e + 1 } else { e };
                let right = if col < 3 { e + 4 } else { e };
                let left = if col > 0 { e - 4 } else { e };
                el(
                    24 + 34 * i16::from(col),
                    11 + 34 * i16::from(row),
                    32,
                    32,
                    [0, up, down, up, down, right, left, 1, 0, 3, 2, 0],
                )
            })
            .collect::<Vec<_>>();
        for (name, root, children) in [
            ("inventor", el(16, 48, 182, 190, [0; 12]), column(10)),
            ("equip", el(130, 48, 182, 190, [0; 12]), grid),
            ("iuse", el(384, 48, 112, 42, [0; 12]), column(2)),
            ("itmsortw", el(384, 48, 112, 58, [0; 12]), column(2)),
            ("itemctrl", el(16, 240, 112, 56, [0; 12]), vec![]),
            ("yesno", el(16, 256, 112, 40, [0; 12]), column(2)),
        ] {
            art.corners.insert(name.into(), 0);
            art.layout.menus.push(Menu {
                name: name.into(),
                space: (512, 448),
                elements: std::iter::once(root).chain(children).collect(),
            });
        }
        Arc::new(art)
    }

    fn owned_play() -> PlayState {
        use world_core::jobs::Job;
        // The fixture bag: Salve x3, Cure scroll x2, Stone scroll x2.
        let mut play = super::super::super::tests::menu_play(Job::Warrior);
        play.set_field_art(Some(item_art()));
        play
    }

    /// A field material's help line is the item record's description when
    /// the item cache is loaded (wrapped lines joined), the engine's own
    /// line otherwise; the tree holds no install description.
    #[test]
    fn material_help_reads_the_owned_description() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::Warrior);
        let engine = play.material_lines(Item::BatWing, "ENGINE line.", "No use action yet");
        assert_eq!(
            engine,
            [
                "ENGINE line.",
                "Material | No use action yet",
                "Stack limit: 99"
            ]
        );
        let mut entries = std::collections::HashMap::new();
        entries.insert(
            Item::BatWing as u32,
            ui::items::ItemEntry {
                owned: Item::BatWing as u32,
                kind: ui::items::ItemKind::General,
                name: "N".into(),
                description: "Owned one\nowned two.\n".into(),
                rare: false,
                ex: false,
                stack: 99,
                level: 0,
                slots: 0,
                races: 0,
                jobs: 0,
                skill: 0,
                icon: ui::layout::Image {
                    width: 32,
                    height: 32,
                    rgba: vec![0; 32 * 32 * 4],
                },
            },
        );
        play.set_item_art(Some(Arc::new(ui::items::ItemArt::new(entries).unwrap())));
        assert_eq!(
            play.material_lines(Item::BatWing, "ENGINE line.", "No use action yet")[0],
            "Owned one owned two."
        );
        // An item without a record keeps the engine's line.
        assert_eq!(
            play.material_lines(Item::BatFang, "ENGINE line.", "No use action yet")[0],
            "ENGINE line."
        );
    }

    #[test]
    fn owned_item_list_walks_opens_use_drop_and_backs_out_with_the_original_sounds() {
        let mut play = owned_play();
        play.inventory_open = true;
        play.open_items();
        let rows = |p: &PlayState| p.field_hud("T").items.unwrap();
        let v = rows(&play);
        assert_eq!(v.bag, "Inventory");
        assert_eq!(v.used, play.inventory.used());
        assert_eq!(v.rows.len(), play.inventory.used());
        assert_eq!(
            (v.selected, v.top, v.stage.clone()),
            (0, 0, ItemStage::Browse)
        );
        // Up at the top edge: no move, no sound.
        play.key(KeyCode::ArrowUp, false);
        assert!(play.take_ui_sounds().is_empty());
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(rows(&play).selected, 1);
        assert_eq!(play.take_ui_sounds(), [UiSound::Cursor]);
        // Confirm opens Use/Drop; Down moves to Drop; cancel backs out.
        play.key(KeyCode::Enter, false);
        assert!(matches!(
            rows(&play).stage,
            ItemStage::Command { focus: 1, .. }
        ));
        play.key(KeyCode::ArrowDown, false);
        assert!(matches!(
            rows(&play).stage,
            ItemStage::Command { focus: 2, .. }
        ));
        play.key(KeyCode::Escape, false);
        assert_eq!(rows(&play).stage, ItemStage::Browse);
        assert_eq!(
            play.take_ui_sounds(),
            [UiSound::Confirm, UiSound::Cursor, UiSound::Cancel]
        );
        // Drop on the two Cure scrolls: the count spinner, then yes/no.
        let cure = play
            .item_choices()
            .iter()
            .position(|i| *i == Entry::Bag(Item::CureScroll))
            .unwrap();
        play.owned_select(cure);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 1, max: 2 });
        play.key(KeyCode::ArrowRight, false);
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 2, max: 2 });
        play.key(KeyCode::ArrowLeft, false);
        play.key(KeyCode::End, false);
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 2, max: 2 });
        play.key(KeyCode::Enter, false);
        let v = rows(&play);
        assert_eq!(
            v.stage,
            ItemStage::Confirm {
                question: format!("Drop {} x2?", Item::CureScroll.label()),
                yes: false
            }
        );
        assert!(v.help.unwrap().starts_with("Drop "));
        // No (the default) keeps them.
        play.take_ui_sounds();
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Item::CureScroll), 2);
        assert_eq!(play.take_ui_sounds(), [UiSound::Cancel]);
        assert_eq!(rows(&play).stage, ItemStage::Browse);
        // Again, Yes this time: one is dropped.
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Item::CureScroll), 1);
        // Escape from the list closes the inventory.
        play.take_ui_sounds();
        play.key(KeyCode::Escape, false);
        assert!(!play.inventory_open && play.items.is_none());
        assert_eq!(play.take_ui_sounds(), [UiSound::Cancel]);
        assert!(play.field_hud("T").items.is_none());
    }

    /// re834: the Modern quantity step's Max/Min, OK and Cancel replay
    /// the item window's End/Home, Enter and Esc on the spinner.
    #[test]
    fn modern_quantity_step_hits_replay_the_spinner_keys() {
        use ui::game::Hit;
        let mut play = owned_play();
        play.inventory_open = true;
        play.open_items();
        let rows = |p: &PlayState| p.field_hud("T").items.unwrap();
        let cure = play
            .item_choices()
            .iter()
            .position(|i| *i == Entry::Bag(Item::CureScroll))
            .unwrap();
        play.owned_select(cure);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 1, max: 2 });
        let shown = play.items_modal();
        let ui::game::Modal::Items { choices, .. } = &shown else {
            unreachable!()
        };
        let choices = choices.clone();
        assert!(play.owned_items_hit(Hit::ItemQuantityLimit(true), &choices));
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 2, max: 2 });
        assert!(play.owned_items_hit(Hit::ItemQuantityLimit(false), &choices));
        assert_eq!(rows(&play).stage, ItemStage::Quantity { count: 1, max: 2 });
        assert!(play.owned_items_hit(Hit::ItemQuantityCancel, &choices));
        assert!(matches!(
            rows(&play).stage,
            ItemStage::Command { focus: 2, .. }
        ));
        // Outside the spinner the step's hits do nothing.
        assert!(!play.owned_items_hit(Hit::ItemQuantityConfirm, &choices));
        play.key(KeyCode::Enter, false);
        assert!(play.owned_items_hit(Hit::ItemQuantityLimit(true), &choices));
        assert!(play.owned_items_hit(Hit::ItemQuantityConfirm, &choices));
        assert!(matches!(rows(&play).stage, ItemStage::Confirm { .. }));
        assert_eq!(play.inventory.count(Item::CureScroll), 2);
    }

    #[test]
    fn owned_auto_sort_orders_by_owned_id_without_touching_the_bag() {
        let mut play = owned_play();
        let stored = play.inventory.stacks;
        play.inventory_open = true;
        play.open_items();
        let before: Vec<_> = play
            .field_hud("T")
            .items
            .unwrap()
            .rows
            .iter()
            .map(|r| r.item.unwrap())
            .collect();
        play.key(KeyCode::KeyS, false);
        assert_eq!(
            play.field_hud("T").items.unwrap().stage,
            ItemStage::Sort { focus: 1 }
        );
        // Manual has no engine action.
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.take_ui_sounds().last(), Some(&UiSound::Error));
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::Enter, false);
        let v = play.field_hud("T").items.unwrap();
        let after: Vec<_> = v.rows.iter().map(|r| r.item.unwrap()).collect();
        let mut sorted = before.clone();
        sorted.sort();
        assert_eq!(after, sorted);
        assert_eq!(v.stage, ItemStage::Browse);
        assert_eq!(play.inventory.stacks, stored, "the bag order is unchanged");
        // Without the owned windows the list keeps the bag order.
        play.set_field_art(None);
        assert_eq!(
            play.item_choices()
                .iter()
                .map(|i| i.choice())
                .collect::<Vec<_>>(),
            before
        );
    }

    #[test]
    fn owned_list_pages_and_pointer_selects_then_confirms() {
        let mut play = owned_play();
        play.inventory_open = true;
        play.open_items();
        let n = play.item_choices().len();
        assert!(n >= 3, "{n}");
        // PageDown/Right step ten rows (clamped), End/Home the ends.
        play.key(KeyCode::PageDown, false);
        let v = play.field_hud("T").items.unwrap();
        assert_eq!((v.selected, v.top), (n - 1, 0));
        play.key(KeyCode::Home, false);
        assert_eq!(play.field_hud("T").items.unwrap().selected, 0);
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(play.field_hud("T").items.unwrap().selected, n - 1);
        play.key(KeyCode::PageUp, false);
        assert_eq!(play.field_hud("T").items.unwrap().selected, 0);
        // Pointer: choosing another row selects it; the selected row again
        // opens the command menu.
        let shown = play.game_modal().unwrap();
        let id = play.item_choices()[2].choice();
        assert!(play.modal_input(&shown, ui::game::Hit::ChooseItem(id)));
        assert_eq!(play.field_hud("T").items.unwrap().selected, 2);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::ChooseItem(id)));
        assert!(matches!(
            play.field_hud("T").items.unwrap().stage,
            ItemStage::Command { focus: 1, .. }
        ));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::ItemCommand(2)));
    }
}
