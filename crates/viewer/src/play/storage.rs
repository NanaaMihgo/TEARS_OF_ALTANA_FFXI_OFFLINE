//! Home storage presentation; transfers carry only item/count and observed stack.
use super::*;
use world_core::account_bank::{self, Key};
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
    /// The account bank (`world_core::account_bank`).
    Bank,
    /// The crafting satchel, to look into (`world_core::crafting::Satchel`).
    Satchel,
}
/// What the crafting satchel is, wherever it is shown.
pub(super) const SATCHEL_HELP: &str =
    "Goods without a place in the bag go here by themselves: Synthesis, trades and quests use them from here";
#[derive(Clone, Copy)]
pub(super) struct Menu {
    container: Container,
    deposit: bool,
    selected: Option<Row>,
    quantity: u16,
    /// Opened from the field: closing it goes back there, not to the bag.
    direct: bool,
}
impl Menu {
    /// re775: this menu shows the Mog Safe.
    #[cfg(test)]
    pub(super) fn is_safe(self) -> bool {
        self.container == Container::Safe
    }
    /// A moogle opened it: closing it goes back to the moogle.
    pub(super) fn is_moogles(self) -> bool {
        matches!(self.container, Container::Safe | Container::Bank)
    }
}
/// One row of the window: an item, or one piece of an item whose pieces take
/// a place each (`inventory::shares_place`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    key: Key,
    /// Which piece, from 0.
    piece: u8,
}
/// A row's id in the window: the piece's number above the key's code.
const PIECE: u32 = 20;
impl Row {
    fn code(self) -> u32 {
        u32::from(self.piece) << PIECE | self.key.code()
    }
    fn decode(code: u32) -> Result<Self, String> {
        Ok(Self {
            key: Key::decode(code & ((1 << PIECE) - 1))?,
            piece: (code >> PIECE) as u8,
        })
    }
}
/// Whether each piece of `key` has a row of its own.
fn single(key: Key) -> bool {
    matches!(key, Key::Item(i) if !world_core::inventory::shares_place(i))
}
fn row_of(key: Key, count: u32) -> impl Iterator<Item = Row> {
    let pieces = if single(key) { count.min(255) } else { 1 };
    (0..pieces).map(move |piece| Row {
        key,
        piece: piece as u8,
    })
}
fn key_label(key: Key) -> String {
    match key {
        Key::Item(Item::TrainingSalve) => "Salve".into(),
        Key::Item(item) => item.label().into(),
        Key::Satchel(id) => world_core::crafting::item_name(id),
    }
}
fn rows(stacks: &[world_core::inventory::Stack]) -> Vec<Row> {
    stacks
        .iter()
        .filter_map(|s| Some((Key::Item(s.item?), s.count)))
        .flat_map(|(key, count)| row_of(key, count.into()))
        .collect()
}
impl PlayState {
    fn container(&self) -> Container {
        self.storage_menu.map_or(Container::Home, |m| m.container)
    }
    /// What the open container holds.
    fn stored(&self) -> Vec<Row> {
        let state = self.authority.state().expect("play state");
        match self.container() {
            Container::Home => rows(state.storage.slots()),
            Container::Safe => rows(state.mog_house.safe.slots()),
            Container::Bag(b) => rows(state.mog_room.bags.slots(b.into())),
            Container::Bank => {
                let rows = state.bank.bank.rows().iter();
                rows.flat_map(|(key, n)| row_of(*key, *n)).collect()
            }
            Container::Satchel => self.satchel_rows(),
        }
    }
    fn satchel_rows(&self) -> Vec<Row> {
        self.crafts
            .satchel_held()
            .into_iter()
            .flat_map(|(id, _)| row_of(Key::Satchel(id), 1))
            .collect()
    }
    fn stored_of(&self, key: Key) -> u16 {
        let state = self.authority.state().expect("play state");
        match (self.container(), key) {
            (Container::Bank, _) => state.bank_count(key),
            (Container::Home, Key::Item(i)) => state.storage.count(i),
            (Container::Safe, Key::Item(i)) => state.mog_house.safe.count(i),
            (Container::Bag(b), Key::Item(i)) => state.mog_room.bags.count(b.into(), i),
            (_, key) => state.bank_held(key),
        }
    }
    #[cfg(test)]
    pub(super) fn stored_count(&self, item: Item) -> u16 {
        self.stored_of(Key::Item(item))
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
            Container::Bank => self.bank_access_blocker(),
            Container::Satchel => Some(SATCHEL_HELP),
        }
    }
    fn container_transfer_blocker(
        &self,
        key: Key,
        count: u16,
        owned: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        match (self.container(), key) {
            (Container::Bank, _) => self.bank_blocker(key, count, owned, deposit),
            (Container::Safe, Key::Item(item)) => {
                self.mog_safe_blocker(item, count, owned, deposit)
            }
            (Container::Home, Key::Item(item)) => {
                self.storage_transfer_blocker(item, count, owned, deposit)
            }
            (Container::Bag(b), Key::Item(item)) => {
                self.mog_bag_blocker(b, item, count, owned, deposit)
            }
            _ => Some(SATCHEL_HELP),
        }
    }
    fn storage_choices(&self, deposit: bool) -> Vec<Row> {
        if !deposit {
            return self.stored();
        }
        let mut out = match self.container() {
            Container::Satchel => return Vec::new(),
            _ => rows(&self.inventory.stacks),
        };
        // The bank takes what the crafting satchel holds too.
        if self.container() == Container::Bank {
            out.extend(self.satchel_rows());
        }
        out
    }
    /// How many of `key` the shown side has.
    fn storage_owned(&self, key: Key, deposit: bool) -> u16 {
        if deposit {
            self.authority.state().expect("play state").bank_held(key)
        } else {
            self.stored_of(key)
        }
    }
    /// The most of it one transfer moves: one piece of equipment.
    fn storage_most(&self, key: Option<Key>, owned: u16) -> u16 {
        if key.is_some_and(single) {
            return owned.min(1);
        }
        match self.container() {
            Container::Bank => owned.min(account_bank::MOST),
            _ => owned,
        }
    }
    fn storage_selected(&self) -> Option<Row> {
        let menu = self.storage_menu?;
        let choices = self.storage_choices(menu.deposit);
        self.list_row(&choices, menu.selected)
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
        if self.with_moogle() || !out.is_empty() {
            out.push(Container::Bank);
        }
        if self.career.campaign().is_some() {
            out.extend((0..mog_bags::BAGS as u8).map(Container::Bag));
        }
        out.push(Container::Satchel);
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
    /// The account bank (the moogle's menu).
    pub(super) fn open_bank(&mut self) {
        self.inventory_open = true;
        self.open_container(Container::Bank);
    }
    /// The crafting satchel, from the field or the item list.
    pub(super) fn open_crafting_satchel(&mut self) {
        self.open_carried(Container::Satchel);
    }
    /// A carried bag (`world_core::mog_bags`), its own contents first.
    pub(super) fn open_mog_bag(&mut self, bag: u8) {
        self.open_carried(Container::Bag(bag));
    }
    fn open_carried(&mut self, container: Container) {
        let direct = !self.inventory_open;
        self.inventory_open = true;
        self.open_container(container);
        if let Some(menu) = self.storage_menu.as_mut() {
            menu.direct = direct;
        }
        if !self.stored().is_empty() || container == Container::Satchel {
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
        let row = self.storage_selected();
        let selected = row.map(|r| r.key);
        let owned = selected.map_or(0, |key| self.storage_owned(key, menu.deposit));
        let quantity = menu.quantity.min(self.storage_most(selected, owned));
        let blocker = if !self.online() {
            Some("Connection unavailable")
        } else {
            self.container_blocker()
                .or_else(|| {
                    selected.and_then(|key| {
                        self.container_transfer_blocker(key, quantity, owned, menu.deposit)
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
                Container::Bank => "Account Bank | Shared by every character".into(),
                Container::Satchel => "Crafting Satchel".into(),
            },
            deposit: menu.deposit,
            selected: row.map(Row::code),
            quantity,
            owned: self.storage_most(selected, owned),
            choices: self
                .storage_choices(menu.deposit)
                .into_iter()
                .map(|row| ui::game::ItemChoice {
                    id: row.code(),
                    label: key_label(row.key),
                    count: match single(row.key) {
                        true => 1,
                        false => self.storage_owned(row.key, menu.deposit),
                    },
                    equipped: menu.deposit
                        && matches!(row.key, Key::Item(i)
                            if self.inventory.equipped_count(i) > row.piece.into()),
                })
                .collect(),
            bag_capacity: self.inventory.capacity(),
            bag_used: self.inventory.used(),
            stored_used: match menu.container {
                Container::Bank => self.bank.bank.used(),
                _ => self.stored().len(),
            },
            stored_capacity: match menu.container {
                Container::Bag(b) => mog_bags::capacity(b.into(), &self.inventory),
                Container::Bank => account_bank::SLOTS,
                // Its two parts.
                Container::Satchel => 2 * world_core::crafting::SATCHEL_KINDS,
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
                self.storage_menu.as_mut().unwrap().selected = Row::decode(id).ok();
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
        let row = self.storage_selected();
        let selected = row.map(|r| r.key);
        let owned = selected.map_or(0, |key| self.storage_owned(key, menu.deposit));
        let most = self.storage_most(selected, owned);
        match key {
            KeyCode::Escape | KeyCode::KeyZ => {
                self.storage_menu = None;
                if menu.direct {
                    self.inventory_open = false;
                }
                // re775: a container the moogle opened returns to its menu.
                if self.in_mog_house() || (menu.is_moogles() && self.with_moogle()) {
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
                let current = choices.iter().position(|i| Some(*i) == row).unwrap_or(0);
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
                    KeyCode::End => most.max(1),
                    KeyCode::Home => 1,
                    KeyCode::PageUp => (menu.quantity + 1).min(most.max(1)),
                    _ => menu.quantity.saturating_sub(1).max(1),
                };
                self.notice = None;
            }
            KeyCode::Enter => {
                if let Some(key) = selected {
                    let count = menu.quantity.min(most);
                    let (expected, deposit) = (owned, menu.deposit);
                    // Read first: the bank's own refusal is a line of its own.
                    let refused = self.container_transfer_blocker(key, count, owned, menu.deposit);
                    let command = match (menu.container, key) {
                        (Container::Bank, _) => Some(Command::MogHouse(MogHouseCommand::Bank {
                            key,
                            count,
                            expected,
                            deposit,
                        })),
                        (Container::Safe, Key::Item(item)) => {
                            Some(Command::MogHouse(MogHouseCommand::Safe {
                                item,
                                count,
                                expected,
                                deposit,
                            }))
                        }
                        (Container::Home, Key::Item(item)) => Some(Command::StorageTransfer {
                            item,
                            count,
                            expected,
                            deposit,
                        }),
                        (Container::Bag(bag), Key::Item(item)) => {
                            Some(Command::MogHouse(MogHouseCommand::Bag {
                                bag,
                                item,
                                count,
                                expected,
                                deposit,
                            }))
                        }
                        _ => None,
                    };
                    let changed = command.is_some_and(|c| self.command(c));
                    self.set_notice(Some(if changed {
                        format!(
                            "{} {} x{}.",
                            if menu.deposit { "Stored" } else { "Withdrew" },
                            key_label(key),
                            count
                        )
                    } else {
                        refused
                            .or_else(|| self.container_blocker())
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
