//! Ordinary skillchain and magic-burst page, reached from the weapon-skill panel.
//! Every row is read from the adopted chain table; nothing here is retail truth.
use super::*;
use ui::game::{Hit, Modal, SkillchainChoice};
use world_core::skillchains::{self, Chain};

fn feedback_modal(
    previous: skillchains::State,
    field: world_core::puppetmaster_feedback::Field,
    window: u16,
) -> Modal {
    let discovered = |chain: Chain| {
        previous.discovered(chain) || field.discovered & (1 << (chain as u8 - 1)) != 0
    };
    let rows = Chain::EVERY
        .into_iter()
        .map(|chain| {
            let mask = world_core::puppetmaster_feedback_catalog::elements(chain);
            let elements = skillchains::Element::EVERY
                .into_iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, e)| e.label())
                .collect::<Vec<_>>()
                .join("/");
            SkillchainChoice {
                id: chain as u8,
                label: chain.label().into(),
                summary: format!(
                    "Tier {} | {} | MB {}% | {}",
                    skillchains::level(chain),
                    elements,
                    ordinary_burst(),
                    if discovered(chain) { "known" } else { "new" }
                ),
                discovered: discovered(chain),
            }
        })
        .collect();
    Modal::Skillchains {
        rows,
        summary: format!(
            "{window} second spell bursts | {} of 14 found | WS cannot burst",
            Chain::EVERY.into_iter().filter(|c| discovered(*c)).count()
        ),
    }
}

/// What a burst on two weapon skills does to a monster of ordinary
/// resistance, in 100. Its weaknesses and a longer chain change it.
fn ordinary_burst() -> u16 {
    world_core::magic_hit::burst_percent(world_core::magic_hit::chained(0), 1)
}

impl PlayState {
    pub(super) fn open_skillchains(&mut self) {
        self.inventory_open = false;
        self.skillchains_open = true;
        self.notice = None;
    }
    fn close_skillchains(&mut self) {
        self.skillchains_open = false;
    }
    pub(super) fn skillchains_modal(&self) -> Modal {
        if self.puppetmaster_feedback.adopted() {
            return feedback_modal(
                self.skillchains,
                self.puppetmaster_feedback,
                self.session_rules.burst_seconds(),
            );
        }
        let rows = Chain::EVERY
            .into_iter()
            .map(|chain| SkillchainChoice {
                id: chain as u8,
                label: chain.label().into(),
                summary: format!(
                    "Tier {} | {} | burst {}% | {}",
                    skillchains::level(chain),
                    skillchains::element(chain).label(),
                    ordinary_burst(),
                    if self.skillchains.discovered(chain) {
                        "discovered"
                    } else {
                        "not yet discovered"
                    }
                ),
                discovered: self.skillchains.discovered(chain),
            })
            .collect();
        Modal::Skillchains {
            rows,
            summary: if self.weapon_skills.enabled() {
                format!(
                    "Close an authored pair with two weapon skills to open a {} second burst window. {} of {} discovered. The closing pair table is an authored, era-unverified approximation.",
                    self.session_rules.burst_seconds(),
                    self.skillchains.discovered_count(),
                    Chain::EVERY.len()
                )
            } else {
                "Adopt weapon-skill rules at home to close a chain; no pair, burst or HP/MP is granted.".into()
            },
        }
    }
    pub(super) fn skillchains_key(&mut self, key: KeyCode) -> KeyAction {
        match key {
            KeyCode::Escape | KeyCode::KeyC => self.close_skillchains(),
            KeyCode::F12 => {
                self.close_skillchains();
                self.weapon_skill_choice = None;
            }
            KeyCode::F8 => {
                self.close_skillchains();
                self.weapon_skill_choice = None;
                self.skills_open = true;
                self.skills_page = 0;
            }
            KeyCode::KeyP => self.toggle_pause(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn skillchains_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        if !matches!(shown, Modal::Skillchains { .. }) {
            return false;
        }
        match hit {
            Hit::SkillchainsClose => {
                self.close_skillchains();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::authority::Authority;
    use world_core::jobs::Job;

    fn fixture(job: Job, adopted: bool) -> (PlayState, u64) {
        let scene = 42;
        let spawn = Vec3::ZERO;
        let area = Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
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
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(scene);
        cp.career = world_core::jobs::Career::start_campaign_encounters(
            job,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        {
            let cp = cp.data_mut();
            cp.magic
                .clamp_to_cap(world_core::resources::caps(cp.career).mp)
        };
        // The same adoption order the shipped weapon-skill fixture uses.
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

            cp.real_magic.adopt_support(cp.career)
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
        if adopted {
            {
                let cp = cp.data_mut();
                cp.weapon_skills.adopt(
                    cp.career,
                    cp.party_battle.physical,
                    cp.tactical.skills,
                    true,
                )
            }
            .unwrap();
        }
        play.restore(cp.clone(), scene).unwrap();
        play.debug_tools = false;
        (play, scene)
    }

    #[test]
    fn scb1_page_lists_the_fourteen_rows_and_returns_to_the_weapon_skill_panel() {
        let (mut play, scene) = fixture(Job::Warrior, true);
        play.key(KeyCode::F8, false);
        assert!(matches!(play.game_modal(), Some(Modal::Skills { .. })));
        play.key(KeyCode::KeyW, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::WeaponSkills { .. })
        ));
        play.open_skillchains();
        let shown = play.game_modal().unwrap();
        let Modal::Skillchains { rows, summary } = &shown else {
            panic!("skillchain page missing");
        };
        assert_eq!(rows.len(), Chain::EVERY.len());
        assert_eq!(rows.len(), 14);
        for (i, chain) in Chain::EVERY.into_iter().enumerate() {
            assert_eq!(rows[i].id, chain as u8);
            assert_eq!(rows[i].label, chain.label());
            assert!(!rows[i].discovered);
            assert!(rows[i].summary.contains("not yet discovered"));
        }
        assert_eq!(rows[8].label, "Distortion");
        assert!(rows[8].summary.contains("Tier 2"));
        assert!(rows[12].summary.contains("Tier 3"));
        assert!(summary.contains("0 of 14 discovered"));
        assert!(summary.contains("era-unverified"));
        // The page paints every row, and only its close control is a live hit.
        let mut hud = crate::load_hud().unwrap();
        for size in [(1280, 720), (720, 480)] {
            hud.update_game(play.game_ui_model("SCB1"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            assert!(text.contains("Skillchains"), "{text}");
            assert_eq!(text.matches("not yet discovered").count(), 14);
            let point = hud.modal_hit_center(Hit::SkillchainsClose).unwrap();
            let (painted, hit) = hud.modal_hit(point, size, 1.).unwrap();
            assert_eq!(painted, shown);
            assert_eq!(hit, Hit::SkillchainsClose);
            assert!(hud.modal_hit_center(Hit::ChooseWeaponSkill(5)).is_none());
        }
        // The pointer close and the key close both return to the weapon panel.
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::SkillchainsClose));
        assert_eq!(play.snapshot(scene), before);
        assert!(!play.skillchains_open);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::WeaponSkills { .. })
        ));
        play.open_skillchains();
        play.key(KeyCode::KeyC, false);
        assert!(!play.skillchains_open);
        play.open_skillchains();
        play.key(KeyCode::F12, false);
        assert!(!play.skillchains_open);
        assert_eq!(play.game_modal(), None);
    }

    #[test]
    fn scb1_page_projects_the_engine_discovery_bit_and_the_unadopted_rule() {
        let (mut play, _) = fixture(Job::Warrior, true);
        play.open_skillchains();
        let Modal::Skillchains { rows, summary } = play.game_modal().unwrap() else {
            panic!("skillchain page missing");
        };
        // Every row's state is the engine's own chain record, not a page guess.
        for (i, chain) in Chain::EVERY.into_iter().enumerate() {
            assert_eq!(rows[i].discovered, play.skillchains.discovered(chain));
        }
        assert_eq!(play.skillchains.discovered_count(), 0);
        assert!(rows.iter().all(|row| !row.discovered));
        assert!(summary.contains("0 of 14"));
        // Without the weapon-skill rules the page still lists all fourteen and
        // says which step earns them.
        let (mut idle, _) = fixture(Job::Warrior, false);
        idle.open_skillchains();
        let Modal::Skillchains { rows, summary } = idle.game_modal().unwrap() else {
            panic!("skillchain page missing");
        };
        assert_eq!(rows.len(), 14);
        assert!(summary.contains("Adopt weapon-skill rules at home"));
    }
}

#[cfg(test)]
mod feedback_tests {
    use super::*;
    #[test]
    fn puppetmaster_feedback_skillchain_page_uses_real_elements_power_and_both_discovery_records() {
        let mut field = world_core::puppetmaster_feedback::Field::default();
        field.adopt();
        field.discovered = 1 << (Chain::Light as u8 - 1);
        let mut previous = skillchains::State::default();
        previous.note_discovery(Chain::Compression);
        let Modal::Skillchains { rows, summary } = feedback_modal(previous, field, 3) else {
            panic!("missing chain page")
        };
        assert_eq!(rows.len(), 14);
        let light = rows.iter().find(|r| r.id == Chain::Light as u8).unwrap();
        assert_eq!(
            light.summary,
            "Tier 3 | Fire/Wind/Lightning/Light | MB 220% | known"
        );
        assert!(light.discovered);
        let dark = rows
            .iter()
            .find(|r| r.id == Chain::Compression as u8)
            .unwrap();
        assert_eq!(dark.summary, "Tier 1 | Darkness | MB 220% | known");
        assert!(dark.discovered);
        assert!(summary.contains("3 second"));
        assert!(summary.contains("2 of 14"));
        assert!(summary.contains("WS cannot burst"));
    }
}
