//! re823: the Magic menu's Trust list (`world_core::trust`): the learned
//! Trust spells (Enter calls one), then the saves folder's other
//! characters as companions (Enter calls one; Left/Right pick its role
//! preset). The party's alter egos are released from the same list (Enter
//! on a called row) or with every one at once (the "Release all" row). A
//! companion's jobs are changed in a list of their own (in its own save).
//! Both interface styles draw it: Modern draws field action lists itself,
//! Classic draws the owned list window.

use super::*;
use world_core::authority::TrustIntent;
use world_core::gambit::Preset;

/// Row ids: Trust spells keep their spell id (896+); companions are
/// `COMPANION + roster row`; the release-all row is `RELEASE_ALL`.
const COMPANION: u16 = 2000;
const RELEASE_ALL: u16 = 2999;
/// `JOBS + roster row`: the companion's jobs; in there the main and the
/// support job, and in those `JOB + job id` (0: no support job).
const JOBS: u16 = 3000;
const MAIN: u16 = 3100;
const SUPPORT: u16 = 3101;
const JOB: u16 = 3200;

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

    /// The jobs list one step back: from a job list to the companion's two
    /// jobs, from there to the Trust list. `false`: none was open.
    pub(super) fn trust_jobs_back(&mut self) -> bool {
        if self.hud_nav.list != Some(super::field_hud::ListKind::Trust) {
            return false;
        }
        let Some((row, choosing)) = self.hud_nav.trust_jobs.take() else {
            return false;
        };
        self.hud_nav.list_selected = Some(match choosing {
            Some(support) => {
                self.hud_nav.trust_jobs = Some((row, None));
                if support {
                    SUPPORT
                } else {
                    MAIN
                }
            }
            None => JOBS + u16::from(row),
        });
        true
    }

    /// The jobs list of the companion being changed.
    fn trust_jobs_list(&self) -> Option<ui::field::ActionList> {
        use ui::{field::ActionRow, game::Hit};
        use world_host::alter_egos::{current_job, job_blocker, jobs};
        let (row, choosing) = self.hud_nav.trust_jobs?;
        let companions = &self.hud_nav.trust_companions;
        let c = companions.iter().find(|c| c.row == row)?;
        let entry = |id: u16, label: String, detail: String, blocker: Option<String>| ActionRow {
            id,
            label,
            details: vec![detail],
            blocker,
            choose: Hit::ChooseFieldAction(id),
            confirm: Hit::FieldMenuConfirm(id),
        };
        let name = &c.profile.name;
        let shown = |support| current_job(c, support).map_or("none", |j| j.label());
        let (title, rows) = match choosing {
            None => (
                format!("{name}: jobs"),
                vec![
                    entry(
                        MAIN,
                        format!("Main job: {}", shown(false)),
                        "Enter: choose another main job. Esc goes back.".into(),
                        None,
                    ),
                    entry(
                        SUPPORT,
                        format!("Support job: {}", shown(true)),
                        "Enter: choose another support job. Esc goes back.".into(),
                        job_blocker(c, true, None).map(str::to_owned),
                    ),
                ],
            ),
            Some(support) => {
                let now = current_job(c, support);
                let mut rows = Vec::new();
                if support {
                    rows.push(entry(
                        JOB,
                        "No support job".into(),
                        "Enter: take the support job off.".into(),
                        None,
                    ));
                }
                rows.extend(jobs(c, support).into_iter().map(|(job, level)| {
                    let worn = if now == Some(job) { " (now)" } else { "" };
                    entry(
                        JOB + job as u16,
                        format!("{} Lv{level}{worn}", job.label()),
                        format!("Enter: change. What it cannot wear goes into {name}'s bag."),
                        None,
                    )
                }));
                let which = if support { "support" } else { "main" };
                (format!("{name}: {which} job"), rows)
            }
        };
        let selected = rows
            .iter()
            .position(|r| Some(r.id) == self.hud_nav.list_selected)
            .unwrap_or(0);
        Some(ui::field::ActionList {
            title,
            record: "ability",
            selected,
            rows,
            target: None,
        })
    }

    /// Enter on row `id` of the jobs list.
    fn trust_jobs_enter(&mut self, id: u16, blocker: Option<String>) {
        use asset_cache::ui_sounds::UiSound;
        let Some((row, choosing)) = self.hud_nav.trust_jobs else {
            return;
        };
        let done = if blocker.is_some() {
            self.set_notice(blocker);
            false
        } else if let Some(support) = choosing {
            let job = world_core::jobs::Job::decode((id - JOB) as u8).ok();
            let changed = self.command(Command::Trust(TrustIntent::ChangeCharacterJob {
                row,
                support,
                job,
            }));
            if changed {
                self.hud_nav.trust_companions = self.trust_companions();
                self.companion_looks = self.companion_looks.wrapping_add(1);
                self.trust_jobs_back();
            }
            changed
        } else {
            let support = id == SUPPORT;
            let companions = &self.hud_nav.trust_companions;
            let now = companions
                .iter()
                .find(|c| c.row == row)
                .and_then(|c| world_host::alter_egos::current_job(c, support));
            self.hud_nav.trust_jobs = Some((row, Some(support)));
            self.hud_nav.list_selected = Some(JOB + now.map_or(0, |j| j as u16));
            true
        };
        self.hud_nav.sounds.push(if done {
            UiSound::Confirm
        } else {
            UiSound::Error
        });
    }

    pub(super) fn trust_action_list(&self) -> ui::field::ActionList {
        use ui::{field::ActionRow, game::Hit};
        if let Some(list) = self.trust_jobs_list() {
            return list;
        }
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
            if let Ok(ego) = &c.ego {
                let id = JOBS + u16::from(c.row);
                let called = self.trust.seat_of_alter_ego(&ego.name).is_some();
                rows.push(ActionRow {
                    id,
                    label: format!("  Change {}'s jobs", ego.name),
                    details: vec![format!(
                        "{}{} | Enter: choose its main and support job",
                        ego.job.label(),
                        ego.sub.map_or(String::new(), |s| format!("/{}", s.label())),
                    )],
                    blocker: c
                        .locked
                        .or(called.then_some("Release this companion before it changes jobs"))
                        .map(str::to_owned),
                    choose: Hit::ChooseFieldAction(id),
                    confirm: Hit::FieldMenuConfirm(id),
                });
            }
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
        if self.hud_nav.trust_jobs.is_some() {
            self.trust_jobs_enter(id, row.blocker.clone());
            return KeyAction::Handled;
        }
        if (JOBS..MAIN).contains(&id) {
            let blocker = row.blocker.clone();
            let open = blocker.is_none();
            if open {
                self.hud_nav.trust_jobs = Some(((id - JOBS) as u8, None));
                self.hud_nav.list_selected = Some(MAIN);
            } else {
                self.set_notice(blocker);
            }
            self.hud_nav.sounds.push(if open {
                UiSound::Confirm
            } else {
                UiSound::Error
            });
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
        self.hud_nav.trust_jobs = None;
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
