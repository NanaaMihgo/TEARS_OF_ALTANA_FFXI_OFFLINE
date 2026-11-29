//! re847: the item rewards older builds withheld (they refuse an unknown
//! inventory id), given as the content that earns them completes.
//!
//! `content/lsb/item-awards.tsv` lists LandSandBoat's rewards of content
//! the engine serves (Crystal War quests, the Bastok/Windurst lines, Aht
//! Urhgan, Promathia, Apocalypse Nigh) whose items are kept beside the save
//! (`inventory::Item::kept_beside`). A reward is *claimed* once given; the
//! claims ride in the `.extras` sidecar (`world_host::extras`) with the
//! kept items. A reward whose content is complete and which is not claimed
//! is *owed* and given as soon as the bag takes it ("Obtained: ..."); while
//! it does not fit it waits ("... cannot be obtained: your inventory is
//! full", once a session). So content completed before re847 (the reward
//! withheld then) gives its reward on the next load, and a save an older
//! build rewrote (the sidecar stale, the kept items gone) gives them back.
//!
//! Dawn's rings and Apocalypse Nigh's earrings are one of several, picked
//! in retail from an event menu (LandSandBoat: 8_4_Dawn's ring menu,
//! Gilgamesh's 232/234); the engine completes both by their battlefield
//! wins, which play no such event, so **ENGINE-AUTHORED**: [`choose`] picks
//! the one suited to the main job.
use crate::{
    inventory::Item,
    jobs::Job,
    titles::{Done, Source},
};

pub const SOURCE: &str = include_str!("../content/lsb/item-awards.tsv");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Award {
    /// Its row (the claim bit).
    pub index: u8,
    /// One item, or the items of a choice.
    pub items: Vec<Item>,
    pub count: u16,
    pub source: Source,
    pub content: &'static str,
}

pub fn awards() -> &'static [Award] {
    static ROWS: std::sync::OnceLock<Vec<Award>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let mut out = Vec::new();
        for line in SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let award = parse(line, out.len() as u8)
                .unwrap_or_else(|e| panic!("item award row {line:?}: {e}"));
            out.push(award);
        }
        assert!(out.len() <= 64, "item award claims are 64 bits");
        out
    })
}

fn parse(line: &'static str, index: u8) -> Result<Award, String> {
    let f: Vec<&'static str> = line.split('\t').collect();
    let [items, count, kind, key, content] = f[..] else {
        return Err("five fields".into());
    };
    let items = items
        .split(',')
        .map(|i| {
            i.parse::<u32>()
                .map_err(|_| "item id".to_string())
                .and_then(Item::decode)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count: u16 = count.parse().map_err(|_| "count")?;
    if items.is_empty()
        || items
            .iter()
            .any(|i| !i.kept_beside() || i.kept_stack().is_none_or(|s| count > s))
        || count == 0
        || items.len() > 1 && count != 1
    {
        return Err("items".into());
    }
    Ok(Award {
        index,
        items,
        count,
        source: crate::titles::parse_source(kind, key, content)?,
        content,
    })
}

/// The rewards claimed (bit = [`Award::index`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Claimed(u64);

impl Claimed {
    pub fn has(self, index: u8) -> bool {
        index < 64 && self.0 & (1 << index) != 0
    }
    pub fn claim(&mut self, index: u8) {
        if index < 64 {
            self.0 |= 1 << index;
        }
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn bits(self) -> u64 {
        self.0
    }
    /// Claims of rows the table holds; others are dropped.
    pub fn from_bits(bits: u64) -> Self {
        let known = awards().iter().fold(0u64, |m, a| m | (1 << a.index));
        Self(bits & known)
    }
}

/// The rewards `done` earns that are not claimed, in table order.
pub fn owed(done: &Done, claimed: Claimed) -> impl Iterator<Item = &'static Award> + '_ {
    awards()
        .iter()
        .filter(move |a| !claimed.has(a.index) && done.met(a.source))
}

/// ENGINE-AUTHORED: the item of `award` given to a character of `main` job
/// (a choice's: Dawn's Rajas Ring for the melee and ranged jobs, the
/// Sattva Ring for the tanks, the Tamas Ring for the mages; Apocalypse
/// Nigh's Static Earring for the black mages, the Magnetic for the healers
/// and singers, the Ethereal for the tanks, the Hollow for the others).
pub fn choose(award: &Award, main: Option<Job>) -> Item {
    use Job::*;
    if award.items.len() == 1 {
        return award.items[0];
    }
    let tank = matches!(main, Some(Paladin | Ninja | RuneFencer));
    let mage = matches!(
        main,
        Some(WhiteMage | BlackMage | RedMage | Bard | Summoner | Scholar | Geomancer)
    );
    let pick = |want: Item| {
        if award.items.contains(&want) {
            want
        } else {
            award.items[0]
        }
    };
    if award.items.contains(&Item::RajasRing) {
        return pick(if tank {
            Item::SattvaRing
        } else if mage {
            Item::TamasRing
        } else {
            Item::RajasRing
        });
    }
    pick(match main {
        Some(BlackMage | Scholar | Geomancer) => Item::StaticEarring,
        Some(WhiteMage | RedMage | Bard | Summoner) => Item::MagneticEarring,
        _ if tank => Item::EtherealEarring,
        _ => Item::HollowEarring,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_and_owes_what_completed_content_earns() {
        let a = awards();
        assert_eq!(a.len(), 18);
        assert!(a.iter().all(|r| r.items.iter().all(|i| i.kept_beside())));
        let bronze = a.iter().find(|r| r.content == "Easterly Winds").unwrap();
        assert_eq!(
            (bronze.items.clone(), bronze.count),
            (vec![Item::ImperialBronzePiece], 10)
        );
        let flag = a
            .iter()
            .find(|r| r.content == "Where Two Paths Converge")
            .unwrap();
        assert_eq!(flag.source, Source::OtherNation(1, 10));
        let mut done = Done::default();
        assert_eq!(owed(&done, Claimed::default()).count(), 0);
        done.aht_urhgan = 7; // Easterly Winds (6) and Westerly Winds (7) done
        let owed_now: Vec<_> = owed(&done, Claimed::default()).map(|r| r.content).collect();
        assert!(owed_now.contains(&"Easterly Winds"), "{owed_now:?}");
        let mut claimed = Claimed::default();
        claimed.claim(bronze.index);
        assert!(owed(&done, claimed).all(|r| r.index != bronze.index));
        assert_eq!(Claimed::from_bits(u64::MAX).bits().count_ones(), 18);
        let dawn = a.iter().find(|r| r.content == "Dawn").unwrap();
        assert_eq!(choose(dawn, Some(Job::Warrior)), Item::RajasRing);
        assert_eq!(choose(dawn, Some(Job::Paladin)), Item::SattvaRing);
        assert_eq!(choose(dawn, Some(Job::WhiteMage)), Item::TamasRing);
        let nigh = a.iter().find(|r| r.content == "Apocalypse Nigh").unwrap();
        assert_eq!(choose(nigh, Some(Job::BlackMage)), Item::StaticEarring);
        assert_eq!(choose(nigh, Some(Job::Bard)), Item::MagneticEarring);
        assert_eq!(choose(nigh, Some(Job::Ninja)), Item::EtherealEarring);
        assert_eq!(choose(nigh, None), Item::HollowEarring);
    }
}
