//! Native Dragoon controls use the same host-owned costs and wyvern state.
use super::*;
use world_core::{
    artifact_chains::Piece, dragoon as drg, dragoon_gear as gear, dragoon_rewards::Merit,
};
fn location_name(area: u16) -> &'static str {
    match area {
        230 => "Southern San d'Oria",
        143 => "Palborough Mines",
        162 => "Castle Zvahl Keep",
        195 => "The Eldieme Necropolis",
        145 => "Giddeus",
        _ => "the marked location",
    }
}
pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(a) = drg::Ability::EVERY
        .into_iter()
        .find(|a| 479 + *a as u16 == id)
    {
        return Some(Command::UseDragoonAbility(a));
    }
    if let Some(m) = Merit::EVERY.into_iter().find(|m| 489 + *m as u16 == id) {
        return Some(Command::SpendDragoonMerit(m));
    }
    if id == 499 {
        return Some(Command::RespecDragoonMerits);
    }
    if id == 500 {
        return Some(Command::BuyDragoonSupply(
            world_core::inventory::Item::Angon,
        ));
    }
    if let Some(p) = Piece::EVERY.into_iter().find(|p| 500 + *p as u16 == id) {
        return Some(Command::ClaimDragoonArtifact(p));
    }
    (id == 507).then_some(Command::LearnDragoonQuestedPolearm)
}
impl PlayState {
    pub(super) fn dragoon_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Dragoon)
            || self.career.support().selected() == Some(world_core::jobs::Job::Dragoon)
    }
    pub(super) fn dragoon_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.dragoon_rows_available() {
            return Vec::new();
        }
        let online = |reason: Option<&'static str>| {
            if self.online() {
                reason.map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            }
        };
        let pet = self.pets.player();
        let wyvern = if pet.kind() == Some(world_core::pets::Kind::Wyvern) && pet.alive() {
            format!(
                "Wyvern HP {}/{} | MP {}/{} | TP {} | {}",
                pet.hp(),
                pet.caps().hp,
                pet.mp(),
                pet.caps().mp,
                pet.tp(),
                drg::mode(self.career).key()
            )
        } else {
            "No living wyvern".into()
        };
        let mut rows:Vec<_>=drg::Ability::EVERY.into_iter().map(|a|ui::game::AbilityChoice{
            id:479+a as u16,label:a.label().into(),blocker:online(self.dragoon_ability_blocker(a)),cancel_blocker:Some("Paid recast remains spent".into()),details:vec![
                format!("Level {} | Ready in {}s",a.definition().level,self.dragoon.recast(a).div_ceil(60)),
                match a {
                    drg::Ability::SpiritSurge=>"Absorb your wyvern's current strength, HP and TP; shares the one-hour recast",
                    drg::Ability::CallWyvern=>"Main only; call one wyvern when your pet slot is empty",
                    drg::Ability::Dismiss=>"Dismiss your wyvern; full HP makes Call Wyvern ready again",
                    drg::Ability::AncientCircle=>"Protect nearby party members against dragons",
                    drg::Ability::Jump=>"Jump at the selected enemy within 10m and sight",
                    drg::Ability::SpiritLink=>"Spend your HP to heal and cleanse your wyvern within 20m",
                    drg::Ability::HighJump=>"Attack the selected enemy within 10m and reduce your enmity",
                    drg::Ability::SuperJump=>"Temporarily evade enemy attacks with your wyvern",
                    drg::Ability::DeepBreathing=>"Strengthen the next eligible wyvern breath",
                    drg::Ability::Angon=>"Spend one equipped Angon within 15m to lower the enemy's defense",
                }.into(),wyvern.clone(),
                if a==drg::Ability::SpiritLink {format!("HP payment {} | Player HP {}",self.dragoon_spirit_link_hp_cost(),self.health.hp)}
                else if a==drg::Ability::SpiritSurge {format!("Active {}s",self.dragoon.surge_remaining().div_ceil(60))}
                else if a==drg::Ability::AncientCircle {format!("Active {}s",self.dragoon.circle_remaining().div_ceil(60))}
                else if a==drg::Ability::DeepBreathing {format!("Active {}s",self.dragoon.deep_breathing_remaining().div_ceil(60))}
                else {format!("Ammo: {}",self.inventory.equipped(world_core::loadout::Slot::Ammo).map_or("Empty",|i|i.label()))},
            ],
        }).collect();
        if self.career.main() == Some(world_core::jobs::Job::Dragoon) {
            rows.extend(Merit::EVERY.into_iter().map(|m| ui::game::AbilityChoice {
                id: 489 + m as u16,
                label: format!("{} {}/5", m.label(), self.dragoon_rewards.rank(m)),
                blocker: online(self.dragoon_merit_blocker(m)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    format!(
                        "Main 75 | Group {} {}/10 | Unspent {}",
                        m.group(),
                        self.dragoon_rewards.spent_group(m.group()),
                        self.merits.points()
                    ),
                    "Spend one earned merit point at the home job station".into(),
                ],
            }));
            if self.dragoon_rewards.spent() > 0 {
                rows.push(ui::game::AbilityChoice{id:499,label:"Respec Dragoon merits".into(),blocker:online(self.dragoon_merit_respec_blocker()),cancel_blocker:Some("No active effect".into()),details:vec!["Refund spent merit points; keep artifacts, learned skills and current recasts".into()]});
            }
            let supply =
                gear::supply(world_core::inventory::Item::Angon).expect("fixed Angon supply");
            rows.push(ui::game::AbilityChoice {
                id: 500,
                label: "Buy Angon".into(),
                blocker: online(self.dragoon_supply_blocker(supply.item)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    format!(
                        "Valeriano | {} gil | Owned {}/{}",
                        supply.price,
                        self.inventory.count(supply.item),
                        world_core::inventory::stack_limit(supply.item)
                    ),
                    "Main DRG 75 | Equip in Ammo | One spent per Angon use".into(),
                ],
            });
            rows.extend(gear::tables().iter().map(|s| ui::game::AbilityChoice {
                id: 500 + s.piece as u16,
                label: format!(
                    "Earn {}",
                    if s.piece == Piece::Hands {
                        "Drachen Fng. Gnt."
                    } else {
                        s.item.label()
                    }
                ),
                blocker: online(self.dragoon_artifact_blocker(s.piece)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    s.item.label().into(),
                    format!(
                        "Main DRG {} | {} in {}",
                        s.level,
                        s.source,
                        location_name(s.area)
                    ),
                    if let Some(key) = s.key {
                        format!("Coffer requires one {}", key.label())
                    } else if s.route == world_core::artifact_chains::Route::Encounter {
                        "Defeat this enemy to earn the artifact".into()
                    } else {
                        "Speak with this character within range and sight".into()
                    },
                    "Each piece can be earned once".into(),
                ],
            }));
            rows.push(ui::game::AbilityChoice {
                id: 507,
                label: "Learn Impulse Drive".into(),
                blocker: online(self.dragoon_quested_polearm_blocker()),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    "Main DRG 75 | Polearm 240 | Home station | 12000 gil".into(),
                    "Learn permanently".into(),
                ],
            });
        }
        rows
    }
    pub(super) fn dragoon_artifact_line(&self) -> Option<String> {
        let s = gear::next(self.dragoon_rewards)?;
        Some(format!(
            "Artifact {} (Lv{}) | {} in {}: {}",
            s.item.label(),
            s.level,
            s.source,
            location_name(s.area),
            self.dragoon_artifact_blocker(s.piece)
                .unwrap_or("Press E here or choose the artifact action")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source_fixture() -> PlayState {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::{Campaign, SOUTHERN_SAN_DORIA},
            jobs::Career,
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: SOUTHERN_SAN_DORIA,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: gear::SUPPLIER,
                    source_row: 1,
                    name: "Valeriano".into(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            SOUTHERN_SAN_DORIA,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_clouds_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career =
            Career::start_campaign_encounters(world_core::jobs::Job::Dragoon, Campaign::SanDoria)
                .unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        // Numeric skills require the real companion-magic predecessor. Record
        // the completed introductory recruit without inviting another actor.
        cp.career
            .recruit_companion(world_core::party::Member::SanDoriaHealer)
            .unwrap();
        cp.party_battle = world_core::party_battle::State::adopt(cp.career).unwrap();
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

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle
                .attributes
                .adopt(cp.career, cp.inventory, true)
        }
        .unwrap();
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

        use world_core::{inventory::Item, limit_break as lb};
        let roster = cp.career.encode_roster_xp();
        let party = cp.career.saved_party();
        let mut career_bytes = {
            let cp = cp.data_mut();
            cp.career
                .encode(world_core::job_content::rules_for(cp.career).unwrap())
        }
        .unwrap();
        let rules = world_core::campaign::level_seventy_rules().unwrap();
        career_bytes[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        cp.career = Career::decode(&career_bytes, rules).unwrap();
        cp.career.restore_roster_xp(&roster).unwrap();
        cp.career.restore_party(party).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(70)
                    .unwrap()
                    - cp.career.xp_of(world_core::jobs::Job::Dragoon),
                rules,
            )
        }
        .unwrap();
        // Import the canonical completed first-four quest evidence through its
        // public codec, matching world-core's completed_fixture_progress record.
        // The fifth limit break below uses actual invitation/admission/report.
        let mut bytes = [0; lb::RECORD_SIZE];
        bytes[..8].copy_from_slice(b"FFXILIMT");
        bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&(lb::QUEST_ID | (2 << 8) | (15 << 10)).to_le_bytes());
        bytes[16..24].copy_from_slice(
            &(lb::identity()
                ^ lb::mountains::identity()
                ^ lb::crests::identity()
                ^ lb::clouds::identity())
            .to_le_bytes(),
        );
        bytes[24] = 2;
        bytes[25] = 2 | (7 << 2);
        bytes[26] = 2 | (7 << 2) | (5 << 5);
        bytes[27] = 15;
        cp.limit_break = lb::Progress::decode(&bytes, cp.career).unwrap();
        cp.royal_mission.adopt(true, true).unwrap();
        {
            let cp = cp.data_mut();

            cp.stars.adopt(cp.career, true, true)
        }
        .unwrap();
        assert!({
            let cp = cp.data_mut();

            cp.stars.accept(cp.career, true)
        }
        .unwrap());
        assert!(cp.inventory.add(Item::DragoonTestimony, 1));
        assert!({
            let cp = cp.data_mut();
            cp.stars.invite(cp.career, cp.inventory)
        });
        assert!({
            let cp = cp.data_mut();
            cp.stars.admit(
                &mut cp.career,
                lb::stars::DRAGOON_TRIAL.ordinal,
                &mut cp.inventory,
            )
        });
        assert!(cp.stars.engage());
        assert!(cp
            .stars
            .damage_resolved(true, lb::stars::DRAGOON_TRIAL.hp / 5));
        assert!({
            let cp = cp.data_mut();
            cp.stars.leave(&mut cp.career)
        }
        .unwrap());
        assert!({
            let cp = cp.data_mut();
            cp.stars.report(&mut cp.career)
        }
        .unwrap());
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    - cp.career.xp_of(world_core::jobs::Job::Dragoon),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle.reconcile_level(cp.career)
        };
        assert_eq!(cp.merits.earn(world_core::merits::POINTS_PER_EXCESS), 1);
        assert!({
            let cp = cp.data_mut();
            cp.dragoon_rewards
                .spend(cp.career, &mut cp.merits, Merit::Angon)
        }
        .unwrap());
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = 0;
        let mut wallet = cp.wallet.prepare().encode();
        wallet[16..20].copy_from_slice(&100000u32.to_le_bytes());
        cp.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
        authority.restore(cp.clone()).unwrap();
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
    }

    #[test]
    fn dragoon_wide_routes_are_unique_and_do_not_alias_earlier_jobs_or_pet_controls() {
        let mut ids = std::collections::BTreeSet::new();
        for a in drg::Ability::EVERY {
            let id = 479 + a as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::UseDragoonAbility(a)));
        }
        for m in Merit::EVERY {
            let id = 489 + m as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::SpendDragoonMerit(m)));
        }
        for p in Piece::EVERY {
            let id = 500 + p as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::ClaimDragoonArtifact(p)));
        }
        for id in [499, 500, 507] {
            assert!(ids.insert(id));
            assert!(menu_command(id).is_some());
        }
        for id in ids {
            assert!(super::super::beastmaster::menu_command(id).is_none());
            assert!(super::super::samurai::menu_command(id).is_none());
        }
        for id in [400, 404, 410, 472, 508, 529] {
            assert_eq!(menu_command(id), None);
        }
    }
    #[test]
    fn dragoon_actual_ui_buys_angon_equips_ammo_calls_once_and_refuses_targetless_angon() {
        use ui::game::{Hit, Modal};
        use world_core::{inventory::Item, loadout::Slot};
        let mut play = source_fixture();
        play.open_abilities();
        let gil = play.wallet.gil();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(500)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(500)));
        assert_eq!(play.inventory.count(Item::Angon), 1);
        assert_eq!(
            play.wallet.gil(),
            gil - gear::supply(Item::Angon).unwrap().price
        );
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::GearSlot(Slot::Ammo as u8)));
        assert!(play.modal_input(
            &play.game_modal().unwrap(),
            Hit::ChooseWeapon(Some(Item::Angon as u32))
        ));
        let shown = play.game_modal().unwrap();
        let Modal::Equipment { details, .. } = &shown else {
            panic!("missing Angon Ammo panel")
        };
        assert!(!details.join(" ").contains("DMG"));
        assert!(!details.join(" ").contains("Delay"));
        assert!(play.modal_input(&shown, Hit::Equip(Some(Item::Angon as u32))));
        assert_eq!(play.inventory.equipped(Slot::Ammo), Some(Item::Angon));
        play.open_abilities();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(481)));
        assert_eq!(play.dragoon_ability_blocker(drg::Ability::CallWyvern), None);
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(481)));
        assert_eq!(
            play.pets.player().kind(),
            Some(world_core::pets::Kind::Wyvern)
        );
        let paid = play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA);
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(481)));
        assert_eq!(
            play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA),
            paid
        );
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(489)));
        let before = play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA);
        assert!(play.dragoon_ability_blocker(drg::Ability::Angon).is_some());
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(489)));
        assert_eq!(
            play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA),
            before
        );
        assert_eq!(play.inventory.count(Item::Angon), 1);
    }

    /// The battle log names the wyvern in its hits (never the host's pet
    /// id), and keeps the name after the wyvern is dismissed.
    #[test]
    fn the_log_names_the_wyvern_in_its_hits() {
        use ui::game::Hit;
        use world_core::pets::{Recipient, Target};
        let mut play = source_fixture();
        play.open_abilities();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(481)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(481)));
        let wyvern = play.pets.player().recipient().unwrap();
        assert!(matches!(wyvern, Recipient::PlayerPet { .. }));
        assert_eq!(play.pet_name(wyvern), ("Wyvern".to_string(), false));
        let entry = world_core::battle::Entry {
            tick: 1,
            sequence: 1,
            kind: world_core::battle::Kind::PetHit {
                pet: wyvern,
                target: Target::Friendly(Recipient::Player),
                amount: 12,
                outgoing: true,
            },
            presentation: None,
        };
        let shown = play.render_battle(&[&entry]);
        assert_eq!(shown, ["Wyvern hits you: 12 HP."]);
        // Dismissed, the wyvern keeps its name in the log.
        play.update(Vec2::ZERO, 1. / 60.);
        play.command(Command::PetOrder(world_core::pets::Command::Dismiss));
        for _ in 0..120 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert!(!play.pets.player().present());
        assert_eq!(play.pet_name(wyvern), ("Wyvern".to_string(), false));
        // A pet never seen is "the pet".
        let other = Recipient::PlayerPet { generation: 999 };
        assert_eq!(play.pet_name(other), ("pet".to_string(), true));
        let shown = play.render_battle(&[&world_core::battle::Entry {
            kind: world_core::battle::Kind::PetHit {
                pet: other,
                target: Target::Friendly(Recipient::Player),
                amount: 3,
                outgoing: false,
            },
            ..entry
        }]);
        assert_eq!(shown, ["The pet takes 3 damage from you."]);
    }
}
