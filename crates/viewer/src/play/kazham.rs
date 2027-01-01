//! Normal paid passage controls, projected from host-owned pass and voyage state.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::kazham::{Pass, Phase, KEYS, PURCHASE};
impl PlayState {
    fn passage_choices(&self) -> Vec<ServiceChoice> {
        let choice = |id, label: &str, blocker: Option<&str>| ServiceChoice {
            item: None,
            id,
            label: label.into(),
            blocker: blocker.map(str::to_owned),
        };
        if self.kazham.busy() {
            return vec![
                choice(
                    4,
                    "X Cancel voyage | no fare charged",
                    (!self.online()).then_some("Connection unavailable"),
                ),
                choice(
                    5,
                    if self.paused {
                        "Space Resume voyage"
                    } else {
                        "Space Pause voyage"
                    },
                    None,
                ),
            ];
        }
        let blocked = self.kazham_service_blocker(false);
        if self.kazham.has_pass() {
            return vec![choice(
                3,
                "B Reserve airship | 200 gil at arrival",
                self.kazham_service_blocker(true),
            )];
        }
        if !self.kazham.accepted() {
            return vec![choice(0, "S Accept Kazham pass request", blocked)];
        }
        if self.kazham_confirmation {
            return vec![
                choice(
                    7,
                    "Y Buy permanent pass | 148,000 gil",
                    blocked
                        .or_else(|| (self.wallet.gil() < PURCHASE).then_some("Insufficient gil")),
                ),
                choice(8, "N Keep my gil | return to passage choices", None),
            ];
        }
        vec![
            choice(
                1,
                "G Trade all three carried chest keys",
                blocked.or_else(|| {
                    KEYS.into_iter()
                        .any(|k| self.inventory.count(k) != 1)
                        .then_some("Carry Ghelsba, Palborough and Giddeus Chest Keys")
                }),
            ),
            choice(
                2,
                "P Purchase pass | review 148,000-gil price",
                blocked.or_else(|| {
                    (self.wallet.gil() < PURCHASE)
                        .then_some("Insufficient gil; the three-key route is also available")
                }),
            ),
        ]
    }
    pub(super) fn kazham_modal(&self) -> Option<Modal> {
        if !self.kazham.busy() && self.kazham_dialogue().is_none() {
            return None;
        }
        let busy = self.kazham.busy();
        let title = if busy {
            "Airship passage"
        } else if self.kazham_confirmation {
            "Confirm Kazham pass purchase"
        } else {
            "Kazham passage service"
        };
        let mut status = if busy {
            let seconds = self.kazham.remaining().div_ceil(60);
            let phase = match self.kazham.phase() {
                Phase::Waiting => "Departure in",
                Phase::Flying => "Arrival in",
                Phase::Ready => "Preparing arrival",
                Phase::Idle => "Idle",
            };
            vec![format!("{} | {} {:02}:{:02}{}", self.kazham.route().map_or("Airship",|r|if r==world_core::kazham::Route::ToKazham {"Port Jeuno to Kazham"} else {"Kazham to Port Jeuno"}), phase,seconds/60,seconds%60,if self.paused {" | Paused"} else {""}),
                "200 gil is reserved until arrival. The saved wait and flight use normal game time; pause freezes both.".into(),
                "Offline adaptation: wait at the dock, then load the arrival. Cancelling keeps your fare. Esc opens the save/pause menu.".into()]
        } else if self.kazham_confirmation {
            vec![format!("Spend 148,000 gil to buy the permanent airship pass for Kazham? Carried gil: {}.",self.wallet.gil()),
                "The three-key quest route remains available if you keep your gil. This pass is separate from the rank 5 city airship pass.".into(),
                "The pass price does not include the 200 gil fare for each future journey. Press Y to buy or N to return.".into()]
        } else if self.kazham.pass() != Pass::None {
            vec![format!("Permanent Kazham pass recorded | {} gil carried",self.wallet.gil()),
                "The fare is 200 gil each way. Reserve a voyage to wait for the next departure, then take a two-hour Vana'diel flight.".into(),
                "Normal game time, saved countdown, no offline fast-forward. The dock queue and loading transition are offline adaptations.".into()]
        } else {
            vec![format!("Airship pass for Kazham | {} gil carried",self.wallet.gil()),
                format!("Carried keys: Ghelsba {} / Palborough {} / Giddeus {}. Bring all three to Guddal, or choose the 148,000 gil purchase.",self.inventory.count(KEYS[0]),self.inventory.count(KEYS[1]),self.inventory.count(KEYS[2])),
                "Key drops: Fort Ghelsba / Orcish Fighter; Palborough / Copper Quadav; Giddeus / Yagudo Votary. 25% offline chance; collect overflow in Items.".into()]
        };
        if let Some(notice) = &self.notice {
            status[2] = notice.clone();
        }
        Some(Modal::Passage {
            title: title.into(),
            status,
            choices: self.passage_choices(),
            close: if busy {
                "Esc Save / pause menu"
            } else {
                "Esc Close passage service"
            }
            .into(),
        })
    }
    fn passage_action(&mut self, id: u8) -> bool {
        if !self
            .passage_choices()
            .iter()
            .any(|c| c.id == id && c.blocker.is_none())
        {
            return false;
        }
        let command = match id {
            0 => Command::AcceptKazhamPass,
            1 => Command::TradeKazhamKeys,
            2 => {
                self.kazham_confirmation = true;
                self.notice = None;
                return true;
            }
            3 => Command::BoardKazhamAirship,
            4 => Command::CancelKazhamVoyage,
            5 => Command::TogglePause,
            7 => Command::PurchaseKazhamPass,
            8 => {
                self.kazham_confirmation = false;
                self.notice = None;
                return true;
            }
            _ => return false,
        };
        let changed = self.command(command);
        if changed {
            self.kazham_confirmation = false;
            self.set_notice(Some(
                match id {
                    0 => "Request accepted. Bring the three keys or review the purchase option.",
                    1 => "Three keys traded. Your permanent Kazham pass is recorded.",
                    3 => "Voyage reserved. The fare is paid only with a committed arrival.",
                    4 => "Voyage cancelled. No fare was charged.",
                    5 => {
                        if self.paused {
                            "Voyage paused. Save through the Esc menu to resume later."
                        } else {
                            "Voyage resumed."
                        }
                    }
                    7 => "148,000 gil paid. Your permanent Kazham pass is recorded.",
                    _ => "Passage updated.",
                }
                .into(),
            ));
        } else {
            self.set_notice(Some(
                "Passage action unavailable; stop moving and review the prerequisites.".into(),
            ));
        }
        changed
    }
    pub(super) fn kazham_key(&mut self, key: KeyCode) -> KeyAction {
        if key == KeyCode::Escape {
            if self.kazham.busy() {
                self.open_pause_menu();
            } else if self.kazham_confirmation {
                self.kazham_confirmation = false;
            } else {
                self.close_dialogue();
            }
            self.notice = None;
            return KeyAction::Handled;
        }
        let id = match key {
            KeyCode::KeyS => 0,
            KeyCode::KeyG => 1,
            KeyCode::KeyP => 2,
            KeyCode::KeyB => 3,
            KeyCode::KeyX => 4,
            KeyCode::Space => 5,
            KeyCode::KeyY => 7,
            KeyCode::KeyN => 8,
            _ => return KeyAction::Handled,
        };
        self.passage_action(id);
        KeyAction::Handled
    }
    pub(super) fn kazham_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id) if matches!(shown,Modal::Passage{choices,..} if choices.iter().any(|c|c.id==id&&c.blocker.is_none())) => {
                self.passage_action(id)
            }
            Hit::PassageClose => self.kazham_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kazham_passage_ui_requires_review_and_explicit_purchase_then_offers_paid_voyage() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: world_core::kazham::Route::ToKazham.source_scene(),
                    area_ordinal: 246,
                    entity_slot: 6966,
                    entity_source: 0x13f329e4a26de670,
                    area_source: 91,
                },
                vec![Actor {
                    id: world_core::kazham::GUDDAL,
                    source_row: 120,
                    name: "Guddal".into(),
                    home: Vec3::X * 2.,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let world = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let mut a = Authority::new_area(world, Vec2::ZERO, area.binding().scene, area)
            .unwrap()
            .with_kazham_content(true)
            .unwrap();
        let mut cp = a.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = 0;
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.kazham.adopt(cp.career, true)
        }
        .unwrap();
        let mut money = cp.wallet.prepare().encode();
        money[16..20].copy_from_slice(&(PURCHASE + 200).to_le_bytes());
        cp.wallet = world_core::currency::Wallet::decode(&money).unwrap();
        a.restore(cp.clone()).unwrap();
        let mut p = PlayState::from_client(Client::diagnostic(a).unwrap(), None);
        p.debug_tools = false;
        assert!(p.command(Command::Interact));
        let initial = p.game_modal().unwrap();
        assert!(matches!(initial, Modal::Passage { .. }));
        assert!(p.modal_input_with_storage(&initial, Hit::PassageAction(0), None));
        let choices = p.game_modal().unwrap();
        assert!(!p.modal_input_with_storage(&choices, Hit::PassageAction(7), None));
        assert!(p.modal_input_with_storage(&choices, Hit::PassageAction(2), None));
        let confirmation = p.game_modal().unwrap();
        assert_eq!(p.wallet.gil(), PURCHASE + 200);
        assert_eq!(p.kazham.pass(), Pass::None);
        assert!(p.modal_input_with_storage(&confirmation, Hit::PassageAction(8), None));
        assert!(!p.modal_input_with_storage(&confirmation, Hit::PassageAction(7), None)); // stale painted confirmation
        assert_eq!(p.wallet.gil(), PURCHASE + 200);
        p.key(KeyCode::KeyP, false);
        p.key(KeyCode::KeyY, false);
        assert!(p.kazham.has_pass());
        assert_eq!(p.wallet.gil(), 200);
        let paid = p.game_modal().unwrap();
        assert!(!p.modal_input_with_storage(&paid, Hit::PassageAction(7), None));
        assert!(p.modal_input_with_storage(&paid, Hit::PassageAction(3), None));
        assert!(p.kazham.busy());
        assert_eq!(p.wallet.gil(), 200);
        // Space is the voyage's own here, not the chat line's.
        assert!(p.space_confirms());
        p.key(KeyCode::Space, false);
        assert!(p.paused);
        p.key(KeyCode::Space, false);
        assert!(!p.paused);
        p.key(KeyCode::KeyX, false);
        assert!(!p.kazham.busy());
        assert_eq!(p.wallet.gil(), 200);
        assert!(world_core::authority::journal::quests(&p)
            .iter()
            .flat_map(|g| &g.entries)
            .any(|e| e.title == "Airship pass for Kazham"
                && e.body.contains("permanent pass earned")));
    }
}
