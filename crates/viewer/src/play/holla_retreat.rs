//! Ordinary Game Menu route to the host's explicit Holla withdrawal policy.
use super::*;
impl PlayState {
    pub(super) fn holla_retreat_offer(&self) -> Option<ui::game::HollaRetreatChoice> {
        let area = self.area.as_ref()?;
        if !self.online()
            || area.binding().scene != world_core::landscapes::SPIRE_OF_HOLLA_SCENE
            || self.cop_battlefields.active_index() != Some(0)
        {
            return None;
        }
        Some(ui::game::HollaRetreatChoice {
            epoch: self.authority.snapshot().presentation_epoch,
            blocker: self.holla_retreat_blocker().map(str::to_owned),
        })
    }
    pub(super) fn holla_retreat_key(&mut self, key: KeyCode) -> KeyAction {
        if self.pending_service().is_some() {
            return KeyAction::Handled;
        }
        if key == KeyCode::Escape {
            if let Some(menu) = self.pause_menu.as_mut() {
                menu.confirm_retreat = None;
            }
        } else if matches!(
            key,
            KeyCode::ArrowLeft | KeyCode::ArrowUp | KeyCode::ArrowRight | KeyCode::ArrowDown
        ) {
            if let Some(menu) = self.pause_menu.as_mut() {
                menu.retreat_yes = matches!(key, KeyCode::ArrowRight | KeyCode::ArrowDown);
            }
        } else if key == KeyCode::Enter {
            let Some(menu) = self.pause_menu.as_ref() else {
                return KeyAction::Handled;
            };
            let Some(epoch) = menu.confirm_retreat else {
                return KeyAction::Handled;
            };
            if !menu.retreat_yes {
                self.pause_menu.as_mut().unwrap().confirm_retreat = None;
                return KeyAction::Handled;
            }
            let resume = menu.resume;
            if self
                .holla_retreat_offer()
                .is_none_or(|o| o.epoch != epoch || o.blocker.is_some())
            {
                self.set_notice(Some("Holla withdrawal is no longer available.".into()));
            } else if self.command(Command::RequestHollaRetreat { epoch, resume }) {
                // Host owns the pause choice until successful durable arrival;
                // do not unpause or clear the active ledger in the viewer.
                // Retain the paused confirmation while loading. Failure or
                // cancellation can retry/return to Resume without losing the
                // original pause choice. Successful world replacement clears it.
                self.set_notice(Some("Withdrawing from Holla…".into()));
            } else {
                self.set_notice(Some(
                    "Withdrawal refused; the current attempt is unchanged.".into(),
                ));
            }
        }
        KeyAction::Handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        battlefield::Ledger,
        mission_line::Promathia,
        promathia_zones as pz,
    };
    fn fixture() -> (PlayState, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "ffxi-holla-menu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let z = pz::SPIRE_OF_HOLLA;
        let foe = pz::HOLLA_SPIRE_FOES[0];
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                vec![Actor {
                    id: foe.id,
                    source_row: foe.row,
                    name: foe.name.into(),
                    home: Vec3::new(0., -1.2, 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
                Vec3::new(0., -1.2, 5.),
            )
            .unwrap(),
        );
        let make = || {
            Authority::new_area(
                CollisionWorld::new([
                    [[-60., -1.2, -60.], [60., -1.2, 60.], [60., -1.2, -60.]],
                    [[-60., -1.2, -60.], [-60., -1.2, 60.], [60., -1.2, 60.]],
                ]),
                Vec2::new(0., 5.),
                z.scene,
                area.clone(),
            )
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
            .with_cop_spires(true)
            .unwrap()
        };
        let rows = [
            pz::ArenaPassage::HollaToSpire,
            pz::ArenaPassage::SpireToHolla,
            pz::ArenaPassage::HollaSpireToLufaise,
        ]
        .map(|p| p.row())
        .join("\n");
        let graph = Arc::new(
            world_host::connections::Graph::parse(
                format!("FFXI_CONNECTIONS_V1\n{rows}\n").as_bytes(),
            )
            .unwrap(),
        );
        let store = crate::save::SaveStore::new(&root, z.scene);
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        let mut host =
            world_host::Host::with_connections(make(), entry.gate(), store.clone(), graph.clone());
        entry
            .enter_with_starting_job(
                "RetreatMenuFixture".into(),
                world_host::identity::Appearance::Default,
                Some(world_core::jobs::Job::Warrior),
            )
            .unwrap();
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))
            .unwrap();
        // Controlled progress fixture only. No earning claim is made here.
        let mut cp = host.checkpoint();
        let (mut progress, mut keys) = (cp.cop, cp.key_items);
        while progress.completed() < 2 {
            assert!(progress
                .complete(&mut keys, &Ledger::<Promathia>::default())
                .unwrap());
        }
        cp.cop = progress;
        cp.key_items = keys;
        assert!(cp.cop_battlefields.enter(0));
        host.restore(cp).unwrap();
        host.save(
            &store,
            crate::save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )
        .unwrap();
        drop(host);
        drop(entry);
        let mut client =
            Client::shared_with_connections(make(), root.clone(), store.clone(), graph, false)
                .unwrap();
        client.continue_saved().unwrap();
        (PlayState::from_client(client, Some(store)), root)
    }
    #[test]
    fn holla_retreat_ordinary_menu_cancel_pointer_stale_and_pending_are_safe() {
        use ui::game::{Hit, Modal};
        let (mut play, root) = fixture();
        let before = play.snapshot(pz::SPIRE_OF_HOLLA.scene);
        play.key(KeyCode::Escape, false);
        let menu = play.game_modal().unwrap();
        assert!(
            matches!(&menu,Modal::Pause{retreat:Some(o),..} if o.epoch!=0&&o.blocker.is_none())
        );
        assert!(play.modal_input(&menu, Hit::PauseChoice(4)));
        let confirm = play.game_modal().unwrap();
        assert!(matches!(&confirm, Modal::HollaRetreat { yes: false, .. }));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s == "Withdraw from Holla?"));
        play.key(KeyCode::Enter, false);
        assert!(
            matches!(play.game_modal(), Some(Modal::Pause { .. })),
            "Enter defaults to Cancel"
        );
        assert_eq!(play.snapshot(pz::SPIRE_OF_HOLLA.scene), before);
        let menu = play.game_modal().unwrap();
        assert!(play.modal_input(&menu, Hit::PauseChoice(4)));
        let confirm = play.game_modal().unwrap();
        assert!(play.modal_input(&confirm, Hit::HollaRetreatCancel));
        let menu = play.game_modal().unwrap();
        assert!(play.modal_input(&menu, Hit::PauseChoice(4)));
        let confirm = play.game_modal().unwrap();
        let mut stale = confirm.clone();
        if let Modal::HollaRetreat { offer, .. } = &mut stale {
            offer.epoch += 1;
        }
        assert!(!play.modal_input(&stale, Hit::HollaRetreatConfirm));
        assert!(play.modal_input(&confirm, Hit::HollaRetreatConfirm));
        assert_eq!(play.pending_service(), Some(pz::PROMYVIONS[0].scene));
        assert_eq!(
            play.snapshot(pz::SPIRE_OF_HOLLA.scene),
            before,
            "pointer intent does not lose the attempt"
        );
        assert!(
            !play.modal_input(&confirm, Hit::HollaRetreatConfirm),
            "old painted confirmation cannot submit twice"
        );
        play.cancel_exit();
        let confirm = play.game_modal().unwrap();
        assert!(play.modal_input(&confirm, Hit::HollaRetreatCancel));
        let menu = play.game_modal().unwrap();
        assert!(play.modal_input(&menu, Hit::PauseChoice(0)));
        assert!(
            !play.paused,
            "failed/cancelled preparation retains original Resume choice"
        );
        assert_eq!(play.snapshot(pz::SPIRE_OF_HOLLA.scene), before);
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn holla_retreat_blocked_choice_explains_and_cannot_submit() {
        use ui::game::{Hit, Modal};
        let (mut play, root) = fixture();
        assert!(play.command(Command::Emote(world_core::emote::Kind::Wave)));
        play.key(KeyCode::Escape, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown, Modal::Pause { selected: 4, retreat: Some(o), .. }
            if o.blocker.as_deref() == Some("Close dialogue, shop or emote first"))
        );
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s.trim() == "> Withdraw from Holla"));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s == "Close dialogue, shop or emote first"));
        let before = play.snapshot(pz::SPIRE_OF_HOLLA.scene);
        assert!(!play.modal_input(&shown, Hit::PauseChoice(4)));
        play.key(KeyCode::Enter, false);
        assert!(matches!(play.game_modal(), Some(Modal::Pause { .. })));
        assert_eq!(play.snapshot(pz::SPIRE_OF_HOLLA.scene), before);
        assert!(play.pending_service().is_none());
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
}
