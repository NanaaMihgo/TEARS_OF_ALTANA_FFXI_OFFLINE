//! Plain classic weapons observed in owned bilingual resources. Level11–68
//! upgrades remain usable through75; prices and unlimited supply are authored.
//! Relic, mythic, trial, latent, resource and unknown effects are excluded.
use crate::{area_shop::Offer, equipment::Weapon, inventory::Item, melee_skills::Skill};
use std::sync::OnceLock;
pub const SOURCE: &str = include_str!("../content/campaign/progression-weapons.txt");

struct Row {
    weapon: Weapon,
    family: Skill,
    key: String,
    buy: u32,
}
struct Catalog {
    rows: Vec<Row>,
    weapons: Vec<Weapon>,
}
fn parse(source: &str) -> Result<Catalog, String> {
    if source.len() > 8192 {
        return Err("Progression weapon source exceeds bounds".into());
    }
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_PROGRESSION_WEAPONS 1") {
        return Err("Unknown progression weapon revision".into());
    }
    let mut rows = Vec::<Row>::new();
    for line in lines {
        let f = line.split_whitespace().collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unsupported progression weapon fields/effects".into());
        }
        let number = |i: usize| {
            f[i].parse::<u32>()
                .map_err(|_| "Invalid progression weapon number")
        };
        let family = match number(6)? {
            1 => Skill::HandToHand,
            2 => Skill::Dagger,
            3 => Skill::Sword,
            11 => Skill::Club,
            12 => Skill::Staff,
            _ => return Err("Unsupported progression weapon family".into()),
        };
        let row = Row {
            weapon: Weapon {
                item: Item::decode(number(0)?)?,
                level: number(2)?.try_into().map_err(|_| "Weapon level overflow")?,
                jobs: u32::from_str_radix(f[3], 16).map_err(|_| "Invalid weapon jobs")?,
                damage: number(4)?
                    .try_into()
                    .map_err(|_| "Weapon damage overflow")?,
                client_delay: number(5)?.try_into().map_err(|_| "Weapon delay overflow")?,
            },
            family,
            key: f[1].into(),
            buy: number(7)?,
        };
        let w = row.weapon;
        // These frozen arrays are intentionally inspected directly. Calling
        // equipment::definition or family predicates here would reenter DATA.
        let mut old = crate::equipment::WEAPONS
            .iter()
            .chain(crate::midgame::WEAPONS.iter())
            .chain([&crate::equipment::ASH_STAFF, &crate::hand_to_hand::CESTI]);
        if !row.key.starts_with("weapon.progression.")
            || row.key.len() > 80
            || !row.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'.')
            || !(10..=75).contains(&w.level)
            || w.jobs == 0
            || w.jobs & !0x7ffffe != 0
            || !(1..=100).contains(&w.damage)
            || !(30..=500).contains(&w.client_delay)
            || (family == Skill::HandToHand && (w.damage > 30 || w.client_delay > 150))
            || row.buy == 0
            || row.buy > 1_000_000
            || old.any(|p| p.item == w.item)
            || rows
                .iter()
                .any(|p| p.weapon.item == w.item || p.key == row.key)
        {
            return Err("Invalid/overlapping progression weapon definition".into());
        }
        rows.push(row);
    }
    if rows.len() != 20 {
        return Err("Incomplete progression weapon catalog".into());
    }
    let weapons = rows.iter().map(|r| r.weapon).collect();
    Ok(Catalog { rows, weapons })
}
fn catalog() -> Result<&'static Catalog, String> {
    static DATA: OnceLock<Result<Catalog, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn weapons() -> Result<&'static [Weapon], String> {
    Ok(&catalog()?.weapons)
}
pub fn definition(item: Item) -> Option<&'static Weapon> {
    weapons().ok()?.iter().find(|w| w.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    catalog()
        .ok()?
        .rows
        .iter()
        .find(|r| r.weapon.item == item)
        .map(|r| r.family)
}
pub fn offers() -> Result<Vec<Offer>, String> {
    Ok(catalog()?
        .rows
        .iter()
        .map(|r| Offer {
            item: r.weapon.item,
            buy: r.buy,
            sell: 0,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn earned(job: crate::jobs::Job, level: u8) -> crate::jobs::Career {
        let mut c = crate::jobs::Career::start_campaign_encounters(
            job,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    #[test]
    fn progression_weapons_new_families_enforce_earned_equip_and_feed_real_cadence_and_physical_dmg(
    ) {
        use crate::{inventory::Bag, jobs::Job};
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let authority = crate::authority::Authority::new(world, glam::Vec2::ZERO).unwrap();
        for (item, job, level, skill, hands, two_handed, cycle, damage, rank) in [
            (
                Item::Tigerfangs,
                Job::Monk,
                66,
                Skill::HandToHand,
                2,
                true,
                416,
                32,
                2,
            ),
            (
                Item::HoplitesHarpe,
                Job::Thief,
                68,
                Skill::Dagger,
                1,
                false,
                210,
                32,
                3,
            ),
            (
                Item::GoldSword,
                Job::Warrior,
                62,
                Skill::Sword,
                1,
                false,
                240,
                38,
                4,
            ),
            (
                Item::DarksteelMace,
                Job::WhiteMage,
                57,
                Skill::Club,
                1,
                false,
                315,
                32,
                3,
            ),
            (
                Item::EbonyPole,
                Job::BlackMage,
                65,
                Skill::Staff,
                1,
                true,
                402,
                53,
                5,
            ),
        ] {
            let c = earned(job, level);
            let low = earned(job, level - 1);
            let wrong = earned(
                if job == Job::BlackMage {
                    Job::Thief
                } else {
                    Job::BlackMage
                },
                75,
            );
            let mut bag = Bag::default();
            assert!(bag.add(item, 1));
            let before = bag;
            assert!(!crate::equipment::allowed(low, item));
            assert!(!bag.equip(Some(item), low));
            assert_eq!(bag, before, "underlevel equip mutated ownership");
            assert!(!crate::equipment::allowed(wrong, item));
            assert!(!bag.equip(Some(item), wrong));
            assert_eq!(bag, before, "wrong-job equip mutated ownership");
            assert!(crate::equipment::allowed(c, item));
            assert!(bag.equip(Some(item), c));
            assert_eq!(crate::melee_skills::weapon(bag), skill);
            assert_eq!(crate::campaign_timing::hands(c, bag), hands);
            assert_eq!(crate::loadout::two_handed(Some(item)), two_handed);
            assert_eq!(crate::campaign_timing::cycle(c, bag), Some(cycle));
            assert_eq!(crate::weapon_timing::cycle(c, bag), cycle);
            assert_eq!(crate::melee_skills::player_delay(c, bag), cycle / hands);
            // Fixed earned100.0 skill tests the actual physical player route:
            // H2H gets floor(100*11/100)+3 plus its owned+18; absolute weapon
            // DMG remains owned32/38/32/53, with no free level component.
            let mut state = authority.state().clone();
            state.career = c;
            state.inventory = bag;
            state.tactical = crate::tactical::Tactical::start(c).unwrap();
            state.tactical.adopt_melee(c, [0; 4]).unwrap();
            let mut bytes = state.tactical.skills.encode();
            bytes[24..26].copy_from_slice(&1u16.to_le_bytes());
            bytes[32..34].copy_from_slice(&(skill as u16).to_le_bytes());
            bytes[34..36].copy_from_slice(&1000u16.to_le_bytes());
            state.tactical.skills = crate::melee_skills::State::decode(&bytes, c).unwrap();
            let fighter = crate::physical::player(&state);
            assert_eq!(fighter.damage, damage, "{item:?} physical DMG path");
            assert_eq!(fighter.rank, rank);
            assert_eq!(fighter.staff, skill == Skill::Staff);
        }
    }
    #[test]
    fn progression_weapons_complete_plain_families_preserve_frozen_definitions_and_no_resale() {
        let list = weapons().unwrap();
        assert_eq!(list.len(), 20);
        let offers = offers().unwrap();
        assert_eq!(offers.len(), list.len());
        for (family, count, late) in [
            (Skill::HandToHand, 5, 66),
            (Skill::Dagger, 4, 68),
            (Skill::Sword, 5, 62),
            (Skill::Club, 3, 57),
            (Skill::Staff, 3, 65),
        ] {
            let rows = list
                .iter()
                .filter(|w| super::family(w.item) == Some(family))
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), count);
            assert_eq!(rows.iter().map(|w| w.level).max(), Some(late));
        }
        for (w, o) in list.iter().zip(offers) {
            assert_eq!(w.item, o.item);
            assert_eq!(o.sell, 0);
            assert_eq!(
                o.buy,
                10 * u32::from(w.level).pow(2) + 100 * u32::from(w.damage)
            );
            assert_eq!(definition(w.item).unwrap().damage, w.damage);
        }
        for old in crate::equipment::WEAPONS
            .iter()
            .chain(crate::midgame::WEAPONS.iter())
        {
            assert!(definition(old.item).is_none());
        }
    }
    #[test]
    fn progression_weapons_reject_unknown_effects_families_overlap_truncation_and_numbers() {
        let line = SOURCE.lines().find(|l| l.starts_with("16407 ")).unwrap();
        for replacement in [
            format!("{line} Accuracy+3"),
            line.replace(" 1 1610", " 29 1610"),
            line.replace(" 11 000c2366", " 76 000c2366"),
            line.replace("000c2366", "ffffffff"),
            line.replace(" 4 60 ", " 65536 60 "),
            line.replace(" 1 1610", " 1 0"),
            line.replace("16407 ", "16385 "),
        ] {
            assert!(
                parse(&SOURCE.replacen(line, &replacement, 1)).is_err(),
                "{replacement}"
            );
        }
        assert!(parse(&SOURCE.replacen(line, "", 1)).is_err());
        assert!(parse(&format!("{SOURCE}{line}\n")).is_err());
        assert!(
            parse(&SOURCE.replace("FFXI_PROGRESSION_WEAPONS 1", "FFXI_PROGRESSION_WEAPONS 2"))
                .is_err()
        );
        let mut lines = SOURCE
            .lines()
            .filter(|l| !l.starts_with('#'))
            .collect::<Vec<_>>();
        lines[2] = lines[1];
        assert!(parse(&lines.join("\n")).is_err());
    }
}
