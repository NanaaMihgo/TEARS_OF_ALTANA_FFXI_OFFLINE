//! Equipment sets: what every slot wears, kept under a number and a name and
//! put on again at once (`/equipset N`, or the Equipment Sets window of
//! `play::books`). The original keeps them with the character's settings,
//! not on its server; here they stand beside the macro file as
//! `character-<id>.gearsets`, never in a save.
//!
//! A set remembers all sixteen slots; one saved empty is emptied when the
//! set is worn. Every piece goes through the equipment screen's own path, so
//! the host's rules (job, level, both hands, a fight) decide each, and a
//! piece in a Mog Wardrobe is worn from there.
use super::*;
use crate::macros::GEAR_SETS;
use std::collections::BTreeMap;
use std::path::PathBuf;
use world_core::{inventory::Item, loadout::Slot};

/// Characters in a set's name.
pub const NAME_MAX: usize = 20;
const HEADER: &str =
    "# Tears of Altana Offline equipment sets: presentation preference, never part of a save.\n";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GearSet {
    pub name: String,
    pub worn: [Option<Item>; 16],
}

#[derive(Debug, Default)]
pub struct GearSets {
    pub sets: BTreeMap<u8, GearSet>,
    store: Option<PathBuf>,
    loaded: Option<Option<PathBuf>>,
    /// The file could not be read: it is never written over.
    locked: bool,
}

pub fn serialize(sets: &BTreeMap<u8, GearSet>) -> String {
    let mut out = format!("{HEADER}version = 1\n");
    for (n, set) in sets {
        let worn: Vec<String> = set
            .worn
            .iter()
            .map(|i| i.map_or(0, |i| i as u32).to_string())
            .collect();
        out.push_str(&format!(
            "{} = {} {}\n",
            n + 1,
            worn.join(","),
            crate::macros::clean(&set.name, NAME_MAX)
        ));
    }
    out
}

/// The sets of a file; an item this version does not know leaves its slot
/// empty, a malformed line is skipped.
pub fn parse(text: &str) -> Result<BTreeMap<u8, GearSet>, String> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("version = 1") {
        return Err("unknown version".into());
    }
    let row = |line: &str| -> Option<(u8, GearSet)> {
        let (n, rest) = line.split_once('=')?;
        let n: usize = n.trim().parse().ok()?;
        let rest = rest.trim();
        let (worn, name) = rest.split_once(' ').unwrap_or((rest, ""));
        let ids: Vec<u32> = worn
            .split(',')
            .map(|i| i.parse().ok())
            .collect::<Option<_>>()?;
        if !(1..=GEAR_SETS).contains(&n) || ids.len() != 16 {
            return None;
        }
        Some((
            (n - 1) as u8,
            GearSet {
                name: crate::macros::clean(name, NAME_MAX),
                worn: std::array::from_fn(|i| Item::decode(ids[i]).ok()),
            },
        ))
    };
    Ok(lines.filter_map(row).collect())
}

impl GearSets {
    pub fn set_store(&mut self, store: Option<PathBuf>) {
        if self.loaded.as_ref() == Some(&store) {
            return;
        }
        self.loaded = Some(store.clone());
        self.store = store;
        self.sets.clear();
        self.locked = false;
        let Some(path) = &self.store else {
            return;
        };
        let read = match std::fs::read_to_string(path) {
            Ok(text) => parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => Err(e.to_string()),
        };
        match read {
            Ok(sets) => self.sets = sets,
            Err(e) => {
                log::warn!("equipment sets {} ignored and kept: {e}", path.display());
                self.locked = true;
            }
        }
    }
    /// Writes the file; why the change is not kept, if it is not.
    fn save(&self) -> Option<String> {
        let path = match &self.store {
            Some(path) if !self.locked => path,
            _ => return Some("It lasts until you quit: its file cannot be written.".into()),
        };
        let temp = path.with_extension("gearsets.tmp");
        std::fs::write(&temp, serialize(&self.sets))
            .and_then(|()| std::fs::rename(&temp, path))
            .err()
            .map(|e| {
                log::warn!("equipment sets not saved to {}: {e}", path.display());
                format!("It lasts until you quit: {e}")
            })
    }
}

impl PlayState {
    pub fn set_gear_sets_store(&mut self, store: Option<PathBuf>) {
        self.gear_sets.set_store(store);
    }
    /// "Set 3" or "Set 3: name".
    pub(super) fn gear_set_label(&self, n: u8) -> String {
        match self.gear_sets.sets.get(&n) {
            Some(s) if !s.name.is_empty() => format!("Set {}: {}", n + 1, s.name),
            _ => format!("Set {}", n + 1),
        }
    }
    /// Keeps what is worn now as set `n` (its name stays).
    pub(super) fn keep_gear_set(&mut self, n: u8) -> String {
        let worn = Slot::ALL.map(|s| self.inventory.equipped(s));
        self.gear_sets.sets.entry(n).or_default().worn = worn;
        let pieces = worn.iter().flatten().count();
        let kept = self.gear_sets.save().unwrap_or_default();
        format!(
            "{} holds your {pieces} worn pieces. {kept}",
            self.gear_set_label(n)
        )
    }
    pub(super) fn name_gear_set(&mut self, n: u8, name: &str) -> String {
        self.gear_sets.sets.entry(n).or_default().name = crate::macros::clean(name, NAME_MAX);
        let kept = self.gear_sets.save().unwrap_or_default();
        format!("{}. {kept}", self.gear_set_label(n))
    }
    pub(super) fn clear_gear_set(&mut self, n: u8) -> String {
        self.gear_sets.sets.remove(&n);
        let kept = self.gear_sets.save().unwrap_or_default();
        format!("Set {} is empty. {kept}", n + 1)
    }
    /// Puts set `n` on: what it changed, or why it changed nothing.
    pub(super) fn wear_gear_set(&mut self, n: u8) -> Result<String, String> {
        let Some(set) = self.gear_sets.sets.get(&n).cloned() else {
            return Err(format!("Equipment set {} is empty.", n + 1));
        };
        // The equipment screen may show a companion's: a set is the player's.
        let companion = self.companion_gear.take();
        let done = self.wear(&set.worn);
        self.companion_gear = companion;
        let label = self.gear_set_label(n);
        match done {
            (0, None) => Ok(format!("{label} is worn already.")),
            (0, Some(why)) => Err(format!("{label}: {why}.")),
            (_, None) => Ok(format!("{label} is worn.")),
            (_, Some(why)) => Ok(format!("{label} is worn, but not all of it: {why}.")),
        }
    }
    /// Slots changed, and the first reason a slot was not.
    fn wear(&mut self, worn: &[Option<Item>; 16]) -> (usize, Option<String>) {
        let before = Slot::ALL.map(|s| self.inventory.equipped(s));
        let changes: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|s| before[*s as usize] != worn[*s as usize])
            .collect();
        // First what comes off for good, or stands in another slot's way: a
        // ring that changes hands, a shield beside a two-handed weapon.
        for &slot in &changes {
            let on = self.inventory.equipped(slot);
            let elsewhere = changes
                .iter()
                .any(|s| *s != slot && on.is_some() && worn[*s as usize] == on);
            if on.is_some() && (worn[slot as usize].is_none() || elsewhere) {
                self.gear_equip(slot, None);
            }
        }
        let mut why = None;
        for &slot in &changes {
            let item = worn[slot as usize];
            if self.inventory.equipped(slot) == item {
                continue;
            }
            let blocker = match item {
                Some(i) if self.gear_count(i) == 0 => Some(format!("you have no {}", i.label())),
                _ => self
                    .gear_blocker(slot, item)
                    .map(|b| b.trim_end_matches('.').to_owned()),
            };
            if (blocker.is_some() || !self.gear_equip(slot, item)) && why.is_none() {
                let mut text = blocker.unwrap_or_else(|| "stop moving first".into());
                if let Some(first) = text.get_mut(..1) {
                    first.make_ascii_lowercase();
                }
                why = Some(text);
            }
        }
        let after = Slot::ALL.map(|s| self.inventory.equipped(s));
        let changed = (0..16).filter(|&i| before[i] != after[i]).count();
        (changed, why)
    }
    /// `/equip SLOT ["Item"]`.
    pub(super) fn equip_named(&mut self, slot: Slot, name: Option<&str>) -> Result<(), String> {
        let companion = self.companion_gear.take();
        let result = self.equip_player(slot, name);
        self.companion_gear = companion;
        result
    }
    fn equip_player(&mut self, slot: Slot, name: Option<&str>) -> Result<(), String> {
        let item = match name {
            None => None,
            Some(name) => Some(self.equipment_named(slot, name)?),
        };
        if self.inventory.equipped(slot) == item {
            return Ok(());
        }
        if self.gear_equip(slot, item) {
            Ok(())
        } else {
            Err(self
                .gear_blocker(slot, item)
                .unwrap_or("Stop moving first")
                .into())
        }
    }
    /// The carried item called `name`, one the slot takes first (a name two
    /// items share).
    fn equipment_named(&self, slot: Slot, name: &str) -> Result<Item, String> {
        let wanted = crate::macros::name_key(name);
        let bags = &self.mog_room.bags;
        let wardrobes = (world_core::mog_bags::WARDROBES..world_core::mog_bags::BAGS)
            .flat_map(|b| bags.slots(b));
        let named: Vec<Item> = self
            .inventory
            .stacks
            .iter()
            .chain(wardrobes)
            .filter_map(|s| s.item)
            // What is worn from a wardrobe lies in no bag now.
            .chain(Slot::ALL.iter().filter_map(|s| self.inventory.equipped(*s)))
            .filter(|i| {
                // Whole names only: "Ring +1" is not "Ring".
                crate::macros::name_key(self.item_name(*i)) == wanted
                    || crate::macros::name_key(i.label()) == wanted
            })
            .collect();
        named
            .iter()
            .find(|i| self.gear_blocker(slot, Some(**i)).is_none())
            .or(named.first())
            .copied()
            .ok_or_else(|| format!("You carry no \"{name}\"."))
    }
    /// An item by the install's name, else the engine's.
    pub(super) fn item_name(&self, item: Item) -> &str {
        self.item_art
            .as_ref()
            .map_or(item.label(), |a| a.name(item as u32, item.label()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::campaign_play;
    use super::*;
    use crate::macros::{Act, Book};
    use world_core::jobs::Job;

    #[test]
    fn a_file_of_sets_reads_back_and_leaves_out_unknown_items() {
        let mut sets = BTreeMap::new();
        let mut worn = [None; 16];
        worn[0] = Some(Item::BronzeSword);
        sets.insert(
            4,
            GearSet {
                name: "Fight = on".into(),
                worn,
            },
        );
        let text = serialize(&sets);
        assert_eq!(parse(&text).unwrap(), sets);
        assert!(parse(&text.replace("version = 1", "version = 9")).is_err());
        let unknown = text.replace(&format!("{},", Item::BronzeSword as u32), "4000000000,");
        assert_eq!(parse(&unknown).unwrap()[&4].worn[0], None);
        assert_eq!(parse("version = 1\n900 = 1\nx\n").unwrap().len(), 0);
    }

    #[test]
    fn a_kept_set_is_worn_again_and_says_what_is_missing() {
        let dir = std::env::temp_dir().join(format!("gearsets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("character-test.gearsets");
        let mut play = campaign_play(Job::Warrior, |cp| {
            let (career, journey) = (cp.career, cp.journey);
            cp.inventory.enable_loadout(career, journey).unwrap();
            cp.inventory.add(Item::BronzeSword, 1);
            cp.inventory.add(Item::BronzeDagger, 1);
        });
        play.set_gear_sets_store(Some(file.clone()));
        let sword = Item::BronzeSword;
        let name = format!("\"{}\"", sword.label());
        let act = |text: &str| crate::macros::parse_chat(text).unwrap().unwrap();
        play.run_macro_act(act(&format!("/equip main {name}")));
        assert_eq!(
            play.inventory.equipped(Slot::Main),
            Some(sword),
            "{:?}",
            play.notice
        );
        play.keep_gear_set(0);
        play.run_macro_act(act("/equip main"));
        assert_eq!(play.inventory.equipped(Slot::Main), None);
        play.run_macro_act(Act::EquipSet(0));
        assert_eq!(play.inventory.equipped(Slot::Main), Some(sword));
        assert!(play.wear_gear_set(0).unwrap().contains("already"));
        assert!(play.wear_gear_set(1).is_err());
        // A piece no longer owned: the rest is worn, and it is named.
        play.gear_sets.sets.get_mut(&0).unwrap().worn[0] = Some(Item::IronSword);
        let said = play.wear_gear_set(0);
        assert!(
            format!("{said:?}").contains(Item::IronSword.label()),
            "{said:?}"
        );
        // It comes back with the next launch.
        play.name_gear_set(0, "Fight");
        let mut again = campaign_play(Job::Warrior, |_| {});
        again.set_gear_sets_store(Some(file));
        assert_eq!(again.gear_set_label(0), "Set 1: Fight");
        again.run_macro_act(Act::OpenBook(Book::EquipmentSets));
        assert!(again.game_modal().is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
