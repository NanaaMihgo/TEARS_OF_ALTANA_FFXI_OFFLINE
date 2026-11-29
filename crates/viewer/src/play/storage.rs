//! Home storage presentation; transfers carry only item/count and observed stack.
use super::*;
use world_core::inventory::Item;
#[derive(Clone, Copy)]
pub(super) struct Menu {
    /// re775: the Mog Safe rather than the home storage.
    safe: bool,
    deposit: bool,
    selected: Option<Item>,
    quantity: u16,
}
impl Menu {
    /// re775: this menu shows the Mog Safe.
    pub(super) fn is_safe(self) -> bool {
        self.safe
    }
}
impl PlayState {
    pub(super) fn world_storage(&self) -> world_core::storage::Storage {
        let state = self.authority.state().expect("play state");
        if self.storage_menu.is_some_and(|m| m.safe) {
            state.mog_house.safe
        } else {
            state.storage
        }
    }
    /// The home storage, whichever container a menu shows.
    pub(super) fn home_storage(&self) -> world_core::storage::Storage {
        self.authority.state().expect("play state").storage
    }
    /// re775: the open container's access blocker.
    fn container_blocker(&self) -> Option<&'static str> {
        if self.storage_menu.is_some_and(|m| m.safe) {
            (!self.mog_house.inside()).then_some("Speak with the moogle in your Mog House")
        } else {
            self.storage_access_blocker()
        }
    }
    fn container_transfer_blocker(
        &self,
        item: Item,
        count: u16,
        owned: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if self.storage_menu.is_some_and(|m| m.safe) {
            self.mog_safe_blocker(item, count, owned, deposit)
        } else {
            self.storage_transfer_blocker(item, count, owned, deposit)
        }
    }
    fn storage_choices(&self, deposit: bool) -> Vec<Item> {
        if deposit {
            self.inventory
                .stacks
                .iter()
                .filter_map(|s| s.item)
                .collect()
        } else {
            self.world_storage()
                .slots()
                .iter()
                .filter_map(|s| s.item)
                .collect()
        }
    }
    fn storage_selected(&self) -> Option<Item> {
        let menu = self.storage_menu?;
        let choices = self.storage_choices(menu.deposit);
        menu.selected
            .filter(|i| choices.contains(i))
            .or_else(|| choices.first().copied())
    }
    pub(super) fn open_storage(&mut self) {
        self.open_container(false);
    }
    /// re775: the Mog Safe (the room moogle's menu).
    pub(super) fn open_mog_safe(&mut self) {
        self.inventory_open = true;
        self.open_container(true);
    }
    fn open_container(&mut self, safe: bool) {
        self.gear_help_open = false;
        self.items = None;
        self.storage_menu = Some(Menu {
            safe,
            deposit: true,
            selected: self.storage_choices(true).first().copied(),
            quantity: 1,
        });
        self.notice = None;
    }
    pub(super) fn storage_modal(&self) -> ui::game::Modal {
        let menu = self.storage_menu.unwrap();
        let bank = self.world_storage();
        let selected = self.storage_selected();
        let count = |item| {
            if menu.deposit {
                self.inventory.count(item)
            } else {
                bank.count(item)
            }
        };
        let owned = selected.map_or(0, count);
        let quantity = menu.quantity.min(owned);
        let blocker = if !self.online() {
            Some("Connection unavailable")
        } else {
            self.container_blocker()
                .or_else(|| {
                    selected.and_then(|item| {
                        self.container_transfer_blocker(item, quantity, owned, menu.deposit)
                    })
                })
                .or_else(|| {
                    selected.is_none().then_some(if menu.deposit {
                        "Bag is empty"
                    } else {
                        "Storage is empty"
                    })
                })
        };
        ui::game::Modal::Storage {
            title: if menu.safe {
                "Mog Safe | Mog House".into()
            } else {
                "Home Storage | Offline service".into()
            },
            deposit: menu.deposit,
            selected: selected.map(|i| i as u32),
            quantity,
            owned,
            choices: self
                .storage_choices(menu.deposit)
                .into_iter()
                .map(|item| ui::game::ItemChoice {
                    id: item as u32,
                    label: if item == Item::TrainingSalve {
                        "Salve"
                    } else {
                        item.label()
                    }
                    .into(),
                    count: count(item),
                    equipped: self.inventory.equipped_count(item) > 0 && menu.deposit,
                })
                .collect(),
            bag_capacity: self.inventory.capacity(),
            bag_used: self
                .inventory
                .stacks
                .iter()
                .filter(|s| s.item.is_some())
                .count(),
            stored_used: bank.slots().iter().filter(|s| s.item.is_some()).count(),
            blocker: blocker.map(str::to_owned),
        }
    }
    pub(super) fn storage_hit(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        use ui::game::{Hit, Modal};
        let Modal::Storage {
            choices, blocker, ..
        } = shown
        else {
            return false;
        };
        let key = match hit {
            Hit::StorageTab(true) => KeyCode::ArrowLeft,
            Hit::StorageTab(false) => KeyCode::ArrowRight,
            Hit::StorageChoose(id) if choices.iter().any(|i| i.id == id) => {
                self.storage_menu.as_mut().unwrap().selected = Item::decode(id).ok();
                self.storage_menu.as_mut().unwrap().quantity = 1;
                self.notice = None;
                return true;
            }
            Hit::StorageQuantity(true) => KeyCode::PageUp,
            Hit::StorageQuantity(false) => KeyCode::PageDown,
            Hit::StorageAll => KeyCode::End,
            Hit::StorageTransfer if blocker.is_none() => KeyCode::Enter,
            Hit::StorageClose => KeyCode::Escape,
            _ => return false,
        };
        self.storage_key(key) == KeyAction::Handled
    }
    pub(super) fn storage_key(&mut self, key: KeyCode) -> KeyAction {
        let menu = self.storage_menu.unwrap();
        let selected = self.storage_selected();
        let owned = selected.map_or(0, |i| {
            if menu.deposit {
                self.inventory.count(i)
            } else {
                self.world_storage().count(i)
            }
        });
        match key {
            KeyCode::Escape | KeyCode::KeyZ => {
                self.storage_menu = None;
                // re775: a container the moogle opened returns to its menu.
                if self.in_mog_house() {
                    self.inventory_open = false;
                    self.room_menu = Some(0);
                }
            }
            KeyCode::KeyI => {
                self.storage_menu = None;
                self.inventory_open = false;
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let deposit = key == KeyCode::ArrowLeft;
                self.storage_menu = Some(Menu {
                    safe: menu.safe,
                    deposit,
                    selected: self.storage_choices(deposit).first().copied(),
                    quantity: 1,
                });
                self.notice = None;
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let choices = self.storage_choices(menu.deposit);
                let current = choices
                    .iter()
                    .position(|i| Some(*i) == selected)
                    .unwrap_or(0);
                let index = if key == KeyCode::ArrowUp {
                    current.saturating_sub(1)
                } else {
                    (current + 1).min(choices.len().saturating_sub(1))
                };
                self.storage_menu.as_mut().unwrap().selected = choices.get(index).copied();
                self.storage_menu.as_mut().unwrap().quantity = 1;
                self.notice = None;
            }
            KeyCode::PageUp | KeyCode::PageDown | KeyCode::End | KeyCode::Home => {
                self.storage_menu.as_mut().unwrap().quantity = match key {
                    KeyCode::End => owned.max(1),
                    KeyCode::Home => 1,
                    KeyCode::PageUp => (menu.quantity + 1).min(owned.max(1)),
                    _ => menu.quantity.saturating_sub(1).max(1),
                };
                self.notice = None;
            }
            KeyCode::Enter => {
                if let Some(item) = selected {
                    let count = menu.quantity.min(owned);
                    let changed = self.command(if menu.safe {
                        Command::MogHouse(world_core::authority::MogHouseCommand::Safe {
                            item,
                            count,
                            expected: owned,
                            deposit: menu.deposit,
                        })
                    } else {
                        Command::StorageTransfer {
                            item,
                            count,
                            expected: owned,
                            deposit: menu.deposit,
                        }
                    });
                    self.set_notice(Some(if changed {
                        format!(
                            "{} {} x{}.",
                            if menu.deposit { "Stored" } else { "Withdrew" },
                            if item == Item::TrainingSalve {
                                "Salve"
                            } else {
                                item.label()
                            },
                            count
                        )
                    } else {
                        self.container_transfer_blocker(item, count, owned, menu.deposit)
                            .unwrap_or("Stop moving and try again")
                            .into()
                    }));
                    self.storage_menu.as_mut().unwrap().quantity = 1;
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
}
