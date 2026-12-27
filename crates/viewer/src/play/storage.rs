//! Home storage presentation; transfers carry only item/count and observed stack.
use super::*;
use world_core::authority::MogHouseCommand;
use world_core::inventory::Item;
use world_core::mog_bags;
/// What the window shows beside the inventory.
#[derive(Clone, Copy, PartialEq)]
enum Container {
    Home,
    /// re775: the Mog Safe.
    Safe,
    /// A carried bag (`world_core::mog_bags`).
    Bag(u8),
}
#[derive(Clone, Copy)]
pub(super) struct Menu {
    container: Container,
    deposit: bool,
    selected: Option<Item>,
    quantity: u16,
    /// Opened from the field: closing it goes back there, not to the bag.
    direct: bool,
}
impl Menu {
    /// re775: this menu shows the Mog Safe.
    pub(super) fn is_safe(self) -> bool {
        self.container == Container::Safe
    }
}
impl PlayState {
    fn container(&self) -> Container {
        self.storage_menu.map_or(Container::Home, |m| m.container)
    }
    /// The open container's stacks.
    fn stored(&self) -> &[world_core::inventory::Stack] {
        let state = self.authority.state().expect("play state");
        match self.container() {
            Container::Home => state.storage.slots(),
            Container::Safe => state.mog_house.safe.slots(),
            Container::Bag(b) => state.mog_room.bags.slots(b.into()),
        }
    }
    pub(super) fn stored_count(&self, item: Item) -> u16 {
        self.stored()
            .iter()
            .find(|s| s.item == Some(item))
            .map_or(0, |s| s.count)
    }
    /// The home storage, whichever container a menu shows.
    pub(super) fn home_storage(&self) -> world_core::storage::Storage {
        self.authority.state().expect("play state").storage
    }
    /// re775: the open container's access blocker.
    fn container_blocker(&self) -> Option<&'static str> {
        match self.container() {
            Container::Safe => {
                (!self.with_moogle()).then_some("Speak with the moogle in your Mog House")
            }
            Container::Home => self.storage_access_blocker(),
            Container::Bag(_) => None,
        }
    }
    fn container_transfer_blocker(
        &self,
        item: Item,
        count: u16,
        owned: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        match self.container() {
            Container::Safe => self.mog_safe_blocker(item, count, owned, deposit),
            Container::Home => self.storage_transfer_blocker(item, count, owned, deposit),
            Container::Bag(b) => self.mog_bag_blocker(b, item, count, owned, deposit),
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
            self.stored().iter().filter_map(|s| s.item).collect()
        }
    }
    fn storage_selected(&self) -> Option<Item> {
        let menu = self.storage_menu?;
        let choices = self.storage_choices(menu.deposit);
        menu.selected
            .filter(|i| choices.contains(i))
            .or_else(|| choices.first().copied())
    }
    /// The home storage; away from home the Mog Satchel instead.
    pub(super) fn open_storage(&mut self) {
        if self.career.campaign().is_some() && self.storage_access_blocker().is_some() {
            self.open_mog_bag(0);
        } else {
            self.open_container(Container::Home);
        }
    }
    /// What the window can show here, in Tab's order.
    fn containers(&self) -> Vec<Container> {
        let mut out = Vec::new();
        if self.with_moogle() {
            out.push(Container::Safe);
        }
        if self.storage_access_blocker().is_none() {
            out.push(Container::Home);
        }
        if self.career.campaign().is_some() {
            out.extend((0..mog_bags::BAGS as u8).map(Container::Bag));
        }
        out
    }
    pub(super) fn next_container(&mut self, forward: bool) {
        let all = self.containers();
        if all.is_empty() {
            return;
        }
        let at = all.iter().position(|c| *c == self.container());
        let to = match (at, forward) {
            (Some(i), true) => (i + 1) % all.len(),
            (Some(i), false) => (i + all.len() - 1) % all.len(),
            (None, _) => 0,
        };
        let (deposit, direct) = self
            .storage_menu
            .map_or((true, false), |m| (m.deposit, m.direct));
        self.storage_menu = Some(Menu {
            direct,
            container: all[to],
            deposit,
            selected: None,
            quantity: 1,
        });
        self.notice = None;
    }
    /// re775: the Mog Safe (the room moogle's menu).
    pub(super) fn open_mog_safe(&mut self) {
        self.inventory_open = true;
        self.open_container(Container::Safe);
    }
    /// A carried bag (`world_core::mog_bags`), its own contents first.
    pub(super) fn open_mog_bag(&mut self, bag: u8) {
        let direct = !self.inventory_open;
        self.inventory_open = true;
        self.open_container(Container::Bag(bag));
        if let Some(menu) = self.storage_menu.as_mut() {
            menu.direct = direct;
        }
        if !self.stored().is_empty() {
            self.storage_key(KeyCode::ArrowRight);
        }
    }
    fn open_container(&mut self, container: Container) {
        self.gear_help_open = false;
        self.items = None;
        self.storage_menu = Some(Menu {
            container,
            direct: false,
            deposit: true,
            selected: self.storage_choices(true).first().copied(),
            quantity: 1,
        });
        self.notice = None;
    }
    pub(super) fn storage_modal(&self) -> ui::game::Modal {
        let menu = self.storage_menu.unwrap();
        let selected = self.storage_selected();
        let count = |item| {
            if menu.deposit {
                self.inventory.count(item)
            } else {
                self.stored_count(item)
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
            title: match menu.container {
                Container::Safe => "Mog Safe | Mog House".into(),
                Container::Home => "Home Storage | Offline service".into(),
                Container::Bag(b) => mog_bags::label(b.into()).into(),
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
            stored_used: self.stored().iter().filter(|s| s.item.is_some()).count(),
            stored_capacity: match menu.container {
                Container::Bag(b) => mog_bags::capacity(b.into(), &self.inventory),
                _ => world_core::storage::CAPACITY,
            },
            others: self.containers().len() > 1,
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
            Hit::StorageNext(forward) => {
                self.next_container(forward);
                return true;
            }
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
                self.stored_count(i)
            }
        });
        match key {
            KeyCode::Escape | KeyCode::KeyZ => {
                self.storage_menu = None;
                if menu.direct {
                    self.inventory_open = false;
                }
                // re775: a container the moogle opened returns to its menu.
                if self.in_mog_house() || (menu.is_safe() && self.with_moogle()) {
                    self.inventory_open = false;
                    self.room_menu = Some(0);
                }
            }
            KeyCode::KeyI => {
                self.storage_menu = None;
                self.inventory_open = false;
            }
            KeyCode::Tab => self.next_container(true),
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let deposit = key == KeyCode::ArrowLeft;
                self.storage_menu = Some(Menu {
                    container: menu.container,
                    direct: menu.direct,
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
                    let (expected, deposit) = (owned, menu.deposit);
                    let changed = self.command(match menu.container {
                        Container::Safe => Command::MogHouse(MogHouseCommand::Safe {
                            item,
                            count,
                            expected,
                            deposit,
                        }),
                        Container::Home => Command::StorageTransfer {
                            item,
                            count,
                            expected,
                            deposit,
                        },
                        Container::Bag(bag) => Command::MogHouse(MogHouseCommand::Bag {
                            bag,
                            item,
                            count,
                            expected,
                            deposit,
                        }),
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
