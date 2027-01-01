//! re817: what the field population drops, and Signet.
//!
//! Data (LandSandBoat, GPL-3.0-or-later data tables, `content/lsb/`):
//! - `mob-drops.tsv`: each field template's drop rolls (rate per mille,
//!   one item or a weighted one-of), for every template the engine's field
//!   spawns and quest spawns use;
//! - re922: `fishing-mob-drops.tsv`: the same rolls for the fishing
//!   monsters (`fishing-mobs.tsv`), each by its spawn's own template (a
//!   fished Snipper is `Snipper_fished`, not the zone's land Snipper);
//!   LandSandBoat gives 76 of the 257 none, and those drop nothing;
//! - `zone-regions.tsv`: each zone's conquest region;
//! - `conquest-guards.tsv`: the nations' gate and embassy guards.
//!
//! Behaviour (LandSandBoat's `CMobEntity::DropItems`, its treasure pool
//! and its conquest scripts read as a behaviour reference; no code copied):
//! - **Drops.** Each roll of the defeated monster's template is independent:
//!   it yields when a roll in 1000 falls under its rate; a one-of roll then
//!   picks one of its items by weight ("nothing" is an outcome). The
//!   Settings "Item drop rate" scales every rate (capped at certain), as
//!   LandSandBoat's drop-rate multiplier does. An item the engine does not
//!   carry (equipment without an engine definition) drops nothing.
//! - **Crystals.** A monster with an element that gives experience (the
//!   engine's EXP for the kill is above zero: not "too weak") yields its
//!   element's crystal (4095 + element) when the character's influence
//!   holds in its zone: Signet in the conquest regions 0-17 (retail also
//!   needs the region not to be beastman-held; ENGINE POLICY, as
//!   `warp_network`: the engine has no conquest war, so every region counts
//!   as allied), 55 % alone (LandSandBoat's solo rate; the engine's party
//!   is its own companions, so the character always rolls alone). Sanction
//!   (Aht Urhgan), Sigil (the [S] fronts) and Ionis (Adoulin) are the
//!   other regions' influences; the engine has none of them, so those
//!   regions yield no crystals, as retail without them.
//! - **Treasure (single player).** A drop goes straight into the bag. When
//!   the bag cannot take it, it waits in the treasure pool (ten items, the
//!   oldest lost first) and goes into the bag as soon as there is room;
//!   after ten minutes (ENGINE-AUTHORED: twice the original's five) it is lost ("... was lost."). The pool is session
//!   state: leaving the area or the session loses it, as leaving a party's
//!   pool does.
//! - **Signet.** A guard of the character's own nation (its gate guards,
//!   its guards in the other nations' cities and its outposts' Conquest
//!   Overseers) bestows the nation's Signet for (rank + nation rank + 3)
//!   hours (LandSandBoat's `bestowSignet`); ENGINE POLICY: the nation rank
//!   is 1 (every region allied). Signet persists through zoning and
//!   knock-outs, counts down in play and is kept with the save in the
//!   conquest record (`crate::conquest::Record`; retail keeps it through a
//!   logout). A gate or embassy guard plays its owned conquest event; the
//!   conquest points Signet earns are `crate::conquest`'s.
use crate::inventory::Item;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/mob-drops.tsv");
/// re922: the fishing monsters' drop lists.
pub const FISHED: &str = include_str!("../content/lsb/fishing-mob-drops.tsv");
pub const REGIONS: &str = include_str!("../content/lsb/zone-regions.tsv");
pub const GUARDS: &str = include_str!("../content/lsb/conquest-guards.tsv");

/// The treasure pool's size (retail: ten items).
pub const POOL: usize = 10;
/// How long an item waits in the pool, in 60 Hz ticks. ENGINE-AUTHORED: ten
/// minutes, twice the original's five.
pub const POOL_TICKS: u64 = 10 * 60 * 60;
/// LandSandBoat's solo crystal rate under Signet (percent).
pub const SIGNET_CRYSTAL_PERCENT: u16 = 55;
/// ENGINE POLICY: the nation's conquest rank (every region allied).
pub const NATION_RANK: u8 = 1;
/// The last conquest region whose crystals Signet brings
/// (`tavnazian_archipelago`, 18, and later regions do not).
pub const LAST_SIGNET_REGION: u8 = 17;

/// The Signet line as LandSandBoat quotes it (`scripts/globals/conquest.lua`,
/// the comment at the Signet message `mOffset + 1`; GPL-3.0-or-later, see
/// NOTICE).
pub mod text {
    pub const SIGNET: &str = "You've received your nation's Signet!";
}

/// One drop roll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roll {
    /// Per mille.
    pub rate: u16,
    /// (retail item id, weight); id 0 is "nothing".
    pub items: Vec<(u16, u16)>,
}

fn parse(source: &str) -> Result<HashMap<(u16, String), Vec<Roll>>, String> {
    let mut out: HashMap<(u16, String), Vec<Roll>> = HashMap::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, template, _roll, rate, items] = f[..] else {
            return Err(format!("mob-drops row needs 5 columns: {line}"));
        };
        out.entry((
            zone.parse().map_err(|_| format!("zone: {line}"))?,
            template.to_string(),
        ))
        .or_default()
        .push(parse_roll(rate, items, line)?);
    }
    Ok(out)
}

/// One roll's rate and items (`item:weight,...`).
fn parse_roll(rate: &str, items: &str, line: &str) -> Result<Roll, String> {
    let rate: u16 = rate.parse().map_err(|_| format!("rate: {line}"))?;
    if rate == 0 || rate > 1000 {
        return Err(format!("rate out of range: {line}"));
    }
    let items = items
        .split(',')
        .map(|p| {
            let (i, w) = p.split_once(':').ok_or(format!("item: {line}"))?;
            Ok((
                i.parse().map_err(|_| format!("item: {line}"))?,
                w.parse().map_err(|_| format!("weight: {line}"))?,
            ))
        })
        .collect::<Result<Vec<(u16, u16)>, String>>()?;
    if items.is_empty() || items.iter().all(|(_, w)| *w == 0) {
        return Err(format!("roll without items: {line}"));
    }
    Ok(Roll { rate, items })
}

/// re922: the fishing monsters' rolls by (zone, template), and each
/// monster's template by its entity id.
struct Fished {
    rolls: HashMap<(u16, String), Vec<Roll>>,
    templates: HashMap<u32, (u16, String)>,
}

fn parse_fished(source: &str) -> Result<Fished, String> {
    let mut out = Fished {
        rolls: HashMap::new(),
        templates: HashMap::new(),
    };
    let mut seen: HashMap<(u16, String), u32> = HashMap::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, id, template, _roll, rate, items] = f[..] else {
            return Err(format!("fishing-mob-drops row needs 6 columns: {line}"));
        };
        let zone: u16 = zone.parse().map_err(|_| format!("zone: {line}"))?;
        let id = u32::from_str_radix(id, 16).map_err(|_| format!("id: {line}"))?;
        let key = (zone, template.to_string());
        if let Some(t) = out.templates.get(&id) {
            if *t != key {
                return Err(format!("two templates for {id:#010x}: {line}"));
            }
        }
        out.templates.insert(id, key.clone());
        // A template shared by several monsters lists its rolls once each.
        if *seen.entry(key.clone()).or_insert(id) == id {
            out.rolls
                .entry(key)
                .or_default()
                .push(parse_roll(rate, items, line)?);
        }
    }
    Ok(out)
}

fn table() -> &'static HashMap<(u16, String), Vec<Roll>> {
    static T: OnceLock<HashMap<(u16, String), Vec<Roll>>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("LandSandBoat mob-drops.tsv"))
}

fn fished() -> &'static Fished {
    static T: OnceLock<Fished> = OnceLock::new();
    T.get_or_init(|| parse_fished(FISHED).expect("LandSandBoat fishing-mob-drops.tsv"))
}

/// The rolls of a zone's template (none when it drops nothing; re922: a
/// fishing monster's template too).
pub fn rolls(zone: u16, template: &str) -> &'static [Roll] {
    let key = (zone, template.to_string());
    table()
        .get(&key)
        .or_else(|| fished().rolls.get(&key))
        .map_or(&[], Vec::as_slice)
}

/// Every template with rolls.
pub fn templates() -> impl Iterator<Item = &'static (u16, String)> {
    table().keys()
}

/// Whether any engine monster's rolls can yield retail item `item` (a quest
/// may then ask for it: `crate::quest_log` keeps it in the pouch). re922: a
/// fishing monster's rolls count too.
pub fn yields(item: u16) -> bool {
    static SEEN: OnceLock<std::collections::HashSet<u16>> = OnceLock::new();
    SEEN.get_or_init(|| {
        let fished = fished().rolls.values().flatten();
        table()
            .values()
            .flatten()
            .chain(fished)
            .flat_map(|r| r.items.iter().map(|(id, _)| *id))
            .filter(|id| *id != 0)
            .collect()
    })
    .contains(&item)
}

/// A zone's conquest region (255 when LandSandBoat lists none).
pub fn region(zone: u16) -> u8 {
    static T: OnceLock<HashMap<u16, u8>> = OnceLock::new();
    *T.get_or_init(|| {
        REGIONS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| {
                let (z, r) = l.split_once('\t').expect("zone-regions row");
                (
                    z.parse().expect("zone-regions zone"),
                    r.trim().parse().expect("zone-regions region"),
                )
            })
            .collect()
    })
    .get(&zone)
    .unwrap_or(&255)
}

/// The influence a zone's crystals need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Influence {
    Signet,
    Sanction,
    Sigil,
    Ionis,
    /// No crystals (cities, Tavnazia, Abyssea, dungeons outside a region).
    None,
}

/// LandSandBoat's region rule.
pub fn influence(zone: u16) -> Influence {
    match region(zone) {
        28..=32 => Influence::Sanction,
        33..=40 => Influence::Sigil,
        44 | 45 => Influence::Ionis,
        r if r <= LAST_SIGNET_REGION => Influence::Signet,
        _ => Influence::None,
    }
}

/// What a defeated field monster is, for its drops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub zone: u16,
    pub template: String,
    /// LandSandBoat element 1-8 (fire .. dark), 0 none.
    pub element: u8,
}

/// The field or quest monster an actor id stands for.
pub fn source(id: u32) -> Option<Source> {
    if let Some(s) = crate::field_spawns::spawn(id) {
        let tables = crate::lsb_mobs::tables().ok()?;
        let point = tables.spawn(s.lsb?)?;
        let element = tables
            .roam(point)
            .and_then(|r| r.element)
            .map_or(0, |e| e + 1);
        return Some(Source {
            zone: point.zone,
            template: point.template.clone(),
            element,
        });
    }
    let q = crate::quest_spawns::spawn(id)?;
    // re922: a fishing monster by its spawn's own template (one LandSandBoat
    // gives no drops keeps its name and drops nothing).
    if q.caller == crate::quest_spawns::Caller::Fished {
        let (zone, template) = fished()
            .templates
            .get(&id)
            .cloned()
            .unwrap_or_else(|| (q.zone, format!("{}_fished", q.name.replace(' ', "_"))));
        return Some(Source {
            zone,
            template,
            element: 0,
        });
    }
    // A called monster whose name another of its zone shares keeps its
    // LandSandBoat template (the Garden's dragoon Ix'aern).
    // A Dynamis monster by its LandSandBoat group (`crate::dynamis_spawns`).
    let template = crate::sea::template(id)
        .or_else(|| crate::dynamis_spawns::template(id))
        .map_or_else(|| q.name.replace(' ', "_"), str::to_owned);
    Some(Source {
        zone: q.zone,
        template,
        element: 0,
    })
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The items `rolls` yield for `seed` at the session's rates.
pub fn roll(rolls: &[Roll], rules: crate::session_rules::Rules, seed: u64) -> Vec<Item> {
    chosen(rolls, rules, seed)
        .into_iter()
        .filter_map(|id| Item::decode(u32::from(id)).ok())
        .collect()
}

/// The retail item numbers `rolls` yield for `seed`, whether or not the
/// engine has the item (`crate::quest_log` keeps a quest's own).
pub fn chosen(rolls: &[Roll], rules: crate::session_rules::Rules, seed: u64) -> Vec<u16> {
    let mut out = Vec::new();
    for (i, r) in rolls.iter().enumerate() {
        let draw = mix(seed ^ (i as u64 + 1).wrapping_mul(0xa076_1d64_78bd_642f));
        if (draw % 1000) as u16 >= rules.drop_permille(r.rate) {
            continue;
        }
        let total: u32 = r.items.iter().map(|(_, w)| u32::from(*w)).sum();
        let mut pick = (mix(draw) % u64::from(total)) as u32;
        let chosen = r.items.iter().find(|(_, w)| {
            if pick < u32::from(*w) {
                true
            } else {
                pick -= u32::from(*w);
                false
            }
        });
        if let Some((id, _)) = chosen.filter(|(id, _)| *id != 0) {
            out.push(*id);
        }
    }
    out
}

/// The crystal a kill yields under Signet, if its roll passes.
pub fn crystal(element: u8, rules: crate::session_rules::Rules, seed: u64) -> Option<Item> {
    let item = crate::inventory::crystal(element)?;
    let draw = mix(seed ^ 0x5157_4e45_5400_0000);
    (((draw % 1000) as u16) < rules.drop_permille(SIGNET_CRYSTAL_PERCENT * 10)).then_some(item)
}

/// Signet's duration in 60 Hz ticks for a mission rank.
pub fn signet_ticks(rank: u8) -> u64 {
    (u64::from(rank) + u64::from(NATION_RANK) + 3) * 3600 * 60
}

/// A guard that bestows Signet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guard {
    pub id: u32,
    pub zone: u16,
    pub name: &'static str,
    /// 0 San d'Oria, 1 Bastok, 2 Windurst.
    pub nation: u8,
    pub foreign: bool,
    /// Its conquest event in its zone (Signet; `crate::conquest`).
    pub event: u16,
}

pub fn guards() -> &'static [Guard] {
    static T: OnceLock<Vec<Guard>> = OnceLock::new();
    T.get_or_init(|| {
        GUARDS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let [id, zone, name, nation, kind, event] = f[..] else {
                    panic!("conquest-guards row: {l}");
                };
                Guard {
                    id: u32::from_str_radix(id, 16).expect("guard id"),
                    zone: zone.parse().expect("guard zone"),
                    name,
                    nation: nation.parse().expect("guard nation"),
                    foreign: match kind {
                        "city" => false,
                        "foreign" => true,
                        _ => panic!("guard type: {l}"),
                    },
                    event: event.parse().expect("guard event"),
                }
            })
            .collect()
    })
}

/// The guard an owned entity id stands for (through `lsb_npcs`).
pub fn guard(id: u32) -> Option<&'static Guard> {
    guards()
        .iter()
        .find(|g| crate::lsb_npcs::row(id).is_some_and(|r| r.lsb_id == g.id))
}

/// A held drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub item: Item,
    /// The tick it was lost at.
    pub until: u64,
}

/// The single player's treasure pool (session state).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Treasure {
    pub held: Vec<Held>,
}

/// What happened to a drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A monster's drop went into the bag.
    Obtained(Item),
    /// The bag could not take it: it waits in the treasure pool.
    Pooled(Item),
    /// It is Rare and one is held already: it waits in the treasure pool.
    Rare(Item),
    /// A pooled item went into the bag.
    Claimed(Item),
    /// A pooled item was lost (its time passed, or the pool was full).
    Lost(Item),
    /// A guard bestowed Signet (hours).
    Signet(u8),
}

impl Event {
    pub fn line(self) -> String {
        match self {
            Self::Obtained(i) | Self::Claimed(i) => format!("Obtained: {}.", i.label()),
            Self::Rare(i) => format!(
                "Treasure found: {}. You already hold one, and a Rare item can only be held once: it waits in the treasure pool for ten minutes (/treasure).",
                i.label()
            ),
            Self::Pooled(i) => format!(
                "Treasure found: {}. Your inventory is full: it waits in the treasure pool for ten minutes (/treasure).",
                i.label()
            ),
            Self::Lost(i) => format!("The {} was lost.", i.label()),
            Self::Signet(hours) => format!("{} ({hours} hours)", text::SIGNET),
        }
    }
}

impl Treasure {
    /// Put a drop into the bag, or the pool (the oldest lost when full).
    /// `kept`: the character's other bags, where a Rare item counts as held.
    pub fn deliver(
        &mut self,
        item: Item,
        bag: &mut crate::inventory::Bag,
        kept: &crate::mog_bags::Record,
        now: u64,
    ) -> Vec<Event> {
        let elsewhere = item.single_owned() && kept.holds(item);
        if !elsewhere && bag.add(item, 1) {
            return vec![Event::Obtained(item)];
        }
        let mut out = vec![if elsewhere || item.single_owned() && bag.count(item) > 0 {
            Event::Rare(item)
        } else {
            Event::Pooled(item)
        }];
        if self.held.len() >= POOL {
            out.push(Event::Lost(self.held.remove(0).item));
        }
        self.held.push(Held {
            item,
            until: now + POOL_TICKS,
        });
        out
    }
    /// Claim what the bag now has room for; lose what has waited too long.
    pub fn tick(
        &mut self,
        bag: &mut crate::inventory::Bag,
        kept: &crate::mog_bags::Record,
        now: u64,
    ) -> Vec<Event> {
        if self.held.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.held.retain(|h| {
            if !(h.item.single_owned() && kept.holds(h.item)) && bag.add(h.item, 1) {
                out.push(Event::Claimed(h.item));
                false
            } else if now >= h.until {
                out.push(Event::Lost(h.item));
                false
            } else {
                true
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_rules::Rules;

    #[test]
    fn the_table_parses_and_names_items_by_retail_id() {
        assert!(table().len() > 1500, "{}", table().len());
        let rolls = rolls(83, "Gnole");
        assert_eq!(
            rolls,
            &[Roll {
                rate: 10,
                items: vec![(2521, 1000)]
            }]
        );
        // Every item a roll names is a retail item; those the engine
        // carries decode (the drop items, the earlier catalog).
        let mut carried = 0;
        for r in table().values().flatten() {
            for (id, _) in &r.items {
                if *id != 0 && Item::decode(u32::from(*id)).is_ok() {
                    carried += 1;
                }
            }
        }
        assert!(carried > 3000, "{carried}");
    }

    /// ENGINE-AUTHORED row: one Lord of Onzozo in a hundred drops it.
    #[test]
    fn lord_of_onzozo_drops_the_kraken_club() {
        let club = rolls(213, "Lord_of_Onzozo")
            .iter()
            .find(|r| r.items == [(17440, 1000)])
            .unwrap();
        assert_eq!(club.rate, 10);
        assert!(Item::decode(17440).is_ok(), "the engine carries it");
    }

    /// re922: a fishing monster's drop counts for a quest's pouch item.
    #[test]
    fn a_fished_monsters_drop_is_a_yield() {
        assert!(yields(1727), "the Garhada Teak Lumber of a fished Fishtrap");
        assert!(yields(1668), "the Clean Snap Rod of a fished Lancet Jagil");
        assert!(!yields(0));
    }

    /// re922 (v135: fished-up monsters dropped nothing): every fishing
    /// monster LandSandBoat gives drops has its spawn template's rolls; the
    /// others have none, and none borrows a land template's list.
    #[test]
    fn fishing_monsters_drop_their_own_templates_rolls() {
        let mobs: Vec<_> = crate::fishing::all_mobs().collect();
        let with: Vec<_> = mobs.iter().filter(|m| !rolls_of(m.id).is_empty()).collect();
        assert_eq!((mobs.len(), with.len()), (257, 181));
        for id in fished().templates.keys() {
            assert!(crate::fishing::mob(*id).is_some(), "{id:#010x}");
        }
        // Valkurm Dunes' Stag Crab (the v135 capture's catch): Rock Salt
        // common, Land Crab Meat rare, Crab Shell very rare.
        let crab = source(0x0106_7001).unwrap();
        assert_eq!((crab.zone, crab.template.as_str()), (103, "Stag_Crab"));
        let r = rolls(103, "Stag_Crab");
        assert_eq!(
            r.iter()
                .map(|r| (r.rate, r.items.clone()))
                .collect::<Vec<_>>(),
            [
                (150, vec![(936, 1000)]),
                (50, vec![(4400, 1000)]),
                (10, vec![(881, 1000)])
            ]
        );
        // Valkurm's fished Cutter is its own template.
        let cutter = source(0x0106_7005).unwrap();
        assert_eq!(cutter.template, "Cutter_fished");
        assert_eq!(rolls(103, "Cutter_fished").len(), 3);
        // LandSandBoat's fished Greater Pugil has no drops.
        let pugil = source(0x0106_9004).unwrap();
        assert!(rolls(pugil.zone, &pugil.template).is_empty(), "{pugil:?}");
        // The items roll and those the engine carries decode.
        let mut got = std::collections::BTreeMap::new();
        for seed in 0..20_000u64 {
            for item in roll(r, Rules::DEFAULT, seed) {
                *got.entry(item as u32).or_insert(0u32) += 1;
            }
        }
        assert_eq!(got.keys().copied().collect::<Vec<_>>(), [881, 936, 4400]);
        // 15 %, 5 %, 1 % of 20,000 kills, near enough.
        assert!((2_600..3_400).contains(&got[&936]), "{got:?}");
        assert!((800..1_200).contains(&got[&4400]), "{got:?}");
        assert!((120..280).contains(&got[&881]), "{got:?}");
    }

    fn rolls_of(id: u32) -> &'static [Roll] {
        source(id).map_or(&[], |s| rolls(s.zone, &s.template))
    }

    #[test]
    fn rolls_follow_their_rates_and_the_drop_rate_setting() {
        let once = |rate: u16| Roll {
            rate,
            items: vec![(2521, 1000)],
        };
        let count = |rate: u16, rules: Rules| {
            (0..20_000u64)
                .filter(|s| !roll(&[once(rate)], rules, *s).is_empty())
                .count()
        };
        let plain = count(100, Rules::DEFAULT);
        assert!((1_800..2_200).contains(&plain), "{plain}");
        assert_eq!(count(1000, Rules::DEFAULT), 20_000);
        let double = Rules::new(100, 200, 100, 100, 100, 100, 100);
        let twice = count(100, double);
        assert!((3_700..4_300).contains(&twice), "{twice}");
        // A one-of roll picks by weight; "nothing" is an outcome.
        let pick = Roll {
            rate: 1000,
            items: vec![(0, 500), (703, 500)],
        };
        let logs = (0..10_000u64)
            .filter(|s| {
                roll(std::slice::from_ref(&pick), Rules::DEFAULT, *s) == [Item::PetrifiedLog]
            })
            .count();
        assert!((4_600..5_400).contains(&logs), "{logs}");
        // An item the engine does not carry yields nothing.
        let gear = Roll {
            rate: 1000,
            items: vec![(16_000, 1000)],
        };
        assert!(Item::decode(16_000).is_err());
        assert!(roll(&[gear], Rules::DEFAULT, 7).is_empty());
    }

    #[test]
    fn regions_decide_the_influence() {
        assert_eq!(influence(100), Influence::Signet); // West Ronfaure
        assert_eq!(influence(102), Influence::Signet); // La Theine Plateau
        assert_eq!(influence(83), Influence::Sigil); // Vunkerl Inlet [S]
        assert_eq!(influence(51), Influence::Sanction); // Wajaom Woodlands
        assert_eq!(influence(261), Influence::Ionis); // Ceizak Battlegrounds
        assert_eq!(influence(230), Influence::None); // Southern San d'Oria
        assert_eq!(influence(15), Influence::None); // Abyssea - Konschtat
    }

    #[test]
    fn crystals_follow_the_solo_signet_rate() {
        let n = (0..20_000u64)
            .filter(|s| crystal(1, Rules::DEFAULT, *s) == Some(Item::FireCrystal))
            .count();
        assert!((10_600..11_400).contains(&n), "{n}");
        assert_eq!(crystal(0, Rules::DEFAULT, 3), None);
        assert_eq!(signet_ticks(1), 5 * 3600 * 60);
    }

    #[test]
    fn guards_resolve_to_their_owned_residents() {
        assert_eq!(guards().len(), 19);
        for g in guards() {
            let row = crate::lsb_npcs::rows()
                .iter()
                .find(|r| r.lsb_id == g.id)
                .unwrap_or_else(|| panic!("{}", g.name));
            assert_eq!((row.zone, row.name), (g.zone, g.name));
            assert_eq!(guard(row.id), Some(g));
        }
    }

    #[test]
    fn the_pool_holds_ten_for_five_minutes() {
        let none = crate::mog_bags::Record::default();
        let mut bag = crate::inventory::Bag::default();
        let mut t = Treasure::default();
        assert_eq!(
            t.deliver(Item::FireCrystal, &mut bag, &none, 0),
            vec![Event::Obtained(Item::FireCrystal)]
        );
        // Fill the bag.
        let fillers: Vec<Item> = crate::inventory::drop_items::all()
            .filter(|d| !d.rare)
            .map(|d| d.item)
            .filter(|i| *i != Item::FireCrystal)
            .take(bag.capacity() - bag.used())
            .collect();
        for f in &fillers {
            assert!(bag.add(*f, 1));
        }
        assert_eq!(bag.used(), bag.capacity());
        assert!(!bag.add(Item::PetrifiedLog, 1));
        assert_eq!(
            t.deliver(Item::PetrifiedLog, &mut bag, &none, 10),
            vec![Event::Pooled(Item::PetrifiedLog)]
        );
        assert!(t.tick(&mut bag, &none, 20).is_empty());
        // Room made: claimed on the next tick.
        assert!(bag.remove(fillers[0], 1));
        assert_eq!(
            t.tick(&mut bag, &none, 30),
            vec![Event::Claimed(Item::PetrifiedLog)]
        );
        assert_eq!(bag.count(Item::PetrifiedLog), 1);
        // Five minutes without room: lost.
        let mut t = Treasure::default();
        let x = Item::IceCrystal;
        assert_eq!(t.deliver(x, &mut bag, &none, 100), vec![Event::Pooled(x)]);
        assert!(t.tick(&mut bag, &none, 100 + POOL_TICKS - 1).is_empty());
        assert_eq!(
            t.tick(&mut bag, &none, 100 + POOL_TICKS),
            vec![Event::Lost(x)]
        );
        // Eleven pooled: the oldest is lost.
        let mut t = Treasure::default();
        for _ in 0..POOL {
            t.deliver(x, &mut bag, &none, 0);
        }
        let e = t.deliver(Item::WindCrystal, &mut bag, &none, 1);
        assert_eq!(e, vec![Event::Pooled(Item::WindCrystal), Event::Lost(x)]);
        assert_eq!(t.held.len(), POOL);
    }
}
