//! re823: the Magic menu's Trust list (`world_core::trust`): the learned
//! Trust spells (Enter calls one), then the saves folder's other
//! characters as companions (Enter calls one; Left/Right pick its role
//! preset). The party's alter egos are released from the same list (Enter
//! on a called row) or with every one at once (the "Release all" row).
//! Both interface styles draw it: Modern draws field action lists itself,
//! Classic draws the owned list window.

use super::*;
use world_core::authority::TrustIntent;
use world_core::gambit::Preset;

/// Row ids: Trust spells keep their spell id (896+); companions are
/// `COMPANION + roster row`; the release-all row is `RELEASE_ALL`.
const COMPANION: u16 = 2000;
const RELEASE_ALL: u16 = 2999;

impl PlayState {
    /// The other characters of the saves folder, read read-only once per
    /// opening of the list.
    pub(super) fn trust_companions(&self) -> Vec<world_host::alter_egos::Companion> {
        let snapshot = self.authority.snapshot();
        let (Some(store), Some(profile)) = (
            snapshot.storage.as_ref(),
            self.authority.entry().profile.as_ref(),
        ) else {
            return Vec::new();
        };
        let Some(root) = store.path.parent() else {
            return Vec::new();
        };
        world_host::alter_egos::list(root, &profile.name)
    }

    /// re823: a seated character companion's profile and equipped gear (its
    /// look), read read-only from its save.
    pub fn trust_companion_look(&self, name: &str) -> Option<world_host::alter_egos::Companion> {
        self.hud_nav
            .trust_companions
            .iter()
            .find(|c| c.profile.name.eq_ignore_ascii_case(name))
            .cloned()
            .or_else(|| {
                self.trust_companions()
                    .into_iter()
                    .find(|c| c.profile.name.eq_ignore_ascii_case(name))
            })
    }

    fn trust_preset(&self, row: u8) -> Preset {
        self.hud_nav
            .trust_presets
            .iter()
            .find(|(r, _)| *r == row)
            .map_or(Preset::Auto, |(_, p)| *p)
    }

    pub(super) fn trust_action_list(&self) -> ui::field::ActionList {
        use ui::{field::ActionRow, game::Hit};
        let mut rows = Vec::new();
        for (name, spell, blocker) in self.trust_list() {
            let called = self.trust.seat_of(spell).is_some();
            let t = world_core::trust::get(spell);
            rows.push(ActionRow {
                id: spell,
                label: if called {
                    format!("{name} (in party)")
                } else {
                    name.into()
                },
                details: vec![t.map_or(String::new(), |t| {
                    format!(
                        "{}{} | {} gambits | Enter: {}",
                        t.main.label(),
                        t.sub.map_or(String::new(), |s| format!("/{}", s.label())),
                        t.gambits.len(),
                        if called { "release" } else { "call (no MP)" }
                    )
                })],
                blocker: if called {
                    None
                } else {
                    blocker.map(str::to_owned)
                },
                choose: Hit::ChooseFieldAction(spell),
                confirm: Hit::FieldMenuConfirm(spell),
            });
        }
        for c in &self.hud_nav.trust_companions {
            let id = COMPANION + u16::from(c.row);
            let preset = self.trust_preset(c.row);
            let (label, details, blocker) = match &c.ego {
                Ok(ego) => {
                    let called = self.trust.seat_of_alter_ego(&ego.name).is_some();
                    let calling = world_core::authority::TrustCalling::Character(
                        world_core::trust::AlterEgo {
                            preset,
                            ..ego.clone()
                        },
                    );
                    (
                        if called {
                            format!("{} (in party)", ego.name)
                        } else {
                            ego.name.clone()
                        },
                        format!(
                            "{} Lv{}{} | role {} (Left/Right) | Enter: {}",
                            ego.job.label(),
                            ego.level,
                            ego.sub.map_or(String::new(), |s| format!("/{}", s.label())),
                            preset.label(),
                            if called { "release" } else { "call" }
                        ),
                        if called {
                            None
                        } else {
                            self.trust_call_blocker(&calling).map(str::to_owned)
                        },
                    )
                }
                Err(e) => (
                    c.profile.name.clone(),
                    "Character companion".into(),
                    Some(e.clone()),
                ),
            };
            rows.push(ActionRow {
                id,
                label: format!("Companion: {label}"),
                details: vec![details],
                blocker,
                choose: Hit::ChooseFieldAction(id),
                confirm: Hit::FieldMenuConfirm(id),
            });
        }
        if self.trust.called() > 0 {
            rows.push(ActionRow {
                id: RELEASE_ALL,
                label: "Release all alter egos".into(),
                details: vec!["Every alter ego and companion leaves the party.".into()],
                blocker: None,
                choose: Hit::ChooseFieldAction(RELEASE_ALL),
                confirm: Hit::FieldMenuConfirm(RELEASE_ALL),
            });
        }
        if rows.is_empty() {
            rows.push(ActionRow {
                id: 0,
                label: "No Trust spells learned".into(),
                details: vec![
                    "Speak to Gondebaud (Southern San d'Oria), Clarion Star (Port Bastok) or Wetata (Windurst Woods) from level 5.".into(),
                ],
                blocker: Some("No Trust spells learned".into()),
                choose: Hit::ChooseFieldAction(0),
                confirm: Hit::FieldMenuConfirm(0),
            });
        }
        let selected = rows
            .iter()
            .position(|r| Some(r.id) == self.hud_nav.list_selected)
            .unwrap_or(0);
        ui::field::ActionList {
            title: "Trust".into(),
            record: "ability",
            selected,
            rows,
            target: None,
        }
    }

    pub(super) fn trust_list_key(&mut self, key: KeyCode) -> KeyAction {
        use asset_cache::ui_sounds::UiSound;
        let list = self.trust_action_list();
        let count = list.rows.len();
        let selected = list.selected.min(count.saturating_sub(1));
        let row = &list.rows[selected];
        let next = match key {
            KeyCode::ArrowUp => Some(selected.saturating_sub(1)),
            KeyCode::ArrowDown => Some((selected + 1).min(count - 1)),
            KeyCode::Home => Some(0),
            KeyCode::End => Some(count - 1),
            _ => None,
        };
        if let Some(next) = next {
            self.hud_nav.list_selected = Some(list.rows[next].id);
            self.hud_nav.sounds.push(UiSound::Cursor);
            return KeyAction::Handled;
        }
        let id = row.id;
        if matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
            && (COMPANION..RELEASE_ALL).contains(&id)
        {
            let r = (id - COMPANION) as u8;
            let at = Preset::ALL
                .iter()
                .position(|p| *p == self.trust_preset(r))
                .unwrap_or(0);
            let n = Preset::ALL.len();
            let next = Preset::ALL[if key == KeyCode::ArrowRight {
                (at + 1) % n
            } else {
                (at + n - 1) % n
            }];
            self.hud_nav.trust_presets.retain(|(x, _)| *x != r);
            self.hud_nav.trust_presets.push((r, next));
            self.hud_nav.sounds.push(UiSound::Cursor);
            return KeyAction::Handled;
        }
        if !matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            return KeyAction::Handled;
        }
        let intent = if id == RELEASE_ALL {
            Some(TrustIntent::ReleaseAll)
        } else if (COMPANION..RELEASE_ALL).contains(&id) {
            let r = (id - COMPANION) as u8;
            let companion = self.hud_nav.trust_companions.iter().find(|c| c.row == r);
            match companion.and_then(|c| c.ego.as_ref().ok()) {
                Some(ego) => Some(match self.trust.seat_of_alter_ego(&ego.name) {
                    Some(m) => TrustIntent::Release(m),
                    None => TrustIntent::CallCharacter {
                        row: r,
                        preset: self.trust_preset(r),
                    },
                }),
                None => None,
            }
        } else if world_core::trust::get(id).is_some() {
            Some(match self.trust.seat_of(id) {
                Some(m) => TrustIntent::Release(m),
                None => TrustIntent::Call(id),
            })
        } else {
            None
        };
        let blocked = row.blocker.clone();
        let accepted = match intent {
            Some(intent @ (TrustIntent::Call(_) | TrustIntent::CallCharacter { .. }))
                if blocked.is_some() =>
            {
                let _ = intent;
                self.set_notice(blocked);
                false
            }
            Some(intent) => self.command(Command::Trust(intent)),
            None => false,
        };
        self.hud_nav.sounds.push(if accepted {
            UiSound::Confirm
        } else {
            UiSound::Error
        });
        if accepted
            && matches!(
                intent,
                Some(TrustIntent::Call(_) | TrustIntent::CallCharacter { .. })
            )
        {
            // The call is cast in the field, as any spell.
            self.close_trust_list();
        }
        KeyAction::Handled
    }

    pub(super) fn open_trust_list(&mut self) {
        self.hud_nav.trust_companions = if self.trust.permit() {
            self.trust_companions()
        } else {
            Vec::new()
        };
    }

    fn close_trust_list(&mut self) {
        self.hud_nav.list = None;
        self.hud_nav.menu = None;
        self.hud_nav.parents.clear();
    }
}

/// re823: the presentation names of the seated alter egos, for the shared
/// label table (`party_battle::set_seat_labels`).
pub(crate) fn seat_labels(state: &world_core::authority::State) -> [Option<&'static str>; 6] {
    std::array::from_fn(|i| {
        let seat = state.trust.seats[i];
        seat.is_bound()
            .then(|| world_core::trust::static_name(&seat.name()))
    })
}
