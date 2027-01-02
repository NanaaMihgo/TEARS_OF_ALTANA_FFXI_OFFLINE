//! Ordinary Maat trial page, reached from the K job-ability panel. Every row is
//! read from the shipped `stars` trials, the owned `stars::world` arenas and the
//! live `maat` duel state; the readiness column is the engine's own refusal.
use super::*;
use ui::game::{Hit, MaatTrialChoice, Modal};
use world_core::jobs::Job;
use world_core::limit_break::stars::{self, Phase};

impl PlayState {
    pub(super) fn open_maat_trials(&mut self) {
        self.stop_auto_attack();
        self.inventory_open = false;
        self.maat_trials_open = true;
        self.notice = None;
    }
    fn close_maat_trials(&mut self) {
        self.maat_trials_open = false;
    }
    /// The engine's live reason this trial cannot start now, or the state that
    /// lets it start. No row claims readiness the host would refuse.
    fn maat_trial_readiness(&self, job: Job) -> (String, bool) {
        match self.stars.entry(self.career, self.inventory, job) {
            stars::Entry::Refused(reason) => (reason.into(), false),
            stars::Entry::InviteReady => ("Ready for Maat's invitation".into(), true),
            stars::Entry::Invited => match self.stars_admission_blocker() {
                Some(reason) => (reason.into(), false),
                None => ("Invitation held; enter at the Burning Circle".into(), true),
            },
        }
    }
    fn maat_trials_summary(&self) -> String {
        if !self.stars.enabled() {
            return "The Shattering Stars pack is not adopted on this character. The six opponents, arenas and testimonies are the shipped rows; nothing on this page grants a level, item or resource.".into();
        }
        let phase = match self.stars.phase() {
            Phase::Idle if self.stars.completed() => {
                "Earned level 75; further trials are optional replays".into()
            }
            Phase::Idle => "No invitation held".to_owned(),
            Phase::Invited => format!(
                "Invitation held for {}",
                self.stars.job().map_or("your main job", Job::label)
            ),
            Phase::Preparing | Phase::Engaged => "Solo trial in progress".to_owned(),
            Phase::Won => "Trial won; report it to Maat in Ru'Lude Gardens".to_owned(),
            Phase::Lost => format!("Last attempt ended: {:?}", self.stars.reason()),
        };
        format!(
            "Current main: {} at job level {} of the authored main {}+ gate. {phase}. Circle admission consumes one matching testimony, and the ten-minute clock includes preparation. The duel itself grants no EXP, gil, item or level.",
            self.career
                .main()
                .map_or("none".to_owned(), |job| job.label().to_owned()),
            world_core::melee_skills::career_level(self.career),
            stars::GATE_LEVEL
        )
    }
    pub(super) fn maat_trials_modal(&self) -> Modal {
        Modal::MaatTrials {
            rows: Job::ALL
                .into_iter()
                .map(|job| {
                    let trial = stars::trial(job);
                    let (readiness, ready) = self.maat_trial_readiness(job);
                    MaatTrialChoice {
                        id: job as u8,
                        label: format!("{} | {}", job.label(), stars::Progress::arena_name(job)),
                        gate: format!(
                            "Maat {:#010x} | main {}+ | {} x{} | {}",
                            stars::maat_actor(job),
                            stars::GATE_LEVEL,
                            trial.testimony.label(),
                            self.inventory.count(trial.testimony),
                            if self.stars.won(job) {
                                "won"
                            } else {
                                "not yet won"
                            }
                        ),
                        readiness,
                        ready,
                    }
                })
                .collect(),
            summary: self.maat_trials_summary(),
        }
    }
    pub(super) fn maat_trials_key(&mut self, key: KeyCode) -> KeyAction {
        match key {
            KeyCode::Escape | KeyCode::KeyM => self.close_maat_trials(),
            KeyCode::KeyK => {
                self.close_maat_trials();
                self.ability_choice = None;
                self.career_choice = Some(0);
            }
            KeyCode::KeyP => self.toggle_pause(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn maat_trials_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        if !matches!(shown, Modal::MaatTrials { .. }) {
            return false;
        }
        match hit {
            Hit::MaatTrialsClose => {
                self.close_maat_trials();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use world_core::authority::Authority;
    use world_core::campaign::Campaign;

    fn fixture(stars_adopted: bool) -> (PlayState, u64) {
        let scene = 42;
        let spawn = Vec3::ZERO;
        let area = Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene,
                    area_ordinal: 100,
                    entity_slot: 6840,
                    entity_source: 93,
                    area_source: 94,
                },
                vec![],
                spawn,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [
                    [spawn.x - 30., 0., spawn.z - 30.],
                    [spawn.x + 30., 0., spawn.z + 30.],
                    [spawn.x + 30., 0., spawn.z - 30.],
                ],
                [
                    [spawn.x - 30., 0., spawn.z - 30.],
                    [spawn.x - 30., 0., spawn.z + 30.],
                    [spawn.x + 30., 0., spawn.z + 30.],
                ],
            ]),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_weapon_skill_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(scene);
        cp.career =
            world_core::jobs::Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)
                .unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        {
            let cp = cp.data_mut();
            cp.magic
                .clamp_to_cap(world_core::resources::caps(cp.career).mp)
        };
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle
                .attributes
                .adopt(cp.career, cp.inventory, true)
        }
        .unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.real_magic
                .adopt_control(cp.career, cp.tactical.abilities.enabled())
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_extension(cp.career, true)
        }
        .unwrap();
        use world_core::melee_skills::Skill;
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Sword) / 10,
        );
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Staff) / 10,
        );
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Dagger) / 10,
        );
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::HandToHand) / 10,
        );
        {
            let cp = cp.data_mut();
            cp.party_battle.physical.adopt(
                cp.career,
                cp.party_battle.attributes,
                cp.tactical.skills,
                true,
            )
        }
        .unwrap();
        cp.royal_mission.adopt(true, true).unwrap();
        if stars_adopted {
            let mut stars = stars::Progress::default();
            assert!(stars.adopt(cp.career, true, true).unwrap());
            cp.stars = stars;
        }
        play.restore(cp.clone(), scene).unwrap();
        play.debug_tools = false;
        (play, scene)
    }

    #[test]
    fn maat_page_lists_the_six_authored_trials_and_returns_to_the_ability_panel() {
        let (mut play, scene) = fixture(true);
        play.open_abilities();
        assert!(matches!(play.game_modal(), Some(Modal::Abilities { .. })));
        play.key(KeyCode::KeyM, false);
        let shown = play.game_modal().unwrap();
        let Modal::MaatTrials { rows, summary } = &shown else {
            panic!("Maat trial page missing");
        };
        assert_eq!(rows.len(), 6);
        for (i, job) in Job::ALL.into_iter().enumerate() {
            let row = &rows[i];
            assert_eq!(row.id, job as u8);
            assert_eq!(
                row.label,
                format!("{} | {}", job.label(), stars::Progress::arena_name(job))
            );
            assert!(row
                .gate
                .contains(&format!("{:#010x}", stars::maat_actor(job))));
            assert!(row.gate.contains(stars::trial(job).testimony.label()));
            assert!(row.gate.contains("main 66+"));
            assert!(row.gate.contains("x0"));
            assert!(row.gate.contains("not yet won"));
            // The accepted-but-unmet gate is the engine's own refusal.
            assert!(!row.ready);
            assert_eq!(
                row.readiness,
                "Speak with Maat at main level 66+ after Riding on the Clouds"
            );
        }
        assert_eq!(rows[0].label, "Warrior | Horlais Peak");
        assert_eq!(rows[1].label, "Monk | Balga's Dais");
        assert_eq!(rows[5].label, "Thief | Waughroon Shrine");
        assert!(summary.contains("Current main: Warrior"));
        assert!(summary.contains("authored main 66+ gate"));
        assert!(summary.contains("No invitation held"));
        // Every row is painted at two sizes, and only the close control is live.
        let mut hud = crate::load_hud().unwrap();
        for size in [(1280, 720), (720, 480)] {
            hud.update_game(play.game_ui_model("MAT1"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            assert!(text.contains("Maat Trials"), "{text}");
            for job in Job::ALL {
                assert!(text.contains(job.label()), "missing {}", job.label());
            }
            assert_eq!(text.matches("Speak with Maat at main level 66+").count(), 6);
            let point = hud.modal_hit_center(Hit::MaatTrialsClose).unwrap();
            let (painted, hit) = hud.modal_hit(point, size, 1.).unwrap();
            assert_eq!(&painted, &shown);
            assert_eq!(hit, Hit::MaatTrialsClose);
            assert!(hud.modal_hit_center(Hit::MaatTrialsOpen).is_none());
        }
        // Pointer and key closes both return to the panel behind the page.
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::MaatTrialsClose));
        assert_eq!(play.snapshot(scene), before);
        assert!(!play.maat_trials_open);
        assert!(matches!(play.game_modal(), Some(Modal::Abilities { .. })));
        play.key(KeyCode::KeyM, false);
        assert!(play.maat_trials_open);
        play.key(KeyCode::KeyK, false);
        assert!(!play.maat_trials_open);
        assert!(matches!(play.game_modal(), Some(Modal::Career { .. })));
    }

    #[test]
    fn maat_page_opens_from_the_ability_panel_and_names_the_unadopted_pack() {
        let (mut play, _) = fixture(true);
        play.open_abilities();
        let panel = play.game_modal().unwrap();
        assert!(play.modal_input(&panel, Hit::MaatTrialsOpen));
        assert!(play.maat_trials_open);
        assert!(matches!(play.game_modal(), Some(Modal::MaatTrials { .. })));
        // Without the pack every row keeps its authored identity and refuses.
        let (mut idle, _) = fixture(false);
        idle.open_maat_trials();
        let Modal::MaatTrials { rows, summary } = idle.game_modal().unwrap() else {
            panic!("Maat trial page missing");
        };
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().all(|row| !row.ready));
        assert!(rows.iter().all(|row| row.readiness
            == "Install and adopt the complete Shattering Stars content pack first"));
        assert_eq!(rows[3].label, "Black Mage | Horlais Peak");
        assert!(rows[3].gate.contains("Black Mage's Testimony"));
        assert!(summary.contains("not adopted"));
    }
}
