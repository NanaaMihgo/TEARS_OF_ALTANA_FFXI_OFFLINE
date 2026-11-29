//! Bounded PUP band acceptance. Career/cap/previous ownership inputs are explicit
//! earned-eligibility fixtures, not ordinary PUP selection, EXP farming or native
//! quest completion. Purchases, equipment, component and oil actions are real.
use super::puppetmaster_damage_record_tests::{capture, send, step, temporary};
use super::puppetmaster_gear_effects_record_tests::{restore, station};
use crate::{
    identity::{Appearance, CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{SaveStore, Snapshot},
    Host,
};
use std::{fs, path::PathBuf, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command},
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
    puppetmaster::Ability,
    puppetmaster_rewards::Component,
};
pub(super) fn root(label: &str) -> PathBuf {
    temporary(&format!(
        "pup-band-{label}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
pub(super) fn band(level: u8) -> Snapshot {
    let mut s = super::puppetmaster_master_actions_record_tests::eligible134();
    // Exact previous earned PUP EXP is restored through its existing bounded
    // roster record. This never exercises or bypasses ordinary job selection.
    let mut record = s.career.encode_roster_xp();
    let at = 16 + 4 * (Job::Puppetmaster as usize - world_core::jobs::JOB_COUNT - 1);
    record[at..at + 4].copy_from_slice(
        &world_core::campaign::progression()
            .unwrap()
            .threshold(level)
            .unwrap()
            .to_le_bytes(),
    );
    s.career.restore_roster_xp(&record).unwrap();
    assert_eq!(world_core::melee_skills::career_level(s.career), level);
    {
        let portable_data = s.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    let mut wallet = s.wallet.prepare().encode();
    wallet[16..20].copy_from_slice(&1_000_000u32.to_le_bytes());
    s.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
    let caps = s.resource_caps();
    s.health.hp = caps.hp;
    s.magic.mana = caps.mp;
    s.validate().unwrap();
    s
}
pub(super) fn source(s: Snapshot) -> (Box<Authority>, Snapshot) {
    let host = Box::new(restore(station(), s.clone()));
    let mut model = s.clone();
    model.zone = host.state().area.as_ref().unwrap().binding().scene;
    let saved = capture(&host, model.clone());
    (host, saved.clone())
}
fn acquire_prerequisites(s: &mut Snapshot, c: Component) {
    if matches!(c, Component::SoulsootherHead | Component::SpiritreaverHead) {
        for kit in [
            Component::ValoredgeKit,
            Component::SharpshotKit,
            Component::StormwakerKit,
        ] {
            assert!(s.puppetmaster_rewards.acquire_component(kit).unwrap());
        }
    }
}
#[test]
fn puppetmaster_fresh_host_gates_all_seven_incomplete_jobs_atomically_and_preserves_profile_bytes()
{
    let path = root("fresh-gate");
    fs::create_dir_all(&path).unwrap();
    let entry = CharacterEntry::load(&path);
    let mut host = Host::new(
        station(),
        entry.gate(),
        SaveStore::new(&path, world_core::campaign::SOUTHERN_SAN_DORIA),
    );
    let before = Box::new(host.checkpoint());
    // Every roster row is enabled now; the six jobs admitted after PUP are
    // still refused for a fresh character when the catalog lacks their policy.
    assert!(Job::ROSTER
        .into_iter()
        .all(|j| world_core::job_access::blocker(j).is_none()));
    let incomplete = [
        Job::Bard,
        Job::Ninja,
        Job::BlueMage,
        Job::Corsair,
        Job::Dancer,
        Job::Scholar,
    ];
    for job in incomplete {
        let reason = host.state().job_catalog_blocker(job).unwrap();
        assert!(reason.contains(job.label()), "{reason}");
        let profile =
            Profile::with_starting_job(format!("Gate{job:?}"), Appearance::Default, Some(job))
                .unwrap();
        let bytes = profile.encode();
        for campaign in [None, Some(world_core::campaign::Campaign::SanDoria)] {
            match host.prepare_initial_character(&profile, campaign, None) {
                Err(error) => assert_eq!(error, reason),
                Ok(_) => panic!("Incomplete {job:?} initialized"),
            }
            assert!(host.checkpoint() == *before);
            assert!(host.character.is_none());
            assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        }
        assert_eq!(Profile::decode(&bytes).unwrap(), profile);
        assert_eq!(profile.encode(), bytes);
    }
    let profile = Profile::with_starting_job(
        "CompleteWar".into(),
        Appearance::Default,
        Some(Job::Warrior),
    )
    .unwrap();
    let prepared = host
        .prepare_initial_character(
            &profile,
            Some(world_core::campaign::Campaign::SanDoria),
            None,
        )
        .unwrap();
    assert_eq!(
        prepared.checkpoint.as_ref().unwrap().career.main(),
        Some(Job::Warrior)
    );
    assert!(host.checkpoint() == *before);
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn puppetmaster_fresh_gate_does_not_regate_existing_profile_origin_or_saved_current_career() {
    for (index, origin) in [Job::Warrior, Job::Puppetmaster].into_iter().enumerate() {
        let path = root(&format!("old-profile-{index}"));
        let mut entry = CharacterEntry::load(&path);
        entry
            .create_with_starting_job("ExistingPup".into(), Appearance::Default, Some(origin))
            .unwrap();
        let profile = entry.view().profile.as_ref().unwrap().clone();
        let profile_bytes = profile.encode();
        let (host, model) = source(band(30));
        let saved = capture(&host, model);
        let store = Store::new(&path, &profile).unwrap();
        let journal = Journal::new(&profile, saved.clone())
            .unwrap()
            .first_commit();
        store.commit(None, &journal).unwrap();
        let original = fs::read(store.path()).unwrap();
        let mut cold = Host::new(station(), entry.gate(), SaveStore::new(&path, saved.zone));
        cold.continue_character(&mut entry).unwrap();
        assert_eq!(cold.state().career, saved.career);
        assert_eq!(cold.state().inventory, saved.inventory);
        assert_eq!(profile.encode(), profile_bytes);
        assert_eq!(fs::read(store.path()).unwrap(), original);
        fs::remove_dir_all(path).unwrap();
    }
}
#[test]
fn puppetmaster_actual_existing_war30_starter_cost_and_component_band_unlocks_no_grants_on_refusal()
{
    let mut s = super::beastmaster_record_tests::legacy_vendor();
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    s.career.change_main(Job::Warrior, context, rules).unwrap();
    // Explicit previously earned WAR30 eligibility via the actual career/rules
    // API. This is not an EXP-farming or ordinary PUP-selection claim.
    let earned = world_core::campaign::progression()
        .unwrap()
        .threshold(30)
        .unwrap();
    let missing = earned.checked_sub(s.career.xp_of(Job::Warrior)).unwrap();
    assert_eq!(s.career.award(missing, rules).unwrap(), missing);
    assert_eq!(world_core::melee_skills::career_level(s.career), 30);
    {
        let portable_data = s.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    s.health.hp = s.resource_caps().hp;
    s.magic.mana = s.resource_caps().mp;
    assert!(!s.puppetmaster_rewards.starter_earned());
    let (mut host, _) = source(s.clone());
    let hp = host.state().health;
    let mp = host.state().magic;
    let gil = host.state().wallet.gil();
    assert_eq!(
        world_core::melee_skills::career_level(host.state().career),
        30
    );
    assert!(send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.state().wallet.gil(), gil - 1000);
    assert_eq!(host.state().inventory.count(Item::Animator), 1);
    assert!(host.state().puppetmaster_rewards.starter_earned());
    assert_eq!(host.state().health, hp);
    assert_eq!(host.state().magic, mp);
    assert!(!send(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.state().wallet.gil(), gil - 1000);
    for (component, level, price) in [
        (Component::ValoredgeKit, 10, 3_000),
        (Component::SharpshotKit, 20, 6_000),
        (Component::StormwakerKit, 30, 10_000),
        (Component::SoulsootherHead, 40, 15_000),
        (Component::SpiritreaverHead, 50, 20_000),
    ] {
        assert_eq!((component.level(), component.price()), (level, price));
        let mut low = band(level - 1);
        acquire_prerequisites(&mut low, component);
        let (mut denied, _) = source(low.clone());
        let before = Box::new(denied.checkpoint());
        assert!(!send(
            &mut denied,
            Command::AcquirePuppetmasterComponent(component)
        ));
        assert!(denied.checkpoint() == *before);
        let mut ready = band(level);
        acquire_prerequisites(&mut ready, component);
        let (mut actual, _) = source(ready.clone());
        let gil = actual.state().wallet.gil();
        let items = actual.state().inventory;
        let hp = actual.state().health;
        assert!(send(
            &mut actual,
            Command::AcquirePuppetmasterComponent(component)
        ));
        assert_eq!(actual.state().wallet.gil(), gil - price);
        assert_eq!(actual.state().inventory, items);
        assert_eq!(actual.state().health, hp);
        assert!(actual.state().puppetmaster_rewards.owns(component));
        assert!(!send(
            &mut actual,
            Command::AcquirePuppetmasterComponent(component)
        ));
        assert_eq!(actual.state().wallet.gil(), gil - price);
    }
    assert!(host.state().puppetmaster_catalog_blocker().is_some());
}
fn shop(s: Snapshot, item: Item, price: u32, armor: bool) -> Box<Authority> {
    let (actor, ordinal, name) = if armor {
        (world_core::progression_armor::SUPPLIER, 248, "Graegham")
    } else {
        (world_core::midgame::COUMUNA, 244, "Coumuna")
    };
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == ordinal)
        .unwrap()
        .scene;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: actor,
                source_row: actor & 0xfff,
                name: name.into(),
                home: glam::Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    // Bounded exact source/price metadata fixture, not a complete stock catalog.
    let stock = Arc::new(
        world_core::area_shop::Definition::new(
            &area,
            actor,
            vec![world_core::area_shop::Offer {
                item,
                buy: price,
                sell: 0,
            }],
        )
        .unwrap(),
    );
    let authority = Authority::new_area(
        world_core::collision::CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        scene,
        area,
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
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
    .unwrap()
    .with_area_shop(stock)
    .unwrap();
    let (source, model) = source(s.clone());
    let outgoing = capture(&source, model);
    let journal =
        Journal::new(&Profile::new("BandShop".into()).unwrap(), outgoing.clone()).unwrap();
    let destination = crate::snapshot(
        authority.state(),
        scene,
        crate::saved_camera(&(outgoing.clone())),
    );
    let arrival = journal
        .arrive(outgoing.clone(), destination.clone())
        .unwrap();
    let mut actual = Box::new(authority);
    actual.restore(crate::checkpoint(&(arrival))).unwrap();
    // Ordinary supplier dialogue is a required service precondition. Arrival
    // only projects the supported town spawn; it does not open NPC services.
    assert!(send(&mut actual, Command::Interact));
    assert_eq!(actual.state().conversation.npc_id(), Some(actor));
    assert_eq!(actual.state().shop_open_blocker(actor), None);
    assert!(send(&mut actual, Command::OpenShop(actor)));
    let gil = actual.state().wallet.gil();
    assert!(send(
        &mut actual,
        Command::BuyShop {
            actor,
            item,
            count: 1
        }
    ));
    assert_eq!(actual.state().wallet.gil(), gil - price);
    assert_eq!(actual.state().inventory.count(item), 1);
    assert!(send(&mut actual, Command::CloseShop));
    actual
}
#[test]
fn puppetmaster_actual_ordinary_weapon_and_armor_band_stock_payment_and_equip_edges() {
    for (band_level, raw, required, price, armor) in [
        (15, 16407, 11, 1610, false),
        (40, 16399, 33, 15488, false),
        (50, 16419, 48, 24440, false),
        (60, 16420, 56, 32960, false),
        (70, 16422, 66, 45360, false),
        (75, 40076, 75, 101000, false),
        (20, 12601, 12, 826, true),
        (30, 12602, 28, 3586, true),
        (50, 12595, 48, 9991, true),
        (60, 12604, 53, 12061, true),
        (70, 13985, 70, 10150, true),
        (75, 40072, 75, 49300, true),
    ] {
        let item = Item::decode(raw).unwrap();
        let mut low = shop(band(required - 1), item, price, armor);
        let before = Box::new(low.checkpoint());
        let command = if armor {
            Command::EquipSlot {
                slot: if raw == 13985 {
                    Slot::Hands
                } else {
                    Slot::Body
                },
                item: Some(item),
            }
        } else {
            Command::EquipWeapon(Some(item))
        };
        assert!(!send(&mut low, command));
        assert!(low.checkpoint() == *before);
        let mut actual = shop(band(band_level), item, price, armor);
        let hp = actual.state().health;
        assert!(send(&mut actual, command));
        assert_eq!(actual.state().health, hp);
        if armor {
            assert!(world_core::physical::player(actual.state()).defense > 0);
        } else {
            assert_eq!(actual.state().inventory.weapon, Some(item));
            assert_eq!(actual.state().weapon_hands(), 2);
        }
    }
}
#[test]
fn puppetmaster_actual_oil15_30_50_payment_regen_not_instant_and_native_main_only_mask() {
    for (level, raw, price, power) in [
        (15, 18731, 100, 10),
        (30, 18732, 300, 20),
        (50, 18733, 600, 30),
    ] {
        let oil = Item::decode(raw).unwrap();
        let (mut denied, _) = source(band(level - 1));
        let before = Box::new(denied.checkpoint());
        assert!(!send(&mut denied, Command::BuyPuppetmasterSupply(oil)));
        assert!(denied.checkpoint() == *before);
        let (mut actual, _) = source(band(level));
        let gil = actual.state().wallet.gil();
        assert!(send(&mut actual, Command::BuyPuppetmasterSupply(oil)));
        assert_eq!(actual.state().wallet.gil(), gil - price);
        assert!(send(
            &mut actual,
            Command::EquipSlot {
                slot: Slot::Ammo,
                item: Some(oil)
            }
        ));
        assert!(send(
            &mut actual,
            Command::UsePuppetmasterAbility(Ability::Activate)
        ));
        step(&mut actual, 1);
        let mut cp = actual.checkpoint();
        assert_eq!(cp.pets.player_mut().receive_damage(50), 50);
        actual.restore(cp.clone()).unwrap();
        let hp = actual.state().pets.player().hp();
        assert!(send(
            &mut actual,
            Command::UsePuppetmasterAbility(Ability::Repair)
        ));
        assert_eq!(actual.state().inventory.count(oil), 0);
        assert_eq!(actual.state().pets.player().hp(), hp);
        step(&mut actual, 179);
        assert_eq!(actual.state().pets.player().hp(), hp);
        step(&mut actual, 1);
        assert_eq!(actual.state().pets.player().hp(), hp + power);
        assert_eq!(actual.state().wallet.gil(), gil - price);
        assert!(actual.state().puppetmaster.recast(Ability::Repair) > 0);
        let mut other = band(level);
        let rules = world_core::job_content::rules_for(other.career).unwrap();
        other
            .career
            .change_main(
                Job::Warrior,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap();
        assert!(!world_core::puppetmaster_gear::allowed(
            other.career,
            Slot::Ammo,
            oil
        ));
    }
}

fn earned_af(mut s: Snapshot) -> Snapshot {
    use world_core::artifact_chains::Piece;
    // Already-earned AF receipts/items are fixture inputs. Actual reports and
    // all88k fees/effects have independent checkpoint16 acceptance coverage.
    s.clock = world_core::clock::WorldClock::decode(100).unwrap();
    for (index, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
        .into_iter()
        .enumerate()
    {
        let row = world_core::puppetmaster_gear::step(piece);
        let tick = 10 + index as u64 * 2;
        assert!(s.puppetmaster_rewards.start_quest(piece, tick).unwrap());
        assert!(s
            .puppetmaster_rewards
            .record_victory(row.area, row.actor, tick + 1)
            .unwrap());
        assert!(s.puppetmaster_rewards.claim(piece).unwrap());
        assert!(s.inventory.add(row.item, 1));
    }
    for piece in [Piece::Body, Piece::Hands, Piece::Feet] {
        assert!(s.puppetmaster_rewards.claim(piece).unwrap());
        assert!(s
            .inventory
            .add(world_core::puppetmaster_gear::step(piece).item, 1));
    }
    s
}
#[test]
fn puppetmaster_actual_af52_54_56_58_60_equip_boundaries_and_animator71_source_gate() {
    use world_core::artifact_chains::Piece;
    for (piece, level) in [
        (Piece::Head, 60),
        (Piece::Body, 58),
        (Piece::Hands, 56),
        (Piece::Legs, 52),
        (Piece::Feet, 54),
    ] {
        let row = world_core::puppetmaster_gear::step(piece);
        assert_eq!(row.level, level);
        let (mut denied, _) = source(earned_af(band(level - 1)));
        let before = Box::new(denied.checkpoint());
        assert!(!send(
            &mut denied,
            Command::EquipSlot {
                slot: row.slot,
                item: Some(row.item)
            }
        ));
        assert!(denied.checkpoint() == *before);
        let (mut actual, _) = source(earned_af(band(level)));
        let hp = actual.state().health.hp;
        assert!(send(&mut actual, Command::AdoptPuppetmasterGearEffects));
        assert!(send(
            &mut actual,
            Command::EquipSlot {
                slot: row.slot,
                item: Some(row.item)
            }
        ));
        assert_eq!(actual.state().inventory.equipped(row.slot), Some(row.item));
        assert_eq!(actual.state().health.hp, hp);
        assert!(actual.state().resource_caps().hp > hp);
    }
    for (level, allowed) in [(39, false), (40, true)] {
        let (mut actual, _) = source(earned_af(band(level)));
        let before = Box::new(actual.checkpoint());
        assert_eq!(
            send(
                &mut actual,
                Command::EquipSlot {
                    slot: Slot::Range,
                    item: Some(Item::TurboAnimator),
                }
            ),
            allowed
        );
        if allowed {
            assert_eq!(
                actual.state().inventory.equipped(Slot::Range),
                Some(Item::TurboAnimator)
            );
        } else {
            assert!(actual.checkpoint() == *before);
        }
    }
    let (mut denied, _) = source(earned_af(band(70)));
    let before = Box::new(denied.checkpoint());
    assert!(!send(
        &mut denied,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert!(denied.checkpoint() == *before);
    let (mut actual, _) = source(earned_af(band(71)));
    let gil = actual.state().wallet.gil();
    assert!(send(
        &mut actual,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert_eq!(actual.state().wallet.gil(), gil - 40_000);
    assert!(send(
        &mut actual,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::AnimatorPlusOne)
        }
    ));
    assert!(!send(
        &mut actual,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert_eq!(actual.state().wallet.gil(), gil - 40_000);
}
#[test]
fn puppetmaster_actual_unarmed_pair_admission_tracks25_49_50_74_75_trait_edges() {
    for (level, cycle) in [
        (1, 480),
        (10, 480),
        (15, 480),
        (20, 480),
        (24, 480),
        (25, 400),
        (30, 400),
        (40, 400),
        (49, 400),
        (50, 380),
        (60, 380),
        (70, 380),
        (71, 380),
        (74, 380),
        (75, 360),
    ] {
        let s = band(level);
        let mut host = Box::new(super::puppetmaster_master_actions_record_tests::field(
            s.clone(),
        ));
        // Checked supported pose in the existing native rabbit analytical field;
        // no native road walk is claimed. Native combat and pending swing follow.
        let mut cp = host.checkpoint();
        cp.position = glam::Vec3::new(12.5, 0., 0.);
        host.restore(cp.clone()).unwrap();
        assert!(send(&mut host, Command::SelectTarget(Some(0x01064007))));
        assert!(send(&mut host, Command::Engage));
        assert!(send(&mut host, Command::Attack));
        let round = host.state().practice.unwrap();
        assert!(round.player_swing.is_some());
        assert_eq!((round.hands(), round.cycle_ticks), (2, cycle));
    }
}
