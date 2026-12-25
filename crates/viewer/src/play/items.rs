//! Own item-selection UI. Confirmation binds quantity and the observed owned stack.
use super::*;
use world_core::inventory::Item;
pub(super) mod owned;
#[derive(Clone, Copy)]
pub(super) struct Confirmation {
    item: Item,
    count: u16,
    expected: u16,
}
#[derive(Clone, Copy)]
pub(super) struct Menu {
    selected: Option<Item>,
    quantity: u16,
    confirmation: Option<Confirmation>,
    yes: bool,
    /// re732: the owned windows' stage and the list's first visible row.
    stage: Stage,
    top: usize,
}
/// re732: the second-level owned windows over the item list (the discard
/// confirmation is `Menu::confirmation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Browse,
    /// `iuse`: 1 Use, 2 Drop.
    Command(usize),
    /// `itemctrl`: the drop count is `Menu::quantity`.
    Quantity,
    /// `itmsortw`: 1 Auto, 2 Manual.
    Sort(usize),
}
fn item_label(item: Item) -> &'static str {
    if item == Item::TrainingSalve {
        "Salve"
    } else {
        item.label()
    }
}
impl PlayState {
    /// A field material's help: the install's own description of the item
    /// (the owned item record, `asset_cache::ui_items`; its wrapped lines
    /// joined into one) when the item cache is loaded, else `engine`
    /// (ENGINE: a plain line of where it comes from); then the engine's use
    /// and stack lines.
    fn material_lines(&self, item: Item, engine: &str, action: &str) -> Vec<String> {
        let owned = self
            .item_art
            .as_ref()
            .and_then(|a| a.get(item as u32))
            .map(|e| {
                e.description
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|d| !d.is_empty());
        vec![
            owned.unwrap_or_else(|| engine.to_owned()),
            format!("Material | {action}"),
            "Stack limit: 99".into(),
        ]
    }
    fn item_choices(&self) -> Vec<Item> {
        let mut items: Vec<Item> = self
            .inventory
            .stacks
            .iter()
            .filter_map(|s| s.item)
            .collect();
        // re732: the owned list's Auto sort (presentation order only).
        if self.item_sorted && self.owned_items() {
            let art = self.item_art.clone();
            items.sort_by_key(|i| {
                let id = *i as u32;
                (art.as_ref().map_or(id, |a| a.sort_key(id)), id)
            });
        }
        items
    }
    pub(super) fn selected_item(&self) -> Option<Item> {
        self.items
            .and_then(|m| m.selected)
            .filter(|i| self.inventory.count(*i) > 0)
            .or_else(|| self.item_choices().first().copied())
    }
    pub(super) fn open_items(&mut self) {
        self.gear_help_open = false;
        self.gear_list = false;
        self.items = Some(Menu {
            selected: self.item_choices().first().copied(),
            quantity: 1,
            confirmation: None,
            yes: false,
            stage: Stage::Browse,
            top: 0,
        });
        self.item_focus_tick = self.clock.ticks();
        self.notice = None;
    }
    fn item_pending_details(&self) -> Option<String> {
        (self.loot.pending() + self.kazham.pending_count() > 0).then(|| {
            let names: Vec<_> = [
                Item::TrainingSalve,
                Item::BatFang,
                Item::BatWing,
                Item::RabbitHide,
                Item::BirdFeather,
                Item::Sleepshroom,
                Item::GhelsbaChestKey,
                Item::PalboroughChestKey,
                Item::GiddeusChestKey,
            ]
            .into_iter()
            .filter_map(|item| {
                let count: u16 = self
                    .loot
                    .slots()
                    .iter()
                    .filter(|s| s.item == Some(item))
                    .map(|s| s.count)
                    .sum::<u16>()
                    + u16::from(self.kazham.pending(item));
                (count > 0).then(|| format!("{} x{count}", item_label(item)))
            })
            .collect();
            format!(
                "Pending: {} | {}",
                names.join(", "),
                self.loot_collection_blocker().unwrap_or("U or Collect")
            )
        })
    }
    pub(super) fn items_modal(&self) -> ui::game::Modal {
        use ui::game::{ItemChoice, ItemConfirmation, Modal};
        let menu = self.items.unwrap();
        let selected = self.selected_item();
        let owned = selected.map_or(0, |i| self.inventory.count(i));
        let quantity = menu.quantity.min(owned);
        let offline = (!self.online()).then_some("Connection unavailable");
        let use_blocker = offline
            .or_else(|| {
                selected
                    .filter(|i| !self.starts_synthesis(*i))
                    .and_then(|i| self.item_use_blocker(i))
            })
            .or_else(|| selected.is_none().then_some("Bag is empty"));
        let discard_blocker = offline
            .or_else(|| selected.and_then(|i| self.item_discard_blocker(i, quantity, owned)))
            .or_else(|| selected.is_none().then_some("Bag is empty"));
        let mut details = selected.map_or_else(
            || vec!["No owned items".into()],
            |item| match item {
                Item::InstantWarp => vec![
                    "Returns you to the campaign home point.".into(),
                    "Activation:10s | Move to cancel | No HP/MP refill".into(),
                    "One scroll is consumed when you arrive.".into(),
                ],
                Item::GhelsbaChestKey | Item::PalboroughChestKey | Item::GiddeusChestKey => vec![
                    "Chest key | Unique carried/storage/pending copy".into(),
                    "Bring all three keys to Guddal in Port Jeuno for the Kazham pass.".into(),
                    "Use through the passage service; no direct item action.".into(),
                ],
                Item::BatWing | Item::BatFang => {
                    self.material_lines(item, "Material from a bat.", "No use action yet")
                }
                Item::BirdFeather => {
                    self.material_lines(item, "Material from a bird.", "Sell at Field Supplies")
                }
                Item::Sleepshroom => {
                    let mut lines = self.material_lines(
                        item,
                        "Material from a funguar.",
                        "Sell at Field Supplies",
                    );
                    if let Some(stack) = lines.last_mut() {
                        stack.push_str(" (offline inventory policy)");
                    }
                    lines
                }
                Item::RabbitHide => {
                    self.material_lines(item, "Material from a rabbit.", "Sell at Field Supplies")
                }
                Item::TrainingSalve => {
                    vec!["Recovery item".into(), "Restores up to 30 HP".into()]
                }
                _ if item.real_scroll().is_some() => {
                    let scroll = world_core::spellbook::Scroll::decode(item as u32).unwrap();
                    vec![
                        format!("Learns {}", scroll.spell().definition().label),
                        "Consumes one eligible scroll".into(),
                    ]
                }
                Item::TrailToken => vec![
                    "Authored quest item".into(),
                    "Protected from discard".into(),
                ],
                _ if world_core::loadout::definition(item).is_some() => {
                    let a = world_core::loadout::definition(item).unwrap();
                    vec![
                        format!(
                            "{} | Lv{}",
                            world_core::equipment_mods::describe(a.item)
                                .or_else(|| world_core::stat_gear::describe(a.item))
                                .unwrap_or_else(|| format!("DEF +{}", a.defense)),
                            a.level
                        ),
                        format!(
                            "Slot: {}",
                            world_core::loadout::Slot::decode(a.slots.trailing_zeros() as u8)
                                .unwrap()
                                .label()
                        ),
                        "Equip through Equipment or Use".into(),
                    ]
                }
                _ if world_core::equipment_mods::ranged_definition(item).is_some() => {
                    let g = world_core::equipment_mods::ranged_definition(item).unwrap();
                    vec![
                        format!("DMG {} | Delay {} | Lv{}", g.damage, g.delay, g.level),
                        "Equip through Equipment".into(),
                    ]
                }
                _ => world_core::equipment::definition(item).map_or_else(
                    || vec!["Authored training item".into()],
                    |d| {
                        vec![
                            format!("DMG {} | Delay {}", d.damage, d.client_delay),
                            format!("Required level {}", d.level),
                            "Discarded rewards are not reissued".into(),
                        ]
                    },
                ),
            },
        );
        if let Some(item) = selected {
            let pge = self.puppetmaster_gear_effects_help(item);
            if !pge.is_empty() {
                details = pge;
            }
        }
        // The temporary items (`world_core::temporary_items`): listed, used
        // with the chat's `/temp NAME`.
        if !self.temporary.is_empty() {
            let names: Vec<&str> = self
                .temporary
                .held()
                .iter()
                .map(|id| world_core::temporary_items::name(*id))
                .collect();
            details.push(format!(
                "Temporary: {} (T, /temp NAME uses)",
                names.join(", ")
            ));
        }
        Modal::Items {
            bag_capacity: self.inventory.capacity(),
            choices: self
                .item_choices()
                .into_iter()
                .map(|i| ItemChoice {
                    id: i as u32,
                    label: if i == Item::TrainingSalve {
                        "Salve".into()
                    } else {
                        i.label().into()
                    },
                    count: self.inventory.count(i),
                    equipped: self.inventory.equipped_count(i) > 0,
                })
                .collect(),
            selected: selected.map(|i| i as u32),
            label: selected.map_or("Empty bag", item_label).into(),
            details,
            quantity,
            owned,
            use_label: match selected.and_then(world_core::authority::item_use_command) {
                Some(Command::EquipWeapon(_) | Command::EquipSlot { .. }) => "Equip",
                Some(Command::LearnRealScroll(_) | Command::LearnScroll(_)) => "Learn",
                _ => "Use",
            }
            .into(),
            use_blocker: use_blocker.map(str::to_owned),
            discard_blocker: discard_blocker.map(str::to_owned),
            confirmation: menu.confirmation.map(|c| ItemConfirmation {
                item: c.item as u32,
                label: item_label(c.item).into(),
                count: c.count,
                expected: c.expected,
                blocker: offline
                    .or_else(|| self.item_discard_blocker(c.item, c.count, c.expected))
                    .map(str::to_owned),
                yes: menu.yes,
            }),
            pending: self.loot.pending() + self.kazham.pending_count(),
            pending_details: self.item_pending_details(),
            collect_enabled: self.online() && self.loot_collection_blocker().is_none(),
        }
    }
    pub(super) fn choose_item(&mut self, item: Item) {
        let top = self.items.map_or(0, |m| m.top);
        self.items = Some(Menu {
            selected: Some(item),
            quantity: 1,
            confirmation: None,
            yes: false,
            stage: Stage::Browse,
            top,
        });
        self.notice = None;
        self.item_focus_tick = self.clock.ticks();
    }
    pub(super) fn use_selected_item(&mut self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        if self.starts_synthesis(item) {
            self.inventory_open = false;
            self.items = None;
            self.open_synthesis_with(item);
            return;
        }
        let Some(command) = world_core::authority::item_use_command(item) else {
            self.set_notice(Some("No use action for this item".into()));
            return;
        };
        if let Some(reason) = self.item_use_blocker(item) {
            self.set_notice(Some(reason.into()));
            return;
        }
        let changed = self.command(command);
        self.set_notice(Some(if changed && command == Command::UseInstantWarp {
            "Reading Instant Warp:10 seconds. Move to cancel.".into()
        } else if changed {
            format!(
                "{}: {} completed. F5 saves.",
                item_label(item),
                match command {
                    Command::EquipWeapon(_) | Command::EquipSlot { .. } => "Equip",
                    Command::LearnRealScroll(_) | Command::LearnScroll(_) => "Learn",
                    _ => "Use",
                }
            )
        } else {
            "Item action rejected; try again.".into()
        }));
        if changed && command == Command::UseInstantWarp {
            self.inventory_open = false;
            self.items = None;
        }
    }
    fn begin_discard(&mut self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        let expected = self.inventory.count(item);
        let count = self.items.unwrap().quantity.min(expected);
        if let Some(reason) = self.item_discard_blocker(item, count, expected) {
            self.set_notice(Some(reason.into()));
            return;
        }
        let menu = self.items.as_mut().unwrap();
        menu.confirmation = Some(Confirmation {
            item,
            count,
            expected,
        });
        menu.yes = false;
        self.notice = None;
    }
    fn confirm_discard(&mut self) {
        let Some(c) = self.items.and_then(|m| m.confirmation) else {
            return;
        };
        if !self.items.unwrap().yes {
            self.items.as_mut().unwrap().confirmation = None;
            return;
        }
        if let Some(reason) = self.item_discard_blocker(c.item, c.count, c.expected) {
            self.set_notice(Some(reason.into()));
            return;
        }
        let changed = self.command(Command::DiscardItem {
            item: c.item,
            count: c.count,
            expected: c.expected,
        });
        self.items.as_mut().unwrap().confirmation = None;
        self.items.as_mut().unwrap().quantity = 1;
        self.set_notice(Some(if changed {
            // The original "You throw away ..." (system 180) when the log
            // shows the original wording.
            self.original_discard(item_label(c.item), u32::from(c.count))
                .unwrap_or_else(|| {
                    format!("Discarded {} x{}. F5 saves.", item_label(c.item), c.count)
                })
        } else {
            "Discard rejected; select the current stack again.".into()
        }));
    }
    pub(super) fn items_key(&mut self, key: KeyCode) -> KeyAction {
        if self.owned_items() {
            return self.owned_items_key(key);
        }
        if self.items.unwrap().confirmation.is_some() {
            match key {
                KeyCode::Escape | KeyCode::Delete => {
                    self.items.as_mut().unwrap().confirmation = None
                }
                KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown => {
                    let m = self.items.as_mut().unwrap();
                    m.yes = !m.yes;
                }
                KeyCode::Enter => self.confirm_discard(),
                KeyCode::KeyI => {
                    self.inventory_open = false;
                    self.items = None;
                }
                KeyCode::KeyP => self.toggle_pause(),
                _ => {}
            };
            return KeyAction::Handled;
        }
        match key {
            KeyCode::KeyI => {
                self.inventory_open = false;
                self.items = None;
            }
            KeyCode::Escape | KeyCode::KeyO => self.items = None,
            KeyCode::KeyP => self.toggle_pause(),
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::PageUp | KeyCode::PageDown => {
                let choices = self.item_choices();
                if !choices.is_empty() {
                    let at = choices
                        .iter()
                        .position(|i| Some(*i) == self.selected_item())
                        .unwrap_or(0);
                    let step = if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
                        8
                    } else {
                        1
                    };
                    let next = if matches!(key, KeyCode::ArrowUp | KeyCode::PageUp) {
                        at.saturating_sub(step)
                    } else {
                        (at + step).min(choices.len() - 1)
                    };
                    self.choose_item(choices[next]);
                }
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Home | KeyCode::End => {
                let max = self.selected_item().map_or(0, |i| self.inventory.count(i));
                let m = self.items.as_mut().unwrap();
                m.quantity = match key {
                    KeyCode::Home => 1.min(max),
                    KeyCode::End => max,
                    KeyCode::ArrowLeft => m.quantity.saturating_sub(1).max(1).min(max),
                    _ => m.quantity.saturating_add(1).min(max),
                };
                self.notice = None;
            }
            KeyCode::Enter => self.use_selected_item(),
            KeyCode::Delete => self.begin_discard(),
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
            }
            _ => {}
        };
        KeyAction::Handled
    }
    pub(super) fn items_hit(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        use ui::game::{Hit, Modal};
        let Modal::Items {
            selected,
            choices,
            use_blocker,
            discard_blocker,
            confirmation,
            collect_enabled,
            quantity,
            owned,
            ..
        } = shown
        else {
            return false;
        };
        if self.owned_items() {
            return self.owned_items_hit(hit, choices);
        }
        if let Some(c) = confirmation {
            return match hit {
                Hit::ItemCancelDiscard => {
                    self.items.as_mut().unwrap().confirmation = None;
                    true
                }
                Hit::ItemConfirmDiscard if c.blocker.is_none() => {
                    self.items.as_mut().unwrap().yes = true;
                    self.confirm_discard();
                    true
                }
                _ => false,
            };
        }
        let key = match hit {
            Hit::ChooseItem(id) if choices.iter().any(|i| i.id == id) => {
                self.choose_item(Item::decode(id).unwrap());
                return true;
            }
            Hit::ItemQuantity(true) if quantity < owned => KeyCode::ArrowRight,
            Hit::ItemQuantity(false) if *quantity > 1 => KeyCode::ArrowLeft,
            Hit::UseItem(id) if *selected == Some(id) && use_blocker.is_none() => KeyCode::Enter,
            Hit::DiscardItem(id) if *selected == Some(id) && discard_blocker.is_none() => {
                KeyCode::Delete
            }
            Hit::Collect if *collect_enabled => KeyCode::KeyU,
            Hit::ItemsWeapons => KeyCode::Escape,
            Hit::InventoryClose => KeyCode::KeyI,
            _ => return false,
        };
        self.items_key(key) == KeyAction::Handled
    }
}
