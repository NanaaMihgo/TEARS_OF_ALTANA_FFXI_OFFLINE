//! Dynamis: the ten original areas (San d'Oria, Bastok, Windurst, Jeuno,
//! Beaucedine, Xarcabard, Valkurm, Buburimu, Qufim and Tavnazia), their
//! entry, the hour inside and the ejection, the Prismatic Hourglass and
//! the ancient currency the beastmen drop.
//!
//! The data is LandSandBoat's (`content/lsb/dynamis.tsv`, GPL-3.0-or-later
//! data); its scripts (`globals/dynamis.lua`, `effects/dynamis.lua`,
//! `mixins/dynamis_beastmen.lua`, `zones/Xarcabard/Zone.lua` and the entry
//! NPCs' scripts) were read as a behaviour reference; no code is copied.
//! The rules:
//!
//! - **Unlock.** Arriving in Xarcabard at nation rank 6 or more and main
//!   level [`LEVEL`] or more, without the Vial of Shrouded Sand, opens the
//!   way (LandSandBoat's event 13 sets bit 0 of `Dynamis_Status`; the event
//!   is not played here, a battle log line says it). The Trail Markings of
//!   a nation city then hand over the Vial of Shrouded Sand.
//! - **The hourglass.** Holding the vial, Lootblox (Davoi), Haggleblix
//!   (Beadeaux) or Antiqix (Castle Oztroja) sells the Prismatic Hourglass
//!   for [`HOURGLASS_PRICE`] gil (LandSandBoat's trade of the gil is a menu
//!   row here). The hourglass is kept: it is the key to every entry.
//! - **Entry.** An entry NPC (Trail Markings in the cities, Beaucedine
//!   Glacier and Xarcabard; Hieroglyphics in Valkurm Dunes, Buburimu
//!   Peninsula, Qufim Island and the Tavnazian Safehold) carries a
//!   character of main level [`LEVEL`] or more who holds the hourglass into
//!   its Dynamis area, at LandSandBoat's `enterPos`. Beaucedine asks the
//!   four city lords' key items, Xarcabard Beaucedine's; Valkurm, Buburimu
//!   and Qufim ask Chains of Promathia 3-5 Darkness Named done, Tavnazia
//!   their three slivers (`entryInfo.reqs`).
//! - **The hour.** Inside, [`MINUTES`] minutes run (LandSandBoat's Dynamis
//!   effect, 3600 s); the warnings at 10 and 5 minutes, 1 minute, 30 and 10
//!   seconds are LandSandBoat's (`effects/dynamis.lua`). When the time runs
//!   out the character is sent out to the area's `ejectPos`; the Somnial
//!   Threshold offers the same way out at any time. A character found in
//!   Dynamis without a running hour (a save made inside, loaded later) is
//!   sent out at once, as LandSandBoat's `zoneOnZoneIn` does without the
//!   Dynamis effect. The hour is session state, never saved.
//! - **Currency.** A beastman or Kindred defeated in Dynamis (a monster of
//!   LandSandBoat's `dynamis_*` species, which its currency mixin is given
//!   to) may drop its family's ancient currency: Ordelle bronzepieces from
//!   orcs, one byne bills from quadav, Tukuku whiteshells from yagudo, and
//!   any of the three from the others (goblins, Kindred), at LandSandBoat's base single-coin chance (100
//!   in 1000, 150 above level 90); a notorious monster adds a hundred-coin
//!   roll at 5 in 1000 (`mixins/dynamis_beastmen.lua` without Treasure
//!   Hunter or procs). The coins are bag items.
//! - **Not served (documented gaps):** the cutscenes (the vial, the first
//!   visit, the victory and the ejection events), the 24-hour wait between
//!   entries (the engine has no trusted real-time clock), the support job
//!   restriction and its unlock at the Somnial Threshold, the proc system
//!   (Treasure Hunter and the weakness procs), the relic exchange, the
//!   Timeless Hourglass and the Dynamis maps. The time extensions, refill
//!   statues, ???, lottery monsters and megaboss wins are
//!   `crate::dynamis_spawns`.
//! - **Exchange.** With the vial, a goblin of the hourglass changes its
//!   ancient currency (`rate` singles for a hundred piece, `rate` hundreds
//!   for a ten-thousand piece, a ten-thousand piece back into `rate`
//!   hundreds) and sells its shop's items for hundred pieces
//!   (`hourglassAndCurrencyExchangeNPCOnTrade`; a menu row here, no trade
//!   window).
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/dynamis.tsv");

/// The main level entry asks (LandSandBoat `DYNA_LEVEL_MIN`).
pub const LEVEL: u8 = 65;
/// The nation rank the Xarcabard unlock asks (its `Zone.lua`).
pub const RANK: u8 = 6;
/// The Prismatic Hourglass's price in gil (`PRISMATIC_HOURGLASS_COST`).
pub const HOURGLASS_PRICE: u32 = 50_000;
/// The hour in Dynamis, minutes (the Dynamis effect's 3600 s).
pub const MINUTES: u32 = 60;
/// The authority clock's rate.
pub const TICKS_PER_SECOND: u32 = 60;
/// Xarcabard, where the unlock happens.
pub const XARCABARD: u16 = 112;
/// The seconds left at which the hour warns (`effects/dynamis.lua`).
pub const WARNINGS: [u32; 5] = [600, 300, 60, 30, 10];
/// The index blocks of `warp_network::Network::Dynamis`: an entry NPC's
/// passage (its row) and an area's way out (its row of [`ejects`]).
pub const ENTRIES: u8 = 0;
pub const EJECTS: u8 = 16;
/// The goblins' menu action (`warp_network::Choice::Dynamis`).
pub const BUY_HOURGLASS: u8 = 1;
/// The currency exchanges: singles for a hundred piece, hundreds for a
/// ten-thousand piece, a ten-thousand piece for hundreds.
pub const EXCHANGE_SINGLES: u8 = 2;
pub const EXCHANGE_HUNDREDS: u8 = 3;
pub const BREAK_TEN_THOUSAND: u8 = 4;
/// The shop's rows: `SHOP + index`.
pub const SHOP: u8 = 16;
/// The most rows a goblin's shop holds.
pub const SHOP_ROWS: usize = 8;
pub const ACTIONS: [u8; 12] = [
    BUY_HOURGLASS,
    EXCHANGE_SINGLES,
    EXCHANGE_HUNDREDS,
    BREAK_TEN_THOUSAND,
    SHOP,
    SHOP + 1,
    SHOP + 2,
    SHOP + 3,
    SHOP + 4,
    SHOP + 5,
    SHOP + 6,
    SHOP + 7,
];

/// The Chains of Promathia step the Promathia areas ask done (3-5 Darkness
/// Named; done when the line has completed more steps than it).
pub const DARKNESS_NAMED: u8 = crate::promathia_zones::DARKNESS_NAMED;

/// The ancient currency (LandSandBoat item ids): single, hundred and
/// ten-thousand pieces of each kind.
pub const BRONZEPIECE: u16 = 1452;
pub const WHITESHELL: u16 = 1449;
pub const BYNE_BILL: u16 = 1455;
/// The base single-coin chance in 1000 (`thCurrency[0].single`), and above
/// level 90 (`math.floor(single * 1.5)`).
pub const SINGLE_CHANCE: u32 = 100;
pub const SINGLE_CHANCE_HIGH: u32 = 150;
/// The hundred-coin chance of a notorious monster in 1000
/// (`thCurrency[0].hundred`).
pub const HUNDRED_CHANCE: u32 = 5;

/// LandSandBoat's message texts the engine shows (the zones' `IDs.lua`
/// comments: Dynamis areas' 7338-7343, the entry zones'
/// `PLAYERS_HAVE_NOT_REACHED_LEVEL`).
pub mod text {
    pub const BEGIN: &str = "The sands of the Prismatic Hourglass have begun to fall. You have {n} minutes (Earth time) remaining in Dynamis.";
    pub const EXPELLED_IN: &str = "You will be expelled from Dynamis in {n} (Earth time).";
    pub const EXPIRED: &str = "The sands of the hourglass have emptied...";
    pub const LEVEL: &str =
        "Players who have not reached level {n} are prohibited from entering Dynamis.";
    pub const OBTAINED_VIAL: &str = "Obtained key item: Vial of Shrouded Sand.";
    pub const OBTAINED_HOURGLASS: &str = "Obtained key item: Prismatic Hourglass.";
    /// ENGINE-AUTHORED: LandSandBoat plays event 13 in Xarcabard here.
    pub const UNLOCKED: &str = "A strange sand stirs in the wind of Xarcabard. Examine the Trail Markings of a nation's city.";
    /// ENGINE-AUTHORED: the goblins' greeting and the Threshold's prompt
    /// (LandSandBoat plays their events).
    pub const VENDOR: &str = "Hourglass, hourglass! Gil for the sands of time, yes?";
    pub const THRESHOLD: &str = "A gateway to the waking world.";
    /// ENGINE-AUTHORED: an entry the character cannot take yet.
    pub const NOT_YET: &str = "Something more is needed to pass here.";
    /// ENGINE-AUTHORED: a ??? whose monster stands.
    pub const NOTHING: &str = "Nothing happens.";
    /// LandSandBoat's `DYNAMIS_TIME_EXTEND` (the zones' IDs.lua comment).
    pub const EXTENDED: &str = "Your stay in Dynamis has been extended by {n} minute{s}.";
}

/// An entry NPC: Trail Markings or Hieroglyphics.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    /// The Dynamis area it leads into.
    pub dynamis: u16,
    /// LandSandBoat's `csBit` (1-10).
    pub bit: u8,
    /// Where it places a character (`enterPos`).
    pub arrival: Point,
    /// What examining it says when it offers nothing.
    pub page: &'static str,
}

impl Entry {
    /// The display name of its NPC.
    pub fn name(&self) -> &'static str {
        if self.bit >= 7 {
            "Hieroglyphics"
        } else {
            "Trail Markings"
        }
    }
    /// Whether it is a nation city's (the vial is handed over there).
    pub fn city(&self) -> bool {
        self.bit <= 4
    }
}

/// An area's Somnial Threshold and its way out.
#[derive(Clone, Debug, PartialEq)]
pub struct Eject {
    pub dynamis: u16,
    /// The Somnial Threshold's owned entity id.
    pub id: u32,
    pub position: Vec3,
    /// Where a character leaving or ejected is sent (`ejectPos`).
    pub arrival: Point,
}

/// A goblin that sells the Prismatic Hourglass.
#[derive(Clone, Debug, PartialEq)]
pub struct Vendor {
    pub zone: u16,
    pub id: u32,
    pub name: &'static str,
    pub position: Vec3,
    pub heading: f32,
}

/// A time extension group (kept data; see the module notes).
#[derive(Clone, Debug, PartialEq)]
pub struct TimeExtension {
    pub dynamis: u16,
    pub minutes: u32,
    pub mobs: Vec<u32>,
}

/// A goblin's ancient currency and its exchange rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exchange {
    pub zone: u16,
    /// The single, hundred and ten-thousand pieces.
    pub tiers: [u16; 3],
    pub rate: u16,
}

/// A goblin's shop row: an item for hundred pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopRow {
    pub zone: u16,
    pub price: u16,
    pub item: u16,
}

struct Tables {
    entries: Vec<Entry>,
    ejects: Vec<Eject>,
    vendors: Vec<Vendor>,
    times: Vec<TimeExtension>,
    exchanges: Vec<Exchange>,
    shop: Vec<ShopRow>,
}

/// The engine's Dynamis area ordinals.
pub fn is_dynamis(zone: u16) -> bool {
    matches!(zone, 39..=42 | 134 | 135 | 185..=188)
}

fn parse(text: &'static str) -> Result<Tables, String> {
    let mut t = Tables {
        entries: Vec::new(),
        ejects: Vec::new(),
        vendors: Vec::new(),
        times: Vec::new(),
        exchanges: Vec::new(),
        shop: Vec::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("dynamis number: {line}"))
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("dynamis integer: {line}"))
        };
        let zone = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("dynamis zone: {line}"));
        let rot = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("dynamis rot: {line}"));
        let id = |z: u16, s: &str| {
            let v = u32::from_str_radix(s, 16).map_err(|_| format!("dynamis id: {line}"))?;
            if v >> 24 != 1 || (v >> 12) & 0xfff != u32::from(z) || v & 0xfff == 0 {
                return Err(format!("dynamis entity of another zone: {line}"));
            }
            Ok(v)
        };
        let at = |z: u16, x: &str, y: &str, w: &str, r: &str| -> Result<Point, String> {
            Ok(server_point(z, float(x)?, float(y)?, float(w)?, rot(r)?))
        };
        match f[..] {
            ["entry", z, owned, x, y, w, r, d, bit, ex, ey, ez, er, page] => {
                let z = zone(z)?;
                let d = zone(d)?;
                let bit = u8::try_from(n(bit)?).map_err(|_| "dynamis bit")?;
                if is_dynamis(z) || !is_dynamis(d) || !(1..=10).contains(&bit) || page.is_empty() {
                    return Err(format!("dynamis entry: {line}"));
                }
                let p = at(z, x, y, w, r)?;
                t.entries.push(Entry {
                    zone: z,
                    id: id(z, owned)?,
                    position: p.position,
                    heading: p.heading,
                    dynamis: d,
                    bit,
                    arrival: at(d, ex, ey, ez, er)?,
                    page,
                });
            }
            ["eject", d, owned, x, y, w, dest, ex, ey, ez, er] => {
                let d = zone(d)?;
                let dest = zone(dest)?;
                if !is_dynamis(d) || is_dynamis(dest) {
                    return Err(format!("dynamis eject: {line}"));
                }
                t.ejects.push(Eject {
                    dynamis: d,
                    id: id(d, owned)?,
                    position: at(d, x, y, w, "0")?.position,
                    arrival: at(dest, ex, ey, ez, er)?,
                });
            }
            ["vendor", z, owned, name, x, y, w, r] => {
                let z = zone(z)?;
                let p = at(z, x, y, w, r)?;
                t.vendors.push(Vendor {
                    zone: z,
                    id: id(z, owned)?,
                    name,
                    position: p.position,
                    heading: p.heading,
                });
            }
            ["time", d, minutes, mobs] => {
                let d = zone(d)?;
                let mobs = mobs.split(',').map(n).collect::<Result<Vec<_>, _>>()?;
                if !is_dynamis(d) || mobs.is_empty() {
                    return Err(format!("dynamis time: {line}"));
                }
                t.times.push(TimeExtension {
                    dynamis: d,
                    minutes: n(minutes)?,
                    mobs,
                });
            }
            ["exchange", z, a, b, c, rate] => {
                let item =
                    |s: &str| u16::try_from(n(s)?).map_err(|_| format!("dynamis item: {line}"));
                let rate = item(rate)?;
                if !(2..=198).contains(&rate) {
                    return Err(format!("dynamis rate: {line}"));
                }
                t.exchanges.push(Exchange {
                    zone: zone(z)?,
                    tiers: [item(a)?, item(b)?, item(c)?],
                    rate,
                });
            }
            ["shop", z, price, item] => {
                let num =
                    |s: &str| u16::try_from(n(s)?).map_err(|_| format!("dynamis shop: {line}"));
                let row = ShopRow {
                    zone: zone(z)?,
                    price: num(price)?,
                    item: num(item)?,
                };
                if row.price == 0 || row.price > 99 || row.item == 0 {
                    return Err(format!("dynamis shop: {line}"));
                }
                t.shop.push(row);
            }
            _ => return Err(format!("dynamis row: {line}")),
        }
    }
    let areas: Vec<u16> = t.entries.iter().map(|e| e.dynamis).collect();
    let mut bits: Vec<u8> = t.entries.iter().map(|e| e.bit).collect();
    bits.sort_unstable();
    if t.entries.len() != 10
        || bits != (1..=10).collect::<Vec<_>>()
        || t.ejects.len() != 10
        || t.ejects.iter().any(|e| !areas.contains(&e.dynamis))
        || areas
            .iter()
            .any(|a| t.ejects.iter().filter(|e| e.dynamis == *a).count() != 1)
        || t.vendors.len() != 3
        || areas
            .iter()
            .any(|a| t.times.iter().filter(|x| x.dynamis == *a).count() != 5)
        || t.vendors.iter().any(|v| {
            t.exchanges.iter().filter(|e| e.zone == v.zone).count() != 1
                || !(1..=SHOP_ROWS).contains(&t.shop.iter().filter(|s| s.zone == v.zone).count())
        })
        || t.exchanges.len() != t.vendors.len()
        || t.shop
            .iter()
            .any(|s| t.vendors.iter().all(|v| v.zone != s.zone))
    {
        return Err("dynamis table shape".into());
    }
    Ok(t)
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("dynamis table"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

pub fn entries() -> &'static [Entry] {
    &tables().entries
}
pub fn ejects() -> &'static [Eject] {
    &tables().ejects
}
pub fn vendors() -> &'static [Vendor] {
    &tables().vendors
}
pub fn time_extensions() -> &'static [TimeExtension] {
    &tables().times
}

/// The goblin of `zone`'s currency and rate.
pub fn exchange(zone: u16) -> Option<Exchange> {
    tables().exchanges.iter().find(|e| e.zone == zone).copied()
}

/// The goblin of `zone`'s shop, in order.
pub fn shop(zone: u16) -> impl Iterator<Item = ShopRow> {
    tables()
        .shop
        .iter()
        .filter(move |s| s.zone == zone)
        .copied()
}

/// The entry row that leads into `dynamis`.
pub fn entry_into(dynamis: u16) -> Option<&'static Entry> {
    entries().iter().find(|e| e.dynamis == dynamis)
}

/// The way out of `dynamis`.
pub fn eject(dynamis: u16) -> Option<&'static Eject> {
    ejects().iter().find(|e| e.dynamis == dynamis)
}

/// The passage key of entry row `i`.
pub fn entry_key(i: usize) -> Option<crate::warp_network::Key> {
    (i < entries().len()).then(|| crate::warp_network::Key {
        network: crate::warp_network::Network::Dynamis,
        index: ENTRIES + i as u8,
    })
}

/// The way-out key of `dynamis`.
pub fn eject_key(dynamis: u16) -> Option<crate::warp_network::Key> {
    let i = ejects().iter().position(|e| e.dynamis == dynamis)?;
    Some(crate::warp_network::Key {
        network: crate::warp_network::Network::Dynamis,
        index: EJECTS + i as u8,
    })
}

/// The passages Dynamis adds to the catalog's reach (from zone, to zone):
/// each entry NPC into its area, and each area's way out.
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    entries()
        .iter()
        .map(|e| (e.zone, e.dynamis))
        .chain(ejects().iter().map(|e| (e.dynamis, e.arrival.zone)))
}

/// What an area's entry asks beyond the level and the hourglass
/// (`entryInfo.reqs`), by its bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requirement {
    None,
    /// The four city lords' key items (bits 1-4 beaten).
    CityLords,
    /// Beaucedine's (bit 5 beaten).
    Beaucedine,
    /// Chains of Promathia 3-5 done.
    Promathia,
    /// The Valkurm, Buburimu and Qufim slivers (bits 7-9 beaten).
    Slivers,
}

pub fn requirement(bit: u8) -> Requirement {
    match bit {
        5 => Requirement::CityLords,
        6 => Requirement::Beaucedine,
        7..=9 => Requirement::Promathia,
        10 => Requirement::Slivers,
        _ => Requirement::None,
    }
}

/// The area's display name ("Dynamis - Bastok").
pub fn area_name(dynamis: u16) -> &'static str {
    crate::warp_network::area_name(dynamis).unwrap_or("Dynamis")
}

/// What a Dynamis visit or the unlock says (the battle log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Unlocked,
    Vial,
    Hourglass,
    Began {
        minutes: u32,
    },
    Warning {
        seconds: u32,
    },
    Expired,
    /// A time extension's granule (its row index, `dynamis_spawns::GRANULES`).
    Granule(u8),
    /// The hour extended by this many minutes.
    Extended {
        minutes: u32,
    },
    /// A refill statue's fall restored HP (`hp`) or MP, this much.
    Refilled {
        hp: bool,
        amount: u32,
    },
    /// An item handed over at a ???.
    Handed(u16),
    /// A monster called (by a ??? or a placeholder's fall).
    Called(u32),
    /// A megaboss fell: the area of this bit is won (its key item).
    Won(u8),
    /// Currency exchanged at a goblin: `count` of `item` received.
    Exchanged {
        item: u16,
        count: u16,
    },
    /// An item bought at a goblin for hundred pieces.
    Bought(u16),
}

impl Event {
    pub fn text(self) -> String {
        match self {
            Self::Unlocked => text::UNLOCKED.into(),
            Self::Vial => text::OBTAINED_VIAL.into(),
            Self::Hourglass => text::OBTAINED_HOURGLASS.into(),
            Self::Began { minutes } => text::BEGIN.replace("{n}", &minutes.to_string()),
            Self::Warning { seconds } => {
                let span = match seconds {
                    60 => "1 minute".to_string(),
                    s if s > 60 => format!("{} minutes", s / 60),
                    1 => "1 second".to_string(),
                    s => format!("{s} seconds"),
                };
                text::EXPELLED_IN.replace("{n}", &span)
            }
            Self::Expired => text::EXPIRED.into(),
            Self::Granule(n) => format!(
                "Obtained key item: {}.",
                crate::dynamis_spawns::GRANULES
                    .get(usize::from(n))
                    .copied()
                    .unwrap_or("Granules of Time")
            ),
            Self::Extended { minutes } => text::EXTENDED
                .replace("{n}", &minutes.to_string())
                .replace("{s}", if minutes == 1 { "" } else { "s" }),
            Self::Refilled { hp, amount } => {
                format!("You recover {amount} {}.", if hp { "HP" } else { "MP" })
            }
            Self::Handed(item) => format!("You hand over the {}.", item_label(item)),
            Self::Called(id) => format!("{} appears!", crate::dynamis_spawns::name(id)),
            Self::Won(bit) => format!(
                "Obtained key item: {}.",
                crate::dynamis_spawns::win_key_item(bit).unwrap_or("Dynamis key item")
            ),
            Self::Exchanged { item, count } => {
                format!("Obtained: {} x{count}.", item_label(item))
            }
            Self::Bought(item) => format!("Obtained: {}.", item_label(item)),
        }
    }
}

fn item_label(item: u16) -> &'static str {
    crate::inventory::Item::decode(u32::from(item)).map_or("item", |i| i.label())
}

/// A visit to a Dynamis area: session state, never saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub zone: u16,
    /// Ticks of time left.
    pub ticks: u32,
    /// Whether the hour has begun (the character has arrived).
    pub begun: bool,
    /// Whether the time has run out (the eject is under way).
    pub expired: bool,
}

impl Visit {
    /// An entry taken toward `zone`: the hour begins on arrival.
    pub fn enter(zone: u16) -> Self {
        Self {
            zone,
            ticks: MINUTES * 60 * TICKS_PER_SECOND,
            begun: false,
            expired: false,
        }
    }
    /// A character in `zone` without a running hour: sent out at once.
    pub fn without_time(zone: u16) -> Self {
        Self {
            zone,
            ticks: 0,
            begun: true,
            expired: true,
        }
    }
    pub fn seconds(self) -> u32 {
        self.ticks.div_ceil(TICKS_PER_SECOND)
    }
    /// A time extension: `minutes` more (nothing once the time is out).
    pub fn extend(&mut self, minutes: u32) {
        if !self.expired {
            self.ticks = self
                .ticks
                .saturating_add(minutes.saturating_mul(60 * TICKS_PER_SECOND));
        }
    }
    /// One clock tick inside: what it says, if anything.
    pub fn tick(&mut self) -> Option<Event> {
        if self.expired {
            return None;
        }
        if !self.begun {
            self.begun = true;
            return Some(Event::Began {
                minutes: self.seconds() / 60,
            });
        }
        let before = self.seconds();
        self.ticks = self.ticks.saturating_sub(1);
        if self.ticks == 0 {
            self.expired = true;
            return Some(Event::Expired);
        }
        let now = self.seconds();
        (now != before && WARNINGS.contains(&now)).then_some(Event::Warning { seconds: now })
    }
}

/// The ancient currency a defeated beastman of LandSandBoat family `family`
/// (its name in `content/lsb/mob-family-system.tsv`) pays
/// (`familyCurrency`; any other family draws one of the three).
pub fn currency(family: &str, draw: u64) -> u16 {
    match family {
        "orc" => BRONZEPIECE,
        "quadav" => BYNE_BILL,
        "yagudo" => WHITESHELL,
        _ => [WHITESHELL, BRONZEPIECE, BYNE_BILL][(draw % 3) as usize],
    }
}

/// The coins a defeat in Dynamis drops: the single coin's roll, and a
/// notorious monster's hundred-coin roll (`draw` gives values in 0..1000).
pub fn coins(family: &str, level: u8, notorious: bool, mut draw: impl FnMut() -> u32) -> Vec<u16> {
    let kind = currency(family, u64::from(draw()));
    let mut out = Vec::new();
    if notorious && draw() < HUNDRED_CHANCE {
        out.push(kind + 1);
    }
    let single = if level > 90 {
        SINGLE_CHANCE_HIGH
    } else {
        SINGLE_CHANCE
    };
    if draw() < single {
        out.push(kind);
    }
    out
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"DYN1";
const REVISION: u32 = 1;
const UNLOCKING: u8 = 1;
const VIAL: u8 = 2;
const HOURGLASS: u8 = 4;
const FLAGS: u8 = UNLOCKING | VIAL | HOURGLASS;
const BITS: u16 = 0b111_1111_1110;

/// DYN1: the character's Dynamis progress (kept beside the save,
/// `world_host::dynamis`): the unlock (`Dynamis_Status` bit 0), the Vial of
/// Shrouded Sand and the Prismatic Hourglass, the areas visited (bits 1-10,
/// `Dynamis_Status`) and the areas won (bits 1-10: the lords' key items).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    flags: u8,
    visited: u16,
    beaten: u16,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    pub fn unlocking(self) -> bool {
        self.flags & UNLOCKING != 0
    }
    pub fn vial(self) -> bool {
        self.flags & VIAL != 0
    }
    pub fn hourglass(self) -> bool {
        self.flags & HOURGLASS != 0
    }
    pub fn visited(self, bit: u8) -> bool {
        (1..=10).contains(&bit) && self.visited & (1 << bit) != 0
    }
    pub fn beaten(self, bit: u8) -> bool {
        (1..=10).contains(&bit) && self.beaten & (1 << bit) != 0
    }
    /// The Xarcabard unlock; `true` when it was new.
    pub fn unlock(&mut self) -> bool {
        if self.unlocking() || self.vial() {
            return false;
        }
        self.flags |= UNLOCKING;
        true
    }
    /// The Vial of Shrouded Sand (clears the unlock); `true` when new.
    pub fn take_vial(&mut self) -> bool {
        if !self.unlocking() || self.vial() {
            return false;
        }
        self.flags = (self.flags & !UNLOCKING) | VIAL;
        true
    }
    /// The Prismatic Hourglass; `true` when new.
    pub fn take_hourglass(&mut self) -> bool {
        if !self.vial() || self.hourglass() {
            return false;
        }
        self.flags |= HOURGLASS;
        true
    }
    /// An entry into the area of `bit`.
    pub fn visit(&mut self, bit: u8) {
        if (1..=10).contains(&bit) {
            self.visited |= 1 << bit;
        }
    }
    /// The area of `bit` won (its lord's key item).
    pub fn beat(&mut self, bit: u8) {
        if (1..=10).contains(&bit) {
            self.beaten |= 1 << bit;
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.flags & !FLAGS != 0
            || self.visited & !BITS != 0
            || self.beaten & !BITS != 0
            || (self.unlocking() && self.vial())
            || (self.hourglass() && !self.vial())
        {
            return Err("invalid Dynamis record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..8].copy_from_slice(&REVISION.to_le_bytes());
        b[8] = self.flags;
        b[10..12].copy_from_slice(&self.visited.to_le_bytes());
        b[12..14].copy_from_slice(&self.beaten.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE
            || &b[..4] != MAGIC
            || u32::from_le_bytes(b[4..8].try_into().unwrap()) != REVISION
            || b[9] != 0
            || b[14..] != [0, 0]
        {
            return Err("invalid Dynamis record".into());
        }
        let r = Self {
            flags: b[8],
            visited: u16::from_le_bytes([b[10], b[11]]),
            beaten: u16::from_le_bytes([b[12], b[13]]),
        };
        r.validate()?;
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_ten_areas_their_ways_out_and_the_three_goblins() {
        validate().unwrap();
        assert_eq!(entries().len(), 10);
        for e in entries() {
            assert!(is_dynamis(e.dynamis));
            assert_eq!(e.arrival.zone, e.dynamis);
            let out = eject(e.dynamis).unwrap();
            assert!(!is_dynamis(out.arrival.zone));
            assert_eq!(entry_into(e.dynamis), Some(e));
        }
        // Bastok's Trail Markings (the owned row LandSandBoat also names).
        let bastok = entries().iter().find(|e| e.zone == 234).unwrap();
        assert_eq!(bastok.id, 0x010e_a076);
        assert_eq!(bastok.dynamis, 186);
        assert_eq!(bastok.name(), "Trail Markings");
        assert!(bastok.city());
        assert_eq!(eject(186).unwrap().arrival.zone, 234);
        let valkurm = entry_into(39).unwrap();
        assert_eq!(valkurm.name(), "Hieroglyphics");
        assert_eq!(requirement(valkurm.bit), Requirement::Promathia);
        assert_eq!(requirement(5), Requirement::CityLords);
        assert_eq!(requirement(6), Requirement::Beaucedine);
        assert_eq!(requirement(10), Requirement::Slivers);
        assert_eq!(requirement(1), Requirement::None);
        let names: Vec<_> = vendors().iter().map(|v| v.name).collect();
        assert_eq!(names, ["Lootblox", "Haggleblix", "Antiqix"]);
        assert!(time_extensions().iter().all(|t| is_dynamis(t.dynamis)));
        assert_ne!(entry_key(0), None);
        assert_eq!(entry_key(10), None);
        assert_eq!(eject_key(186).unwrap().index, EJECTS + 1);
        assert_eq!(eject_key(230), None);
    }

    #[test]
    fn the_hour_begins_warns_and_runs_out() {
        let mut v = Visit::enter(186);
        assert_eq!(v.tick(), Some(Event::Began { minutes: 60 }));
        v.ticks = 601 * TICKS_PER_SECOND;
        let mut said = Vec::new();
        while !v.expired {
            if let Some(e) = v.tick() {
                said.push(e);
            }
        }
        assert_eq!(
            said,
            [600, 300, 60, 30, 10]
                .map(|seconds| Event::Warning { seconds })
                .into_iter()
                .chain([Event::Expired])
                .collect::<Vec<_>>()
        );
        assert_eq!(v.tick(), None);
        assert_eq!(
            Event::Warning { seconds: 600 }.text(),
            "You will be expelled from Dynamis in 10 minutes (Earth time)."
        );
        assert_eq!(
            Event::Warning { seconds: 60 }.text(),
            "You will be expelled from Dynamis in 1 minute (Earth time)."
        );
        assert!(Visit::without_time(186).expired);
    }

    #[test]
    fn the_record_follows_the_unlock_vial_and_hourglass_and_round_trips() {
        let mut r = Record::default();
        assert!(r.is_default());
        assert!(!r.take_vial());
        assert!(!r.take_hourglass());
        assert!(r.unlock());
        assert!(!r.unlock());
        assert!(r.take_vial());
        assert!(!r.unlocking());
        assert!(!r.unlock());
        assert!(r.take_hourglass());
        assert!(!r.take_hourglass());
        r.visit(2);
        r.beat(7);
        r.visit(0);
        r.beat(11);
        assert!(r.visited(2) && !r.visited(1));
        assert!(r.beaten(7) && !r.beaten(0));
        let b = r.encode();
        assert_eq!(&b[..4], b"DYN1");
        assert_eq!(Record::decode(&b), Ok(r));
        for i in [0, 4, 8, 9, 14, 15] {
            let mut bad = b;
            bad[i] ^= 0x80;
            assert!(Record::decode(&bad).is_err(), "byte {i}");
        }
        let mut bad = b;
        bad[10] |= 1;
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&b[..15]).is_err());
    }

    #[test]
    fn beastmen_drop_their_familys_currency() {
        assert_eq!(currency("orc", 0), BRONZEPIECE);
        assert_eq!(currency("quadav", 0), BYNE_BILL);
        assert_eq!(currency("yagudo", 0), WHITESHELL);
        assert_eq!(currency("goblin", 0), WHITESHELL);
        assert_eq!(currency("goblin", 1), BRONZEPIECE);
        assert_eq!(currency("goblin", 2), BYNE_BILL);
        // A sure draw: the single coin; a notorious monster adds a hundred.
        assert_eq!(coins("quadav", 75, false, || 0), vec![BYNE_BILL]);
        assert_eq!(
            coins("quadav", 75, true, || 0),
            vec![BYNE_BILL + 1, BYNE_BILL]
        );
        assert_eq!(coins("quadav", 75, true, || 999), Vec::<u16>::new());
        let mut d = [0, 120].into_iter();
        assert_eq!(
            coins("orc", 91, false, || d.next().unwrap()),
            vec![BRONZEPIECE]
        );
        let mut d = [0, 120].into_iter();
        assert_eq!(
            coins("orc", 75, false, || d.next().unwrap()),
            Vec::<u16>::new()
        );
    }
}
