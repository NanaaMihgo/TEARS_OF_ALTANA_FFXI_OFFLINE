//! Native Bard item classification and ordinary equipment metadata.
//! No purchase, learning, reward, job access or compatible-save adoption occurs here.
use crate::{
    artifact_chains::Piece,
    bard_catalog::{self as catalog, Learning, SongId},
    bard_gear,
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::{Armor, Slot},
    storage::Storage,
};
use std::{collections::BTreeSet, sync::OnceLock};

pub const SOURCE: &str = include_str!("../content/campaign/bard-items.txt");
/// Authored offline scroll supplier: Valeriano's troupe in Southern San
/// d'Oria (the loaded actor already supplying BST/SMN/DRG/PUP stock). Prices
/// are an explicit authored offline policy, not retail vendor data.
pub const SUPPLIER: u32 = 0x010e6080;
pub const SUPPLIER_AREA: u16 = 230;
/// Basic NQ instruments with merchant leads, sold by the same authored offline
/// supplier at explicit authored prices. Quest, crafted, HQ and relic
/// instruments are never stock (see BARD_ACQUISITION_PREPARATION.md).
pub fn basic_instrument_price(item: Item) -> Option<u32> {
    match item {
        Item::Flute | Item::MapleHarp => Some(150),
        Item::Cornette => Some(600),
        Item::Piccolo => Some(1300),
        Item::Gemshorn => Some(2800),
        _ => None,
    }
}
/// Authored offline price: 100 gil plus 60 per native song level.
pub fn scroll_price(song: SongId) -> u32 {
    100 + 60 * u32::from(catalog::definition(song).level)
}
const ITEMS: [Item; 100] = [
    Item::FoeRequiemScroll,
    Item::FoeRequiemIIScroll,
    Item::FoeRequiemIIIScroll,
    Item::FoeRequiemIVScroll,
    Item::FoeRequiemVScroll,
    Item::FoeRequiemVIScroll,
    Item::HordeLullabyScroll,
    Item::ArmysPaeonScroll,
    Item::ArmysPaeonIIScroll,
    Item::ArmysPaeonIIIScroll,
    Item::ArmysPaeonIVScroll,
    Item::ArmysPaeonVScroll,
    Item::MagesBalladScroll,
    Item::MagesBalladIIScroll,
    Item::KnightsMinneScroll,
    Item::KnightsMinneIIScroll,
    Item::KnightsMinneIIIScroll,
    Item::KnightsMinneIVScroll,
    Item::ValorMinuetScroll,
    Item::ValorMinuetIIScroll,
    Item::ValorMinuetIIIScroll,
    Item::ValorMinuetIVScroll,
    Item::SwordMadrigalScroll,
    Item::BladeMadrigalScroll,
    Item::HuntersPreludeScroll,
    Item::ArchersPreludeScroll,
    Item::SheepfoeMamboScroll,
    Item::DragonfoeMamboScroll,
    Item::FowlAubadeScroll,
    Item::HerbPastoralScroll,
    Item::ShiningFantasiaScroll,
    Item::ScopsOperettaScroll,
    Item::PuppetsOperettaScroll,
    Item::GoldCapriccioScroll,
    Item::WardingRoundScroll,
    Item::GoblinGavotteScroll,
    Item::AdvancingMarchScroll,
    Item::VictoryMarchScroll,
    Item::BattlefieldElegyScroll,
    Item::CarnageElegyScroll,
    Item::SinewyEtudeScroll,
    Item::DextrousEtudeScroll,
    Item::VivaciousEtudeScroll,
    Item::QuickEtudeScroll,
    Item::LearnedEtudeScroll,
    Item::SpiritedEtudeScroll,
    Item::EnchantingEtudeScroll,
    Item::HerculeanEtudeScroll,
    Item::UncannyEtudeScroll,
    Item::VitalEtudeScroll,
    Item::SwiftEtudeScroll,
    Item::SageEtudeScroll,
    Item::LogicalEtudeScroll,
    Item::BewitchingEtudeScroll,
    Item::FireCarolScroll,
    Item::IceCarolScroll,
    Item::WindCarolScroll,
    Item::EarthCarolScroll,
    Item::LightningCarolScroll,
    Item::WaterCarolScroll,
    Item::LightCarolScroll,
    Item::DarkCarolScroll,
    Item::FireThrenodyScroll,
    Item::IceThrenodyScroll,
    Item::WindThrenodyScroll,
    Item::EarthThrenodyScroll,
    Item::LtngThrenodyScroll,
    Item::WaterThrenodyScroll,
    Item::LightThrenodyScroll,
    Item::DarkThrenodyScroll,
    Item::MagicFinaleScroll,
    Item::FoeLullabyScroll,
    Item::GoddessHymnusScroll,
    Item::ChocoboMazurkaScroll,
    Item::MaidensVirelaiScroll,
    Item::RaptorMazurkaScroll,
    Item::Flute,
    Item::Cornette,
    Item::Piccolo,
    Item::Gemshorn,
    Item::SirenFlute,
    Item::Traversiere,
    Item::Horn,
    Item::AngelsFlute,
    Item::Crumhorn,
    Item::Shofar,
    Item::MapleHarp,
    Item::Harp,
    Item::RoseHarp,
    Item::LamiaHarp,
    Item::EbonyHarp,
    Item::MythicHarp,
    Item::CytharaAnglica,
    Item::PaperKnife,
    Item::ChoralRoundlet,
    Item::ChoralJstcorps,
    Item::ChoralCuffs,
    Item::ChoralCannions,
    Item::ChoralSlippers,
    Item::BardTestimony,
];

pub fn scroll(song: SongId) -> Option<Item> {
    if catalog::definition(song).learning != Learning::Scroll {
        return None;
    }
    Item::decode(u32::from(song.native()) + 4608).ok()
}
pub fn song(item: Item) -> Option<SongId> {
    let native = (item as u32).checked_sub(4608)?;
    let id = SongId::new(native.try_into().ok()?)?;
    (catalog::definition(id).learning == Learning::Scroll).then_some(id)
}
pub fn is_instrument(item: Item) -> bool {
    u16::try_from(item as u32)
        .ok()
        .and_then(bard_gear::instrument)
        .is_some()
}
pub fn is_artifact(item: Item) -> bool {
    u16::try_from(item as u32)
        .ok()
        .and_then(bard_gear::artifact)
        .is_some()
}
pub fn is_bard(item: Item) -> bool {
    item == Item::BardTestimony || song(item).is_some() || is_instrument(item) || is_artifact(item)
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    bag.stacks
        .iter()
        .chain(storage.slots())
        .filter_map(|s| s.item)
        .chain(Slot::ALL.into_iter().filter_map(|slot| bag.equipped(slot)))
        .any(is_bard)
}
/// Only new Bard AF/testimony constraints; absent Bard adds no predecessor rule.
/// Actual new-envelope/adoption validation belongs to bard_context and the host.
pub fn validate_ownership(bag: Bag, storage: Storage) -> Result<(), String> {
    for item in ITEMS
        .into_iter()
        .filter(|i| is_artifact(*i) || *i == Item::BardTestimony)
    {
        if u32::from(bag.count(item)) + u32::from(storage.count(item)) > 1 {
            return Err("Bard artifact/testimony permits one copy across bag and storage".into());
        }
    }
    Ok(())
}

pub(crate) fn supports_slot(slot: Slot, item: Item) -> bool {
    is_instrument(item) && slot == Slot::Range
}
pub(crate) fn instrument_allowed(career: Career, slot: Slot, item: Item) -> bool {
    if !supports_slot(slot, item) || career.main() != Some(Job::Bard) || !career.equipment_enabled()
    {
        return false;
    }
    let Some(row) = u16::try_from(item as u32)
        .ok()
        .and_then(bard_gear::instrument)
    else {
        return false;
    };
    crate::job_content::rules_for(career)
        .and_then(|rules| career.progress(Job::Bard, rules))
        .is_ok_and(|progress| progress.level >= row.level)
}
pub(crate) fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<[Weapon; 1]> = OnceLock::new();
    DATA.get_or_init(|| {
        let row = bard_gear::artifact_for(Piece::Weapon).expect("verified Bard artifact weapon");
        [Weapon {
            item: Item::PaperKnife,
            level: row.level,
            jobs: row.jobs,
            damage: row.damage,
            client_delay: row.delay,
        }]
    })
}
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        bard_gear::ARTIFACTS
            .iter()
            .filter(|r| r.piece.is_armor())
            .map(|row| Armor {
                item: Item::decode(u32::from(row.native)).expect("verified Bard artifact item"),
                revision: 1,
                key: format!("gear.artifact.brd.{}", row.piece.key()),
                level: row.level,
                slots: row.slot_mask,
                jobs: row.jobs,
                defense: row.stats.defense,
                modifiers: row.stats.attributes,
                buy: 0,
                sell: 0,
            })
            .collect()
    })
}
pub(crate) fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|row| row.item == item)
}
const POLICIES: [&str; 5] = [
    "policy native100 scroll76 instrument17 artifact6 testimony1 no407-no416-no468-no469-scrolls",
    "policy stack1-scrolls-instruments artifact-testimony-global-single-owned instruments-not-global-rare",
    "policy mainBard-Range-only zero-projectile-damage no-Ammo no-Sub-knife-extension",
    "policy metadata-no-source-grants compatible-envelope-used-context-required bag30 storage50",
    "policy armor-attributes-DEF-once weapon-instrument-HP-skill-resistance-evasion-parry-enmity-parent-consumers",
];
fn validate_source(source: &str) -> Result<(), String> {
    let mut expected = vec!["FFXI_BARD_ITEMS 1".to_string()];
    for id in SongId::ALL {
        if let Some(item) = scroll(id) {
            let row = catalog::definition(id);
            expected.push(format!(
                "scroll {} {} {} {}",
                item as u32,
                id.native(),
                row.level,
                item.label().replace(' ', "_")
            ));
        }
    }
    for row in bard_gear::INSTRUMENTS {
        expected.push(format!(
            "instrument {} {}",
            row.native,
            row.name.replace(' ', "_")
        ));
    }
    for row in bard_gear::ARTIFACTS {
        expected.push(format!(
            "artifact {} {}",
            row.native,
            row.name.replace(' ', "_")
        ));
    }
    expected.push("testimony 1435 Bard's_Testimony".to_string());
    expected.extend(POLICIES.map(str::to_string));
    let actual: Vec<_> = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if actual != expected {
        return Err("Bard item dictionary/policy differs".into());
    }
    Ok(())
}
pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    bard_gear::validate_definition()?;
    validate_source(SOURCE)?;
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for item in ITEMS {
        if !ids.insert(item as u32)
            || !names.insert(item.label())
            || !is_bard(item)
            || Item::decode(item as u32)? != item
        {
            return Err("Bard item identity/classification mismatch".into());
        }
    }
    if ids.len() != 100
        || SongId::ALL.into_iter().filter_map(scroll).count() != 76
        || ITEMS.into_iter().filter(|i| is_instrument(*i)).count() != 17
        || ITEMS.into_iter().filter(|i| is_artifact(*i)).count() != 6
        || Item::BardTestimony.testimony_job() != Some(Job::Bard)
    {
        return Err("Bard native100 census differs".into());
    }
    for id in SongId::ALL {
        if let Some(item) = scroll(id) {
            if song(item) != Some(id)
                || item.label() != format!("Scroll of {}", catalog::definition(id).name)
            {
                return Err("Bard scroll name/mapping differs".into());
            }
        }
    }
    for (native, name) in bard_gear::INSTRUMENTS
        .iter()
        .map(|r| (r.native, r.name))
        .chain(bard_gear::ARTIFACTS.iter().map(|r| (r.native, r.name)))
    {
        if Item::decode(u32::from(native))?.label() != name {
            return Err("Bard gear label differs from owned report".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{campaign::Campaign, journey::Journey};

    // Truthful typed domain fixture only. This does not use ordinary job entry,
    // grant production availability or certify any Bard acquisition source.
    fn career(level: u8) -> Career {
        let mut career = Career::start_campaign_encounters(Job::Bard, Campaign::SanDoria).unwrap();
        if level > 50 {
            career.unlock_first_limit_break().unwrap();
            career.unlock_mountains().unwrap();
            career.unlock_crests().unwrap();
            career.unlock_clouds().unwrap();
            career.unlock_stars().unwrap();
        }
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                rules,
            )
            .unwrap();
        assert_eq!(crate::melee_skills::career_level(career), level);
        career
    }
    fn bag(career: Career) -> Bag {
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        bag
    }

    #[test]
    fn dictionary_is_exactly_native100_and_scrolls_remain_a_separate_namespace() {
        validate_definition().unwrap();
        let ids: BTreeSet<_> = ITEMS.into_iter().map(|i| i as u32).collect();
        assert_eq!(ids.len(), 100);
        for id in SongId::ALL {
            match catalog::definition(id).learning {
                Learning::Scroll => {
                    let item = scroll(id).unwrap();
                    assert_eq!(item as u32, u32::from(id.native()) + 4608);
                    assert_eq!(song(item), Some(id));
                    assert!(item.real_scroll().is_none());
                    assert!(!item.stars_rare());
                }
                Learning::Merit(_) => assert_eq!(scroll(id), None),
            }
        }
        for excluded in [5015, 5024, 5076, 5077] {
            assert!(!ids.contains(&excluded));
            assert!(Item::decode(excluded).is_err());
        }
        for item in [
            Item::StoneScroll,
            Item::InfernoClaws,
            Item::PuppetmasterTestimony,
        ] {
            assert!(!is_bard(item));
            assert_eq!(song(item), None);
        }
        assert_eq!(Item::decode(2333).unwrap(), Item::PuppetmasterTestimony);
        assert_eq!(Item::decode(18754).unwrap(), Item::InfernoClaws);
        assert_eq!(Item::BardTestimony as u32, 1435);
        assert_eq!(Item::BardTestimony.testimony_job(), Some(Job::Bard));
    }

    #[test]
    fn instruments_use_only_eligible_main_bard_range_and_never_projectile_payment() {
        let first = career(1);
        assert!(crate::loadout::allowed(first, Slot::Range, Item::Flute));
        assert!(crate::loadout::allowed(first, Slot::Range, Item::MapleHarp));
        assert!(!crate::loadout::allowed(first, Slot::Range, Item::Piccolo));
        let full = career(75);
        let warrior = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        for row in bard_gear::INSTRUMENTS {
            let item = Item::decode(u32::from(row.native)).unwrap();
            assert!(!item.stars_rare());
            assert!(!crate::loadout::allowed(warrior, Slot::Range, item));
            for slot in Slot::ALL {
                assert_eq!(
                    crate::loadout::supports_slot(slot, item),
                    slot == Slot::Range
                );
                assert_eq!(
                    crate::loadout::allowed(full, slot, item),
                    slot == Slot::Range
                );
            }
            assert!(crate::equipment::definition(item).is_none());
            assert!(crate::ranged_gear::definition(item).is_none());
            assert!(crate::ranged_gear::shot_definition(Some(item), None).is_err());
            assert!(crate::ranged_gear::shot_definition(Some(item), Some(Item::Pebble)).is_err());
            let mut held = bag(full);
            assert!(held.add(item, 1));
            assert!(held.equip_slot(Slot::Range, Some(item), full));
            let before = held;
            assert!(held.pay_projectile(item).is_err());
            assert_eq!(held, before);
            assert!(!held.consume_equipped_ammo(item));
            assert_eq!(held, before);
            held.reconcile_loadout(warrior);
            assert_eq!(held.equipped(Slot::Range), None);
            assert_eq!(held.count(item), 1);
        }
    }

    #[test]
    fn paper_knife_and_five_artifacts_have_ordinary_owned_eligibility_and_attributes_once() {
        assert!(!crate::equipment::allowed(career(39), Item::PaperKnife));
        assert!(crate::equipment::allowed(career(40), Item::PaperKnife));
        let full = career(75);
        let mut held = bag(full);
        assert!(!held.equip(Some(Item::PaperKnife), full));
        assert!(held.add(Item::PaperKnife, 1));
        assert!(held.equip(Some(Item::PaperKnife), full));
        assert!(!held.equip_slot(Slot::Sub, Some(Item::PaperKnife), full));
        let weapon = crate::equipment::definition(Item::PaperKnife).unwrap();
        assert_eq!(
            (weapon.damage, weapon.client_delay, weapon.jobs),
            (15, 195, 0x400)
        );
        for row in bard_gear::ARTIFACTS
            .into_iter()
            .filter(|r| r.piece.is_armor())
        {
            let item = Item::decode(u32::from(row.native)).unwrap();
            let slot = row.piece.slot();
            assert!(held.add(item, 1));
            assert!(held.equip_slot(slot, Some(item), full));
            assert_eq!(
                crate::loadout::definition(item).unwrap().modifiers,
                row.stats.attributes
            );
            assert_eq!(
                crate::loadout::all_armor()
                    .filter(|r| r.item == item)
                    .count(),
                1
            );
        }
        assert_eq!(held.loadout.defense(), 105);
        assert_eq!(crate::attributes::equipped(held), [5, 0, 3, 3, 0, 3, 4]);
        // Weapon/instrument attributes and HP/skill/signed modifiers belong to
        // the parent's real consumers, not a second copy of armor attributes.
        held.validate(Journey::Available).unwrap();
        held.loadout.validate(held, full).unwrap();
        // The outer character codec stores the main weapon separately.
        let decoded = Bag::decode(&held.encode(), Journey::Available).unwrap();
        assert_eq!(decoded.stacks, held.stacks);
        assert_eq!(decoded.loadout, held.loadout);
    }

    #[test]
    fn bard_stacks_refuse_overflow_and_component_decoding_never_claims_envelope_adoption() {
        let full = career(75);
        for item in [Item::Flute, Item::FoeRequiemScroll] {
            let mut held = bag(full);
            assert!(held.add(item, 1));
            let before = held;
            assert!(!held.add(item, 99));
            assert_eq!(held, before);
            assert!(held.requires_equipment_format() || song(item).is_some());
            let index = held
                .stacks
                .iter()
                .position(|s| s.item == Some(item))
                .unwrap();
            let mut forged = held;
            forged.stacks[index].count = 100;
            assert!(forged.validate(Journey::Available).is_err());
            // Save decoding first assembles this prefix, then BAG1/loadout and
            // finally the new Bard context. Rejecting here breaks valid142 saves.
            let prefix = Bag::decode(&held.encode_prefix(), Journey::Available).unwrap();
            assert!(!prefix.expanded());
            assert_eq!(prefix.count(item), 1);
            assert!(owned(prefix, Storage::default()));
            if is_instrument(item) {
                assert!(prefix.loadout.validate(prefix, full).is_err());
            }
            assert_eq!(
                Bag::decode(&held.encode(), Journey::Available).unwrap(),
                held
            );
        }
        let old = Bag::default();
        assert_eq!(
            Bag::decode(&old.encode_prefix(), Journey::Available).unwrap(),
            old
        );
        assert!(!owned(old, Storage::default()));
    }

    #[test]
    fn storage_conserves_stack1_and_global_af_testimony_rarity_without_making_instruments_rare() {
        let full = career(75);
        for item in [
            Item::Flute,
            Item::FoeRequiemScroll,
            Item::PaperKnife,
            Item::BardTestimony,
        ] {
            let mut held = bag(full);
            let mut bank = Storage::default();
            assert!(held.add(item, 1));
            assert!(bank.transfer(&mut held, item, 1, 1, true));
            assert!(owned(held, bank));
            validate_ownership(held, bank).unwrap();
            assert!(held.add(item, 1));
            // A single item has room for one in each; the rest stack.
            if crate::inventory::stack_limit(item) == 1 {
                let before = (held, bank);
                assert!(!bank.transfer(&mut held, item, 1, 1, true));
                assert!(!bank.transfer(&mut held, item, 1, 1, false));
                assert_eq!((held, bank), before);
            }
            if is_artifact(item) || item == Item::BardTestimony {
                assert!(validate_ownership(held, bank).is_err());
            } else {
                validate_ownership(held, bank).unwrap();
            }
            assert!(held.remove(item, 1));
            assert!(bank.transfer(&mut held, item, 1, 1, false));
            assert_eq!(held.count(item), 1);
            assert_eq!(bank.count(item), 0);
            validate_ownership(held, bank).unwrap();
            bank.validate(full).unwrap();
        }
    }

    #[test]
    fn fixed_capacity_and_equipped_storage_refusals_are_atomic() {
        let full = career(75);
        let mut held = bag(full);
        let mut bank = Storage::default();
        assert!(held.add(Item::Flute, 1));
        assert!(held.equip_slot(Slot::Range, Some(Item::Flute), full));
        let before = (held, bank);
        assert!(!bank.transfer(&mut held, Item::Flute, 1, 1, true));
        assert_eq!((held, bank), before);
        assert!(held.equip_slot(Slot::Range, None, full));
        assert!(bank.transfer(&mut held, Item::Flute, 1, 1, true));
        assert!(held.remove(Item::TrainingSalve, 3));
        for item in SongId::ALL
            .into_iter()
            .filter_map(scroll)
            .take(crate::inventory::CAPACITY)
        {
            assert!(held.add(item, 1));
        }
        assert_eq!(held.used(), 30);
        assert_eq!(held.capacity(), 30);
        assert_eq!(crate::storage::CAPACITY, 50);
        let before = (held, bank);
        assert!(!held.add(Item::MapleHarp, 1));
        assert!(!bank.transfer(&mut held, Item::Flute, 1, 1, false));
        assert_eq!((held, bank), before);
        assert!(held.remove(Item::FoeRequiemScroll, 1));
        assert!(bank.transfer(&mut held, Item::Flute, 1, 1, false));
        assert_eq!(held.used(), 30);
    }

    #[test]
    fn canonical_item_policy_refuses_source_and_label_drift() {
        validate_source(SOURCE).unwrap();
        for changed in [
            SOURCE.replace("scroll 4976 368", "scroll 4977 368"),
            SOURCE.replace("Choral_Jstcorps", "Choral_Justaucorps"),
            SOURCE.replace("instruments-not-global-rare", "all-instruments-global-rare"),
            format!("{SOURCE}supplier free-all-items\n"),
        ] {
            assert_ne!(changed, SOURCE);
            assert!(validate_source(&changed).is_err());
        }
    }
}
