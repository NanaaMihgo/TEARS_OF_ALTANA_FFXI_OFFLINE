//! What a new character is given besides its weapon: its race's starter
//! clothes (body, hands, legs, feet), worn; its job's starting items
//! ([`job_items`], carried); and its nation's ring when the nation is the
//! race's home (Hume and Galka Bastok, Elvaan San d'Oria, Tarutaru and
//! Mithra Windurst).
//!
//! The choice follows LandSandBoat's character creation (the race, nation
//! and job tables of `scripts/globals/player.lua`, read as a behavioural
//! reference; no code was copied). The items are kept gear
//! (`crate::kept_gear`, `content/lsb/kept-gear.tsv`): held beside the save,
//! so no save format changes. The nation's map key item LandSandBoat also
//! gives is not given (the engine has no use for it yet).
use crate::{
    appearance::BodyKey, attributes::Race, campaign::Campaign, inventory::Item, jobs::Job,
    loadout::Slot,
};

/// The race's starter clothes with the slot each is worn in.
pub fn clothes(body: BodyKey) -> [(Slot, Item); 4] {
    use Item::*;
    let [b, h, l, f] = match body {
        BodyKey::HumeMale => [HumeTunic, HumeMGloves, HumeSlacks, HumeMBoots],
        BodyKey::HumeFemale => [HumeVest, HumeFGloves, HumePants, HumeFBoots],
        BodyKey::ElvaanMale => [
            ElvaanJerkin,
            ElvaanGloves,
            ElvaanMChausses,
            ElvaanMLedelsens,
        ],
        BodyKey::ElvaanFemale => [
            ElvaanBodice,
            ElvaanGauntlets,
            ElvaanFChausses,
            ElvaanFLedelsens,
        ],
        BodyKey::TarutaruMale | BodyKey::TarutaruFemale => [
            TarutaruKaftan,
            TarutaruMitts,
            TarutaruBraccae,
            TarutaruClomps,
        ],
        BodyKey::Mithra => [
            MithranSeparates,
            MithranGauntlets,
            MithranLoincloth,
            MithranGaiters,
        ],
        BodyKey::Galka => [GalkanSurcoat, GalkanBracers, GalkanBraguette, GalkanSandals],
    };
    [
        (Slot::Body, b),
        (Slot::Hands, h),
        (Slot::Legs, l),
        (Slot::Feet, f),
    ]
}

/// The job's starting items, carried, not worn: the six jobs a character
/// can begin as have them, the others none. The host gives an item only
/// when the new character does not hold it already (the engine's own kit
/// gives a weapon, equipped, and the Cure and Stone scrolls to every
/// job), so a Warrior's Onion Sword, a White Mage's Onion Rod and Scroll
/// of Cure and a Black Mage's Onion Staff and Scroll of Stone are not
/// doubled. The Red Mage's Onion Dagger and the Thief's Onion Knife come
/// beside the engine's weapon (the Onion Sword and the Onion Dagger,
/// which its companions' balance is built on). The scrolls are the
/// ordinary ones; LandSandBoat gives their Rare/Ex copies. Dia is a control
/// spell: its scroll is given only in a world whose control magic the
/// character adopts (every campaign world of a build).
pub fn job_items(job: Job) -> &'static [Item] {
    match job {
        Job::Warrior => &[Item::OnionSword],
        Job::Monk => &[Item::WhiteBelt],
        Job::WhiteMage => &[Item::OnionRod, Item::CureScroll],
        Job::BlackMage => &[Item::OnionStaff, Item::StoneScroll],
        Job::RedMage => &[Item::OnionDagger, Item::DiaScroll],
        Job::Thief => &[Item::OnionKnife],
        _ => &[],
    }
}

/// The race's home nation.
pub fn home(race: Race) -> Campaign {
    match race {
        Race::Hume | Race::Galka => Campaign::Bastok,
        Race::Elvaan => Campaign::SanDoria,
        Race::Tarutaru | Race::Mithra => Campaign::Windurst,
    }
}

/// The nation's ring, given (carried) only when it is the race's home.
pub fn ring(race: Race, nation: Campaign) -> Option<Item> {
    (home(race) == nation).then_some(match nation {
        Campaign::SanDoria => Item::SanDorianRing,
        Campaign::Bastok => Item::BastokanRing,
        Campaign::Windurst => Item::WindurstianRing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_kept_gear_of_its_slot_at_level_one_for_every_job() {
        let bodies = [
            BodyKey::HumeMale,
            BodyKey::HumeFemale,
            BodyKey::ElvaanMale,
            BodyKey::ElvaanFemale,
            BodyKey::TarutaruMale,
            BodyKey::TarutaruFemale,
            BodyKey::Mithra,
            BodyKey::Galka,
        ];
        for body in bodies {
            for (slot, item) in clothes(body) {
                let row = crate::kept_gear::row(item).expect("kept row");
                assert_eq!(row.slots, 1 << slot as u8, "{item:?}");
                assert_eq!((row.level, row.model), (1, 8), "{item:?}");
                assert_eq!(row.jobs, 0x7f_fffe, "{item:?}");
                assert!(item.kept_beside());
            }
        }
        let belt = crate::kept_gear::row(Item::WhiteBelt).unwrap();
        assert_eq!(belt.jobs, 1 << Job::Monk as u8);
        assert_eq!(belt.slots, 1 << Slot::Waist as u8);
        for ring in [
            Item::SanDorianRing,
            Item::WindurstianRing,
            Item::BastokanRing,
        ] {
            let row = crate::kept_gear::row(ring).unwrap();
            assert_eq!(
                row.slots,
                1 << Slot::RingLeft as u8 | 1 << Slot::RingRight as u8
            );
            assert!(ring.stars_rare());
        }
    }

    #[test]
    fn a_ring_only_in_the_home_nation() {
        assert_eq!(
            ring(Race::Galka, Campaign::Bastok),
            Some(Item::BastokanRing)
        );
        assert_eq!(ring(Race::Galka, Campaign::Windurst), None);
        assert_eq!(
            ring(Race::Elvaan, Campaign::SanDoria),
            Some(Item::SanDorianRing)
        );
        assert_eq!(
            ring(Race::Mithra, Campaign::Windurst),
            Some(Item::WindurstianRing)
        );
        assert_eq!(job_items(Job::Monk), [Item::WhiteBelt]);
        assert_eq!(
            job_items(Job::RedMage),
            [Item::OnionDagger, Item::DiaScroll]
        );
        assert_eq!(job_items(Job::Thief), [Item::OnionKnife]);
        assert!(job_items(Job::Paladin).is_empty());
    }
}
