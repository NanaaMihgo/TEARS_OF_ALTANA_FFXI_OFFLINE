//! Ordinary party actions: stable choices, fresh host eligibility and real allies.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice, WeaponSkillChoice};
use world_core::{party::Member, party_abilities::Ability};

impl PlayState {
    fn party_ability_reason(&self, ability: Ability, member: Option<Member>) -> Option<String> {
        if !self.online() {
            Some("Connection unavailable".into())
        } else if self.storage_pending() {
            Some("Wait for character storage".into())
        } else {
            self.party_ability_blocker(ability, member)
                .map(str::to_owned)
        }
    }
    /// The ally the ordinary panel preselects: a real recruited companion,
    /// active members first, in stable member order. It only reads the roster.
    pub(super) fn party_ability_default_friend(&self) -> Option<Member> {
        Member::ALL
            .into_iter()
            .filter(|m| self.career.party().is_recruited(*m))
            .min_by_key(|m| !self.career.party().is_active(*m))
    }
    pub(super) fn open_party_abilities(&mut self) {
        self.inventory_open = false;
        self.career_choice = None;
        self.skills_open = false;
        self.ability_choice = None;
        self.weapon_skill_choice = None;
        self.party_ability_choice = Some(
            if self.career.main() == Some(world_core::jobs::Job::Thief) {
                Ability::Collaborator
            } else {
                Ability::Provoke
            },
        );
        self.party_ability_friend = self.party_ability_default_friend();
        self.notice = None;
    }
    /// The ordinary transfer rows open this same panel on their own ability;
    /// the member chooser and `Command::UsePartyAbility` stay the only path.
    pub(super) fn open_party_abilities_with(&mut self, ability: Ability) {
        // The native action list hands input to the ordinary real-ally chooser.
        self.hud_nav.list = None;
        self.hud_nav.list_selected = None;
        self.open_party_abilities();
        self.party_ability_choice = Some(ability);
    }
    pub(super) fn party_abilities_modal(&self) -> Modal {
        let selected = self.party_ability_choice.expect("open party-ability panel");
        let friend = self.party_ability_friend;
        let target = self.selected_target;
        let enemy_label = target.map_or_else(
            || "None".into(),
            |id| {
                self.npcs
                    .iter()
                    .find(|n| n.id == id)
                    .map_or_else(|| format!("{id:#010x}"), |n| n.name.clone())
            },
        );
        let enmity = |actor| {
            target
                .and_then(|target| self.enmity.entry(target, actor))
                .map_or_else(
                    || "no enmity entry".into(),
                    |(ce, ve)| format!("CE {ce} | VE {ve}"),
                )
        };
        let friend_label = friend
            .map(world_core::party_battle::label)
            .unwrap_or("Choose a recruited ally");
        let rows = Ability::ALL.into_iter().map(|ability| {
            let member = ability.is_transfer().then_some(friend).flatten();
            let effect = match ability {
                Ability::Provoke => "Raises enmity on the selected enemy; can begin a pull",
                Ability::Warcry => "Raises nearby party attack for 30s; keeps stronger effects",
                Ability::Accomplice => "Across current enemies: takes 50% CE/VE; overflow lost",
                Ability::Collaborator => "Across current enemies: takes 25% CE/VE; overflow lost",
            };
            WeaponSkillChoice {
                id: ability.id(), label: ability.name().into(),
                blocker: self.party_ability_reason(ability, member),
                details: vec![
                    format!("{} {} | {}",ability.job().label(),ability.required_level(),if ability.is_transfer(){"Main job at current level cap"}else{"Main or earned support"}),
                    format!("Recast {}s | Ready in {}s",ability.recast()/60,self.party_abilities.cooldown(ability).div_ceil(60)),
                    effect.into(),
                    if ability.is_transfer(){format!("Target: {friend_label}. Shared THF timer; empty transfer still pays.")}else if ability==Ability::Provoke {format!("Selected enemy: {}",enemy_label)}else{format!("Your Warcry: {}s | Cast WAR level {}",self.party_abilities.remaining(0).div_ceil(60),self.party_abilities.source_level(0))},
                    if ability.is_transfer(){format!("Ally: {} | You: {}",friend.map_or_else(||"None".into(),|m|enmity(m as u8)),enmity(0))}else{format!("You: {}",enmity(0))},
                    "Range/LOS, enmity formulas and Warcry scaling use authored approximations".into(),
                ],
            }
        }).collect();
        let friends = if selected.is_transfer() {
            Member::ALL
                .into_iter()
                .filter(|m| self.career.party().is_recruited(*m))
                .map(|member| {
                    let actor = self.party_battle.actor(member);
                    ServiceChoice {
                        id: member as u8,
                        label: format!(
                            "{} {}HP | {}",
                            world_core::party_battle::label(member),
                            actor.hp,
                            if !self.career.party().is_active(member) {
                                "Bench"
                            } else if !self.party_battle.used() || !actor.placed {
                                "Not placed"
                            } else if actor.hp == 0 {
                                "Down"
                            } else {
                                "Active"
                            }
                        ),
                        blocker: self.party_ability_reason(selected, Some(member)),
                    }
                })
                .collect()
        } else {
            vec![]
        };
        Modal::PartyAbilities {
            selected: selected.id(),
            member: if selected.is_transfer() {
                friend.map(|m| m as u8)
            } else {
                None
            },
            enemy: target,
            rows,
            friends,
            summary: self.notice.clone().unwrap_or_else(|| {
                if !self.party_abilities.enabled() {
                    format!(
                        "{}. No levels, items or resources granted.",
                        self.party_ability_adoption_blocker()
                            .unwrap_or("Adopt party rules at home")
                    )
                } else {
                    format!(
                        "Enemy: {enemy_label}. CE persists; VE decays. {}",
                        if selected.is_transfer() {
                            "Left/Right: ally. Shift+Enter: choose target."
                        } else if selected == Ability::Provoke {
                            "Enter: use. Shift+Enter: choose target."
                        } else {
                            "Enter: use."
                        }
                    )
                }
            }),
            adoption_blocker: if !self.online() {
                Some("Connection unavailable".into())
            } else if self.storage_pending() {
                Some("Wait for character storage".into())
            } else {
                self.party_ability_adoption_blocker().map(str::to_owned)
            },
        }
    }
    fn use_party_ability(&mut self) -> bool {
        let Some(ability) = self.party_ability_choice else {
            return false;
        };
        let member = ability
            .is_transfer()
            .then_some(self.party_ability_friend)
            .flatten();
        if let Some(reason) = self.party_ability_reason(ability, member) {
            self.set_notice(Some(format!("{}: {reason}", ability.name())));
            return false;
        }
        let before = self.enmity;
        let accepted = self.command(Command::UsePartyAbility { ability, member });
        self.set_notice(Some(if accepted {
            if ability.is_transfer() && self.enmity == before {
                format!("{}: no enmity moved; shared recast spent.", ability.name())
            } else {
                format!("{} attempted; recast spent.", ability.name())
            }
        } else {
            format!("{} rejected; check target and readiness.", ability.name())
        }));
        accepted
    }
    fn cycle_party_ability_friend(&mut self, forward: bool) {
        let members: Vec<_> = Member::ALL
            .into_iter()
            .filter(|m| self.career.party().is_recruited(*m))
            .collect();
        if members.is_empty() {
            self.party_ability_friend = None;
            return;
        }
        let at = self
            .party_ability_friend
            .and_then(|m| members.iter().position(|v| *v == m))
            .unwrap_or(0);
        let next = if forward {
            (at + 1) % members.len()
        } else {
            (at + members.len() - 1) % members.len()
        };
        self.party_ability_friend = Some(members[next]);
    }
    pub(super) fn party_abilities_key(&mut self, key: KeyCode) -> KeyAction {
        let selected = self.party_ability_choice.expect("open party abilities");
        match key {
            KeyCode::Escape | KeyCode::Semicolon => self.party_ability_choice = None,
            KeyCode::KeyK => {
                self.party_ability_choice = None;
                self.career_choice = Some(0);
            }
            KeyCode::F12 => {
                self.party_ability_choice = None;
                self.open_weapon_skills();
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let at = Ability::ALL.iter().position(|a| *a == selected).unwrap();
                self.party_ability_choice = Some(
                    Ability::ALL[if key == KeyCode::ArrowUp {
                        at.saturating_sub(1)
                    } else {
                        (at + 1).min(Ability::ALL.len() - 1)
                    }],
                );
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight if selected.is_transfer() => {
                self.cycle_party_ability_friend(key == KeyCode::ArrowRight)
            }
            KeyCode::Enter => {
                self.use_party_ability();
            }
            KeyCode::KeyP => self.toggle_pause(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn party_abilities_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        let Modal::PartyAbilities {
            selected,
            member,
            rows,
            friends,
            adoption_blocker,
            ..
        } = shown
        else {
            return false;
        };
        match hit {
            Hit::ChoosePartyAbility(id) if rows.iter().any(|r| r.id == id) => {
                let Ok(ability) = Ability::from_id(id) else {
                    return false;
                };
                self.party_ability_choice = Some(ability);
                true
            }
            Hit::PartyAbilityFriend(id) if friends.iter().any(|r| r.id == id) => {
                let Ok(friend) = Member::decode(id) else {
                    return false;
                };
                if !self.career.party().is_recruited(friend) {
                    return false;
                }
                self.party_ability_friend = Some(friend);
                true
            }
            Hit::UsePartyAbility(id, friend)
                if id == *selected
                    && friend == *member
                    && rows.iter().any(|r| r.id == id && r.blocker.is_none()) =>
            {
                self.use_party_ability()
            }
            Hit::AdoptPartyAbilities if adoption_blocker.is_none() => {
                let accepted = self.online()
                    && self.party_ability_adoption_blocker().is_none()
                    && self.command(Command::AdoptPartyAbilities);
                self.set_notice(Some(if accepted {
                    "Party rules adopted; no resources or earned state granted.".into()
                } else {
                    "Party-rule adoption rejected.".into()
                }));
                accepted
            }
            Hit::PartyAbilitiesClose => {
                self.party_ability_choice = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        campaign::Campaign,
        jobs::{Career, Job},
        melee_skills::Skill,
    };
    const TARGET: u32 = 0x01064006;
    fn career(job: Job) -> Career {
        let initial = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        let mut saved = initial
            .encode(world_core::job_content::rules_for(initial).unwrap())
            .unwrap();
        // Synthetic earned-cap fixture through the public strict save codec;
        // production limit-break transitions remain authority-private.
        let level = if job == Job::Thief { 65 } else { 50 };
        let rules = if level == 65 {
            world_core::campaign::level_sixty_five_rules().unwrap()
        } else {
            world_core::campaign::rules(Campaign::SanDoria).unwrap()
        };
        assert_eq!(rules.level_cap(), level);
        saved[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        let mut career = Career::decode(&saved, rules).unwrap();
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                rules,
            )
            .unwrap();
        assert_eq!(career.progress(job, rules).unwrap().level, level);
        career
    }
    fn completed_limit_breaks(career: Career) -> world_core::limit_break::Progress {
        use world_core::limit_break as lb;
        // Completed predecessor fixture from limit_break/clouds.rs: first
        // quest, three mountain pieces and all three crests/crimson orb.
        // At cap65 Clouds and Stars correctly remain unused.
        let mut saved = [0; lb::RECORD_SIZE];
        saved[..8].copy_from_slice(b"FFXILIMT");
        saved[8..12].copy_from_slice(&3u32.to_le_bytes());
        saved[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
        saved[16..24].copy_from_slice(
            &(lb::identity() ^ lb::mountains::identity() ^ lb::crests::identity()).to_le_bytes(),
        );
        saved[24] = 2;
        saved[25] = 30;
        saved[26] = 190;
        saved[27] = 15;
        saved[28] = 128;
        let progress = lb::Progress::decode(&saved, career).unwrap();
        assert_eq!(progress.encode(), saved);
        progress
    }
    pub(in crate::play) fn fixture(
        job: Job,
        adopted: bool,
        home: bool,
        allies: bool,
    ) -> (PlayState, u64) {
        let (scene, ordinal, slot, spawn) = if home {
            (
                world_host::home_point::SOUTHERN_SAN_DORIA,
                230,
                6950,
                Vec3::from(world_core::campaign::INITIAL_HOME),
            )
        } else {
            (42, 100, 6820, Vec3::ZERO)
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: slot,
                    entity_source: 91,
                    area_source: 92,
                },
                if home {
                    vec![]
                } else {
                    vec![Actor {
                        id: TARGET,
                        source_row: 1,
                        name: "Young Wild Rabbit".into(),
                        home: spawn + Vec3::Z * 2.,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Hostile,
                    }]
                },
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
        .with_party_ability_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(scene);
        cp.career = career(job);
        if job == Job::Thief {
            cp.limit_break = completed_limit_breaks(cp.career);
        }
        if allies {
            for member in Member::ALL {
                cp.career.recruit_companion(member).unwrap();
            }
            cp.career
                .invite_companion(Member::SanDoriaGuardian)
                .unwrap();
            cp.career.invite_companion(Member::SanDoriaHealer).unwrap();
            cp.party_battle = world_core::party_battle::State::adopt(cp.career).unwrap();
            cp.party_battle
                .set_order(world_core::party_battle::Order::Hold);
        }
        cp.health.hp = 17;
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
        // Match the normal Host initializer's numeric skills -> support ->
        // job abilities -> control ordering before adopting status/MEL1 rules.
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
                cp.party_abilities.adopt(
                    cp.career,
                    cp.party_battle.physical,
                    cp.tactical.abilities,
                    true,
                )
            }
            .unwrap();
        }
        play.restore(cp.clone(), scene).unwrap();
        play.debug_tools = false;
        if allies {
            play.update(Vec2::ZERO, 1. / 60.);
            for member in [Member::SanDoriaGuardian, Member::SanDoriaHealer] {
                assert!(play.party_battle.actor(member).placed);
            }
        }
        (play, scene)
    }

    fn choose(play: &mut PlayState, ability: Ability) {
        play.key(KeyCode::Semicolon, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChoosePartyAbility(ability.id())));
    }
    #[test]
    fn eab1_home_adoption_is_typed_idempotent_and_grants_nothing() {
        let (mut play, scene) = fixture(Job::Warrior, false, true, false);
        play.key(KeyCode::Semicolon, false);
        let shown = play.game_modal().unwrap();
        assert!(matches!(
            &shown,
            Modal::PartyAbilities {
                adoption_blocker: None,
                ..
            }
        ));
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::AdoptPartyAbilities));
        assert!(!play.modal_input(&shown, Hit::AdoptPartyAbilities));
        let mut after = play.snapshot(scene);
        assert!(after.party_abilities.enabled());
        after.party_abilities = before.party_abilities;
        assert_eq!(after, before);
    }
    #[test]
    fn eab1_provoke_painted_target_is_fresh_and_can_pull_without_autoattack() {
        let (mut play, scene) = fixture(Job::Warrior, true, false, false);
        choose(&mut play, Ability::Provoke);
        let untargeted = play.game_modal().unwrap();
        assert!(!play.modal_input(&untargeted, Hit::UsePartyAbility(1, None)));
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        let targeted = play.game_modal().unwrap();
        assert_eq!(play.party_ability_blocker(Ability::Provoke, None), None);
        assert!(play.command(Command::SelectTarget(None)));
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&targeted, Hit::UsePartyAbility(1, None)));
        assert_eq!(play.snapshot(scene), before);
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        let targeted = play.game_modal().unwrap();
        assert!(play.modal_input(&targeted, Hit::UsePartyAbility(1, None)));
        assert!(play.practice.is_some_and(|r| r.active()));
        assert_eq!(play.auto_attack, None);
        assert_eq!(play.party_abilities.cooldown(Ability::Provoke), 1800);
        assert_eq!(play.enmity.entry(TARGET, 0).unwrap().1, 1800);
        let paid = play.snapshot(scene);
        assert!(!play.modal_input(&targeted, Hit::UsePartyAbility(1, None)));
        assert_eq!(play.snapshot(scene), paid);
    }

    /// Testers' report: Provoke showed nothing. A running player's was refused.
    #[test]
    fn provoke_is_used_and_shown_on_the_run() {
        let (mut play, _) = fixture(Job::Warrior, true, false, false);
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        let _ = play.take_ability_uses();
        play.update(Vec2::X, 1. / 60.);
        assert!(play.moving, "the player does not run");
        assert_eq!(play.party_ability_blocker(Ability::Provoke, None), None);
        assert!(play.command(Command::UsePartyAbility {
            ability: Ability::Provoke,
            member: None,
        }));
        let uses = play.take_ability_uses();
        assert_eq!(uses.len(), 1);
        assert_eq!((uses[0].client, uses[0].target), (35, Some(TARGET)));
        assert_eq!(play.party_abilities.cooldown(Ability::Provoke), 1800);
        assert!(play.moving, "the run ended");
    }
    #[test]
    fn provoke_job_list_never_labels_friendly_magic_target_as_hostile() {
        let (mut play, _) = fixture(Job::Warrior, true, false, false);
        play.set_field_art(Some(super::super::tests::field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let list = play.field_hud("Tester").actions.unwrap();
        let ordinary = list.rows.iter().find(|r| r.label == "Berserk").unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ordinary.choose));
        let friendly = play.field_hud("Tester").actions.unwrap();
        assert!(friendly
            .target
            .as_deref()
            .is_some_and(|s| s.starts_with("Self ")));
        let provoke = friendly.rows.iter().find(|r| r.id == 8000).unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, provoke.choose));
        let hostile = play.field_hud("Tester").actions.unwrap();
        assert_eq!(hostile.rows[hostile.selected].id, 8000);
        assert_eq!(hostile.target, None);
        play.key(KeyCode::Enter, false);
        assert_eq!(
            play.sub_target().unwrap().candidate,
            super::super::sub_target::Candidate::Npc(TARGET)
        );
    }
    #[test]
    fn eab1_real_friend_selector_shared_timer_and_empty_transfer_payment() {
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        choose(&mut play, Ability::Collaborator);
        let shown = play.game_modal().unwrap();
        let Modal::PartyAbilities {
            member, friends, ..
        } = &shown
        else {
            panic!("missing panel")
        };
        assert_eq!(*member, Some(Member::SanDoriaGuardian as u8));
        assert_eq!(
            friends.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6]
        );
        assert!(friends
            .iter()
            .find(|r| r.id == 6)
            .unwrap()
            .blocker
            .is_some());
        let before = play.snapshot(scene);
        for hit in [
            Hit::PartyAbilityFriend(0),
            Hit::PartyAbilityFriend(7),
            Hit::ChoosePartyAbility(u16::MAX),
            Hit::UsePartyAbility(4, Some(3)),
            Hit::UsePartyAbility(4, None),
        ] {
            assert!(!play.modal_input(&shown, hit));
        }
        assert_eq!(play.snapshot(scene), before);
        assert!(play.modal_input(&shown, Hit::UsePartyAbility(4, Some(2))));
        assert!(play.notice.as_deref().unwrap().contains("no enmity moved"));
        assert!(play.enmity.is_empty());
        assert_eq!(play.party_abilities.cooldown(Ability::Collaborator), 3600);
        assert_eq!(play.party_abilities.cooldown(Ability::Accomplice), 3600);
        let after = play.snapshot(scene);
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.health, before.health);
        assert_eq!(after.magic, before.magic);
        assert_eq!(after.tactical, before.tactical);
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(4, Some(2))));
    }
    #[test]
    fn eab1_member_ids_survive_roster_order_and_stale_bench_ko_is_unpaid() {
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        choose(&mut play, Ability::Accomplice);
        let mut cp = play.snapshot(scene);
        cp.career
            .dismiss_companion(Member::SanDoriaGuardian)
            .unwrap();
        cp.career
            .invite_companion(Member::SanDoriaGuardian)
            .unwrap();
        play.restore(cp.clone(), scene).unwrap();
        assert_eq!(play.party_ability_friend, Some(Member::SanDoriaGuardian));
        assert_eq!(
            play.career.party().members().next(),
            Some(Member::SanDoriaHealer)
        );
        let shown = play.game_modal().unwrap();
        let mut cp = play.snapshot(scene);
        cp.career
            .dismiss_companion(Member::SanDoriaGuardian)
            .unwrap();
        play.restore(cp.clone(), scene).unwrap();
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.snapshot(scene), before);
        let mut cp = before;
        cp.career
            .invite_companion(Member::SanDoriaGuardian)
            .unwrap();
        cp.party_battle.hurt(Member::SanDoriaGuardian, u16::MAX);
        play.restore(cp.clone(), scene).unwrap();
        let before = play.snapshot(scene);
        let shown = play.game_modal().unwrap();
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.snapshot(scene), before);
    }
    #[test]
    fn eab1_ordinary_links_paint_all_actions_real_friends_and_resize_guards() {
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::PartyAbilitiesOpen));
        let before = play.snapshot(scene);
        for size in [(640, 480), (1280, 720)] {
            let mut hud = crate::load_hud().unwrap();
            hud.update_game(play.game_ui_model("EAB1"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            for name in ["Provoke", "Warcry", "Accomplice", "Collaborator"] {
                assert!(text.contains(name), "{name} clipped at {size:?}");
            }
            let point = hud.modal_hit_center(Hit::PartyAbilityFriend(2)).unwrap();
            assert_eq!(
                hud.modal_hit(point, size, 1.).unwrap().1,
                Hit::PartyAbilityFriend(2)
            );
            assert!(hud.modal_hit(point, (size.0 + 1, size.1), 1.).is_none());
            assert!(hud
                .modal_hit_center(Hit::UsePartyAbility(4, Some(2)))
                .is_some());
        }
        assert_eq!(play.snapshot(scene), before);
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::KeyA, false);
        let shown = play.game_modal().unwrap();
        assert!(matches!(&shown, Modal::Abilities { .. }));
        assert!(play.modal_input(&shown, Hit::PartyAbilitiesOpen));
        play.key(KeyCode::F12, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::WeaponSkills { .. })
        ));
        assert_eq!(play.snapshot(scene), before);
    }
    #[test]
    fn eab1_warcry_needs_no_friend_and_paints_cooldown_after_use() {
        let (mut play, scene) = fixture(Job::Warrior, true, false, false);
        choose(&mut play, Ability::Warcry);
        let shown = play.game_modal().unwrap();
        assert_eq!(play.party_ability_blocker(Ability::Warcry, None), None);
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::UsePartyAbility(2, None)));
        assert_eq!(play.party_abilities.remaining(0), 1800);
        assert_eq!(play.party_abilities.source_level(0), 50);
        assert_eq!(play.party_abilities.cooldown(Ability::Warcry), 18000);
        let shown = play.game_modal().unwrap();
        let Modal::PartyAbilities { rows, friends, .. } = &shown else {
            panic!("missing panel")
        };
        assert!(friends.is_empty());
        assert!(rows
            .iter()
            .find(|r| r.id == 2)
            .unwrap()
            .details
            .join(" ")
            .contains("Ready in 300s"));
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(2, None)));
        assert_eq!(play.inventory, before.inventory);
        assert_eq!(play.health, before.health);
        assert_eq!(play.magic, before.magic);
        assert_eq!(play.tactical, before.tactical);
    }
    #[test]
    fn eab1_changed_friendly_reach_invalidates_painted_use_without_payment() {
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        choose(&mut play, Ability::Accomplice);
        assert_eq!(
            play.party_ability_blocker(Ability::Accomplice, Some(Member::SanDoriaGuardian)),
            None
        );
        let shown = play.game_modal().unwrap();
        let mut cp = play.snapshot(scene);
        cp.position[0] += 24.;
        play.restore(cp.clone(), scene).unwrap();
        let before = play.snapshot(scene);
        assert!(play
            .party_ability_blocker(Ability::Accomplice, Some(Member::SanDoriaGuardian))
            .unwrap()
            .contains("range or line of sight"));
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.snapshot(scene), before);
    }
    #[test]
    fn eab1_accomplice_uses_selected_member_on_actual_enemy_table() {
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        assert!(play.command(Command::Engage));
        let mut cp = play.snapshot(scene);
        // Trusted earned-enmity fixture, bound to the actual active population
        // and placed Guardian; the painted action still uses normal authority.
        {
            let cp = cp.data_mut();
            cp.enmity
                .claim(TARGET, 2, 1000, 2000, scene, cp.area_identity)
        }
        .unwrap();
        play.restore(cp.clone(), scene).unwrap();
        choose(&mut play, Ability::Accomplice);
        let shown = play.game_modal().unwrap();
        let player = play.enmity.entry(TARGET, 0).unwrap_or((0, 0));
        assert_eq!(play.enmity.entry(TARGET, 2), Some((1000, 2000)));
        assert!(play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.enmity.entry(TARGET, 2), Some((500, 1000)));
        assert_eq!(
            play.enmity.entry(TARGET, 0),
            Some((player.0 + 500, player.1 + 1000))
        );
        assert_eq!(play.party_abilities.cooldown(Ability::Collaborator), 18000);
        let paid = play.snapshot(scene);
        assert!(!play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.snapshot(scene), paid);
    }

    #[test]
    fn jab9_transfer_rows_are_ordinary_abilities_rows_with_gate_clock_and_real_blocker() {
        use ui::game::Modal;
        // A WAR at the level-50 cap: both THF 65 rows are listed and refused by
        // the same host gate the `;` panel uses.
        let (mut play, _) = fixture(Job::Warrior, true, false, true);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        for (label, recast, percent) in [("Accomplice", 300, 50), ("Collaborator", 60, 25)] {
            let row = rows
                .iter()
                .find(|r| r.label == label)
                .unwrap_or_else(|| panic!("the ordinary abilities page lists {label}"));
            assert_eq!(
                row.blocker.as_deref(),
                Some("Actual main or support job level is too low"),
                "{label} names the real level gate"
            );
            for expected in [
                "THF 65 | Main only; support caps at 37".to_string(),
                format!(
                    "Takes {percent}% of the ally's CE/VE across current enemies; overflow lost"
                ),
                format!("Recast {recast}s | Shared THF timer"),
                "Default ally: Guardian | Enter opens the party panel".to_string(),
                "Ready in 0s".to_string(),
            ] {
                assert!(
                    row.details.contains(&expected),
                    "{label} missing {expected}: {:?}",
                    row.details
                );
            }
        }
        // A THF at the earned cap: the same rows clear against a placed ally.
        let (mut play, _) = fixture(Job::Thief, true, false, true);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        for label in ["Accomplice", "Collaborator"] {
            let row = rows
                .iter()
                .find(|r| r.label == label)
                .expect("ordinary transfer row");
            assert_eq!(
                row.blocker, None,
                "{label} clears with an earned THF 65 and a placed ally"
            );
            assert!(row.details.iter().any(|d| d == "Ready in 0s"));
        }
        // Both rows read the one shared THF clock.
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        let mut cp = play.snapshot(scene);
        assert!({
            let cp = cp.data_mut();
            cp.party_abilities.begin(Ability::Collaborator, cp.career)
        }
        .is_ok());
        play.restore(cp.clone(), scene).unwrap();
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        for label in ["Accomplice", "Collaborator"] {
            let row = rows
                .iter()
                .find(|r| r.label == label)
                .expect("ordinary transfer row");
            assert_eq!(
                row.blocker.as_deref(),
                Some("Party ability is recharging"),
                "{label} reads the shared THF clock"
            );
            assert!(
                row.details.iter().any(|d| d == "Ready in 60s"),
                "{label} paints the shared remainder: {:?}",
                row.details
            );
        }
    }

    #[test]
    fn jab9_transfer_rows_open_the_party_panel_preselected_and_use_the_real_transfer() {
        use ui::game::Modal;
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        assert!(play.command(Command::Engage));
        let mut cp = play.snapshot(scene);
        {
            let cp = cp.data_mut();
            cp.enmity
                .claim(TARGET, 2, 1000, 2000, scene, cp.area_identity)
        }
        .unwrap();
        play.restore(cp.clone(), scene).unwrap();
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let accomplice = rows
            .iter()
            .find(|r| r.label == "Accomplice")
            .expect("Accomplice row")
            .id;
        play.ability_choice = Some(accomplice);
        play.key(KeyCode::Enter, false);
        let Some(Modal::PartyAbilities {
            selected, member, ..
        }) = play.game_modal()
        else {
            panic!("the row opens the ordinary party panel");
        };
        assert_eq!(selected, Ability::Accomplice.id());
        assert_eq!(member, Some(Member::SanDoriaGuardian as u8));
        assert_eq!(play.party_ability_choice, Some(Ability::Accomplice));
        let player = play.enmity.entry(TARGET, 0).unwrap_or((0, 0));
        assert_eq!(play.enmity.entry(TARGET, 2), Some((1000, 2000)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.enmity.entry(TARGET, 2), Some((500, 1000)));
        assert_eq!(
            play.enmity.entry(TARGET, 0),
            Some((player.0 + 500, player.1 + 1000))
        );
        assert_eq!(play.party_abilities.cooldown(Ability::Collaborator), 18000);
        play.key(KeyCode::Escape, false);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let collaborator = rows
            .iter()
            .find(|r| r.label == "Collaborator")
            .expect("Collaborator row")
            .id;
        play.ability_choice = Some(collaborator);
        play.key(KeyCode::Enter, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::PartyAbilities { selected, .. })
                if selected == Ability::Collaborator.id()
        ));
        // A failed gate still opens the panel and reaches the real refusal
        // without paying either shared clock.
        let (mut play, _) = fixture(Job::Warrior, true, false, true);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let accomplice = rows
            .iter()
            .find(|r| r.label == "Accomplice")
            .expect("Accomplice row")
            .id;
        play.ability_choice = Some(accomplice);
        play.key(KeyCode::Enter, false);
        let Some(Modal::PartyAbilities {
            selected,
            member,
            rows: panel_rows,
            ..
        }) = play.game_modal()
        else {
            panic!("the row still opens the panel to name the refusal");
        };
        assert_eq!(selected, Ability::Accomplice.id());
        assert_eq!(member, Some(Member::SanDoriaGuardian as u8));
        assert!(panel_rows.iter().any(|r| r.id == Ability::Accomplice.id()
            && r.blocker.as_deref() == Some("Actual main or support job level is too low")));
        let refused = play.game_modal().unwrap();
        assert!(!play.modal_input(&refused, Hit::UsePartyAbility(3, Some(2))));
        assert_eq!(play.party_abilities.cooldown(Ability::Accomplice), 0);
        assert_eq!(play.party_abilities.cooldown(Ability::Collaborator), 0);
    }

    #[test]
    fn eab1_ui_proof_export() {
        let Some(output) = std::env::var_os("FFXI_EAB1_PROOF_OUTPUT") else {
            return;
        };
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let output = asset_cache::proof_output::Output::create(
            std::path::Path::new(&output),
            &workspace.join("target"),
            &workspace.join(".git"),
        )
        .expect("exclusive absolute output below workspace target");
        let gpu = renderer::Headless::new().expect("requested UI proof needs GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, format);
        let mut overlay = renderer::overlay::OverlayRenderer::new(&gpu.device, format);
        let mut notes=String::from("EAB1 normal SceneHud/font, native Headless GPU composites; synthetic cap50 WAR/cap65 THF earned-history and real stable recruited/placed Member fixtures. Empty background; no terrain, DAT/profile writes, retail-completeness or human-review claim.\n");
        for ability in Ability::ALL {
            for locked in [false, true] {
                let (mut play, scene) = fixture(
                    if ability.is_transfer() {
                        Job::Thief
                    } else {
                        Job::Warrior
                    },
                    true,
                    false,
                    ability.is_transfer(),
                );
                if ability == Ability::Provoke {
                    assert!(play.command(Command::SelectTarget(Some(TARGET))));
                }
                if locked {
                    let mut cp = play.snapshot(scene);
                    {
                        let cp = cp.data_mut();
                        cp.party_abilities.begin(ability, cp.career)
                    }
                    .unwrap();
                    play.restore(cp.clone(), scene).unwrap();
                }
                choose(&mut play, ability);
                let member = if ability.is_transfer() { Some(2) } else { None };
                assert_eq!(
                    play.party_ability_reason(ability, member.map(|m| Member::decode(m).unwrap()))
                        .is_some(),
                    locked
                );
                let mut hud = crate::load_hud().unwrap();
                for size in [(640, 480), (1280, 720)] {
                    let canvas = hud
                        .update_game(play.game_ui_model("EAB1 UI proof"), size, 1.)
                        .unwrap();
                    overlay
                        .upload(
                            &gpu.device,
                            &gpu.queue,
                            (canvas.width, canvas.height),
                            &canvas.pixels,
                        )
                        .unwrap();
                    let visible = hud.visible_lines().join("\n");
                    for a in Ability::ALL {
                        assert!(visible.contains(a.name()));
                    }
                    assert_eq!(
                        hud.modal_hit_center(Hit::UsePartyAbility(ability.id(), member))
                            .is_none(),
                        locked
                    );
                    let frame = world.render_offscreen_with_overlays(
                        &gpu.device,
                        &gpu.queue,
                        (Mat4::IDENTITY, Vec3::ZERO),
                        size,
                        &mut [],
                        &[&overlay],
                    );
                    assert!(frame.non_background_count() > 1000);
                    let name = format!(
                        "eab1-{}-{}-{}x{}",
                        ability.id(),
                        if locked { "locked" } else { "usable" },
                        size.0,
                        size.1
                    );
                    output
                        .write(&format!("{name}.png"), &frame.png_bytes())
                        .unwrap();
                    output
                        .write(&format!("{name}.txt"), visible.as_bytes())
                        .unwrap();
                    notes.push_str(&format!(
                        "{name}.png ability={} member={member:?}\n",
                        ability.name()
                    ));
                }
            }
        }
        output.write("proof.txt", notes.as_bytes()).unwrap();
    }

    #[test]
    fn s3m_sub_target_provoke_transfer_and_party_cure_use_host_commands() {
        use super::super::{sub_target::SubAction, SubCandidate};
        use world_core::spellbook::Spell;
        // Provoke <st>: Shift+Enter on the panel row chooses the enemy; Enter
        // selects it and uses the ordinary command.
        let (mut play, _) = fixture(Job::Warrior, true, false, true);
        assert_eq!(play.selected_target, None);
        choose(&mut play, Ability::Provoke);
        assert_eq!(
            play.sub_target_key(KeyCode::Enter, true, false),
            Some(KeyAction::Handled)
        );
        assert_eq!(play.party_ability_choice, None);
        let sub = play.sub_target().unwrap();
        assert_eq!(sub.action, SubAction::PartyAbility(Ability::Provoke));
        assert_eq!(sub.candidate, SubCandidate::Npc(TARGET));
        assert!(play.sub_target_key(KeyCode::Enter, false, false).is_some());
        assert_eq!(play.selected_target, Some(TARGET));
        assert!(play.party_abilities.cooldown(Ability::Provoke) > 0);
        assert!(play.sub_target().is_none());
        // Accomplice <st>: the candidates are the placed living members; the
        // marked member receives the transfer through `UsePartyAbility`.
        let (mut play, scene) = fixture(Job::Thief, true, false, true);
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        assert!(play.command(Command::Engage));
        let mut cp = play.snapshot(scene);
        {
            let cp = cp.data_mut();
            cp.enmity
                .claim(TARGET, 2, 1000, 2000, scene, cp.area_identity)
        }
        .unwrap();
        play.restore(cp.clone(), scene).unwrap();
        choose(&mut play, Ability::Accomplice);
        play.sub_target_key(KeyCode::Enter, true, false);
        let mut seen = Vec::new();
        for _ in 0..4 {
            let candidate = play.sub_target().unwrap().candidate;
            assert!(matches!(candidate, SubCandidate::Member(_)));
            seen.push(candidate);
            play.sub_target_key(KeyCode::Tab, false, false);
        }
        assert!(seen.contains(&SubCandidate::Member(Member::SanDoriaGuardian)));
        assert!(seen.contains(&SubCandidate::Member(Member::SanDoriaHealer)));
        while play.sub_target().unwrap().candidate != SubCandidate::Member(Member::SanDoriaGuardian)
        {
            play.sub_target_key(KeyCode::Tab, false, false);
        }
        assert_eq!(play.sub_target_mark().unwrap().range, 15.);
        play.sub_target_key(KeyCode::Enter, false, false);
        assert_eq!(play.enmity.entry(TARGET, 2), Some((500, 1000)));
        // Party Cure <st> from the K magic list: yourself and both placed
        // members; plain C keeps casting at the menu's chosen member.
        let (mut play, _) = fixture(Job::WhiteMage, true, false, true);
        let cure = play
            .real_magic
            .spells()
            .iter()
            .position(|s| *s == Spell::Cure)
            .unwrap();
        play.key(KeyCode::KeyK, false);
        play.career_choice = Some(PlayState::choose_magic_index(cure));
        assert_eq!(play.sub_target_key(KeyCode::KeyC, false, false), None);
        play.sub_target_key(KeyCode::KeyC, true, false);
        assert_eq!(play.career_choice, None);
        let sub = play.sub_target().unwrap();
        assert_eq!(
            (sub.action, sub.candidate),
            (SubAction::Spell(Spell::Cure), SubCandidate::Own)
        );
        let candidates = play.sub_candidates(SubAction::Spell(Spell::Cure));
        assert_eq!(candidates.len(), 3);
        for m in [Member::SanDoriaGuardian, Member::SanDoriaHealer] {
            assert!(candidates.contains(&SubCandidate::Member(m)));
        }
        // Cura is centred on its caster: only yourself.
        assert_eq!(
            play.sub_candidates(SubAction::Spell(Spell::Cura)),
            vec![SubCandidate::Own]
        );
        while play.sub_target().unwrap().candidate != SubCandidate::Member(Member::SanDoriaHealer) {
            play.sub_target_key(KeyCode::Tab, false, false);
        }
        let blocker = play.real_spell_blocker_for(Spell::Cure, Some(Member::SanDoriaHealer));
        let accepted = play.confirm_sub_target();
        assert_eq!(accepted, blocker.is_none());
        if accepted {
            let cast = play.real_magic.cast().unwrap();
            assert_eq!(
                (cast.spell, cast.friend),
                (Spell::Cure, Some(Member::SanDoriaHealer))
            );
        } else {
            assert_eq!(play.notice.as_deref(), blocker);
        }
    }
}
