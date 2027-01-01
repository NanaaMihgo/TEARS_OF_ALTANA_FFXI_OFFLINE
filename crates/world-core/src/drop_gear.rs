//! The equipment monsters drop, crafts make and sparks buy: every piece
//! `content/lsb/mob-drops.tsv`, the recipe tables and `roe-sparks.tsv` name
//! that no other engine table holds.
//!
//! `content/lsb/drop-gear.tsv` and `drop-weapons.tsv` hold LandSandBoat's
//! numbers. The pieces are kept gear (`crate::kept_gear`, whose [`Row`]s and
//! [`WeaponRow`]s these become): they join the shared armour, weapon and
//! ranged catalogs, go into the bag and are kept beside the save
//! (`inventory::Item::kept_beside`).
//!
//! - A shield's size is its block kind (`shield_gear::kind`).
//! - A grip or strap ([`is_grip`]) is held in Sub under a two-handed weapon
//!   and nothing else, hand-to-hand excepted.
//! - Ammunition is a [`Kind`] the ranged rules fire. A trinket worn in the
//!   ammo slot, or a pet's food, is worn for its
//!   modifiers only.
//! - A name is the install's ([`install_names`], from the item cache), else
//!   the table's.
use std::sync::OnceLock;

use crate::{
    inventory::Item,
    kept_gear::{Row, Use, WeaponRow},
    loadout::Slot,
    ranged_gear::Kind,
};

mod ids;

pub const SOURCE: &str = include_str!("../content/lsb/drop-gear.tsv");
pub const WEAPON_SOURCE: &str = include_str!("../content/lsb/drop-weapons.tsv");

pub const VALUE_SOURCE: &str = include_str!("../content/lsb/drop-gear-values.tsv");

const HEADER: &str = "id\tlabel\tlevel\tjobs\tslot\tmodel\tdef\thp\tmp\tstr\tdex\tvit\tagi\tint\tmnd\tchr\tshield\trare\tuse\tother";
const VALUE_HEADER: &str = "id\tlabel\tsell\tcategory\tflags";
const WEAPON_HEADER: &str = "id\tskill\tsubskill\tdamage_type\thit\tdelay\tdamage";

const SUB: u16 = 1 << Slot::Sub as u8;

/// The place of an item's row, for the pieces of this table.
fn place(item: Item) -> Option<usize> {
    ids::ITEMS
        .binary_search_by_key(&(item as u32), |i| *i as u32)
        .ok()
}
pub fn contains(item: Item) -> bool {
    place(item).is_some()
}
pub(crate) fn decode(id: u32) -> Option<Item> {
    ids::ITEMS
        .binary_search_by_key(&id, |i| *i as u32)
        .ok()
        .map(|at| ids::ITEMS[at])
}
pub fn items() -> &'static [Item] {
    &ids::ITEMS
}

/// The facts beside the kept gear row. Parsed without `Item::decode`'s
/// callers in the way: names and RARE are asked for while other tables load.
struct Facts {
    label: &'static str,
    shield: u8,
    rare: bool,
    penalty: u16,
    /// What a counter pays for one; 0: it takes none.
    sell: u32,
    /// What any shopkeeper pays for one (BaseSell); 0: none takes it.
    base: u32,
    /// The Auction House category (0: none).
    category: u8,
}

fn table(source: &'static str, header: &str) -> Vec<Vec<&'static str>> {
    let mut lines = source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    assert_eq!(lines.next(), Some(header), "drop gear header");
    lines
        .map(|l| {
            let f: Vec<_> = l.split('\t').collect();
            assert_eq!(f.len(), header.split('\t').count(), "drop gear row {l}");
            f
        })
        .collect()
}

fn facts() -> &'static [Facts] {
    static DATA: OnceLock<Vec<Facts>> = OnceLock::new();
    DATA.get_or_init(|| {
        let rows = table(SOURCE, HEADER);
        let values = table(VALUE_SOURCE, VALUE_HEADER);
        assert_eq!(rows.len(), ids::ITEMS.len(), "drop gear ids");
        assert_eq!(values.len(), ids::ITEMS.len(), "drop gear values");
        rows.iter()
            .zip(values)
            .zip(ids::ITEMS)
            .map(|((f, v), item)| {
                assert_eq!(f[0].parse(), Ok(item as u32), "drop gear order");
                assert_eq!(v[0], f[0], "drop gear value order");
                // A piece outside the auction (or without a category there)
                // is paid as a shop pays it: BaseSell.
                let flag = |name| v[4].split(',').any(|x| x == name);
                let category = v[3].parse().expect("drop gear category");
                let base: u32 = v[2].parse().expect("drop gear BaseSell");
                let auction = category != 0 && !["EX", "RARE", "NOAUCTION"].into_iter().any(flag);
                let factor = if auction {
                    crate::lsb_shops::AUCTION_SELL_FACTOR
                } else {
                    1
                };
                Facts {
                    label: f[1],
                    shield: f[16].parse().expect("drop gear shield"),
                    rare: f[17] == "1",
                    sell: if flag("NOSALE") { 0 } else { base * factor },
                    base: if flag("NOSALE") { 0 } else { base },
                    category,
                    penalty: f[6]
                        .parse::<i16>()
                        .expect("drop gear DEF")
                        .min(0)
                        .unsigned_abs(),
                }
            })
            .collect()
    })
}

static NAMES: OnceLock<Vec<Option<Box<str>>>> = OnceLock::new();

/// Take the install's names (`(item id, name)`, the item cache's) for the
/// pieces of this table. The first call counts.
pub fn install_names<'a>(names: impl Iterator<Item = (u32, &'a str)>) {
    NAMES.get_or_init(|| {
        let mut out = vec![None; ids::ITEMS.len()];
        for (id, name) in names {
            if let Some(at) = decode(id).and_then(place) {
                out[at] = Some(name.into());
            }
        }
        out
    });
}

/// A piece's name.
pub fn label(item: Item) -> Option<&'static str> {
    let at = place(item)?;
    Some(
        NAMES
            .get()
            .and_then(|n| n[at].as_deref())
            .unwrap_or(facts()[at].label),
    )
}
pub fn rare(item: Item) -> bool {
    place(item).is_some_and(|at| facts()[at].rare)
}
/// ENGINE: what an Auction House counter pays for one: BaseSell times
/// [`crate::lsb_shops::AUCTION_SELL_FACTOR`], or BaseSell for a piece that is
/// EX, RARE or never auctioned; `None` when no shop takes it.
pub fn sell_price(item: Item) -> Option<u32> {
    place(item).map(|at| facts()[at].sell).filter(|p| *p > 0)
}
/// What any shopkeeper pays for one: BaseSell; `None` when no shop takes it.
pub fn base_price(item: Item) -> Option<u32> {
    place(item).map(|at| facts()[at].base).filter(|p| *p > 0)
}
pub fn auction_category(item: Item) -> Option<u8> {
    place(item).map(|at| facts()[at].category)
}
/// The DEF a piece takes away.
pub fn defense_penalty(item: Item) -> u16 {
    place(item).map_or(0, |at| facts()[at].penalty)
}
/// A shield's block kind (LandSandBoat's shieldSize).
pub fn shield(item: Item) -> Option<u8> {
    place(item).map(|at| facts()[at].shield).filter(|k| *k > 0)
}
/// A grip or strap: a Sub piece that is no shield.
pub fn is_grip(item: Item) -> bool {
    place(item).is_some_and(|at| facts()[at].shield == 0)
        && crate::kept_gear::row(item).is_some_and(|r| r.slots == SUB)
}

/// The pieces as kept gear rows.
pub(crate) fn rows() -> Result<Vec<Row>, String> {
    let mut out = Vec::with_capacity(ids::ITEMS.len());
    for (f, item) in table(SOURCE, HEADER).into_iter().zip(ids::ITEMS) {
        let n = |i: usize| {
            f[i].parse::<i32>()
                .map_err(|_| format!("Invalid drop gear number {} in {}", f[i], f[1]))
        };
        let small = |i: usize| {
            i16::try_from(n(i)?).map_err(|_| format!("Invalid drop gear stat in {}", f[1]))
        };
        let mut attributes = [0; 7];
        for (i, a) in attributes.iter_mut().enumerate() {
            *a = small(9 + i)?;
        }
        let row = Row {
            item,
            name: f[1],
            level: n(2)? as u8,
            jobs: (n(3)? as u32) << 1 & 0x7f_fffe,
            slots: n(4)? as u16,
            model: n(5)? as u16,
            // What a piece takes away is `defense_penalty`.
            defense: n(6)?.max(0) as u16,
            hp: small(7)?,
            mp: small(8)?,
            attributes,
            uses: f[18],
            other: f[19],
            mods: crate::gear_mods::parse(f[19])?,
        };
        let shield = facts()[place(item).unwrap()].shield;
        if !(1..=99).contains(&row.level)
            || row.jobs == 0
            || row.slots == 0
            || shield > 6
            || shield > 0 && row.slots != SUB
        {
            return Err(format!("Invalid drop gear row {}", row.name));
        }
        out.push(row);
    }
    Ok(out)
}

fn weapon_use(skill: u8, subskill: u8, ammo: bool) -> Option<Option<Use>> {
    Some(Some(match (skill, subskill, ammo) {
        // Trinkets, pet food and grips: no weapon.
        (0, _, _) => return Some(None),
        (25, 0 | 4, false) => Use::Ranged(Kind::Bow),
        (25, 0, true) => Use::Ranged(Kind::Arrow),
        (26, 0, true) => Use::Ranged(Kind::Bolt),
        (26, 0, false) => Use::Ranged(Kind::Crossbow),
        (26, 1, false) => Use::Ranged(Kind::Gun),
        (26, 2, false) => Use::Ranged(Kind::Cannon),
        (26, 2, true) => Use::Ranged(Kind::Shell),
        (26, 1, true) => Use::Ranged(Kind::Bullet),
        (27, 0, false) => Use::Ranged(Kind::Returning),
        (27, 0 | 3, true) => Use::Ranged(Kind::Thrown),
        (41 | 42, 0, false) => Use::Instrument,
        (s, 0, false) => Use::Melee(crate::kept_gear::melee_skill(s)?),
        _ => return None,
    }))
}

/// The weapons among them.
pub(crate) fn weapons() -> Result<Vec<WeaponRow>, String> {
    let gear = table(SOURCE, HEADER);
    let mut out = Vec::new();
    for f in table(WEAPON_SOURCE, WEAPON_HEADER) {
        let bad = || format!("Invalid drop weapon row {}", f.join(" "));
        let n = |i: usize| f[i].parse::<u16>().map_err(|_| bad());
        let item = decode(u32::from(n(0)?)).ok_or_else(bad)?;
        let g = &gear[place(item).unwrap()];
        let slots: u16 = g[4].parse().map_err(|_| bad())?;
        let (skill, subskill) = (n(1)? as u8, n(2)? as u8);
        let Some(kind) =
            weapon_use(skill, subskill, slots == 1 << Slot::Ammo as u8).ok_or_else(bad)?
        else {
            continue;
        };
        let row = WeaponRow {
            item,
            name: g[1],
            kind,
            skill,
            subskill,
            damage_type: n(3)? as u8,
            hit: n(4)? as u8,
            delay: n(5)?,
            damage: n(6)?,
            wsp: 0,
            ilevel: 0,
        };
        // A hand-to-hand weapon's damage is on top of the fists', so may be 0.
        let unarmed = kind == Use::Melee(crate::melee_skills::Skill::HandToHand);
        if row.hit == 0
            || row.delay == 0
            || row.damage == 0 && kind != Use::Instrument && !unarmed
            || unarmed && row.delay < crate::campaign_timing::BASE_HAND_TO_HAND_DELAY
        {
            return Err(bad());
        }
        out.push(row);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_an_item_something_gives() {
        let made: std::collections::HashSet<u16> = crate::crafting::items()
            .iter()
            .filter(|i| i.made)
            .map(|i| i.id)
            .collect();
        // An orb or key item battlefield's crate, a vision given to Venessa and
        // the side systems' trades.
        let fought: std::collections::HashSet<u16> = crate::bcnm::table()
            .iter()
            .flat_map(|f| &f.loot)
            .flat_map(|g| &g.rows)
            .map(|r| r.item)
            .collect();
        let armor = crate::side_systems::armor_trades::table();
        let charts = crate::side_systems::charts::table();
        let traded: std::collections::HashSet<u16> = armor
            .abjurations
            .iter()
            .chain(&armor.upgrades)
            .map(|t| t.gives)
            .chain(crate::enm::VISIONS.iter().map(|v| v.1))
            .chain(armor.shop.iter().map(|s| s.0))
            .chain(
                crate::side_systems::guild_points::table()
                    .rewards
                    .iter()
                    .map(|r| r.item),
            )
            .chain(
                crate::side_systems::beastman_treasure::table()
                    .hunts
                    .iter()
                    .map(|h| h.prize),
            )
            // Garrison, the charts and Zaldon's fish, the Strange Apparatus
            // and Drahbah.
            .chain(
                crate::side_systems::garrison::table()
                    .loot
                    .iter()
                    .map(|l| l.2),
            )
            .chain(charts.etui.iter().map(|e| e.1))
            .chain(charts.boxed.iter().map(|b| b.2))
            .chain(
                charts
                    .fish
                    .iter()
                    .flat_map(|f| f.inside.iter().map(|i| i.1)),
            )
            .chain([crate::side_systems::charts::PENGUIN_RING])
            .chain(
                crate::side_systems::strange_apparatus::table()
                    .prizes
                    .iter()
                    .map(|p| p.1),
            )
            .chain(crate::side_systems::appraisal::results())
            .chain(
                crate::item_awards::awards()
                    .iter()
                    .flat_map(|a| a.items.iter().map(|i| *i as u16)),
            )
            // The conquest guards' stock.
            .chain((0..3).flat_map(crate::conquest::offers).map(|o| o.item))
            .collect();
        for item in items() {
            let id = *item as u16;
            assert!(
                crate::field_drops::yields(id)
                    || made.contains(&id)
                    || crate::roe::offers().iter().any(|o| o.item == *item)
                    || crate::quest_log::given_items().contains(&id)
                    || crate::lsb_shops::sold_in_play(*item)
                    // Wings of the Goddess mission 54's reward.
                    || *item == Item::MoonshadeEarring
                    // What a Rotten Quiver holds (item-uses.tsv).
                    || *item == Item::OldArrow
                    || fought.contains(&id)
                    || traded.contains(&id),
                "{item:?}"
            );
            assert_eq!(Item::decode(*item as u32), Ok(*item));
        }
        assert!(ids::ITEMS.windows(2).all(|w| (w[0] as u32) < (w[1] as u32)));
    }

    #[test]
    fn every_piece_is_named_kept_and_fits_a_slot() {
        let mut labels = std::collections::BTreeSet::new();
        for item in items() {
            assert!(labels.insert(item.label()), "{item:?}");
            assert!(item.kept_beside());
            assert_eq!(item.kept_stack(), Some(1));
            assert_eq!(crate::inventory::stack_limit(*item) == 1, rare(*item));
            let row = crate::kept_gear::row(*item).unwrap();
            for slot in Slot::ALL {
                // A one-handed weapon's Sub is Dual Wield's.
                assert_eq!(
                    crate::loadout::supports_slot(slot, *item),
                    row.slots & (1 << slot as u8) != 0,
                    "{item:?} {slot:?}"
                );
            }
        }
    }

    #[test]
    fn shields_grips_and_ammunition_keep_their_kinds() {
        assert_eq!(
            crate::shield_gear::kind(Item::ShellShield),
            shield(Item::ShellShield)
        );
        assert!(shield(Item::ShellShield).is_some() && !is_grip(Item::ShellShield));
        // Every shield that drops has a block rate and a reduction of its own.
        for kind in items().iter().filter_map(|i| shield(*i)) {
            assert!(crate::defensive_skills::chance(100, 100, Some(kind)) >= 30);
            assert!(crate::defensive_skills::shield_reduction(kind, 0) >= 22);
        }
        assert!(is_grip(Item::FireGrip) && shield(Item::FireGrip).is_none());
        let kind = |i| crate::kept_gear::weapon(i).map(|w| w.kind);
        assert_eq!(kind(Item::Shuriken), Some(Use::Ranged(Kind::Thrown)));
        assert_eq!(kind(Item::HeavyShell), Some(Use::Ranged(Kind::Shell)));
        assert_eq!(crate::kept_gear::weapon(Item::Ridill).unwrap().hit, 3);
    }
}
