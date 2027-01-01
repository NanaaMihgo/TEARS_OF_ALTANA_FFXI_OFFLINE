//! re775: LandSandBoat shop and guild stock, item values, and the engine's
//! single-player Auction House.
//!
//! Data (GPL, `content/lsb/`):
//! - `shop-stock.tsv`: each LandSandBoat shop NPC's always-offered stock and
//!   each guild shop's stock, kept only for items of the engine's catalog,
//!   with the listed price (guild: the buy curve at the item's target stock)
//!   and the sell-back price. A shop whose rows are all outside the catalog
//!   is absent. These are the town residents' shops that the engine's own
//!   shopkeeper table (`town_vendors`, `content/npc/town-shops.tsv`) does
//!   not already keep: song (Bard scroll) shops, ninjutsu tool shops, guild
//!   shops and the other general shops. Food shops have no row: the engine
//!   has no food items.
//! - `item-values.tsv`: item_basic's stack, BaseSell and flags (EX, RARE,
//!   NOAUCTION...) for the engine's items.
//!
//! Engine policy:
//! - A resident shop is a session shop like the town shopkeepers'
//!   (`area_shop::Definition::for_session_actor`), built when the resident
//!   is in its zone; trades go through the same blockers (magic upgrades,
//!   gear rules, medicine) and change only the bag and wallet.
//! - Guild shops sell at fixed prices (the curve at target stock; no stock
//!   count is kept) and only within their guild hours, never on their guild
//!   holiday ([`Shop::closed`]).
//! - Retail shops are optional: Settings > Gameplay "Retail town shops"
//!   (`session_rules::Rules::retail_shops`), on by default.
//!
//! The Auction House ([`auction`]) is engine policy, not retail behaviour
//! (there are no other players to trade with):
//! - Every `Auction Counter` resident opens it, and every auctioneer (the
//!   people of [`AUCTIONEERS`]). re811: a counter whose
//!   retail spot has no standable ground within the resident rule (1 m;
//!   the spot is on a dais or inside the drawn counter: all of Southern San
//!   d'Oria's, Bastok Mines' and Windurst Walls' and Woods' counters, so
//!   re775 left those towns without an Auction House) stands on the floor
//!   under the spot, or else on the nearest floor in front of it
//!   ([`counter_stand`]).
//! - Stock: every engine item LandSandBoat's item_basic allows on the
//!   auction (not EX, RARE or NOAUCTION, an Auction House category, a
//!   BaseSell above 0).
//! - re811, level-appropriate stock ([`auction_stock`], recomputed when the
//!   main job or its level changes): an item is for sale when the player's
//!   main job may use it at its current level ([`auction_level`]):
//!   - equipment (weapons, armor, ammunition, pet food...): item_equipment's
//!     jobs include the main job and its level is at most the main level;
//!   - scrolls: the main job learns the spell (spell_list) at or below the
//!     main level;
//!   - everything else (materials, medicines, crystals, ninja tools, cards,
//!     automaton attachments, food...): a level band from its BaseSell
//!     ([`price_band`]: up to 50 gil level 1, 200 level 10, 1,000 level 20,
//!     5,000 level 30, 20,000 level 40, 50,000 level 50, above that 60);
//!     cards only for a Corsair and automaton attachments only for a
//!     Puppetmaster (their only users).
//! - The rest stay on the Auction House list as sell-only rows (buy price
//!   0): it still buys them. Over [`AUCTION_MAX_OFFERS`] rows the
//!   sell-only rows go first, then the lowest-level ones.
//! - Categories: item_basic's aH, the retail Auction House categories
//!   ([`category`]), browsed by group in the shop window.
//! - re9xx (engine policy): the quest items the engine has no other source
//!   for. A carried quest may take an item that no shop, synthesis, field or
//!   fishing drop, auction row or other quest supplies; the Auction House
//!   sells exactly those, at the same price formula and at any level,
//!   whatever their EX or RARE flag says, except the items the shop layer
//!   refuses (`area_shop::refused_item`). This is the engine's own answer for
//!   a single player, not retail behaviour.
//! - Engine policy, the level 76-99 scrolls ([`late_scrolls`]): a scroll of
//!   a spell some job learns only past 75 that no shop, monster drop,
//!   synthesis, catch or the engine's magic catalog supplies is sold at the
//!   same price formula, whatever its RARE flag says, under the scroll
//!   level rule ([`late_scroll_supply`]). Their retail sources are content
//!   the engine lacks; this is not retail behaviour.
//! - Buying: [`AUCTION_BUY_FACTOR`] times BaseSell (at least
//!   [`AUCTION_MIN_PRICE`] gil), or the lowest town shop price where a shop
//!   sells the item for less.
//! - Selling: the Auction House buys any of those items for
//!   [`AUCTION_SELL_FACTOR`] times BaseSell (an NPC pays 1x).
//! - Optional: Settings > Gameplay "Auction House" (on by default).
use crate::area_shop::Offer;
use crate::inventory::Item;
use std::sync::OnceLock;

pub const STOCK_SOURCE: &str = include_str!("../content/lsb/shop-stock.tsv");
pub const VALUES_SOURCE: &str = include_str!("../content/lsb/item-values.tsv");
/// re811: item_basic aH, item_equipment level/jobs/slot and the scrolls'
/// spell_list job levels of the engine's items.
pub const AUCTION_SOURCE: &str = include_str!("../content/lsb/auction-items.tsv");

/// The Auction House's price to buy: this many times BaseSell.
pub const AUCTION_BUY_FACTOR: u32 = 4;
/// What the Auction House pays for an item: this many times BaseSell.
pub const AUCTION_SELL_FACTOR: u32 = 2;
/// The lowest Auction House price.
pub const AUCTION_MIN_PRICE: u32 = 10;
/// The most rows an Auction House offer list may hold.
pub const AUCTION_MAX_OFFERS: usize = 1024;

/// One item's item_basic values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub item: Item,
    pub stack: u16,
    pub sell: u32,
    flags: u8,
}
const EX: u8 = 1;
const RARE: u8 = 2;
const NO_AUCTION: u8 = 4;
const NO_SALE: u8 = 8;
impl Value {
    pub fn ex(&self) -> bool {
        self.flags & EX != 0
    }
    pub fn rare(&self) -> bool {
        self.flags & RARE != 0
    }
    pub fn no_sale(&self) -> bool {
        self.flags & NO_SALE != 0
    }
    /// LandSandBoat lets this item on the auction.
    pub fn auctionable(&self) -> bool {
        self.flags & (EX | RARE | NO_AUCTION) == 0 && self.sell > 0
    }
}

fn parse_values(source: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 5 {
            return Err(format!("item-values row needs 5 columns: {line}"));
        }
        out.push(parse_value(&f, line)?);
    }
    Ok(out)
}

/// One `item  name  stack  sell  flags` row's value (item-values.tsv, and
/// auction-items.tsv's first five columns).
fn parse_value(f: &[&str], line: &str) -> Result<Value, String> {
    let [id, _name, stack, sell, flags] = f[..5] else {
        return Err(format!("item value needs 5 columns: {line}"));
    };
    let item = Item::decode(id.parse().map_err(|_| format!("item: {line}"))?)?;
    let mut bits = 0;
    for flag in flags.split(',') {
        bits |= match flag {
            "EX" => EX,
            "RARE" => RARE,
            "NOAUCTION" => NO_AUCTION,
            "NOSALE" => NO_SALE,
            _ => 0,
        };
    }
    Ok(Value {
        item,
        stack: stack.parse().map_err(|_| format!("stack: {line}"))?,
        sell: sell.parse().map_err(|_| format!("sell: {line}"))?,
        flags: bits,
    })
}

pub fn values() -> &'static [Value] {
    static TABLE: OnceLock<Vec<Value>> = OnceLock::new();
    TABLE.get_or_init(|| parse_values(VALUES_SOURCE).expect("LandSandBoat item-values.tsv"))
}

pub fn value(item: Item) -> Option<&'static Value> {
    values().iter().find(|v| v.item == item)
}

/// What any shopkeeper pays for one `item`, whatever the shop itself sells,
/// as in the original: item_basic's BaseSell. `None` for what no shop takes
/// (NOSALE, no BaseSell, and what the engine keeps out of shops).
pub fn base_price(item: Item) -> Option<u32> {
    if crate::area_shop::refused_item(item) || item == Item::CrystalBass {
        return None;
    }
    if crate::drop_gear::contains(item) {
        return crate::drop_gear::base_price(item);
    }
    let v = auction_row(item)
        .map(|r| r.value)
        .or_else(|| value(item).copied())?;
    (!v.no_sale() && v.sell > 0).then_some(v.sell)
}

/// Whether "Sell all" leaves `item` in the bag: RARE and EX pieces are sold
/// one at a time only.
pub fn sold_singly(item: Item) -> bool {
    crate::drop_gear::rare(item)
        || auction_row(item)
            .map(|r| r.value)
            .or_else(|| value(item).copied())
            .is_some_and(|v| v.rare() || v.ex())
}

/// What a resident shop is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shop,
    Guild,
}

/// Guild hours (Vana'diel hours) and the closed weekday (0 Firesday .. 7
/// Darksday).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hours {
    pub open: u8,
    pub close: u8,
    pub holiday: Option<u8>,
}

/// One resident's LandSandBoat shop.
#[derive(Clone, Debug, PartialEq)]
pub struct Shop {
    /// The resident's owned identity (`lsb_npcs::Row::id`).
    pub id: u32,
    pub lsb_id: u32,
    pub zone: u16,
    pub name: &'static str,
    pub kind: Kind,
    pub hours: Option<Hours>,
    pub offers: Vec<Offer>,
}

const DAYS: [&str; 8] = [
    "firesday",
    "earthsday",
    "watersday",
    "windsday",
    "iceday",
    "lightningday",
    "lightsday",
    "darksday",
];

impl Shop {
    /// Why the guild is closed at this Vana'diel hour and weekday.
    pub fn closed(&self, hour: u8, weekday: u8) -> Option<&'static str> {
        let h = self.hours?;
        if h.holiday == Some(weekday) {
            return Some("The guild is closed for its holiday today");
        }
        let open = if h.open <= h.close {
            (h.open..h.close).contains(&hour)
        } else {
            hour >= h.open || hour < h.close
        };
        (!open).then_some("The guild shop is closed at this hour")
    }
    /// The page and menu wording of the stock.
    pub fn label(&self) -> &'static str {
        let songs = self
            .offers
            .iter()
            .filter(|o| crate::bard_items::song(o.item).is_some())
            .count();
        let tools = self
            .offers
            .iter()
            .filter(|o| crate::ninja_supply::offer(o.item).is_some())
            .count();
        match self.kind {
            Kind::Guild => "Guild Shop",
            Kind::Shop if songs * 2 >= self.offers.len() => "Song Scrolls",
            Kind::Shop if tools * 2 >= self.offers.len() => "Ninja Tools",
            Kind::Shop => "Wares",
        }
    }
}

fn parse_stock(source: &'static str) -> Result<Vec<Shop>, String> {
    let mut shops: Vec<Shop> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let [npc, zone, name, kind, open, close, holiday, item, price, sell] = f[..] else {
            return Err(format!("shop-stock row needs 10 columns: {line}"));
        };
        let lsb_id = u32::from_str_radix(npc, 16).map_err(|_| format!("npc: {line}"))?;
        let kind = match kind {
            "shop" => Kind::Shop,
            "guild" => Kind::Guild,
            _ => return Err(format!("kind: {line}")),
        };
        let hours = if kind == Kind::Guild && open != "-" {
            Some(Hours {
                open: open.parse().map_err(|_| format!("open: {line}"))?,
                close: close.parse().map_err(|_| format!("close: {line}"))?,
                holiday: match holiday {
                    "-" => None,
                    d => Some(
                        DAYS.iter()
                            .position(|x| *x == d)
                            .ok_or(format!("holiday: {line}"))? as u8,
                    ),
                },
            })
        } else {
            None
        };
        let offer = Offer {
            item: Item::decode(item.parse().map_err(|_| format!("item: {line}"))?)?,
            buy: price.parse().map_err(|_| format!("price: {line}"))?,
            sell: sell.parse().map_err(|_| format!("sell: {line}"))?,
        };
        if offer.buy == 0 || offer.sell > offer.buy {
            return Err(format!("price: {line}"));
        }
        let id = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.lsb_id == lsb_id)
            .map_or(lsb_id, |r| r.id);
        match shops.iter_mut().find(|s| s.lsb_id == lsb_id) {
            Some(s) if s.kind == kind && s.hours == hours => {
                if s.offers.iter().any(|o| o.item == offer.item) {
                    return Err(format!("duplicate stock row: {line}"));
                }
                s.offers.push(offer);
            }
            Some(_) => return Err(format!("shop rows disagree: {line}")),
            None => shops.push(Shop {
                id,
                lsb_id,
                zone: zone.parse().map_err(|_| format!("zone: {line}"))?,
                name,
                kind,
                hours,
                offers: vec![offer],
            }),
        }
    }
    Ok(shops)
}

/// Every resident shop with stock in the engine's catalog.
pub fn shops() -> &'static [Shop] {
    static TABLE: OnceLock<Vec<Shop>> = OnceLock::new();
    TABLE.get_or_init(|| parse_stock(STOCK_SOURCE).expect("LandSandBoat shop-stock.tsv"))
}

/// The shop resident `id` keeps, unless the engine's own shopkeeper table
/// already keeps a shop for it.
pub fn shop_for(id: u32) -> Option<&'static Shop> {
    if crate::town_vendors::vendor_for(id).is_some() {
        return None;
    }
    shops().iter().find(|s| s.id == id)
}

/// The LandSandBoat stock of a shopkeeper of the engine's own table
/// (`town_vendors`): it joins what the shopkeeper's category sells.
pub fn vendor_stock(id: u32) -> &'static [Offer] {
    shops()
        .iter()
        .find(|s| s.id == id && s.kind == Kind::Shop)
        .map_or(&[], |s| &s.offers)
}

/// The page a silent shop resident or Auction House counter shows.
pub fn page(name: &str, label: &str) -> String {
    if label == "Auction House" {
        "Auction House. Items are bought and sold here at set prices (engine policy: no other players trade). Choose Shop to buy, or to sell.".into()
    } else {
        format!("{name}: {label} for sale. Choose Shop to buy, or to sell what you no longer need.")
    }
}

/// The Auction House counters of `zone` (npc_list `Auction Counter` rows of
/// served content). Their owned models are counters, not bodies: the
/// authority adds them as talk targets and the viewer draws no body.
pub fn auction_counters(zone: u16) -> impl Iterator<Item = &'static crate::lsb_npcs::Row> {
    crate::lsb_npcs::rows().iter().filter(move |r| {
        r.zone == zone && r.name == "Auction Counter" && crate::lsb_npcs::served(r.content)
    })
}

/// The people who open the Auction House as a counter does: the residents
/// whose LandSandBoat script (`scripts/zones/*/npcs`, `onTrigger`) sends the
/// auction menu, by zone and name (names only; read at commit
/// 8b86eb22dfce75f4883a133f148a729abe9c16f4). Unlike a counter each is a
/// person with a body.
pub const AUCTIONEERS: [(u16, &str); 26] = [
    (TAVNAZIAN_SAFEHOLD, "Eliot"),
    (TAVNAZIAN_SAFEHOLD, "Ferocious Artisan"),
    (TAVNAZIAN_SAFEHOLD, "Senvaleget"),
    (48, "Goyuyu"),
    (48, "Sojan-Tamjan"),
    (48, "Yando-Memondo"),
    (53, "Momoroon"),
    (53, "Pupuroon"),
    (244, "Indika"),
    (244, "Shama Pikholo"),
    (244, "Ulesa"),
    (244, "Wise Wolf"),
    (246, "Basmus"),
    (246, "Kouang"),
    (246, "Rilve-Hitolve"),
    (246, "Sapladrepoin"),
    (247, "Cavalgrinne"),
    (247, "Hyesun"),
    (247, "Smiling Rat"),
    (250, "Cha Chalco"),
    (250, "Cophi Ricuub"),
    (250, "Sulo Mouzho"),
    (252, "Agatsum"),
    (252, "Atrevaux"),
    (252, "Gofufu"),
    (252, "Zoldba"),
];
/// Its auctioneers trade once Chains of Promathia's Darkness Named is done.
pub const TAVNAZIAN_SAFEHOLD: u16 = 26;

/// Whether resident `id` is one of the [`AUCTIONEERS`].
pub fn is_auctioneer(id: u32) -> bool {
    static IDS: OnceLock<std::collections::HashSet<u32>> = OnceLock::new();
    IDS.get_or_init(|| {
        crate::lsb_npcs::rows()
            .iter()
            .filter(|r| AUCTIONEERS.contains(&(r.zone, r.name)))
            .map(|r| r.id)
            .collect()
    })
    .contains(&id)
}

/// Whether `id` opens the Auction House: a counter or an auctioneer.
pub fn opens_auction(id: u32) -> bool {
    is_auction_counter(id) || is_auctioneer(id)
}

/// Whether resident `id` is an Auction House counter.
pub fn is_auction_counter(id: u32) -> bool {
    static IDS: OnceLock<std::collections::HashSet<u32>> = OnceLock::new();
    IDS.get_or_init(|| {
        crate::lsb_npcs::rows()
            .iter()
            .filter(|r| r.name == "Auction Counter")
            .map(|r| r.id)
            .collect()
    })
    .contains(&id)
}

/// The Auction House's offers (engine policy, see the module notes).
/// ENGINE POLICY (re9xx): the quest items the engine has no other source for.
///
/// A carried quest's trade names items a player may have no way to get: the
/// engine carries the item (it is a bag item) but no shop, synthesis, field
/// or fishing drop, auction row or other quest hands it over. The Auction
/// House sells exactly those, at [`AUCTION_BUY_FACTOR`] times item_basic's
/// BaseSell (at least [`AUCTION_MIN_PRICE`] gil, so an item with a BaseSell
/// of 0 costs the minimum), whatever its EX or RARE flag says, and at any
/// level. This is the engine's own answer for a single player with no other
/// source; it is not retail behaviour, and the module notes say so.
fn quest_supplies() -> &'static [Offer] {
    static OFFERS: OnceLock<Vec<Offer>> = OnceLock::new();
    OFFERS.get_or_init(|| {
        let given = crate::quest_log::given_items();
        let mut v: Vec<Offer> = crate::quest_log::traded_items()
            .iter()
            .copied()
            // What the field areas' ??? take (`crate::field_pops`).
            .chain(crate::field_pops::items())
            .filter(|id| !given.contains(id))
            .filter_map(|id| Item::decode(u32::from(id)).ok())
            .filter(|item| !item.kept_beside())
            .filter(|item| !crate::area_shop::refused_item(*item))
            .filter_map(|item| {
                let row = auction_row(item)?;
                if row.value.auctionable() {
                    return None;
                }
                if supplied_elsewhere(item, id_of(item)) {
                    return None;
                }
                let buy = row
                    .value
                    .sell
                    .saturating_mul(AUCTION_BUY_FACTOR)
                    .max(AUCTION_MIN_PRICE);
                let sell = row.value.sell.saturating_mul(AUCTION_SELL_FACTOR).min(buy);
                Some(Offer { item, buy, sell })
            })
            .collect();
        v.sort_by_key(|o| o.item as u32);
        v.dedup_by_key(|o| o.item);
        v
    })
}

/// Whether the engine has some other source for `item` besides the auction's
/// quest-supply rule: a town shop, a synthesis recipe, a field or fishing
/// monster's drop, a fishing catch, an orb battlefield's loot, a ??? that
/// hides it, or Sanraku.
fn supplied_elsewhere(item: Item, id: u16) -> bool {
    shops()
        .iter()
        .flat_map(|s| &s.offers)
        .any(|o| o.item == item)
        || crate::field_drops::yields(id)
        || crate::fishing::item(id).is_some()
        || crate::crafting::item(id).is_some_and(|i| i.made)
        || crate::field_pops::finds().iter().any(|f| f.item == id)
        || crate::znm::LURES.iter().any(|l| l.item == id)
        || crate::bcnm::table()
            .iter()
            .flat_map(|f| &f.loot)
            .any(|g| g.rows.iter().any(|r| r.item == id))
}

/// Whether a player can come by item `id` at all: some shop, monster,
/// recipe, catch or the Auction House has it.
#[cfg(test)]
pub(crate) fn obtainable(id: u16) -> bool {
    crate::fishing::item(id).is_some()
        || crate::field_drops::yields(id)
        || crate::crafting::item(id).is_some_and(|i| i.made || i.buy_price().is_some())
        || Item::decode(u32::from(id)).is_ok_and(|item| {
            supplied_elsewhere(item, id)
                || quest_supply(item)
                || auction_row(item).is_some_and(|r| r.value.auctionable())
        })
}

fn id_of(item: Item) -> u16 {
    item as u16
}

/// Whether `item` is sold by [`quest_supplies`].
pub fn quest_supply(item: Item) -> bool {
    quest_supplies().iter().any(|o| o.item == item)
}

/// Ezura-Romazura of Windurst Waters [S] (owned entity id): her shop sells
/// the level 76-99 nuke scrolls (`shop-stock.tsv`), so she is placed though
/// LandSandBoat files her under Abyssea (`lsb_npcs::area_npcs`).
pub const EZURA_ROMAZURA: u32 = 0x0105_e27c;

/// The scroll items of the spells some job learns only past level 75 (a
/// learning level of 76 to 99 for at least one job) and of the shared
/// table's newest ones (the storms to Flurry II), in item order.
pub fn late_scrolls() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let mut v: Vec<Item> = crate::spellbook::Spell::SHARED
            .iter()
            .map(|s| s.definition())
            .filter(|d| {
                crate::jobs::Job::ROSTER
                    .iter()
                    .any(|j| d.required_level(*j).is_some_and(|l| l > 75))
                    || crate::expansion_magic::newest().contains(&d.spell)
            })
            .filter_map(|d| Item::decode(d.scroll as u32).ok())
            .collect();
        v.sort_by_key(|i| *i as u32);
        v.dedup();
        v
    })
}

/// ENGINE POLICY: the level 76-99 scrolls the engine has no source for.
///
/// A scroll of [`late_scrolls`] that no shop open in play
/// ([`sold_in_play`]), monster drop, synthesis or fishing catch supplies,
/// and that the engine's own magic catalog (`complete_magic::offers`) does
/// not sell, is sold by the Auction House
/// at the quest-supply formula ([`AUCTION_BUY_FACTOR`] times BaseSell, at
/// least [`AUCTION_MIN_PRICE`] gil), whatever its RARE flag says. Unlike a
/// quest supply it keeps the scroll level rule: a main job buys it at the
/// level it learns the spell ([`auction_level`]). Their retail sources are
/// content the engine lacks (Legion, Meeble Burrows, Voidwatch, the
/// Goblin Box, the Sparks of Eminence shop, Ranguemont Pass's Taisaijin and
/// Macchi Gazlitah's third stock tier):
/// this is the engine's own answer for a single player, not retail
/// behaviour.
fn late_scroll_supplies() -> &'static [Offer] {
    static OFFERS: OnceLock<Vec<Offer>> = OnceLock::new();
    OFFERS.get_or_init(|| {
        let catalog = crate::complete_magic::offers();
        late_scrolls()
            .iter()
            .copied()
            .filter(|item| !quest_supply(*item))
            .filter(|item| !crate::quest_log::given_items().contains(&(*item as u16)))
            .filter(|item| !sold_in_play(*item))
            .filter(|item| {
                let id = id_of(*item);
                !crate::field_drops::yields(id)
                    && crate::fishing::item(id).is_none()
                    && !crate::crafting::item(id).is_some_and(|i| i.made)
            })
            .filter(|item| !catalog.iter().any(|o| o.item == *item && o.buy > 0))
            .filter_map(|item| {
                let row = auction_row(item)?;
                let listed = crate::expansion_magic::newest()
                    .iter()
                    .find(|s| crate::expansion_magic::row(**s).scroll == item as u32)
                    .map(|s| crate::expansion_magic::price(*s))
                    .filter(|price| *price > 0);
                // A scroll no NPC buys is on no auction row of its own.
                if row.value.auctionable() && row.value.sell > 0 {
                    return None;
                }
                let buy = listed.unwrap_or_else(|| {
                    row.value
                        .sell
                        .saturating_mul(AUCTION_BUY_FACTOR)
                        .max(AUCTION_MIN_PRICE)
                });
                let sell = row.value.sell.saturating_mul(AUCTION_SELL_FACTOR).min(buy);
                Some(Offer { item, buy, sell })
            })
            .collect()
    })
}

/// Whether a shop of `shop-stock.tsv` is open in play: a resident the engine
/// places with this shop ([`shop_for`], `lsb_npcs::area_npcs`), or a town
/// shopkeeper of the engine's own table, whose rows of [`late_scrolls`] join
/// its stock ([`vendor_late_scrolls`]).
fn open_in_play(s: &Shop) -> bool {
    crate::town_vendors::vendor_for(s.id).is_some()
        || (shop_for(s.id).is_some() && crate::lsb_npcs::area_npcs(s.zone).any(|r| r.id == s.id))
}

/// Whether a shop open in play sells `item` (a town shopkeeper: only its
/// level 76-99 scroll rows, the rest of its stock being its category's).
pub fn sold_in_play(item: Item) -> bool {
    shops().iter().any(|s| {
        open_in_play(s)
            && s.offers.iter().any(|o| o.item == item && o.buy > 0)
            && (crate::town_vendors::vendor_for(s.id).is_none() || late_scrolls().contains(&item))
    })
}

/// A town shopkeeper's LandSandBoat rows of [`late_scrolls`]: they join the
/// stock its category gives it (`Authority::refresh_vendor_shops`), so a
/// level 76-99 scroll a retail magic vendor sells is sold there.
pub fn vendor_late_scrolls(id: u32) -> Vec<Offer> {
    if crate::town_vendors::vendor_for(id).is_none() {
        return Vec::new();
    }
    shops()
        .iter()
        .filter(|s| s.id == id)
        .flat_map(|s| &s.offers)
        .filter(|o| o.buy > 0 && late_scrolls().contains(&o.item))
        .copied()
        .collect()
}

/// Whether `item` is sold by the late-scroll rule ([`late_scroll_supplies`]).
pub fn late_scroll_supply(item: Item) -> bool {
    late_scroll_supplies().iter().any(|o| o.item == item)
}

/// Whether the Auction House sells `item` by one of the engine's own
/// supply rules (quest items or late scrolls) rather than item_basic's.
pub fn engine_supply(item: Item) -> bool {
    quest_supply(item) || late_scroll_supply(item)
}

pub fn auction() -> &'static [Offer] {
    static OFFERS: OnceLock<Vec<Offer>> = OnceLock::new();
    OFFERS.get_or_init(|| {
        // re811: every engine item item_basic has (auction-items.tsv; re775
        // read item-values.tsv, which lacks the Cure and Stone scrolls
        // and the items added since).
        let mut v: Vec<Offer> = auction_rows()
            .iter()
            .filter(|r| r.category != 0)
            .map(|r| &r.value)
            .filter(|v| v.auctionable())
            .filter(|v| !crate::mog_house::safe_refuses(v.item))
            // Never sold back to a shop in the engine (area_shop's rule).
            .filter(|v| {
                !matches!(
                    v.item,
                    Item::CrystalBass | Item::TrailToken | Item::TrainingBlade
                )
            })
            .filter_map(|v| {
                let shop_low = shops()
                    .iter()
                    .flat_map(|s| s.offers.iter())
                    .filter(|o| o.item == v.item)
                    .map(|o| o.buy)
                    .min();
                let buy = v
                    .sell
                    .checked_mul(AUCTION_BUY_FACTOR)?
                    .max(AUCTION_MIN_PRICE)
                    .min(shop_low.unwrap_or(u32::MAX));
                let sell = v.sell.checked_mul(AUCTION_SELL_FACTOR)?.min(buy);
                (buy <= crate::currency::MAX_GIL).then_some(Offer {
                    item: v.item,
                    buy,
                    sell,
                })
            })
            .take(
                AUCTION_MAX_OFFERS
                    .saturating_sub(quest_supplies().len() + late_scroll_supplies().len()),
            )
            .collect();
        // The quest supplies and the late scrolls join the list in item
        // order, with room kept for them under the cap.
        v.extend_from_slice(quest_supplies());
        v.extend_from_slice(late_scroll_supplies());
        v.sort_by_key(|o| o.item as u32);
        v
    })
}

/// re811: one engine item's LandSandBoat auction data (`auction-items.tsv`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuctionRow {
    pub item: Item,
    /// item_basic stack, BaseSell and flags.
    pub value: Value,
    /// item_basic aH (0: never on the auction).
    pub category: u8,
    /// item_equipment level and jobs (bit N-1 = job N), when equipment.
    pub equip: Option<(u8, u32)>,
    /// A scroll's spell: the job levels that learn it.
    pub learn: Vec<(Job, u8)>,
}

use crate::jobs::Job;

fn parse_auction(source: &str) -> Result<Vec<AuctionRow>, String> {
    let mut out = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [_, _, _, _, _, ah, level, jobs, _slot, learn] = f[..] else {
            return Err(format!("auction-items row needs 10 columns: {line}"));
        };
        let value = parse_value(&f, line)?;
        let item = value.item;
        let equip = match (level, jobs) {
            ("-", "-") => None,
            (l, j) => Some((
                l.parse().map_err(|_| format!("level: {line}"))?,
                u32::from_str_radix(j, 16).map_err(|_| format!("jobs: {line}"))?,
            )),
        };
        let learn = if learn == "-" {
            Vec::new()
        } else {
            learn
                .split(',')
                .map(|p| {
                    let (j, l) = p.split_once(':').ok_or(format!("learn: {line}"))?;
                    // Jobs past the engine's roster (LandSandBoat's 23+) are
                    // skipped.
                    let job = j.parse::<u8>().map_err(|_| format!("learn: {line}"))?;
                    Ok(Job::decode(job)
                        .ok()
                        .zip(Some(l.parse().map_err(|_| format!("learn: {line}"))?)))
                })
                .collect::<Result<Vec<_>, String>>()?
                .into_iter()
                .flatten()
                .collect()
        };
        out.push(AuctionRow {
            item,
            value,
            category: ah.parse().map_err(|_| format!("ah: {line}"))?,
            equip,
            learn,
        });
    }
    Ok(out)
}

/// re811: every engine item's auction data.
pub fn auction_rows() -> &'static [AuctionRow] {
    static TABLE: OnceLock<Vec<AuctionRow>> = OnceLock::new();
    TABLE.get_or_init(|| parse_auction(AUCTION_SOURCE).expect("LandSandBoat auction-items.tsv"))
}

pub fn auction_row(item: Item) -> Option<&'static AuctionRow> {
    static INDEX: OnceLock<std::collections::HashMap<u32, usize>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            auction_rows()
                .iter()
                .enumerate()
                .map(|(i, r)| (r.item as u32, i))
                .collect()
        })
        .get(&(item as u32))
        .map(|i| &auction_rows()[*i])
}

/// The retail Auction House's top-level groups, in menu order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Weapons,
    Armor,
    Scrolls,
    Medicines,
    Furnishings,
    Materials,
    Food,
    Crystals,
    Others,
}

impl Group {
    pub const ALL: [Self; 9] = [
        Self::Weapons,
        Self::Armor,
        Self::Scrolls,
        Self::Medicines,
        Self::Furnishings,
        Self::Materials,
        Self::Food,
        Self::Crystals,
        Self::Others,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Weapons => "Weapons",
            Self::Armor => "Armor",
            Self::Scrolls => "Scrolls",
            Self::Medicines => "Medicines",
            Self::Furnishings => "Furnishings",
            Self::Materials => "Materials",
            Self::Food => "Food",
            Self::Crystals => "Crystals",
            Self::Others => "Others",
        }
    }
}

/// re811: an item_basic aH category's retail group and name
/// (item_basic.sql's own list of the categories).
pub fn category(ah: u8) -> Option<(Group, &'static str)> {
    use Group::*;
    Some(match ah {
        1 => (Weapons, "Hand-to-Hand"),
        2 => (Weapons, "Dagger"),
        3 => (Weapons, "Sword"),
        4 => (Weapons, "Great Sword"),
        5 => (Weapons, "Axe"),
        6 => (Weapons, "Great Axe"),
        7 => (Weapons, "Scythe"),
        8 => (Weapons, "Polearm"),
        9 => (Weapons, "Katana"),
        10 => (Weapons, "Great Katana"),
        11 => (Weapons, "Club"),
        12 => (Weapons, "Staff"),
        13 => (Weapons, "Ranged"),
        14 => (Weapons, "Instruments"),
        15 => (Weapons, "Ammunition"),
        47 => (Weapons, "Fishing Gear"),
        48 => (Weapons, "Pet Items"),
        62 => (Weapons, "Grips"),
        16 => (Armor, "Shields"),
        17 => (Armor, "Head"),
        18 => (Armor, "Body"),
        19 => (Armor, "Hands"),
        20 => (Armor, "Legs"),
        21 => (Armor, "Feet"),
        22 => (Armor, "Neck"),
        23 => (Armor, "Waist"),
        24 => (Armor, "Earrings"),
        25 => (Armor, "Rings"),
        26 => (Armor, "Back"),
        28 => (Scrolls, "White Magic"),
        29 => (Scrolls, "Black Magic"),
        30 => (Scrolls, "Summoning"),
        31 => (Scrolls, "Ninjutsu"),
        32 => (Scrolls, "Songs"),
        45 => (Scrolls, "Geomancy"),
        60 => (Scrolls, "Dice"),
        33 => (Medicines, "Medicines"),
        34 => (Furnishings, "Furnishings"),
        38 => (Materials, "Smithing"),
        39 => (Materials, "Goldsmithing"),
        40 => (Materials, "Clothcraft"),
        41 => (Materials, "Leathercraft"),
        42 => (Materials, "Bonecraft"),
        43 => (Materials, "Woodworking"),
        44 | 63 => (Materials, "Alchemy"),
        51 => (Food, "Fish"),
        52 => (Food, "Meat & Eggs"),
        53 => (Food, "Seafood"),
        54 => (Food, "Vegetables"),
        55 => (Food, "Soups"),
        56 => (Food, "Breads & Rice"),
        57 => (Food, "Sweets"),
        58 => (Food, "Drinks"),
        59 => (Food, "Ingredients"),
        35 => (Crystals, "Crystals"),
        36 => (Others, "Cards"),
        37 => (Others, "Cursed Items"),
        49 => (Others, "Ninja Tools"),
        50 => (Others, "Beast-made"),
        61 => (Others, "Automaton"),
        0 => return None,
        _ => (Others, "Misc."),
    })
}

/// re811: the group and category name of an Auction House item.
pub fn item_category(item: Item) -> Option<(Group, &'static str)> {
    if let Some(c) = crate::drop_gear::auction_category(item) {
        return Some(category(c).unwrap_or((Group::Others, "Misc.")));
    }
    category(auction_row(item)?.category)
}

/// re811 (engine policy): the level band of an item without an equipment
/// or spell level, from its BaseSell.
pub fn price_band(sell: u32) -> u8 {
    match sell {
        0..=50 => 1,
        51..=200 => 10,
        201..=1_000 => 20,
        1_001..=5_000 => 30,
        5_001..=20_000 => 40,
        20_001..=50_000 => 50,
        _ => 60,
    }
}

/// re811 (engine policy): the main-job level at which `job` may buy `item`
/// at the Auction House, or `None` when that job never may (module notes).
pub fn auction_level(item: Item, job: Option<Job>) -> Option<u8> {
    if quest_supply(item) {
        return Some(1);
    }
    let row = auction_row(item)?;
    if row.category == 0 {
        return None;
    }
    if let Some((level, jobs)) = row.equip {
        let job = job?;
        return (jobs & (1 << (job as u8 - 1)) != 0).then_some(level.max(1));
    }
    if !row.learn.is_empty() || matches!(category(row.category), Some((Group::Scrolls, _))) {
        let job = job?;
        return row
            .learn
            .iter()
            .filter(|(j, _)| *j == job)
            .map(|(_, l)| (*l).max(1))
            .min();
    }
    let only = match row.category {
        36 => Some(Job::Corsair),
        61 => Some(Job::Puppetmaster),
        _ => None,
    };
    if only.is_some_and(|o| job != Some(o)) {
        return None;
    }
    Some(price_band(row.value.sell))
}

/// re811: the Auction House's list for a main job at a level (module
/// notes): [`auction`]'s rows, those the player may not use yet sell-only.
pub fn auction_stock(job: Option<Job>, level: u8) -> Vec<Offer> {
    auction_stock_within(job, level, AUCTION_MAX_OFFERS)
}

/// ENGINE: [`auction_stock`] and, sell-only, the dropped equipment in `bag`
/// (`crate::drop_gear`): the house buys what a monster dropped and never
/// stocks it. These rows come before the last ordinary ones under the cap.
pub fn auction_stock_for(job: Option<Job>, level: u8, gear: &[Item]) -> Vec<Offer> {
    let mut v = auction_stock_within(job, level, AUCTION_MAX_OFFERS - gear.len());
    v.extend(gear.iter().filter_map(|item| {
        Some(Offer {
            item: *item,
            buy: 0,
            sell: crate::drop_gear::sell_price(*item)?,
        })
    }));
    v.sort_by_key(|o| o.item as u32);
    v
}

/// [`auction_stock`] within `cap` rows: sell-only rows go first, then the
/// lowest-level ones.
pub fn auction_stock_within(job: Option<Job>, level: u8, cap: usize) -> Vec<Offer> {
    let mut rows: Vec<(Option<u8>, Offer)> = auction()
        .iter()
        .map(|o| {
            let at = auction_level(o.item, job).filter(|l| *l <= level);
            (
                at,
                Offer {
                    buy: if at.is_some() { o.buy } else { 0 },
                    ..*o
                },
            )
        })
        .filter(|(_, o)| o.buy > 0 || o.sell > 0)
        .collect();
    if rows.len() > cap {
        // Buyable first, the highest level first; stable on the item order.
        rows.sort_by_key(|(at, _)| std::cmp::Reverse(at.map_or(0, |l| u16::from(l) + 1)));
        rows.truncate(cap);
        rows.sort_by_key(|(_, o)| o.item as u32);
    }
    rows.into_iter().map(|(_, o)| o).collect()
}

/// re811: where an Auction House counter stands on this collision: its
/// resident spot ([`crate::lsb_npcs::stand`]); else, when the retail spot
/// is on a dais or inside the drawn counter:
/// - at the spot on the floor under it, within [`COUNTER_RISE`] of the
///   row's height (Bastok Mines, Windurst Walls and Woods, Southern San
///   d'Oria's east and west counters): talked to at the resident reach
///   (6 m), as a resident at its spot;
/// - else (no floor at the spot: Southern San d'Oria's middle counters, in
///   the wall) on the nearest standable floor around it (rings of 0.5 m out
///   to [`COUNTER_SEARCH`], within [`COUNTER_RISE`] of the row's height, the
///   nearest ring first, then the floor nearest the row's height): there
///   the counter window stands in front of the player, still talked to at the
///   resident reach (`lsb_npcs::talk_reach`).
pub fn counter_stand(collision: &crate::collision::CollisionWorld, id: u32) -> Option<glam::Vec3> {
    if let Some(p) = crate::lsb_npcs::stand(collision, id) {
        return Some(p);
    }
    let row = crate::lsb_npcs::row(id).filter(|r| r.name == "Auction Counter")?;
    let p = row.position;
    let floor = |x: f32, z: f32| {
        collision
            .ground(glam::Vec2::new(x, z), p.y + COUNTER_RISE)
            .filter(|g| g.normal.y >= 0.7 && (g.height - p.y).abs() <= COUNTER_RISE)
            .map(|g| glam::Vec3::new(x, g.height, z))
    };
    if let Some(at) = floor(p.x, p.z) {
        return Some(at);
    }
    for ring in 1..=(COUNTER_SEARCH * 2.) as u32 {
        let r = ring as f32 * 0.5;
        let best = (0..16)
            .filter_map(|step| {
                let a = step as f32 * std::f32::consts::TAU / 16.;
                floor(p.x + r * a.cos(), p.z + r * a.sin())
            })
            .min_by(|a, b| (a.y - p.y).abs().total_cmp(&(b.y - p.y).abs()));
        if best.is_some() {
            return best;
        }
    }
    None
}

/// How far around a counter's retail spot [`counter_stand`] looks (m).
pub const COUNTER_SEARCH: f32 = 4.0;
/// How far above or below the row's height its floor may be (m).
pub const COUNTER_RISE: f32 = 5.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_stock_parse_for_engine_items_only() {
        assert!(values().len() > 700);
        let antidote = value(Item::Antidote).unwrap();
        assert!(antidote.sell > 0 && !antidote.ex());
        assert!(value(Item::WarriorTestimony).unwrap().rare());
        assert!(!shops().is_empty());
        for s in shops() {
            assert!(!s.offers.is_empty());
            assert!(s.offers.iter().all(|o| o.buy > 0 && o.sell <= o.buy));
        }
    }

    /// No item can be bought at one counter and sold dearer at another.
    #[test]
    fn a_base_price_is_never_above_what_a_shop_asks() {
        let mut priced = 0;
        for s in shops() {
            for o in &s.offers {
                let paid = base_price(o.item).unwrap_or(0);
                assert!(
                    paid <= o.buy,
                    "{:?} at {}: {paid} > {}",
                    o.item,
                    s.label(),
                    o.buy
                );
                priced += usize::from(paid > 0);
            }
        }
        assert!(priced > 300, "{priced}");
    }

    #[test]
    fn sell_all_leaves_rare_and_ex_pieces() {
        assert!(sold_singly(Item::WarriorTestimony));
        assert!(!sold_singly(Item::BatWing) && !sold_singly(Item::Antidote));
    }

    #[test]
    fn song_and_guild_shops_and_their_hours() {
        let songs = shops()
            .iter()
            .filter(|s| s.label() == "Song Scrolls")
            .count();
        assert!(songs >= 3, "song shops {songs}");
        let guild = shops().iter().find(|s| s.kind == Kind::Guild).unwrap();
        let h = guild.hours.unwrap();
        assert!(guild
            .closed(h.open, (h.holiday.unwrap_or(0) + 1) % 8)
            .is_none());
        if let Some(day) = h.holiday {
            assert!(guild.closed(h.open, day).is_some());
        }
        assert!(guild
            .closed(h.close, (h.holiday.unwrap_or(0) + 1) % 8)
            .is_some());
    }

    #[test]
    fn auction_policy_prices_and_refusals() {
        let ah = auction();
        assert!(ah.len() > 100 && ah.len() <= AUCTION_MAX_OFFERS);
        for o in ah {
            let v = &auction_row(o.item).unwrap().value;
            if engine_supply(o.item) {
                // ENGINE POLICY: an EX or RARE quest item the engine has no
                // other source for, sold at the same formula; a scroll an
                // unplaced shop lists keeps that shop's price.
                let listed = crate::expansion_magic::newest()
                    .iter()
                    .find(|s| crate::expansion_magic::row(**s).scroll == o.item as u32)
                    .map_or(0, |s| crate::expansion_magic::price(*s));
                let formula = v
                    .sell
                    .saturating_mul(AUCTION_BUY_FACTOR)
                    .max(AUCTION_MIN_PRICE);
                assert_eq!(o.buy, if listed > 0 { listed } else { formula });
                assert!(o.sell <= o.buy);
                continue;
            }
            assert!(v.auctionable());
            assert!(o.buy >= AUCTION_MIN_PRICE.min(o.buy) && o.sell <= o.buy);
            assert!(o.sell <= v.sell * AUCTION_SELL_FACTOR);
        }
        assert!(ah.iter().all(|o| o.item != Item::WarriorTestimony));
    }

    #[test]
    fn the_auction_house_buys_dropped_gear_and_never_stocks_it() {
        let gear: Vec<Item> = crate::drop_gear::items()
            .iter()
            .copied()
            .filter(|i| crate::drop_gear::sell_price(*i).is_some())
            .take(30)
            .collect();
        assert!(auction().iter().all(|o| !gear.contains(&o.item)));
        let v = auction_stock_for(Some(Job::Warrior), 75, &gear);
        assert!(v.len() <= AUCTION_MAX_OFFERS);
        assert!(v
            .windows(2)
            .all(|w| (w[0].item as u32) < (w[1].item as u32)));
        for item in &gear {
            let o = v.iter().find(|o| o.item == *item).unwrap();
            assert_eq!(o.buy, 0);
            assert_eq!(Some(o.sell), crate::drop_gear::sell_price(*item));
            assert!(item_category(*item).is_some());
        }
        // A Shell Shield is auctioned, so it pays twice its BaseSell of 111.
        assert_eq!(crate::drop_gear::sell_price(Item::ShellShield), Some(222));
        // RARE Fruit Punches pay the BaseSell a shop gives.
        assert_eq!(crate::drop_gear::sell_price(Item::FruitPunches), Some(12));
    }

    fn buyable(job: Option<Job>, level: u8) -> Vec<Offer> {
        auction_stock(job, level)
            .into_iter()
            .filter(|o| o.buy > 0)
            .collect()
    }

    #[test]
    fn auction_data_covers_every_engine_item_with_categories() {
        // Every re775 item-values row, with the same values, and the
        // engine items it lacked (re811's root cause, in part).
        assert!(auction_rows().len() > values().len());
        for v in values() {
            assert_eq!(
                auction_row(v.item).map(|r| r.value),
                Some(*v),
                "{:?}",
                v.item
            );
        }
        assert!(value(Item::CureScroll).is_none());
        assert!(auction().iter().any(|o| o.item == Item::CureScroll));
        assert!(auction().iter().any(|o| o.item == Item::StoneScroll));
        // Only the engine's own placeholders and authored ids have no row
        // (re846: nor the story rewards kept beside the save, never sold).
        for id in 6..40_000 {
            if let Ok(item) = Item::decode(id).map_err(drop).and_then(|i| {
                if i.kept_beside() {
                    Err(())
                } else {
                    Ok(i)
                }
            }) {
                assert!(auction_row(item).is_some(), "{item:?}");
            }
        }
        for o in auction() {
            if engine_supply(o.item) {
                // ENGINE POLICY: a quest supply may have no retail category.
                continue;
            }
            let (group, name) = item_category(o.item).expect("an auction category");
            assert!(Group::ALL.contains(&group) && !name.is_empty());
        }
        let sword = auction_row(Item::BronzeSword).unwrap();
        assert_eq!(
            item_category(Item::BronzeSword),
            Some((Group::Weapons, "Sword"))
        );
        assert_eq!(sword.equip.map(|e| e.0), Some(1));
        let cure = auction_row(Item::CureScroll).unwrap();
        assert!(cure.learn.contains(&(Job::WhiteMage, 1)));
        assert!(cure.learn.contains(&(Job::RedMage, 3)));
        assert_eq!(item_category(Item::CureScroll).unwrap().0, Group::Scrolls);
    }

    /// re9xx: the eight quest items LandSandBoat lets on the Auction House
    /// are stocked by the engine's own rule (a category, a BaseSell, no EX
    /// or RARE flag), so a quest that takes them can be met.
    /// re9xx: the quest-supply rule lists exactly the items a carried quest
    /// takes that nothing else supplies, and nothing that is supplied.
    #[test]
    fn quest_supplies_are_the_unsourced_quest_items_only() {
        assert!(quest_supply(Item::OnionDagger), "Donate to Recycling");
        // A supplied item is not a quest supply.
        assert!(!quest_supply(Item::Marguerite));
        assert!(!quest_supply(Item::Rolanberry881));
        assert!(!quest_supply(Item::PhalanxScroll));
        // The shop layer refuses these two (the quest pouch keeps them), so
        // the rule may not list them either.
        assert!(!quest_supply(Item::QuadavCharm));
        assert!(!quest_supply(Item::QuadavAuguryShell));
        // At any level, from the first.
        assert_eq!(
            auction_level(Item::OnionDagger, Some(Job::Warrior)),
            Some(1)
        );
        assert!(auction_stock(Some(Job::Warrior), 1)
            .iter()
            .any(|o| o.item == Item::OnionDagger && o.buy > 0));
    }

    /// Every scroll of a spell some job learns only past level 75 has a
    /// source in play: a placed resident's shop, a field monster's drop, the
    /// engine's magic catalog, or, only where none of those exists, the
    /// Auction House's late-scroll rule (ENGINE POLICY). The rule's set is
    /// exactly the scrolls whose retail sources the engine lacks.
    #[test]
    fn every_level_99_scroll_has_a_source() {
        let catalog = crate::complete_magic::offers();
        let (mut by_rule, mut missing) = (Vec::new(), Vec::new());
        assert!(late_scrolls().len() >= 40, "{}", late_scrolls().len());
        for item in late_scrolls().iter().copied() {
            let shop = sold_in_play(item);
            let drop = crate::field_drops::yields(item as u16);
            let listed = catalog.iter().any(|o| o.item == item && o.buy > 0);
            let rule = late_scroll_supply(item);
            // Flurry's shop is in Selbina, whose keeper is not placed: its
            // scroll is an ordinary auction row.
            let auctioned = auction().iter().any(|o| o.item == item && o.buy > 0);
            let given = crate::quest_log::given_items().contains(&(item as u16));
            if !(shop || drop || listed || rule || auctioned || given) {
                missing.push(item);
            }
            if rule {
                assert!(!shop && !drop && !listed, "{item:?}");
                by_rule.push(item);
            }
        }
        assert!(missing.is_empty(), "no source: {missing:?}");
        assert_eq!(
            by_rule,
            [
                Item::CuragaVScroll,
                Item::HolyIIScroll,
                Item::HasteIIScroll,
                Item::TemperScroll,
                Item::EnlightScroll,
                Item::EndarkScroll,
                Item::ThunderVScroll,
                Item::GravityIIScroll,
                Item::AbsorbAttriScroll,
                Item::BlizzajaScroll,
                Item::ThundajaScroll,
                Item::DistractScroll,
                Item::DistractIIScroll,
                Item::FrazzleScroll,
                Item::FrazzleIIScroll,
                Item::CuraIIIScroll,
                Item::RegenVScroll,
                Item::AriseScroll,
                Item::FlurryIIScroll,
                Item::FirestormSchema,
                Item::RainstormSchema,
                Item::ThunderstormSchema,
                Item::HailstormSchema,
                Item::SandstormSchema,
                Item::WindstormSchema,
                Item::AurorastormSchema,
                Item::VoidstormSchema,
            ]
        );
        // The rule keeps the scroll level rule and the price formula: Curaga
        // V for a White Mage of 91, not of 90 nor of another job; Holy II's
        // BaseSell of 0 costs the minimum.
        let buyable = |job, level| {
            auction_stock(Some(job), level)
                .into_iter()
                .any(|o| o.item == Item::CuragaVScroll && o.buy > 0)
        };
        assert!(buyable(Job::WhiteMage, 91));
        assert!(!buyable(Job::WhiteMage, 90));
        assert!(!buyable(Job::BlackMage, 99));
        let holy = auction().iter().find(|o| o.item == Item::HolyIIScroll);
        assert_eq!(holy.map(|o| o.buy), Some(AUCTION_MIN_PRICE));
        // Each vendor the engine places keeps its retail stock: Brave Ox Cure
        // VI, Ezura-Romazura Stone V, and the town shopkeepers their rows
        // (Susu Fire IV, Tya Padolih Baramnesia, Mazween Aspir II).
        for (name, item) in [
            ("Brave Ox", Item::CureVIScroll),
            ("Ezura-Romazura", Item::StoneVScroll),
            ("Susu", Item::FireIVScroll),
            ("Tya Padolih", Item::BaramnesiaScroll),
            ("Mazween", Item::AspirIIScroll),
            ("Ledericus", Item::FiraIIScroll),
            ("Ledericus", Item::ThundaraIIScroll),
        ] {
            let s = shops().iter().find(|s| s.name == name).unwrap();
            assert!(s.offers.iter().any(|o| o.item == item), "{name}");
            assert!(open_in_play(s) && sold_in_play(item), "{name}");
            assert!(!late_scroll_supply(item), "{name}");
        }
        let susu = shops().iter().find(|s| s.name == "Susu").unwrap();
        assert!(vendor_late_scrolls(susu.id)
            .iter()
            .any(|o| o.item == Item::FireIVScroll));
    }

    #[test]
    fn auction_stocks_the_quest_items_of_the_carried_trades() {
        for (item, buy, level) in [
            (Item::Marguerite, 116, 1),
            (Item::ShakudoIngot, 1200, 20),
            (Item::SquareOfBallonCloth, 1200, 20),
            (Item::Iolite, 1200, 20),
            (Item::HighQualityEftSkin, 1200, 20),
            (Item::Rolanberry881, 96, 1),
            (Item::Rolanberry874, 96, 1),
            (Item::Rolanberry864, 96, 1),
        ] {
            let offer = auction()
                .iter()
                .find(|o| o.item == item)
                .unwrap_or_else(|| panic!("{item:?} is not stocked"));
            assert_eq!(offer.buy, buy, "{item:?}");
            assert_eq!(auction_level(item, None), Some(level), "{item:?}");
            assert!(offer.sell > 0, "{item:?}");
        }
    }

    #[test]
    fn auction_stock_is_what_the_main_job_may_use_at_its_level() {
        for job in Job::ROSTER {
            let mut last = 0;
            for level in [1, 10, 20, 30, 40, 50, 60, 75, 99] {
                let stock = auction_stock(Some(job), level);
                // Every auction row stays on the list (sell-only above the
                // level), at re775's prices; a late scroll with a BaseSell of
                // 0 (Holy II, Regen V) only while it is buyable, since the
                // house pays nothing for it.
                let rows: Vec<&Offer> = auction()
                    .iter()
                    .filter(|f| {
                        f.sell > 0 || auction_level(f.item, Some(job)).is_some_and(|l| l <= level)
                    })
                    .collect();
                assert_eq!(stock.len(), rows.len());
                for (o, full) in stock.iter().zip(rows) {
                    assert_eq!((o.item, o.sell), (full.item, full.sell));
                    assert!(o.buy == 0 || o.buy == full.buy);
                    let at = auction_level(o.item, Some(job));
                    assert_eq!(
                        o.buy > 0,
                        at.is_some_and(|l| l <= level),
                        "{job:?} {level} {:?}",
                        o.item
                    );
                    let row = auction_row(o.item).unwrap();
                    // A quest supply is sold to any job at any level (policy).
                    if o.buy > 0 && !quest_supply(o.item) {
                        if let Some((need, jobs)) = row.equip {
                            assert!(need <= level && jobs & 1 << (job as u8 - 1) != 0);
                        }
                        if !row.learn.is_empty() {
                            assert!(row.learn.iter().any(|(j, l)| *j == job && *l <= level));
                        }
                    }
                }
                let n = buyable(Some(job), level).len();
                assert!(n >= last, "{job:?} {level}: fewer than below");
                last = n;
            }
        }
        // A level-1 Warrior buys bronze gear, not a level-75 Warrior's.
        let low = buyable(Some(Job::Warrior), 1);
        assert!(low.iter().any(|o| o.item == Item::BronzeSword));
        assert!(low.len() >= 20, "{}", low.len());
        let high = buyable(Some(Job::Warrior), 75);
        assert!(high.len() > low.len() + 100);
        assert!(high.iter().any(|o| auction_row(o.item)
            .unwrap()
            .equip
            .is_some_and(|e| e.0 >= 60)));
        assert!(low
            .iter()
            .all(|o| auction_row(o.item).unwrap().equip.is_none_or(|e| e.0 <= 1)));
        // Without a main job only level-1 goods anyone uses are sold.
        assert!(buyable(None, 1)
            .iter()
            .filter(|o| !quest_supply(o.item))
            .all(|o| auction_row(o.item).unwrap().equip.is_none()
                && auction_row(o.item).unwrap().learn.is_empty()));
    }

    #[test]
    fn auction_stock_follows_a_job_change() {
        let war = buyable(Some(Job::Warrior), 30);
        let whm = buyable(Some(Job::WhiteMage), 30);
        assert!(whm.iter().any(|o| o.item == Item::CureScroll));
        assert!(!war.iter().any(|o| o.item == Item::CureScroll));
        assert!(war
            .iter()
            .all(|o| auction_row(o.item).unwrap().learn.is_empty()));
        assert_ne!(war, whm);
        // A Red Mage learns Cure at 3: not at 2.
        assert!(!buyable(Some(Job::RedMage), 2)
            .iter()
            .any(|o| o.item == Item::CureScroll));
        assert!(buyable(Some(Job::RedMage), 3)
            .iter()
            .any(|o| o.item == Item::CureScroll));
        // Cards for a Corsair, automaton parts for a Puppetmaster only.
        let card = auction()
            .iter()
            .find(|o| auction_row(o.item).unwrap().category == 36 && !quest_supply(o.item))
            .unwrap()
            .item;
        assert!(auction_level(card, Some(Job::Corsair)).is_some());
        assert!(auction_level(card, Some(Job::Warrior)).is_none());
    }

    #[test]
    fn ex_rare_and_no_auction_items_are_never_listed() {
        let listed: std::collections::HashSet<u32> = auction_stock(Some(Job::Warrior), 99)
            .iter()
            .map(|o| o.item as u32)
            .collect();
        let mut refused = 0;
        for v in auction_rows().iter().map(|r| r.value) {
            if v.ex() || v.rare() || !v.auctionable() {
                // The exception is the engine's quest-supply rule: an item a
                // carried quest takes that nothing else supplies.
                // The late-scroll rule lists its scrolls too (sell-only
                // rows for a Warrior; one the house pays nothing for is
                // left off a list that cannot buy it).
                if engine_supply(v.item) {
                    assert!(
                        listed.contains(&(v.item as u32)) || v.sell == 0,
                        "{:?}",
                        v.item
                    );
                    continue;
                }
                assert!(!listed.contains(&(v.item as u32)), "{:?}", v.item);
                refused += 1;
            }
        }
        assert!(refused > 100, "{refused}");
        for job in Job::ROSTER {
            assert!(auction_stock(Some(job), 99)
                .iter()
                .filter(|o| !engine_supply(o.item))
                .all(|o| auction_row(o.item).unwrap().value.auctionable()));
        }
    }

    #[test]
    fn auction_stock_within_the_cap_keeps_the_highest_tiers() {
        assert!(auction().len() <= AUCTION_MAX_OFFERS);
        let full = auction_stock(Some(Job::Warrior), 75);
        let buy = full.iter().filter(|o| o.buy > 0).count();
        let cap = buy - 40;
        let kept = auction_stock_within(Some(Job::Warrior), 75, cap);
        assert_eq!(kept.len(), cap);
        assert!(kept.iter().all(|o| o.buy > 0), "sell-only rows go first");
        assert!(kept
            .windows(2)
            .all(|w| (w[0].item as u32) < (w[1].item as u32)));
        let level = |o: &Offer| auction_level(o.item, Some(Job::Warrior)).unwrap();
        let lowest_kept = kept.iter().map(level).min().unwrap();
        let dropped: Vec<_> = full
            .iter()
            .filter(|o| o.buy > 0 && !kept.iter().any(|k| k.item == o.item))
            .collect();
        assert_eq!(dropped.len(), 40);
        assert!(dropped.iter().all(|o| level(o) <= lowest_kept));
        // Within the cap nothing is dropped.
        assert_eq!(
            auction_stock_within(Some(Job::Warrior), 75, full.len()),
            full
        );
    }

    #[test]
    fn every_auctioneer_is_a_resident_with_a_body() {
        for (zone, name) in AUCTIONEERS {
            let r = crate::lsb_npcs::area_npcs(zone)
                .find(|r| r.name == name)
                .unwrap_or_else(|| panic!("{zone} {name}"));
            assert!(is_auctioneer(r.id) && opens_auction(r.id) && !is_auction_counter(r.id));
            assert!(shop_for(r.id).is_none(), "{name} keeps a shop of his own");
            assert!(crate::town_vendors::vendor_for(r.id).is_none(), "{name}");
        }
    }

    #[test]
    fn counter_inside_the_drawn_counter_stands_on_the_floor_around_it() {
        use crate::collision::CollisionWorld;
        // Southern San d'Oria's middle counter: its retail spot has no
        // ground (in the wall); the floor lies 2 m in front.
        let r = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == 230 && r.name == "Auction Counter" && r.position.y > 3.)
            .unwrap();
        let p = r.position;
        let floor = |x: f32, z: f32, y: f32, half: f32| {
            [
                [
                    [x - half, y, z - half],
                    [x + half, y, z + half],
                    [x + half, y, z - half],
                ],
                [
                    [x - half, y, z - half],
                    [x - half, y, z + half],
                    [x + half, y, z + half],
                ],
            ]
        };
        let before = CollisionWorld::new(floor(p.x, p.z + 3., p.y + 1.4, 1.));
        // The resident rule refuses it (no ground at the spot: re775 left
        // the counter out).
        assert!(crate::lsb_npcs::stand(&before, r.id).is_none());
        let at = counter_stand(&before, r.id).expect("the floor in front");
        let off = glam::Vec2::new(at.x - p.x, at.z - p.z).length();
        assert!((2.0..=2.51).contains(&off), "{off}");
        assert!((at.y - (p.y + 1.4)).abs() < 1e-3);
        assert_eq!(
            crate::lsb_npcs::talk_reach(r.id, at),
            crate::lsb_npcs::TALK_REACH
        );
        // Farther from its spot than the search, a counter is no resident.
        assert_eq!(
            crate::lsb_npcs::talk_reach(r.id, p + glam::Vec3::X * 5.),
            2.5
        );
        // A floor under the spot (a dais 1.1 m up, Bastok Mines): there, at
        // the resident reach.
        let dais = CollisionWorld::new(floor(p.x, p.z, p.y - 1.1, 3.));
        assert!(crate::lsb_npcs::stand(&dais, r.id).is_none());
        let at = counter_stand(&dais, r.id).unwrap();
        assert!(at.abs_diff_eq(glam::Vec3::new(p.x, p.y - 1.1, p.z), 1e-3));
        assert_eq!(
            crate::lsb_npcs::talk_reach(r.id, at),
            crate::lsb_npcs::TALK_REACH
        );
        // Nothing within reach: still refused; a resident is never moved.
        let far = CollisionWorld::new(floor(p.x + 20., p.z, p.y, 1.));
        assert!(counter_stand(&far, r.id).is_none());
        let resident = crate::lsb_npcs::rows()
            .iter()
            .find(|x| x.zone == 230 && x.name != "Auction Counter")
            .unwrap();
        let near = CollisionWorld::new(floor(
            resident.position.x,
            resident.position.z + 2.,
            resident.position.y + 1.5,
            1.,
        ));
        assert!(counter_stand(&near, resident.id).is_none());
    }
    /// Rabao's shops: its five LandSandBoat shopkeepers are residents of
    /// the area (so each opens its shop there) and each has stock.
    #[test]
    fn rabaos_shopkeepers_are_residents_with_stock() {
        let residents: Vec<u32> = crate::lsb_npcs::area_npcs(247).map(|r| r.id).collect();
        let rabao: Vec<&Shop> = shops().iter().filter(|s| s.zone == 247).collect();
        assert_eq!(rabao.len(), 5);
        for shop in rabao {
            assert!(residents.contains(&shop.id), "{}", shop.name);
            assert!(!shop.offers.is_empty(), "{}", shop.name);
            assert_eq!(shop_for(shop.id).map(|s| s.id), Some(shop.id));
        }
    }
}
