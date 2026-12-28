//! What the worn pieces of a gear set give together
//! (`content/lsb/gear-sets.tsv`): from `least` pieces on, more with each
//! further one. A set the engine has too few pieces of is skipped, so new
//! gear brings its set with it.
use crate::{
    gear_mods::Mod,
    inventory::{Bag, Item},
    jobs::Career,
    loadout::Slot,
};
use std::{collections::HashMap, sync::OnceLock};

pub const SOURCE: &str = include_str!("../content/lsb/gear-sets.tsv");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub id: u16,
    pub least: usize,
    /// Pieces past it count no further.
    pub most: usize,
    pub pieces: Vec<Item>,
    /// A value a step from `least` up; the last stands for the rest.
    pub mods: Vec<(Mod, Vec<i32>)>,
}
impl Set {
    fn value(&self, m: Mod, worn: usize) -> i32 {
        let Some(step) = worn.min(self.most).checked_sub(self.least) else {
            return 0;
        };
        self.mods
            .iter()
            .filter(|(have, _)| *have == m)
            .map(|(_, v)| v[step.min(v.len() - 1)])
            .sum()
    }
}

/// A set's modifier: the uncapped damage kinds count as the plain ones, and
/// what no rule reads is left out.
fn modifier(name: &str) -> Option<Mod> {
    let name = match name {
        "UDMGMAGIC" => "DMGMAGIC",
        "UDMGBREATH" => "DMGBREATH",
        n => n,
    };
    Mod::decode(name).ok().flatten()
}

fn parse(source: &str) -> Result<Vec<Set>, String> {
    let mut out = Vec::new();
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("set\tleast\tmost\tpieces\tmodifiers") {
        return Err("Invalid gear set header".into());
    }
    for line in lines {
        let bad = || format!("Invalid gear set {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let [id, least, most, pieces, mods] = f[..] else {
            return Err(bad());
        };
        let n = |s: &str| s.parse::<u32>().map_err(|_| bad());
        let mut held = Vec::new();
        for p in pieces.split(',') {
            if let Ok(item) = Item::decode(n(p)?) {
                held.push(item);
            }
        }
        let mut values = Vec::new();
        for part in mods.split(", ") {
            let (name, steps) = part.split_once(' ').ok_or_else(bad)?;
            let steps: Vec<i32> = steps
                .split('/')
                .map(|v| v.parse().map_err(|_| bad()))
                .collect::<Result<_, _>>()?;
            if let Some(m) = modifier(name) {
                values.push((m, steps));
            }
        }
        let set = Set {
            id: n(id)? as u16,
            least: n(least)? as usize,
            most: match n(most)? {
                0 => usize::MAX,
                n => n as usize,
            },
            pieces: held,
            mods: values,
        };
        if set.least < 2 || set.most < set.least {
            return Err(bad());
        }
        if set.pieces.len() >= set.least && !set.mods.is_empty() {
            out.push(set);
        }
    }
    Ok(out)
}

/// The sets the engine has the pieces of.
pub fn all() -> &'static [Set] {
    static SETS: OnceLock<Vec<Set>> = OnceLock::new();
    SETS.get_or_init(|| parse(SOURCE).expect("bundled gear set table"))
}
/// The sets (their places in [`all`]) a piece belongs to.
fn sets_of(item: Item) -> &'static [usize] {
    static AT: OnceLock<HashMap<u32, Vec<usize>>> = OnceLock::new();
    AT.get_or_init(|| {
        let mut at: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, set) in all().iter().enumerate() {
            for p in &set.pieces {
                at.entry(*p as u32).or_default().push(i);
            }
        }
        at
    })
    .get(&(item as u32))
    .map_or(&[], Vec::as_slice)
}
/// The sets some piece of which is worn, with how many are.
fn worn(level: u8, bag: Bag) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for item in Slot::ALL
        .into_iter()
        .filter_map(|slot| bag.equipped(slot).filter(|i| bag.count(*i) > 0))
    {
        let sets = sets_of(item);
        // A piece above the level counts for nothing.
        if sets.is_empty() || crate::kept_gear::row(item).is_some_and(|r| r.level > level) {
            continue;
        }
        for set in sets {
            match out.iter_mut().find(|(s, _)| s == set) {
                Some((_, n)) => *n += 1,
                None => out.push((*set, 1)),
            }
        }
    }
    out
}
/// What the worn sets give of a modifier.
pub fn bonus(career: Career, bag: Bag, m: Mod) -> i32 {
    worn(crate::melee_skills::career_level(career), bag)
        .into_iter()
        .map(|(set, n)| all()[set].value(m, n))
        .sum()
}
/// Whether the equipped pieces can make a set that changes a swing's
/// interval at any level (`gear_mods::wears_haste`).
pub fn swings(bag: Bag) -> bool {
    worn(u8::MAX, bag).into_iter().any(|(set, n)| {
        crate::gear_mods::SWING
            .into_iter()
            .any(|m| all()[set].value(m, n) != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sets_give_by_their_worn_pieces() {
        assert!(all().len() >= 18, "{}", all().len());
        let set = |id| all().iter().find(|s| s.id == id).unwrap();
        let slim = set(25);
        assert_eq!(slim.pieces.len(), 4);
        let store: Vec<i32> = (0..6).map(|n| slim.value(Mod::StoreTp, n)).collect();
        assert_eq!(store, [0, 0, 5, 10, 20, 20]);
        // Two of the earring and its weapons, no more.
        assert_eq!(set(43).value(Mod::Accuracy, 3), 6);
        assert_eq!(set(6).value(Mod::SubtleBlow, 4), 0);
        assert_eq!(set(6).value(Mod::SubtleBlow, 5), 8);
        assert_eq!(set(24).value(Mod::MagicTaken, 5), -800);
        for s in all() {
            assert!(s.mods.iter().all(|(_, v)| !v.is_empty()));
            assert!(s
                .pieces
                .iter()
                .all(|p| sets_of(*p).iter().any(|i| all()[*i] == *s)));
        }
        assert!(parse("set\tleast\tmost\tpieces\tmodifiers\n1\t1\t0\t5\tACC 1").is_err());
    }
}
