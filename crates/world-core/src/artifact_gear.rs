//! The artifact weapons and armour of thirteen jobs as the original has them:
//! their numbers, names, levels and stats (`content/lsb/artifact-gear.tsv`).
//!
//! Up to 0.142.0-rc29 these pieces were the engine's own, numbered from
//! 40000, with authored stats and seven authored weapons. The campaign tables
//! that hand them out still name them so, because saves keep those tables'
//! identities: [`former_id`] and [`former_label`] are what a table means, and
//! `Item::decode` reads an old number as the piece it is now, so a save opens
//! with the real one.
use crate::{
    equipment::Weapon,
    inventory::Item,
    kept_gear::Row,
    loadout::{Armor, Slot},
    melee_skills::Skill,
    ranged_gear::Gear,
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/artifact-gear.tsv");

/// The Puppetmaster's five pieces: only their numbers were the engine's.
const PUPPETRY: [(Item, u32); 5] = [
    (Item::PuppetryTaj, 40_159),
    (Item::PuppetryTobe, 40_160),
    (Item::PuppetryDastanas, 40_161),
    (Item::PuppetryChuridars, 40_162),
    (Item::PuppetryBabouches, 40_163),
];

/// One piece.
pub struct Piece {
    /// Its stats, as the rest of the gear has them.
    pub row: Row,
    former: u32,
    former_label: Option<&'static str>,
    pub skill: Option<Skill>,
    pub damage: u16,
    pub delay: u16,
}

fn parse(source: &'static str) -> Result<Vec<Piece>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next()
        != Some("id\tformer\tformer_label\tname\tlevel\tjobs\tslot\tmodel\tdef\thp\tmp\tstr\tdex\tvit\tagi\tint\tmnd\tchr\tskill\tdamage\tdelay\tother")
    {
        return Err("Invalid artifact gear header".into());
    }
    let mut out: Vec<Piece> = Vec::new();
    for line in lines {
        let bad = || format!("Invalid artifact gear row: {line}");
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 22 {
            return Err(bad());
        }
        let n = |i: usize| f[i].parse::<i16>().map_err(|_| bad());
        let number = |i: usize| f[i].parse::<u32>().map_err(|_| bad());
        let item = Item::decode(number(0)?)?;
        let former = number(1)?;
        let skill = match number(18)? {
            0 => None,
            1 => Some(Skill::HandToHand),
            2 => Some(Skill::Dagger),
            3 => Some(Skill::Sword),
            5 => Some(Skill::Axe),
            7 => Some(Skill::Scythe),
            8 => Some(Skill::Polearm),
            10 => Some(Skill::GreatKatana),
            11 => Some(Skill::Club),
            12 => Some(Skill::Staff),
            // Archery: a bow is no melee weapon.
            25 => None,
            _ => return Err(bad()),
        };
        let weapon = f[19] != "0";
        let piece = Piece {
            row: Row {
                item,
                name: f[3],
                level: n(4)? as u8,
                jobs: number(5)? << 1,
                slots: number(6)? as u16,
                model: number(7)? as u16,
                defense: number(8)? as u16,
                hp: n(9)?,
                mp: n(10)?,
                attributes: [n(11)?, n(12)?, n(13)?, n(14)?, n(15)?, n(16)?, n(17)?],
                uses: "-",
                other: f[21],
                mods: crate::gear_mods::parse(f[21])?,
            },
            former,
            former_label: (f[2] != "-").then_some(f[2]),
            skill,
            damage: number(19)? as u16,
            // A hand-to-hand weapon adds to the bare hands' 480.
            delay: (number(20)? as u16).saturating_sub(if f[18] == "1" { 480 } else { 0 }),
        };
        let r = &piece.row;
        if item.label() != r.name
            || Item::decode(former)? != item
            || former == item as u32
            || !(40..=60).contains(&r.level)
            || r.jobs.count_ones() != 1
            || r.jobs & !0x7f_fffe != 0
            || weapon != (r.defense == 0)
            || weapon != (r.slots & 0b0111 != 0)
            || weapon != (piece.delay != 0)
            || out.iter().any(|p| p.row.item == item || p.former == former)
        {
            return Err(bad());
        }
        out.push(piece);
    }
    Ok(out)
}

pub fn pieces() -> &'static [Piece] {
    static DATA: OnceLock<Vec<Piece>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("content/lsb/artifact-gear.tsv"))
}
pub fn piece(item: Item) -> Option<&'static Piece> {
    pieces().iter().find(|p| p.row.item == item)
}
/// A piece's stats beside its defense and attributes (those its
/// [`Armor`] carries): HP, MP and the modifiers, as `kept_gear::worn` adds
/// them.
pub fn row(item: Item) -> Option<&'static Row> {
    // Every other item, most of all: by its number first.
    static ITEMS: OnceLock<std::collections::BTreeMap<u32, usize>> = OnceLock::new();
    ITEMS
        .get_or_init(|| {
            pieces()
                .iter()
                .enumerate()
                .map(|(i, p)| (p.row.item as u32, i))
                .collect()
        })
        .get(&(item as u32))
        .map(|i| &pieces()[*i].row)
}
/// The number the campaign tables have for `item`: its own, but for a piece
/// that was the engine's.
pub fn former_id(item: Item) -> u32 {
    PUPPETRY
        .iter()
        .find(|(i, _)| *i == item)
        .map(|(_, id)| *id)
        .or_else(|| piece(item).map(|p| p.former))
        .unwrap_or(item as u32)
}
/// The name those tables have for it.
pub fn former_label(item: Item) -> &'static str {
    piece(item)
        .and_then(|p| p.former_label)
        .unwrap_or_else(|| item.label())
}
/// The skill a weapon among them is used with.
pub fn skill(item: Item) -> Option<Skill> {
    piece(item)?.skill
}

/// A route's piece with its real level, defense and attributes.
pub(crate) fn armor(authored: Armor) -> Armor {
    match row(authored.item) {
        Some(r) => Armor {
            level: r.level,
            slots: r.slots,
            defense: r.defense,
            modifiers: r.attributes,
            ..authored
        },
        None => authored,
    }
}
/// A route's weapon with its real level, damage and delay.
pub(crate) fn weapon(authored: Weapon) -> Weapon {
    match piece(authored.item) {
        Some(p) => Weapon {
            level: p.row.level,
            damage: p.damage,
            client_delay: p.delay,
            ..authored
        },
        None => authored,
    }
}
/// The Ranger's bow the same way.
pub(crate) fn bow(authored: Gear) -> Gear {
    match piece(authored.item) {
        Some(p) => Gear {
            level: p.row.level,
            damage: p.damage,
            delay: p.delay,
            ..authored
        },
        None => authored,
    }
}
/// The swing intervals of the authored weapons that no weapon has any more:
/// a save may have been made in the middle of one.
pub(crate) const FORMER_CYCLES: [u16; 3] = [180, 310, 520];

/// Whether `item` in `slot` is drawn from its row here: the weapons, whose
/// looks were made up in `content/wardrobe/item-models.tsv` (that table and
/// its identity stay; the armour's models there are the original's already).
pub fn model(item: Item, slot: Slot) -> Option<u16> {
    let p = piece(item)?;
    (p.damage != 0 && p.row.slots & (1 << slot as u8) != 0).then_some(p.row.model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gear_mods::Mod, jobs::Job};

    #[test]
    fn the_artifact_pieces_are_the_originals() {
        assert_eq!(pieces().len(), 78);
        let degen = piece(Item::FencingDegen).unwrap();
        assert_eq!(Item::FencingDegen as u32, 16829);
        assert_eq!(Item::FencingDegen.label(), "Fencing Degen");
        assert_eq!(
            (degen.row.level, degen.damage, degen.delay, degen.row.mp),
            (41, 22, 224, 10)
        );
        let held = crate::equipment::definition(Item::FencingDegen).unwrap();
        assert_eq!((held.level, held.damage, held.client_delay), (41, 22, 224));
        let boots = crate::loadout::definition(Item::WarlocksBoots).unwrap();
        assert_eq!(Item::WarlocksBoots as u32, 14093);
        assert_eq!((boots.level, boots.defense), (52, 13));
        assert_eq!(boots.jobs, 1 << Job::RedMage as u8);
        let tabard = row(Item::WarlocksTabard).unwrap();
        assert_eq!(
            tabard.modifier(Mod::decode("ENFEEBLE").unwrap().unwrap()),
            15
        );
        // Every piece is worn as its row says.
        for p in pieces() {
            let r = &p.row;
            if p.damage == 0 {
                let a = crate::loadout::definition(r.item).unwrap();
                assert_eq!(
                    (a.level, a.jobs, a.slots, a.defense, a.modifiers),
                    (r.level, r.jobs, r.slots, r.defense, r.attributes),
                    "{}",
                    r.name
                );
            } else if r.slots == 1 << Slot::Range as u8 {
                let g = crate::ranged_gear::definition(r.item).unwrap();
                assert_eq!((g.level, g.damage, g.delay), (r.level, p.damage, p.delay));
            } else {
                let w = crate::equipment::definition(r.item).unwrap();
                assert_eq!(
                    (w.level, w.jobs, w.damage, w.client_delay),
                    (r.level, r.jobs, p.damage, p.delay),
                    "{}",
                    r.name
                );
                let mut bag = crate::inventory::Bag::default();
                bag.weapon = Some(r.item);
                let skill = Some(crate::melee_skills::weapon(bag));
                assert_eq!(skill, p.skill, "{}", r.name);
            }
        }
    }

    /// An older save's number is the same piece, and no number of the block is
    /// left without one.
    #[test]
    fn an_old_number_reads_as_the_real_piece() {
        for (old, new) in [
            (40_024, 16_829),
            (40_029, 14_093),
            (40_042, 17_643),
            (40_159, 15_267),
        ] {
            let item = Item::decode(old).unwrap();
            assert_eq!(item as u32, new);
            assert_eq!(former_id(item), old);
            assert_eq!(Item::decode(new), Ok(item));
        }
        for id in (40_000..40_036)
            .chain(40_042..40_048)
            .chain(40_110..40_128)
            .chain(40_141..40_164)
        {
            let item = Item::decode(id).unwrap();
            assert!((item as u32) < 20_000, "{id}");
            assert_eq!(former_id(item), id);
        }
        assert_eq!(former_label(Item::FencingDegen), "Warlock's Sword");
        assert_eq!(former_label(Item::WarlocksBoots), "Warlock's Boots");
    }

    /// `bytes` as an older build wrote them: the piece under its former
    /// number, wherever it stands.
    fn renamed(mut bytes: Vec<u8>, piece: &Piece) -> Vec<u8> {
        let (own, former) = (
            (piece.row.item as u32).to_le_bytes(),
            piece.former.to_le_bytes(),
        );
        let mut found = 0;
        for at in 0..bytes.len() - 3 {
            if bytes[at..at + 4] == own {
                bytes[at..at + 4].copy_from_slice(&former);
                found += 1;
            }
        }
        assert!(found > 0, "{}", piece.former);
        bytes
    }
    /// Records older builds wrote name the pieces by the engine's numbers:
    /// they are read, and the reader is told that the bytes differ.
    #[test]
    fn records_with_the_former_numbers_are_read() {
        use crate::account_bank::{Bank, Key};
        use crate::inventory::{noting_former, Bag, Item};
        for piece in pieces() {
            let item = piece.row.item;
            assert!(!crate::crafting::satchel_item(item as u16), "{item:?}");
            let (read, former) = noting_former(|| Item::recorded(piece.former).unwrap());
            assert_eq!((read, former), (item, true));
            let (read, former) = noting_former(|| Item::recorded(item as u32).unwrap());
            assert_eq!((read, former), (item, false));
        }
        let piece = pieces()
            .iter()
            .find(|p| p.row.item == Item::FencingDegen)
            .unwrap();
        let degen = piece.row.item;
        let mut bank = Bank::default();
        bank.apply(7, Key::Item(degen), 1, 0).unwrap();
        bank.apply(7, Key::Item(Item::TrainingSalve), 2, 0).unwrap();
        let old = renamed(bank.encode(), piece);
        assert_eq!(Bank::decode(&old).unwrap(), bank);
        let mut held = Bag::default();
        assert!(held.add(degen, 1));
        let mut bags = crate::mog_bags::Record::default();
        assert!(bags.transfer(0, &mut held, degen, 1, 1, true));
        assert_eq!(bags.count(0, degen), 1);
        let mut now = Vec::new();
        bags.encode(&mut now);
        let old = renamed(now, piece);
        let (read, former) = noting_former(|| crate::mog_bags::Record::decode(&old).unwrap());
        assert_eq!((read.0, former), (bags, true));
    }
}
