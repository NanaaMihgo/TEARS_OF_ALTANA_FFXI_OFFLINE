//! All sixteen equipment positions, with host-owned eligibility and ownership.
use super::*;
use world_core::{inventory::Item, loadout::Slot};
mod owned;
impl PlayState {
    fn gear_choices(&self) -> Vec<Option<Item>> {
        if self.gear_slot == Slot::Main {
            if self.companion_gear.is_none() {
                return self.equipment_choices();
            }
            // re875: the companion's own weapons, as `equipment_choices`.
            let bag = self.gear_bag();
            let mut out = vec![None];
            out.extend(
                world_core::equipment::all_weapons()
                    .filter(|w| bag.count(w.item) > 0)
                    .map(|w| Some(w.item)),
            );
            if bag.count(Item::TrainingBlade) > 0 {
                out.push(Some(Item::TrainingBlade));
            }
            return out;
        }
        let mut out = vec![None];
        out.extend(
            world_core::loadout::all_armor()
                .filter(|a| {
                    a.slots & (1 << self.gear_slot as u8) != 0 && self.gear_bag().count(a.item) > 0
                })
                .map(|a| Some(a.item)),
        );
        out.extend(
            world_core::ranged_gear::catalog()
                .into_iter()
                .flatten()
                .chain(world_core::equipment_mods::ranged_catalog().iter())
                .chain(world_core::kept_gear::ranged_catalog().iter())
                .filter(|g| g.kind.slot() == self.gear_slot && self.gear_bag().count(g.item) > 0)
                .map(|g| Some(g.item)),
        );
        if self.gear_slot == Slot::Range {
            out.extend(
                [Item::Animator, Item::TurboAnimator, Item::AnimatorPlusOne]
                    .into_iter()
                    .filter(|i| self.gear_bag().count(*i) > 0)
                    .map(Some),
            );
        }
        if self.gear_slot == Slot::Ammo {
            out.extend(
                world_core::puppetmaster_gear::supplies()
                    .iter()
                    .filter(|s| {
                        world_core::puppetmaster_gear::oil(s.item).is_some()
                            && self.gear_bag().count(s.item) > 0
                    })
                    .map(|s| Some(s.item)),
            );
            out.extend(
                world_core::dragoon_gear::supplies()
                    .iter()
                    .filter(|s| self.gear_bag().count(s.item) > 0)
                    .map(|s| Some(s.item)),
            );
            out.extend(
                world_core::beastmaster_gear::supplies()
                    .iter()
                    .filter(|s| self.gear_bag().count(s.item) > 0)
                    .map(|s| Some(s.item)),
            );
        }
        out
    }
    fn gear_selected(&self) -> Option<Item> {
        self.equipment_choice
            .filter(|i| self.gear_choices().contains(&Some(*i)))
    }
    pub(super) fn gear_modal(&self) -> ui::game::Modal {
        let selected = self.gear_selected();
        let unsupported = self.gear_slot != Slot::Main
            && !matches!(self.gear_slot, Slot::Range | Slot::Ammo)
            && !world_core::loadout::all_armor()
                .any(|a| a.slots & (1 << self.gear_slot as u8) != 0)
            && !world_core::ranged_gear::catalog()
                .into_iter()
                .flatten()
                .chain(world_core::equipment_mods::ranged_catalog().iter())
                .any(|g| g.kind.slot() == self.gear_slot);
        let status = if unsupported {
            "Equipment for this slot is not available yet"
        } else {
            self.gear_blocker(self.gear_slot, selected).unwrap_or(
                if self.gear_bag().equipped(self.gear_slot) == selected {
                    "Equipped"
                } else {
                    "Ready to equip"
                },
            )
        };
        let details = selected.map_or_else(
            || vec!["Empty slot".into()],
            |i| {
                let pge = self.puppetmaster_gear_effects_help(i);
                if !pge.is_empty() {
                    return pge;
                }
                if let Some(s) = world_core::dragoon_gear::supply(i) {
                    vec![
                        format!("Angon | Ammo | Main DRG{}", s.level),
                        format!(
                            "One per use | x{}/{}",
                            self.gear_bag().count(i),
                            world_core::inventory::stack_limit(i)
                        ),
                    ]
                } else if let Some(s) = world_core::beastmaster_gear::supply(i) {
                    vec![
                        format!("Pet supply | Ammo | Lv{}", s.level),
                        format!(
                            "{} | x{}/{}",
                            if s.jug {
                                "Call Beast jug"
                            } else {
                                "Reward food"
                            },
                            self.gear_bag().count(i),
                            world_core::inventory::stack_limit(i)
                        ),
                    ]
                } else if let Some(g) = world_core::ranged_gear::definition(i) {
                    let jobs = world_core::jobs::Job::ALL
                        .into_iter()
                        .filter(|j| g.jobs & (1 << *j as u8) != 0)
                        .map(|j| ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][j as usize - 1])
                        .collect::<Vec<_>>()
                        .join("/");
                    vec![
                        format!("DMG {} | Delay {} | Lv{}", g.damage, g.delay, g.level),
                        format!(
                            "{jobs} | {:?} | x{}/{}",
                            g.kind,
                            self.gear_bag().count(i),
                            world_core::inventory::stack_limit(i)
                        ),
                    ]
                } else if let Some(a) = world_core::loadout::definition(i) {
                    vec![
                        format!(
                            "{} | Lv{}",
                            world_core::equipment_mods::describe(a.item)
                                .or_else(|| world_core::stat_gear::describe(a.item))
                                .or_else(|| world_core::progression_armor::describe(a.item))
                                .unwrap_or_else(|| format!("DEF +{}", a.defense)),
                            a.level
                        ),
                        if world_core::dragoon_gear::armor_definition(i).is_some() {
                            "Jobs: DRG".into()
                        } else if world_core::beastmaster_gear::armor_definition(i).is_some() {
                            "Jobs: BST | Authored plain defense".into()
                        } else if let Some(kind) = world_core::shield_gear::kind(i) {
                            let jobs = world_core::jobs::Job::ALL
                                .into_iter()
                                .filter(|j| a.jobs & (1 << *j as u8) != 0)
                                .map(|j| ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][j as usize - 1])
                                .collect::<Vec<_>>()
                                .join("/");
                            format!("{jobs} | shield type{kind}")
                        } else if world_core::progression_armor::definition(i).is_some()
                            && a.modifiers != [0; 7]
                        {
                            let jobs = world_core::jobs::Job::ALL
                                .into_iter()
                                .filter(|j| a.jobs & (1 << *j as u8) != 0)
                                .map(|j| ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"][j as usize - 1])
                                .collect::<Vec<_>>()
                                .join("/");
                            format!("{jobs}; INT/CHR pending")
                        } else if a.modifiers != [0; 7] {
                            if self.party_battle.physical.enabled() {
                                "Melee active; INT/CHR pending".into()
                            } else if self.party_battle.attributes.enabled() {
                                "MND:Stoneskin VIT:Chakra; melee pending".into()
                            } else {
                                "Stats pending home adoption".into()
                            }
                        } else {
                            format!(
                                "Jobs: {}",
                                world_core::jobs::Job::ALL
                                    .into_iter()
                                    .filter(|j| a.jobs & (1 << *j as u8) != 0)
                                    .map(|j| ["WAR", "MNK", "WHM", "BLM", "RDM", "THF"]
                                        [j as usize - 1])
                                    .collect::<Vec<_>>()
                                    .join(" / ")
                            )
                        },
                    ]
                } else if let Some(w) = world_core::equipment::definition(i) {
                    vec![
                        format!("DMG {} | Delay {}", w.damage, w.client_delay),
                        format!("Required level {}", w.level),
                    ]
                } else {
                    vec!["Training weapon".into()]
                }
            },
        );
        if self.equipment_help_open() {
            return ui::game::Modal::EquipmentHelp {
                title: selected.map_or_else(|| "Empty slot".into(), |item| item.label().into()),
                details,
            };
        }
        ui::game::Modal::Equipment {
            slots: Slot::ALL
                .into_iter()
                .map(|s| ui::game::GearSlotChoice {
                    id: s as u8,
                    label: s.label().into(),
                    item: self.gear_bag().equipped(s).map_or_else(
                        || "Empty".into(),
                        |i| {
                            if s == Slot::Ammo {
                                format!("{} x{}", i.label(), self.gear_bag().count(i))
                            } else {
                                i.label().into()
                            }
                        },
                    ),
                })
                .collect(),
            slot: self.gear_slot as u8,
            choices: self
                .gear_choices()
                .into_iter()
                .map(|i| ui::game::WeaponChoice {
                    id: i.map(|i| i as u32),
                    label: i.map_or_else(
                        || "Empty".into(),
                        |item| {
                            if world_core::ranged_gear::definition(item).is_some()
                                || world_core::beastmaster_gear::supply(item).is_some()
                                || world_core::dragoon_gear::supply(item).is_some()
                            {
                                format!("{} x{}", item.label(), self.gear_bag().count(item))
                            } else {
                                item.label().into()
                            }
                        },
                    ),
                    equipped: self.gear_bag().equipped(self.gear_slot) == i,
                })
                .collect(),
            selected: selected.map(|i| i as u32),
            details,
            defense: if self.companion_gear.is_some() {
                self.gear_bag().loadout.defense()
            } else {
                (i32::from(self.gear_bag().loadout.defense())
                    + i32::from(
                        world_core::puppetmaster_gear_effects::master(
                            self.puppetmaster_gear_effects,
                            self.career,
                            self.inventory,
                        )
                        .defense_delta,
                    ))
                .clamp(0, 65535) as u16
            },
            status: status.into(),
            equip_enabled: self.online()
                && self.gear_blocker(self.gear_slot, selected).is_none()
                && self.gear_bag().equipped(self.gear_slot) != selected,
            owner: self.gear_owner(),
        }
    }
    pub fn equipment_help_open(&self) -> bool {
        self.inventory_open
            && self.pause_menu.is_none()
            && self.items.is_none()
            && self.storage_menu.is_none()
            && (self.gear_bag().loadout.enabled() || self.companion_gear.is_some())
            && self.gear_help_open
    }
    fn select_gear_slot(&mut self, slot: Slot) {
        self.gear_help_open = false;
        self.gear_slot = slot;
        self.equipment_choice = self.gear_bag().equipped(slot);
        self.notice = None;
    }
    pub(super) fn gear_key(&mut self, key: KeyCode) -> KeyAction {
        if self.equipment_help_open() {
            match key {
                KeyCode::Escape | KeyCode::KeyH => self.gear_help_open = false,
                KeyCode::KeyI => self.close_gear(),
                KeyCode::KeyP => self.toggle_pause(),
                _ => {}
            }
            return KeyAction::Handled;
        }
        if self.owned_items() {
            return self.owned_gear_key(key);
        }
        match key {
            KeyCode::KeyH => self.gear_help_open = true,
            KeyCode::KeyI | KeyCode::Escape => self.close_gear(),
            // re875: a companion's screen has no item list or storage.
            KeyCode::KeyO | KeyCode::KeyZ if self.companion_gear.is_some() => {}
            KeyCode::KeyO => self.open_items(),
            KeyCode::KeyZ => self.open_storage(),
            KeyCode::KeyP => self.toggle_pause(),
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let at = self.gear_slot as usize;
                self.select_gear_slot(
                    Slot::ALL[if key == KeyCode::ArrowLeft {
                        at.saturating_sub(1)
                    } else {
                        (at + 1).min(15)
                    }],
                );
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::PageUp | KeyCode::PageDown => {
                let choices = self.gear_choices();
                let at = choices
                    .iter()
                    .position(|i| *i == self.gear_selected())
                    .unwrap_or(0);
                let step = if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
                    5
                } else {
                    1
                };
                let at = if matches!(key, KeyCode::ArrowUp | KeyCode::PageUp) {
                    at.saturating_sub(step)
                } else {
                    (at + step).min(choices.len() - 1)
                };
                self.equipment_choice = choices[at];
                self.notice = None;
            }
            KeyCode::Enter => {
                let item = self.gear_selected();
                if let Some(reason) = self.gear_blocker(self.gear_slot, item) {
                    self.set_notice(Some(reason.into()));
                } else {
                    let changed = self.gear_equip(self.gear_slot, item);
                    self.set_notice(Some(self.gear_changed_notice(changed)));
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn gear_hit(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        use ui::game::{Hit, Modal};
        if matches!(shown, Modal::EquipmentHelp { .. }) {
            if !self.equipment_help_open() || shown != &self.gear_modal() {
                return false;
            }
            return match hit {
                Hit::EquipmentHelpClose => {
                    self.gear_help_open = false;
                    true
                }
                _ => false,
            };
        }
        let Modal::Equipment {
            choices,
            selected,
            equip_enabled,
            ..
        } = shown
        else {
            return false;
        };
        if self.owned_items() {
            return self.owned_gear_hit(hit);
        }
        match hit {
            Hit::EquipmentHelp if self.inventory_open && shown == &self.gear_modal() => {
                self.gear_help_open = true;
                true
            }
            Hit::GearSlot(id) => {
                if let Ok(slot) = Slot::decode(id) {
                    self.select_gear_slot(slot);
                    true
                } else {
                    false
                }
            }
            Hit::ChooseWeapon(id) if choices.iter().any(|i| i.id == id) => {
                self.equipment_choice = id.and_then(|id| Item::decode(id).ok());
                self.notice = None;
                true
            }
            Hit::Equip(id) if id == *selected && *equip_enabled => {
                self.gear_key(KeyCode::Enter);
                true
            }
            Hit::InventoryItems if self.companion_gear.is_none() => {
                self.open_items();
                true
            }
            Hit::InventoryStorage if self.companion_gear.is_none() => {
                self.open_storage();
                true
            }
            Hit::InventoryClose => {
                self.close_gear();
                true
            }
            _ => false,
        }
    }
}
