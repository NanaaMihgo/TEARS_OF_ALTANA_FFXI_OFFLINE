//! Abyssea's notorious monsters: the ??? that call them with their pop
//! items or key items, the key items their defeats give, and the session's
//! calls.
//!
//! Behaviour reference: LandSandBoat's `scripts/zones/Abyssea-*/npcs/qm*.lua`
//! and `globals/abyssea.lua` (`qmOnTrade`, `qmOnTrigger`,
//! `qmOnEventFinish`, `giveNMDrops`, `canGiveNMKI`), GPL-3.0-or-later, read
//! as a reference; no code is copied. The data (which ??? asks for which
//! items or key items, the monster it calls, the ???' spots, the key items a
//! defeat gives) is `content/lsb/abyssea-pops.tsv`; the called monsters'
//! spawn rows are `content/lsb/quest-spawns.tsv` (caller `abyssea`), their
//! drop lists `content/lsb/mob-drops.tsv` (paid by `crate::field_drops` as a
//! field monster's). The rules:
//!
//! - **Pops.** A ??? asks either for items (LandSandBoat trades them) or for
//!   key items (it asks for them on examination and spends them when the
//!   call is confirmed). Each calls one monster, and answers nothing while
//!   that monster stands.
//! - **Key items.** A notorious monster's defeat gives each key item of its
//!   LandSandBoat list one time in five ([`KEY_ODDS`]; LandSandBoat's
//!   `canGiveNMKI(mob, 20)`; the red stagger that makes it certain is not
//!   served). The pop key items are kept in the quest ledger's key items
//!   (`crate::quest_log::Ledger`), as the area quests' Ivory Abyssites are.
//!   The abyssites among them are held, with no effect (the engine serves
//!   none of the abyssites' effects).
//! - **Atma.** A called monster's defeat gives its atma as a field
//!   notorious monster's does (`crate::abyssea_atma`).
//!
//! Only Abyssea - Konschtat, Tahrongi, La Theine, Attohwa, Altepa and
//! Grauberg are carried: LandSandBoat's ??? of Abyssea - Misareaux, Vunkerl
//! and Uleguerand are stubs (no pop data), so Cirein-croin, Sedna and
//! Resheph cannot be called (gap).
//!
//! ENGINE readings:
//! - There is no trade window: examining a ??? while holding its items (or
//!   key items) hands them over and calls its monster at once, as the Sky's
//!   and the Sea's ??? do (LandSandBoat asks to confirm the key items in its
//!   event 1020; the engine plays no event). Without them the ??? names what
//!   it asks for (engine text after the owned "keen senses" line).
//! - LandSandBoat calls the monster at the character's feet beside the ???;
//!   the engine stands it at the nearest spot that bears it to the ???'s
//!   spot (the ??? that called it), until defeated or the area is left.
//! - The calls are session state: an arrival or a restore sends the called
//!   monsters away.
//! - Its statistics are the engine's notorious level profile at the top of
//!   LandSandBoat's level range, at most 75 (engine policy); a monster whose
//!   LandSandBoat spawn row gives no level (0) is given 75 (ENGINE-AUTHORED).
//!   The fight scripts (staggers, weaknesses, the Abyssea mixins) are not
//!   carried.
//! - The lines the ??? and the calls write are engine text, but "Lost key
//!   item" and "Obtained key item", which follow the owned messages.
use glam::Vec3;
use std::sync::OnceLock;

/// The table (`content/lsb/abyssea-pops.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/abyssea-pops.tsv");

/// A defeat gives each key item of its list one time in this many.
pub const KEY_ODDS: u64 = 5;

/// How far below its spot a ??? may find its floor (metres).
pub const FLOOR_REACH: f32 = 2.5;

/// The areas whose ??? the table holds.
pub const AREAS: [u16; 6] = [15, 45, 132, 215, 218, 254];

/// What a ??? asks of the character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Items, one of each (LandSandBoat's trade).
    Items(Vec<u16>),
    /// Key items, every one held (spent on the call).
    Keys(Vec<u16>),
}

/// A ??? that calls a notorious monster.
#[derive(Clone, Debug, PartialEq)]
pub struct Pop {
    pub zone: u16,
    /// Its owned entity id (LandSandBoat's npc id).
    pub id: u32,
    /// LandSandBoat's spot (server frame: y is down).
    pub at: [f32; 3],
    /// The monster it calls (its spawn id).
    pub monster: u32,
    pub needs: Needs,
}

impl Pop {
    /// Its spot in the engine frame (x, -y, z).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
}

struct Tables {
    pops: Vec<Pop>,
    keys: Vec<(String, Vec<u16>)>,
}

fn parse(text: &str) -> Result<Tables, String> {
    let mut t = Tables {
        pops: Vec::new(),
        keys: Vec::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("abyssea pop row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let list = |s: &str| -> Result<Vec<u16>, String> {
            let v = s
                .split(',')
                .map(|n| n.parse::<u16>().map_err(|_| bad()))
                .collect::<Result<Vec<_>, _>>()?;
            if v.is_empty() || v.len() > 8 || v.contains(&0) {
                return Err(bad());
            }
            Ok(v)
        };
        match f[..] {
            ["qm", zone, id, x, y, z, monster, needs] => {
                let zone: u16 = zone.parse().map_err(|_| bad())?;
                let id: u32 = id.parse().map_err(|_| bad())?;
                let monster: u32 = monster.parse().map_err(|_| bad())?;
                let num = |s: &str| {
                    s.parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(bad)
                };
                let needs = if let Some(items) = needs.strip_prefix("item:") {
                    Needs::Items(list(items)?)
                } else if let Some(keys) = needs.strip_prefix("key:") {
                    Needs::Keys(list(keys)?)
                } else {
                    return Err(bad());
                };
                if !AREAS.contains(&zone)
                    || id >> 12 != 0x01000 | u32::from(zone)
                    || monster >> 12 != 0x01000 | u32::from(zone)
                    || t.pops.iter().any(|p| p.id == id)
                {
                    return Err(bad());
                }
                t.pops.push(Pop {
                    zone,
                    id,
                    at: [num(x)?, num(y)?, num(z)?],
                    monster,
                    needs,
                });
            }
            ["key", name, keys] => {
                if name.is_empty() || t.keys.iter().any(|(n, _)| n == name) {
                    return Err(bad());
                }
                t.keys.push((name.to_owned(), list(keys)?));
            }
            _ => return Err(bad()),
        }
    }
    Ok(t)
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("abyssea-pops.tsv"))
}

/// Every ??? of the table, in table order.
pub fn pops() -> &'static [Pop] {
    &tables().pops
}

/// Every ??? of `zone` the engine places, with its spot (server frame).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, [f32; 3])> {
    pops()
        .iter()
        .filter(move |p| p.zone == zone)
        .map(|p| (p.id, p.at))
}

/// Whether `id` of `zone` is one of the ??? (an undrawn session object).
pub fn actor(zone: u16, id: u32) -> bool {
    pop(zone, id).is_some()
}

/// The ??? `id` of `zone`.
pub fn pop(zone: u16, id: u32) -> Option<&'static Pop> {
    pops().iter().find(|p| p.zone == zone && p.id == id)
}

/// Whether some ??? calls `monster`.
pub fn called(monster: u32) -> bool {
    pops().iter().any(|p| p.monster == monster)
}

/// Every monster a ??? calls (each once, in table order).
pub fn monsters() -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for p in pops() {
        if !out.contains(&p.monster) {
            out.push(p.monster);
        }
    }
    out
}

/// The key items a defeat of the monster named `name` may give
/// (LandSandBoat's name; spaces match its underscores).
pub fn key_drops(name: &str) -> &'static [u16] {
    let name = name.replace(' ', "_");
    tables()
        .keys
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(&name))
        .map_or(&[], |(_, k)| k.as_slice())
}

/// Every key item the table names (a ??? asks for it or a defeat gives it).
pub fn key_items() -> Vec<u16> {
    let mut out: Vec<u16> = tables()
        .keys
        .iter()
        .flat_map(|(_, k)| k.iter().copied())
        .chain(pops().iter().flat_map(|p| match &p.needs {
            Needs::Keys(k) => k.clone(),
            Needs::Items(_) => Vec::new(),
        }))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Every item a ??? asks for.
pub fn pop_items() -> Vec<u16> {
    let mut out: Vec<u16> = pops()
        .iter()
        .flat_map(|p| match &p.needs {
            Needs::Items(i) => i.clone(),
            Needs::Keys(_) => Vec::new(),
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The called monster's name (its quest spawn row's).
pub fn name(monster: u32) -> String {
    crate::quest_spawns::spawn(monster).map_or_else(|| "Something".into(), |s| s.name.clone())
}

/// What the ??? says to a character without its items (engine text after
/// the owned line).
pub fn hint(p: &Pop) -> String {
    let names: Vec<String> = match &p.needs {
        Needs::Items(items) => items.iter().map(|i| label(*i).to_owned()).collect(),
        Needs::Keys(keys) => keys
            .iter()
            .map(|k| crate::quest_log::key_item_name(*k))
            .collect(),
    };
    format!(
        "Your keen senses tell you that something may happen if only you had {}: {}.",
        if names.len() == 1 {
            "this item"
        } else {
            "these items"
        },
        names.join(", ")
    )
}

fn label(item: u16) -> &'static str {
    crate::inventory::Item::decode(u32::from(item)).map_or("item", |i| i.label())
}

/// A line of the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// An item handed over at a ???.
    Handed(u16),
    /// A key item spent at a ??? (the owned "Lost key item" line).
    Spent(u16),
    /// A monster called.
    Called(u32),
    /// A key item a defeat gave (the owned "Obtained key item" line).
    Obtained(u16),
    /// Items of a called monster's loot the engine does not carry.
    LeftOut(u8),
}

impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Handed(item) => format!("You hand over the {}.", label(item)),
            Self::Spent(key) => format!("Lost key item: {}.", crate::quest_log::key_item_name(key)),
            Self::Called(monster) => format!("{} appears!", name(monster)),
            Self::Obtained(key) => format!(
                "Obtained key item: {}.",
                crate::quest_log::key_item_name(key)
            ),
            Self::LeftOut(1) => "1 item of the loot the engine does not carry is left out.".into(),
            Self::LeftOut(n) => {
                format!("{n} items of the loot the engine does not carry are left out.")
            }
        }
    }
}

/// What examining a ??? does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// Nothing happens: its monster stands.
    Nothing,
    /// Its items or key items are not all held: it names them.
    Asks(&'static Pop),
    /// It takes its items or key items and calls its monster.
    Calls(&'static Pop),
}

/// The session's calls (never saved: an arrival or a restore sends the
/// called monsters away).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The monsters called and not yet defeated, with the ??? that called
    /// each.
    called: Vec<(u32, u32)>,
}

impl Session {
    /// Whether `monster` is called and not yet defeated.
    pub fn up(&self, monster: u32) -> bool {
        self.called.iter().any(|(m, _)| *m == monster)
    }
    /// The called monsters still standing, in call order.
    pub fn called(&self) -> impl Iterator<Item = u32> + '_ {
        self.called.iter().map(|(m, _)| *m)
    }
    /// An arrival sends every called monster away.
    pub fn arrive(&mut self) {
        self.called.clear();
    }
    /// Examining ??? `id` of `zone`; `item` and `key` say whether an item
    /// or a key item is held. The session records a call.
    pub fn examine(
        &mut self,
        zone: u16,
        id: u32,
        item: impl Fn(u16) -> bool,
        key: impl Fn(u16) -> bool,
    ) -> Examined {
        let Some(p) = pop(zone, id) else {
            return Examined::Nothing;
        };
        if self.up(p.monster) {
            return Examined::Nothing;
        }
        let held = match &p.needs {
            Needs::Items(items) => items.iter().all(|i| item(*i)),
            Needs::Keys(keys) => keys.iter().all(|k| key(*k)),
        };
        if !held {
            return Examined::Asks(p);
        }
        self.called.push((p.monster, p.id));
        Examined::Calls(p)
    }
    /// A call that cannot stand (no owned floor bears the monster) is
    /// dropped.
    pub fn forget(&mut self, monster: u32) {
        self.called.retain(|(m, _)| *m != monster);
    }
    /// A defeated monster: no longer called. `true` when it was.
    pub fn defeated(&mut self, monster: u32) -> bool {
        let before = self.called.len();
        self.forget(monster);
        self.called.len() != before
    }
    /// Where a called monster stands: the spot of the ??? that called it
    /// (engine frame).
    pub fn spot(&self, monster: u32) -> Option<Vec3> {
        let (_, qm) = self.called.iter().find(|(m, _)| *m == monster)?;
        pops().iter().find(|p| p.id == *qm).map(Pop::spot)
    }
}

/// Whether a defeat with uniform draw `draw` gives the `n`-th key item of
/// its list (each its own one-in-five draw).
pub fn key_drawn(draw: u64, n: usize) -> bool {
    let mut x = draw ^ (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)).is_multiple_of(KEY_ODDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_spawns::{spawn, Caller};

    #[test]
    fn the_table_holds_the_six_areas_pops() {
        let count = |zone: u16| pops().iter().filter(|p| p.zone == zone).count();
        assert_eq!(
            AREAS.map(count),
            [21, 21, 21, 25, 22, 22],
            "??? rows per area"
        );
        assert_eq!(monsters().len(), 114);
        // Kukulkan: three ???, the three key items of Alkonost, Keratyrannos
        // and Arimaspi; the first Kukulkan spawn.
        let kukulkan: Vec<&Pop> = pops().iter().filter(|p| p.monster == 16_838_872).collect();
        assert_eq!(kukulkan.len(), 3);
        assert_eq!(kukulkan[0].needs, Needs::Keys(vec![1464, 1465, 1466]));
        // Alkonost: a Giant Bugard Tusk.
        let alkonost = pop(15, 16_839_087).unwrap();
        assert_eq!(
            (alkonost.monster, &alkonost.needs),
            (16_838_979, &Needs::Items(vec![2912]))
        );
        // Briareus' three key items.
        assert!(pops().iter().any(|p| p.zone == 132
            && p.monster == 17_318_446
            && p.needs == Needs::Keys(vec![1482, 1483, 1484])));
        assert_eq!(key_drops("Alkonost"), [1464]);
        assert_eq!(key_drops("Long-Barreled Chariot"), [1519, 1399]);
        assert_eq!(key_drops("Mangy-tailed Marvin"), [1412]);
        assert!(key_drops("Turul").is_empty());
        assert!(pop_items().len() == 84 && key_items().len() == 100);
    }

    #[test]
    fn every_called_monster_is_an_abyssea_quest_spawn_beside_its_first_qm() {
        for m in monsters() {
            let s = spawn(m).unwrap_or_else(|| panic!("{m}"));
            assert_eq!(s.caller, Caller::Abyssea, "{}", s.name);
            let first = pops().iter().find(|p| p.monster == m).unwrap();
            assert_eq!(s.zone, first.zone, "{}", s.name);
            assert!(s.at.distance(first.spot()) < 0.01, "{}", s.name);
            assert_eq!(s.level(), 75, "{}", s.name);
        }
        // Every final notorious monster of the six area quests.
        for wanted in [
            "Kukulkan",
            "Glavoid",
            "Briareus",
            "Itzpapalotl",
            "Bennu",
            "Amphitrite",
        ] {
            assert!(monsters().iter().any(|m| name(*m) == wanted), "{wanted}");
        }
    }

    #[test]
    fn a_qm_takes_its_items_or_key_items_and_answers_nothing_while_its_monster_stands() {
        let mut s = Session::default();
        let alkonost = pop(15, 16_839_087).unwrap();
        let none = |_: u16| false;
        assert_eq!(
            s.examine(15, alkonost.id, none, none),
            Examined::Asks(alkonost)
        );
        let tusk = |i: u16| i == 2912;
        assert_eq!(
            s.examine(15, alkonost.id, tusk, none),
            Examined::Calls(alkonost)
        );
        assert!(s.up(alkonost.monster));
        assert_eq!(s.examine(15, alkonost.id, tusk, none), Examined::Nothing);
        // Not another area's ???.
        assert_eq!(s.examine(45, alkonost.id, tusk, none), Examined::Nothing);
        assert!(s.spot(alkonost.monster).unwrap().distance(alkonost.spot()) < 0.01);
        // Kukulkan's second ??? calls him beside itself.
        let second = pops()
            .iter()
            .filter(|p| p.monster == 16_838_872)
            .nth(1)
            .unwrap();
        let keys = |k: u16| [1464, 1465, 1466].contains(&k);
        assert_eq!(
            s.examine(15, second.id, none, |k| k == 1464),
            Examined::Asks(second)
        );
        assert_eq!(
            s.examine(15, second.id, none, keys),
            Examined::Calls(second)
        );
        assert!(s.spot(16_838_872).unwrap().distance(second.spot()) < 0.01);
        assert!(s.defeated(alkonost.monster) && !s.defeated(alkonost.monster));
        assert_eq!(s.called().collect::<Vec<_>>(), [16_838_872]);
        s.arrive();
        assert_eq!(s, Session::default());
        assert!(hint(alkonost).ends_with("this item: Gt. Bugard Tusk."));
    }

    #[test]
    fn a_defeat_gives_a_key_item_one_time_in_five() {
        let mut given = [0u32; 2];
        for draw in 0..10_000u64 {
            let d = draw.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (draw << 17);
            for (n, g) in given.iter_mut().enumerate() {
                if key_drawn(d, n) {
                    *g += 1;
                }
            }
        }
        for g in given {
            assert!(g.abs_diff(2000) < 200, "{g}");
        }
    }
}
