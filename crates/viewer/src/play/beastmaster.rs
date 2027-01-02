//! Native Beastmaster controls project actual host costs, recipients and sources.
use super::*;
use world_core::{
    artifact_chains::Piece, beastmaster as bst, beastmaster_gear as gear,
    beastmaster_rewards::Merit,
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
/// The menu id of a Ready command: the first jugs' keep 460-471, the later
/// ones are 9400 and on.
fn ready_menu(m: bst::MoveId) -> u16 {
    match m as u16 {
        n @ 100..=111 => 360 + n,
        n => 9300 + n,
    }
}
pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(a) = bst::Ability::EVERY
        .into_iter()
        .find(|a| 409 + *a as u16 == id)
    {
        return Some(Command::UseBeastmasterAbility(a));
    }
    if let Some(m) = Merit::EVERY.into_iter().find(|m| 429 + *m as u16 == id) {
        return Some(Command::SpendBeastmasterMerit(m));
    }
    if id == 439 {
        return Some(Command::RespecBeastmasterMerits);
    }
    if id == 420 {
        return Some(Command::ScanBeastmaster);
    }

    if let Some(s) = id
        .checked_sub(440)
        .and_then(|i| gear::supplies().get(usize::from(i)))
    {
        return Some(Command::BuyBeastmasterSupply(s.item));
    }
    if let Some(p) = Piece::EVERY.into_iter().find(|p| 453 + *p as u16 == id) {
        return Some(Command::ClaimBeastmasterArtifact(p));
    }
    if let Some(m) = bst::MoveId::READY
        .into_iter()
        .find(|m| ready_menu(*m) == id)
    {
        return Some(Command::UseBeastmasterReady(m));
    }
    (id == 472).then_some(Command::LearnBeastmasterQuestedAxe)
}
impl PlayState {
    pub(super) fn beastmaster_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Beastmaster)
            || self.career.support().selected() == Some(world_core::jobs::Job::Beastmaster)
    }
    pub(super) fn beastmaster_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.beastmaster_rows_available() {
            return Vec::new();
        }
        let online = |reason: Option<&'static str>| {
            if self.online() {
                reason.map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            }
        };
        let mut rows:Vec<_>=bst::Ability::EVERY.into_iter().map(|a|ui::game::AbilityChoice{
            id:409+a as u16,label:a.label().into(),blocker:online(self.beastmaster_ability_blocker(a)),
            cancel_blocker:Some("Paid recast remains spent".into()),details:vec![
                format!("Level {} | Ready in {}s | Active {}s",a.definition().level,self.beastmaster.recast(a).div_ceil(60),self.beastmaster.remaining(a).div_ceil(60)),
                match a{
                    bst::Ability::Familiar=>"Main only; shared one-hour clock; pet maximum HP improves without a current-HP refill",
                    bst::Ability::Charm=>"Charm a living animal; it keeps its current HP",
                    bst::Ability::Gauge=>"Assess the selected animal before attempting Charm",
                    bst::Ability::Reward=>"Consumes one equipped pet food; heals or cleanses your pet",
                    bst::Ability::CallBeast=>"Main only; consumes one equipped jug when a new pet can be called",
                    bst::Ability::Sic=>"Charmed pet chooses a supported family move; spends all current pet TP",
                    bst::Ability::Tame=>"Calm the selected animal",
                    bst::Ability::Snarl=>"Transfers your enmity to your living pet",
                    bst::Ability::FeralHowl=>"Earned merit; terrifies the selected hostile within range and sight",
                    bst::Ability::KillerInstinct=>"Earned merit; supports nearby party members against the pet family's prey",
                }.into(),
                format!("Ammo: {}",self.inventory.equipped(world_core::loadout::Slot::Ammo).map_or("Empty",|i|i.label())),
            ],
        }).collect();
        rows.push(ui::game::AbilityChoice {
            id: 420,
            label: "Wide Scan".into(),
            blocker: online(self.beastmaster_scan_blocker()),
            cancel_blocker: None,
            details: vec![
                format!(
                    "Range {}m | {} visible hostiles",
                    bst::wide_scan(self.career) as u16,
                    self.beastmaster_scan().len()
                ),
                "Lists nearby enemies in the battle log".into(),
            ],
        });
        if let Some(jug) = self.beastmaster.jug() {
            rows.extend(bst::jug_moves(jug).iter().map(|m| {
                let d = m.definition();
                ui::game::AbilityChoice {
                    id: ready_menu(*m),
                    label: format!("Ready: {}", m.label()),
                    blocker: online(self.beastmaster_ready_blocker(*m)),
                    cancel_blocker: Some("Interruption retains paid TP and charges".into()),
                    details: vec![
                        format!(
                            "{} charges | {}/3 available | Next in {}s",
                            d.charges,
                            self.beastmaster.charges(),
                            self.beastmaster.charge_remaining().div_ceil(60)
                        ),
                        format!(
                            "Pet TP {}/3000 | Requires1000; spends all current TP",
                            self.pets.player().tp()
                        ),
                        if d.area {
                            "Affects actual eligible recipients within range and sight".into()
                        } else {
                            "Bound to this pet and the accepted target".into()
                        },
                    ],
                }
            }));
        }
        if self.career.main() == Some(world_core::jobs::Job::Beastmaster) {
            rows.extend(Merit::EVERY.into_iter().map(|m| ui::game::AbilityChoice {
                id: 429 + m as u16,
                label: format!("{} {}/5", m.label(), self.beastmaster_rewards.rank(m)),
                blocker: online(self.beastmaster_merit_blocker(m)),
                cancel_blocker: Some("Use Respec Beastmaster merits".into()),
                details: vec![
                    format!(
                        "Earned main 75 | Group {} {}/10 | Unspent {}",
                        m.group(),
                        self.beastmaster_rewards.spent_group(m.group()),
                        self.merits.points()
                    ),
                    "Spend one earned merit point at the home job station".into(),
                ],
            }));
            if self.beastmaster_rewards.spent() > 0 {
                rows.push(ui::game::AbilityChoice {
                    id: 439,
                    label: "Respec Beastmaster merits".into(),
                    blocker: online(self.beastmaster_merit_respec_blocker()),
                    cancel_blocker: None,
                    details: vec![
                        "Refunds spent merit points; keeps artifacts and current recasts".into(),
                    ],
                });
            }
            rows.extend(gear::supplies().iter().enumerate().map(|(i, s)| {
                ui::game::AbilityChoice {
                    id: 440 + i as u16,
                    label: format!("Buy {}", s.item.label()),
                    blocker: online(self.beastmaster_supply_blocker(s.item)),
                    cancel_blocker: None,
                    details: vec![
                        format!(
                            "Valeriano | {} gil | Owned {}/{}",
                            s.price,
                            self.inventory.count(s.item),
                            world_core::inventory::stack_limit(s.item)
                        ),
                        format!("Equip in Ammo | Minimum level{}", s.level),
                        "One paid unit per purchase; no resale".into(),
                    ],
                }
            }));
            rows.extend(gear::tables().iter().map(|s| ui::game::AbilityChoice {
                id: 453 + s.piece as u16,
                label: format!("Earn {}", s.item.label()),
                blocker: online(self.beastmaster_artifact_blocker(s.piece)),
                cancel_blocker: None,
                details: vec![
                    format!(
                        "Main BST {} | {} in {}",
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
                id: 472,
                label: "Learn Quested Axe skill".into(),
                blocker: online(self.beastmaster_quested_axe_blocker()),
                cancel_blocker: None,
                details: vec![
                    "Earned main BST 75 | Axe 250 | Home station | 12000 gil".into(),
                    "Learn permanently".into(),
                ],
            });
        }
        rows
    }
    pub(super) fn beastmaster_artifact_line(&self) -> Option<String> {
        let s = gear::next(self.beastmaster_rewards)?;
        let readiness = self
            .beastmaster_artifact_blocker(s.piece)
            .unwrap_or("Press E here or choose the artifact action");
        Some(format!(
            "Artifact {} (Lv{}) | {} in {}: {readiness}",
            s.item.label(),
            s.level,
            s.source,
            location_name(s.area)
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beastmaster_wide_routes_are_unique_and_do_not_alias_the_old_drk_scrolls_or_pet_commands() {
        let mut ids = std::collections::BTreeSet::new();
        for a in bst::Ability::EVERY {
            let id = 409 + a as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::UseBeastmasterAbility(a)));
            assert_eq!(menu_command(id + 256), None);
        }
        for m in bst::MoveId::READY {
            let id = ready_menu(m);
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::UseBeastmasterReady(m)));
        }
        for m in Merit::EVERY {
            let id = 429 + m as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::SpendBeastmasterMerit(m)));
        }
        for (i, s) in gear::supplies().iter().enumerate() {
            let id = 440 + i as u16;
            assert!(ids.insert(id));
            assert_eq!(
                menu_command(id),
                Some(Command::BuyBeastmasterSupply(s.item))
            );
        }
        for p in Piece::EVERY {
            let id = 453 + p as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::ClaimBeastmasterArtifact(p)));
        }
        assert_eq!(menu_command(439), Some(Command::RespecBeastmasterMerits));
        assert_eq!(menu_command(420), Some(Command::ScanBeastmaster));
        assert_eq!(menu_command(472), Some(Command::LearnBeastmasterQuestedAxe));
        for id in [
            0,
            255,
            400,
            401,
            402,
            403,
            404,
            429,
            473,
            600,
            610,
            u16::MAX,
        ] {
            assert_eq!(menu_command(id), None);
        }
        for s in world_core::dark_magic::Spell::EVERY {
            let id = 599 + s as u16;
            assert_eq!(
                super::super::martial_jobs::menu_command(id),
                Some(Command::BuyDarkScroll(s))
            );
            assert_eq!(super::super::pets::menu_command(id), None);
            assert_eq!(menu_command(id), None);
        }
    }
    fn source_fixture(job: world_core::jobs::Job, actor: u32, name: &str) -> PlayState {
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
                    id: actor,
                    source_row: 1,
                    name: name.into(),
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
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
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

        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = 0;
        let mut wallet = cp.wallet.prepare().encode();
        wallet[16..20].copy_from_slice(&100000u32.to_le_bytes());
        cp.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
        authority.restore(cp.clone()).unwrap();
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
    }
    #[test]
    fn existing_dark_scroll_purchase_uses_real_paid_wide_ui_without_pet_interception() {
        use ui::game::Hit;
        let mut play = source_fixture(
            world_core::jobs::Job::DarkKnight,
            world_core::dark_magic::SUPPLIER,
            "Endracion",
        );
        play.open_abilities();
        let spell = world_core::dark_magic::Spell::AbsorbStr;
        let id = 599 + spell as u16;
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
        let shown = play.game_modal().unwrap();
        let gil = play.wallet.gil();
        assert!(play.modal_input(&shown, Hit::UseAbility(id)));
        assert_eq!(play.inventory.count(spell.scroll_item()), 1);
        assert_eq!(play.wallet.gil(), gil - spell.definition().price);
        assert!(!play.pets.used());
        let paid = play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA);
        assert!(!play.modal_input(&shown, Hit::UseAbility(id)));
        assert_eq!(
            play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA),
            paid
        );
        let second = world_core::dark_magic::Spell::AbsorbDex;
        let next = 599 + second as u16;
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(next)));
        play.abilities_key(KeyCode::Enter);
        assert_eq!(play.inventory.count(second.scroll_item()), 1);
        assert_eq!(
            play.wallet.gil(),
            gil - spell.definition().price - second.definition().price
        );
    }
    #[test]
    fn beastmaster_supplier_to_ammo_to_call_beast_uses_real_ui_payment_and_last_unit() {
        use ui::game::{Hit, Modal};
        use world_core::{inventory::Item, jobs::Job, loadout::Slot};
        let mut play = source_fixture(Job::Beastmaster, gear::SUPPLIER, "Valeriano");
        play.open_abilities();
        let rows = match play.game_modal().unwrap() {
            Modal::Abilities { rows, .. } => rows,
            _ => panic!("missing BST abilities"),
        };
        let ids: std::collections::BTreeSet<_> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), rows.len());
        let gil = play.wallet.gil();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(440)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(440)));
        assert_eq!(play.inventory.count(Item::CarrotBroth), 1);
        assert_eq!(
            play.wallet.gil(),
            gil - gear::supply(Item::CarrotBroth).unwrap().price
        );
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::GearSlot(Slot::Ammo as u8)));
        assert!(play.modal_input(
            &play.game_modal().unwrap(),
            Hit::ChooseWeapon(Some(Item::CarrotBroth as u32))
        ));
        let gear = play.game_modal().unwrap();
        let Modal::Equipment { details, .. } = &gear else {
            panic!("missing Ammo panel")
        };
        assert!(!details.join(" ").contains("DMG"));
        assert!(!details.join(" ").contains("Delay"));
        assert!(play.modal_input(&gear, Hit::Equip(Some(Item::CarrotBroth as u32))));
        assert_eq!(play.inventory.equipped(Slot::Ammo), Some(Item::CarrotBroth));
        play.open_abilities();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(414)));
        let call = play.game_modal().unwrap();
        assert_eq!(
            play.beastmaster_ability_blocker(bst::Ability::CallBeast),
            None,
            "actual Call Beast readiness, notice: {:?}",
            play.notice
        );
        assert!(
            play.modal_input(&call, Hit::UseAbility(414)),
            "{:?}",
            play.notice
        );
        assert!(play.pets.player().alive());
        assert_eq!(play.inventory.count(Item::CarrotBroth), 0);
        assert_eq!(play.inventory.equipped(Slot::Ammo), None);
        let paid = play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA);
        assert!(!play.modal_input(&call, Hit::UseAbility(414)));
        assert_eq!(
            play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA),
            paid
        );
        for id in [430, 454, 472] {
            let forged = Modal::Abilities {
                selected: id,
                rows: vec![ui::game::AbilityChoice {
                    id,
                    label: "Untrusted action".into(),
                    details: Vec::new(),
                    blocker: None,
                    cancel_blocker: None,
                }],
            };
            assert!(!play.modal_input(&forged, Hit::UseAbility(id)));
            assert_eq!(
                play.snapshot(world_core::campaign::SOUTHERN_SAN_DORIA),
                paid
            );
        }
        assert!(world_core::job_access::enabled(Job::Bard));
    }
}
