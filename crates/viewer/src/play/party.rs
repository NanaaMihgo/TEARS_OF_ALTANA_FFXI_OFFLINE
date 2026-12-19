//! Party selection and live orders, projected from the host-owned roster.
use super::*;
/// Authored cleanse readiness line for the N party panel, in selection order.
/// A zero cooldown means ready; anything else is remaining seconds at 60 Hz.
fn cleanse_line(recasts: [u16; 3]) -> String {
    let readiness = |ticks: u16| {
        if ticks == 0 {
            "ready".to_string()
        } else {
            format!("{:.1}s", f32::from(ticks) / 60.)
        }
    };
    format!(
        "Cleanse: Esuna {} | Erase {} | Sacrifice {}",
        readiness(recasts[0]),
        readiness(recasts[1]),
        readiness(recasts[2])
    )
}

impl PlayState {
    pub(super) fn party_modal(&self, selected: u8) -> ui::game::Modal {
        use world_core::{party::Member, party_battle};
        let member = Member::decode(selected).unwrap();
        let party = self.career.party();
        let medicine_item = self.selected_medicine();
        let rows = Member::ALL
            .into_iter()
            .map(|m| {
                let a = self.party_battle.actor(m);
                let cap = if self.party_battle.used() {
                    self.party_battle.member_caps(m)
                } else {
                    world_core::resources::Caps {
                        hp: 0,
                        mp: if m == Member::SanDoriaHealer {
                            world_core::party::HEALER_MP_CAP
                        } else {
                            0
                        },
                    }
                };
                let casting = world_core::spellbook::Spell::decode(a.spell)
                    .ok()
                    .filter(|_| party.is_active(m) && a.cast != u16::MAX)
                    .map(|s| format!("Casting {}", s.definition().label));
                // re875: alter egos say what they are (a Trust's equipment is
                // its own; a character companion's is in its own save).
                let seat = self.trust.seat(m);
                let kind = match seat.kind {
                    world_core::trust::Kind::Trust(_) => " Trust".to_string(),
                    world_core::trust::Kind::AlterEgo => String::new(),
                    world_core::trust::Kind::None => String::new(),
                };
                let companion = format!("Lv{} Companion", seat.level);
                ui::game::PartyRow {
                    id: m as u8,
                    label: format!(
                        "{} ({}){kind}",
                        party_battle::label(m),
                        self.party_battle.seat_job(m).label()
                    ),
                    status: if self.medicine.busy(m as u8) {
                        format!("Using {}", self.medicine.current_item(m as u8).label())
                    } else {
                        casting.unwrap_or_else(|| {
                            if party.is_active(m) || seat.kind == world_core::trust::Kind::AlterEgo
                            {
                                if self.party_battle.used() && a.hp == 0 {
                                    "Down"
                                } else if let Some(status) = self.afflictions.label(m as u8) {
                                    status
                                } else if self.party_battle.weakness_ticks(m) > 0 {
                                    "Weak"
                                } else if self.friendly_asleep(m as u8) {
                                    "Asleep"
                                } else if self.pet_effects.slow_remaining(m as u8) > 0 {
                                    "Slow"
                                } else if seat.kind == world_core::trust::Kind::AlterEgo {
                                    companion.as_str()
                                } else {
                                    "Active"
                                }
                            } else if party.is_recruited(m) {
                                "Available"
                            } else {
                                "Locked"
                            }
                            .into()
                        })
                    },
                    hp: a.hp,
                    hp_max: cap.hp,
                    mp: if self.party_battle.used() {
                        a.mp
                    } else if m == Member::SanDoriaHealer {
                        self.career.healer_companion_mp()
                    } else {
                        0
                    },
                    mp_max: cap.mp,
                }
            })
            .collect();
        let active = party.is_active(member);
        // The party panel has no spare row, so the selected member's cleanse
        // readiness replaces the generic subtitle while the pack is adopted.
        let cleanse = (self.party_battle.status_cleanse_enabled() && active).then(|| {
            cleanse_line([
                self.party_battle
                    .cleanse_recast(member, world_core::spellbook::Spell::Esuna),
                self.party_battle
                    .cleanse_recast(member, world_core::spellbook::Spell::Erase),
                self.party_battle
                    .cleanse_recast(member, world_core::spellbook::Spell::Sacrifice),
            ])
        });
        ui::game::Modal::Party {
            selected,
            rows,
            order: self.party_battle.order() as u8,
            order_enabled: self.party_battle.used()
                && !self.paused
                && self.health.hp > 0
                && !self.conversation.is_open(),
            toggle_label: if active { "Dismiss" } else { "Invite" }.into(),
            toggle_blocker: if !active && party.is_empty() && self.trust.called() == 0 {
                // Nobody to invite yet: say where to learn how.
                Some("Nobody to invite yet. How to get members: Esc, Tutorial")
            } else if active {
                self.companion_dismiss_blocker(member)
            } else {
                self.companion_invite_blocker(member)
            }
            .map(str::to_owned),
            recruit_blocker: self.party_recruit_blocker().map(str::to_owned),
            medicine: self.medicine.enabled().then(|| ui::game::MedicineSupply {
                label: medicine_item.label().into(),
                cycle_enabled: self.remedies_available,
                held: self.medicine.stock_item(member, medicine_item),
                carried: self.inventory.count(medicine_item),
                give_blocker: self
                    .medicine_transfer_item_blocker(member, medicine_item, 1, true)
                    .map(str::to_owned),
                take_blocker: self
                    .medicine_transfer_item_blocker(member, medicine_item, 1, false)
                    .map(str::to_owned),
            }),
            cleanse,
            equipment: self.party_equipment(member),
        }
    }
    fn selected_medicine(&self) -> world_core::inventory::Item {
        if self.remedies_available {
            world_core::medicine::ALL_ITEMS
                [self.party_medicine % world_core::medicine::ALL_ITEMS.len()]
        } else {
            world_core::inventory::Item::EchoDrops
        }
    }
    pub(super) fn party_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(selected) = self.party_choice else {
            return KeyAction::Ignored;
        };
        match key {
            KeyCode::KeyN | KeyCode::Escape => self.party_choice = None,
            KeyCode::ArrowUp => {
                self.party_choice = Some(if selected == 1 { 6 } else { selected - 1 })
            }
            KeyCode::ArrowDown => {
                self.party_choice = Some(if selected == 6 { 1 } else { selected + 1 })
            }
            KeyCode::Enter => {
                let m = world_core::party::Member::decode(selected).unwrap();
                let active = self.career.party().is_active(m);
                let command = if active {
                    Command::DismissCompanion(m)
                } else {
                    Command::InviteCompanion(m)
                };
                if !self.command(command) {
                    self.set_notice(Some(
                        if active {
                            self.companion_dismiss_blocker(m)
                        } else {
                            self.companion_invite_blocker(m)
                        }
                        .unwrap_or("Party action unavailable")
                        .into(),
                    ));
                }
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight if self.remedies_available => {
                let count = world_core::medicine::ALL_ITEMS.len();
                self.party_medicine = (self.party_medicine
                    + if key == KeyCode::ArrowRight {
                        1
                    } else {
                        count - 1
                    })
                    % count;
            }
            KeyCode::KeyG | KeyCode::KeyV => {
                let m = world_core::party::Member::decode(selected).unwrap();
                let deposit = key == KeyCode::KeyG;
                let item = self.selected_medicine();
                let command = if item == world_core::inventory::Item::EchoDrops {
                    Command::TransferEchoDrops {
                        member: m,
                        count: 1,
                        deposit,
                    }
                } else {
                    Command::TransferMedicine {
                        member: m,
                        item,
                        count: 1,
                        deposit,
                    }
                };
                if !self.command(command) {
                    self.set_notice(Some(
                        self.medicine_transfer_item_blocker(m, item, 1, deposit)
                            .unwrap_or("Medicine transfer unavailable")
                            .into(),
                    ));
                }
            }
            // re875: the selected character companion's equipment (E, or the
            // pad's X, which stands for Backspace in a window).
            KeyCode::KeyE | KeyCode::Backspace => {
                let m = world_core::party::Member::decode(selected).unwrap();
                match self.open_companion_gear(m) {
                    Ok(()) => self.ui_sound(asset_cache::ui_sounds::UiSound::Confirm),
                    Err(reason) => {
                        self.set_notice(Some(reason.into()));
                        self.ui_sound(asset_cache::ui_sounds::UiSound::Error);
                    }
                }
            }
            KeyCode::KeyR => {
                if !self.command(Command::RecruitParty) {
                    self.set_notice(Some(
                        self.party_recruit_blocker()
                            .unwrap_or("Party recruitment unavailable")
                            .into(),
                    ));
                }
            }
            KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 => {
                let i = match key {
                    KeyCode::Digit1 => 1,
                    KeyCode::Digit2 => 2,
                    KeyCode::Digit3 => 3,
                    _ => 4,
                };
                self.command(Command::PartyOrder(
                    world_core::party_battle::Order::decode(i).unwrap(),
                ));
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn party_hit(&mut self, selected: u8, hit: ui::game::Hit) -> bool {
        use ui::game::Hit;
        if self.party_choice != Some(selected) {
            return false;
        }
        let key = match hit {
            Hit::PartyClose => KeyCode::Escape,
            Hit::PartyChoose(id) if (1..=6).contains(&id) => {
                self.party_choice = Some(id);
                return true;
            }
            Hit::PartyToggle => KeyCode::Enter,
            Hit::PartyRecruit => KeyCode::KeyR,
            Hit::PartyEquipment => KeyCode::KeyE,
            Hit::PartyMedicineSelect(true) => KeyCode::ArrowRight,
            Hit::PartyMedicineSelect(false) => KeyCode::ArrowLeft,
            Hit::PartyMedicine(true) => KeyCode::KeyG,
            Hit::PartyMedicine(false) => KeyCode::KeyV,
            Hit::PartyOrder(id) if (1..=4).contains(&id) => {
                return self.command(Command::PartyOrder(
                    world_core::party_battle::Order::decode(id).unwrap(),
                ))
            }
            _ => return false,
        };
        self.party_key(key) == KeyAction::Handled
    }
}

#[cfg(test)]
mod tests {
    use super::cleanse_line;
    #[test]
    fn cleanse_line_reports_ready_and_remaining_seconds() {
        assert_eq!(
            cleanse_line([0, 0, 0]),
            "Cleanse: Esuna ready | Erase ready | Sacrifice ready"
        );
        assert_eq!(
            cleanse_line([1800, 900, 1740]),
            "Cleanse: Esuna 30.0s | Erase 15.0s | Sacrifice 29.0s"
        );
        // Mixed readiness keeps each spell's own slot.
        assert_eq!(
            cleanse_line([0, 60, 0]),
            "Cleanse: Esuna ready | Erase 1.0s | Sacrifice ready"
        );
    }
}
