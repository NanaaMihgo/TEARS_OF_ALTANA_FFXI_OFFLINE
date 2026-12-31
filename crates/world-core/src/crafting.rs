//! re876: crafting skills, guild ranks and synthesis (LandSandBoat's rules).
//!
//! Data (GPL, `content/lsb/`, derived copies of LandSandBoat data only):
//! - `craft-recipes.tsv`: `synth_recipes` (every row but desynthesis and
//!   key-item recipes): the eight craft levels, the crystal and its
//!   high-quality crystal, eight ingredients, the four result tiers.
//! - `craft-items.tsv`: `item_basic` of every item those recipes use or
//!   make and of every rank test item (name, stack, BaseSell, aH, flags),
//!   whether a guild shop always stocks it and whether it is an item of the
//!   engine catalog (`inventory::Item`, kept in the bag).
//! - `craft-ranks.tsv`: the guild masters' rank test items
//!   (`guild_master.lua`'s `testItemTable`).
//!
//! Rules (LandSandBoat `synthutils.cpp` / `crafting/*.lua`, used as a
//! reference only; its settings at their retail defaults,
//! `settings/default/map.lua`):
//! - Skills are kept in tenths, 0.0 to [`MAX_SKILL`] (110.0). A rank caps
//!   its craft at `(rank + 1) * 10` levels ([`rank_cap`]): Amateur 10 ..
//!   Veteran 100, Expert 110 (LandSandBoat's last reachable rank). The
//!   names of ranks 11-15 (Authority .. Legend) are shown but no test
//!   reaches them.
//! - A guild master takes the rank's test item ([`test_item`]) when the
//!   craft is within two levels of its cap ([`Record::test_ready`]).
//! - ENGINE (user decision, a single-player rate; LandSandBoat's own curve
//!   is slower and also raises a craft up to 10 levels over the recipe): a
//!   synthesis raises a craft only while its skill is under the recipe's
//!   level. With `d` levels still to go (a part of a level counts as one),
//!   the chance is `60 + 5 d` % ([`rise`]: certain from 8 levels under) and
//!   the amount an even roll from 0.1 to `0.2 + 0.1 (d / 2)`, at most 0.5
//!   (from 6 levels under); from 11 levels under the least amount grows
//!   too, to 0.4. A break halves the chance; a desynthesis, which mostly
//!   breaks, keeps it whole. A rise stops at the rank's cap.
//! - `CRAFT_COMMON_CAP = 700`, `CRAFT_SPECIALIZATION_POINTS = 400`
//!   (retail): the tenths above 70.0 of all eight synthesis crafts may
//!   total 40.0. A rise past that lowers the highest other craft above 70
//!   by as much ([`Change::Drop`]); with no other craft above 70 the craft
//!   cannot rise. A guild master lets a craft at Artisan or above that is
//!   not the highest renounce to Craftsman 70.0 ([`Record::renounce`]).
//!   re877: this combined limit is the Settings > Gameplay "Craft skill
//!   limit" Retail choice ([`CraftLimit::Retail`]). The default,
//!   [`CraftLimit::None`] (user decision 2026-11-26, "All at 110 (no
//!   limit)"), has no combined limit: every craft rises to its rank's cap,
//!   no craft is lowered and there is nothing to renounce.
//! - `CRAFT_CHANCE_MULTIPLIER = 1.0` and `CRAFT_HQ_CHANCE_MULTIPLIER =
//!   1.0`; ENGINE: the Settings > Gameplay skill-up rate multiplies the
//!   skill-up chance as it does for combat skills (at most certain).
//! - Outcome per involved craft (difficulty = recipe level - level):
//!   success 95 % (difficulty 0 or less), `95 - 5 d` (1..=3), `80 - 10 (d -
//!   3)` (4+), at most 99 %; high quality tier 1..4 by how far the
//!   level is over the recipe (0-10, 11-30, 31-50, 51+), chance 1/64, 1/16,
//!   1/4, 1/2 (at most 80 %), then up to one (tier 2) or two (3, 4) 25 %
//!   upgrades to HQ2 / HQ3.
//! - A break loses the crystal and each ingredient at 50 % (LandSandBoat's
//!   per-item table otherwise, clamped to 20-100 %).
//! - Cancelled before anything is spent: no recipe, a level more than 15
//!   below the recipe's, a RARE result already held.
//!
//! ENGINE (no retail counterpart in a single-player world):
//! - The **crafting satchel** ([`Satchel`]) holds the crafting items that
//!   are not engine catalog items (their LandSandBoat ids), so no save
//!   field changes; it rides in the `.crafts` sidecar.
//! - **Crafting supplies** ([`ItemInfo::buy_price`]): a material a guild
//!   shop always stocks, or one no kept recipe makes that the Auction House
//!   trades, is bought for the engine Auction House price (4x BaseSell, at
//!   least 10 gil; `lsb_shops`); satchel items sell for BaseSell.
//! - The guild masters ([`guild_masters`]) take the rank test item by trade
//!   or when talked to with it in the bag
//!   (`authority::guild_master_actions`); the Synthesis menu takes it from
//!   anywhere, and is where a craft is renounced. The Expert test takes the
//!   test item only (LandSandBoat's Expert mini-quest, its key item and the
//!   item's signature are not kept). Everyone counts as a member of every
//!   guild: there is no sign-up.
//! - Fishing has its skill and ranks (to 110); re878: fishing
//!   (`crate::fishing`) raises it ([`Record::raise_fishing`]), outside the
//!   combined limit.

use std::collections::HashMap;
use std::sync::OnceLock;

pub const RECIPES_SOURCE: &str = include_str!("../content/lsb/craft-recipes.tsv");
pub const ITEMS_SOURCE: &str = include_str!("../content/lsb/craft-items.tsv");
pub const RANKS_SOURCE: &str = include_str!("../content/lsb/craft-ranks.tsv");
/// The guild masters (`guild_master.lua`'s `npcTable`).
pub const MASTERS_SOURCE: &str = include_str!("../content/lsb/guild-masters.tsv");
/// re919: desynthesis recipes (`synth_recipes` Desynth 1).
pub const DESYNTH_SOURCE: &str = include_str!("../content/lsb/craft-desynth.tsv");
/// re919: synthesis recipes that need a key item (`synth_recipes` KeyItem).
pub const KEY_RECIPES_SOURCE: &str = include_str!("../content/lsb/craft-key-recipes.tsv");
/// re919: the items of those recipes that `craft-items.tsv` does not list.
pub const ITEMS_MORE_SOURCE: &str = include_str!("../content/lsb/craft-items-more.tsv");
/// ENGINE: the Synergy recipes as ordinary ones.
pub const SYNERGY_SOURCE: &str = include_str!("../content/lsb/craft-synergy.tsv");
/// The items of the Synergy recipes that no other item table lists.
pub const ITEMS_SYNERGY_SOURCE: &str = include_str!("../content/lsb/craft-items-synergy.tsv");
/// Containers and Instant scrolls, only used (`crate::item_uses`).
pub const ITEMS_USES_SOURCE: &str = include_str!("../content/lsb/craft-items-uses.tsv");
/// What the battlefields give and their key items cost (`crate::bcnm`,
/// `crate::enm`).
pub const ITEMS_BATTLEFIELDS_SOURCE: &str =
    include_str!("../content/lsb/craft-items-battlefields.tsv");
/// What the side systems give and take that no other item table lists
/// (`crate::side_systems`).
pub const ITEMS_SIDE_SOURCE: &str = include_str!("../content/lsb/craft-items-side.tsv");
/// re919: the guild key items (`guild_points.lua`'s `guildKeyItemTable`).
pub const KEY_ITEMS_SOURCE: &str = include_str!("../content/lsb/craft-key-items.tsv");

/// The highest craft skill, tenths (110.0).
pub const MAX_SKILL: u16 = 1100;
/// LandSandBoat's last rank a guild master grants (Expert).
pub const LAST_RANK: u8 = 10;
/// `CRAFT_COMMON_CAP` (retail 700).
pub const COMMON_CAP: u16 = 700;
/// `CRAFT_SPECIALIZATION_POINTS` (retail 400).
pub const SPECIALIZATION_POINTS: u16 = 400;
/// The lowest rank that may be renounced (Artisan,
/// `CRAFT_COMMON_CAP / 100`).
pub const RENOUNCE_RANK: u8 = (COMMON_CAP / 100) as u8;
/// re877: the combined limit past [`COMMON_CAP`] (Settings > Gameplay,
/// "Craft skill limit"; session configuration, never saved).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CraftLimit {
    /// ENGINE (the default): no combined limit; all crafts to 110.
    #[default]
    None,
    /// LandSandBoat's retail limit: 40.0 shared points past 70.0.
    Retail,
}
impl CraftLimit {
    pub const ALL: [CraftLimit; 2] = [CraftLimit::None, CraftLimit::Retail];
    /// The settings file's value.
    pub fn id(self) -> &'static str {
        match self {
            CraftLimit::None => "none",
            CraftLimit::Retail => "retail",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.id() == id)
    }
    pub fn label(self) -> &'static str {
        match self {
            CraftLimit::None => "None (all crafts to 110)",
            CraftLimit::Retail => "Retail (40 shared points past 70)",
        }
    }
    /// The Settings window's value (the full [`CraftLimit::label`] is in
    /// its help line).
    pub fn short_label(self) -> &'static str {
        match self {
            CraftLimit::None => "None (all to 110)",
            CraftLimit::Retail => "Retail (40 past 70)",
        }
    }
    pub fn is_retail(self) -> bool {
        self == CraftLimit::Retail
    }
}

/// ENGINE: kinds of item the satchel holds.
pub const SATCHEL_KINDS: usize = 240;
/// ENGINE: the most of one item the satchel holds.
pub const SATCHEL_STACK: u16 = 9999;
/// The record's encoded size before the satchel rows.
pub const FIXED_SIZE: usize = 1 + 2 * CRAFTS + CRAFTS + 8 + 2;

/// LandSandBoat's `xi.craftRank` names, rank 0..=15.
pub const RANK_NAMES: [&str; 16] = [
    "Amateur",
    "Recruit",
    "Initiate",
    "Novice",
    "Apprentice",
    "Journeyman",
    "Craftsman",
    "Artisan",
    "Adept",
    "Veteran",
    "Expert",
    "Authority",
    "Luminary",
    "Master",
    "Grandmaster",
    "Legend",
];

pub const CRAFTS: usize = 9;

/// A craft, by its LandSandBoat guild id (`xi.guild`; skill id 48 + guild).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Craft {
    Fishing = 0,
    Woodworking = 1,
    Smithing = 2,
    Goldsmithing = 3,
    Clothcraft = 4,
    Leathercraft = 5,
    Bonecraft = 6,
    Alchemy = 7,
    Cooking = 8,
}

impl Craft {
    pub const ALL: [Craft; CRAFTS] = [
        Craft::Fishing,
        Craft::Woodworking,
        Craft::Smithing,
        Craft::Goldsmithing,
        Craft::Clothcraft,
        Craft::Leathercraft,
        Craft::Bonecraft,
        Craft::Alchemy,
        Craft::Cooking,
    ];
    /// The synthesis crafts, in the recipe columns' order.
    pub const SYNTHESIS: [Craft; 8] = [
        Craft::Woodworking,
        Craft::Smithing,
        Craft::Goldsmithing,
        Craft::Clothcraft,
        Craft::Leathercraft,
        Craft::Bonecraft,
        Craft::Alchemy,
        Craft::Cooking,
    ];
    pub fn decode(v: u8) -> Result<Self, String> {
        Self::ALL
            .get(usize::from(v))
            .copied()
            .ok_or_else(|| "Invalid craft".to_string())
    }
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn label(self) -> &'static str {
        match self {
            Craft::Fishing => "Fishing",
            Craft::Woodworking => "Woodworking",
            Craft::Smithing => "Smithing",
            Craft::Goldsmithing => "Goldsmithing",
            Craft::Clothcraft => "Clothcraft",
            Craft::Leathercraft => "Leathercraft",
            Craft::Bonecraft => "Bonecraft",
            Craft::Alchemy => "Alchemy",
            Craft::Cooking => "Cooking",
        }
    }
    /// re900: the short name the Synthesis summary line uses (ENGINE
    /// abbreviations; the full names are on the Crafts page).
    pub fn short_label(self) -> &'static str {
        match self {
            Craft::Fishing => "Fish",
            Craft::Woodworking => "Wood",
            Craft::Smithing => "Smith",
            Craft::Goldsmithing => "Gold",
            Craft::Clothcraft => "Cloth",
            Craft::Leathercraft => "Leather",
            Craft::Bonecraft => "Bone",
            Craft::Alchemy => "Alchemy",
            Craft::Cooking => "Cook",
        }
    }
    /// The skill's name inside a log line ("woodworking skill rises").
    pub fn log_name(self) -> &'static str {
        match self {
            Craft::Fishing => "fishing",
            Craft::Woodworking => "woodworking",
            Craft::Smithing => "smithing",
            Craft::Goldsmithing => "goldsmithing",
            Craft::Clothcraft => "clothcraft",
            Craft::Leathercraft => "leathercraft",
            Craft::Bonecraft => "bonecraft",
            Craft::Alchemy => "alchemy",
            Craft::Cooking => "cooking",
        }
    }
    /// The recipe column of a synthesis craft (0 Woodworking .. 7 Cooking).
    fn column(self) -> Option<usize> {
        (self != Craft::Fishing).then(|| self as usize - 1)
    }
}

/// A rank's skill cap, tenths (`(rank + 1) * 100`, at most 110.0).
pub fn rank_cap(rank: u8) -> u16 {
    ((u16::from(rank) + 1) * 100).min(MAX_SKILL)
}

pub fn rank_name(rank: u8) -> &'static str {
    RANK_NAMES[usize::from(rank.min(15))]
}

const EX: u32 = 0x4000;
const RARE: u32 = 0x8000;
const NOAUCTION: u32 = 0x40;
const NOSALE: u32 = 0x1000;

/// One crafting item (`craft-items.tsv`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: u16,
    pub name: String,
    pub stack: u16,
    pub sell: u32,
    pub ah: u8,
    pub flags: u32,
    pub guild: bool,
    pub catalog: bool,
    pub made: bool,
    /// re919: listed in re876's `craft-items.tsv`, so it may ride in the
    /// `.crafts` satchel older builds read; the items of
    /// `craft-items-more.tsv` ride in the [`Extras`] satchel instead.
    pub legacy: bool,
}

impl ItemInfo {
    pub fn rare(&self) -> bool {
        self.flags & RARE != 0
    }
    /// ENGINE: what the crafting supplies charge for one, `None` when they
    /// do not sell it (only a guild shop's stock, or an Auction House item
    /// no kept recipe makes).
    pub fn buy_price(&self) -> Option<u32> {
        let auction = !self.made
            && self.ah != 0
            && self.flags & (EX | RARE | NOAUCTION) == 0
            && self.sell > 0;
        (self.guild || auction).then(|| {
            self.sell
                .saturating_mul(crate::lsb_shops::AUCTION_BUY_FACTOR)
                .max(crate::lsb_shops::AUCTION_MIN_PRICE)
        })
    }
    /// ENGINE: what the crafting supplies pay for one satchel item.
    pub fn sell_price(&self) -> Option<u32> {
        (!self.catalog && self.sell > 0 && self.flags & NOSALE == 0).then_some(self.sell)
    }
}

fn parse_items(src: &str, legacy: bool) -> Result<Vec<ItemInfo>, String> {
    let mut out = Vec::new();
    for line in src.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() != 9 {
            return Err(format!("craft item: {line}"));
        }
        let n = |i: usize| -> Result<u32, String> {
            c[i].parse()
                .map_err(|_| format!("craft item column {i}: {line}"))
        };
        out.push(ItemInfo {
            id: n(0)? as u16,
            name: c[1].to_string(),
            stack: n(2)?.max(1) as u16,
            sell: n(3)?,
            ah: n(4)? as u8,
            flags: n(5)?,
            guild: c[6] == "1",
            catalog: c[7] == "1" && n(0)? > ENGINE_ITEMS,
            made: c[8] == "1",
            legacy,
        });
    }
    Ok(out)
}

/// The engine's own items (the training blade, its salve...) took the first
/// numbers, which are the beds' in the client: a bed is kept in the satchel.
const ENGINE_ITEMS: u32 = 5;

pub fn items() -> &'static [ItemInfo] {
    static TABLE: OnceLock<Vec<ItemInfo>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut v = parse_items(ITEMS_SOURCE, true).expect("LandSandBoat craft-items.tsv");
        v.extend(parse_items(ITEMS_MORE_SOURCE, false).expect("LandSandBoat craft-items-more.tsv"));
        v.extend(parse_items(ITEMS_SYNERGY_SOURCE, false).expect("craft-items-synergy.tsv"));
        v.extend(parse_items(ITEMS_USES_SOURCE, false).expect("craft-items-uses.tsv"));
        v.extend(
            parse_items(ITEMS_BATTLEFIELDS_SOURCE, false).expect("craft-items-battlefields.tsv"),
        );
        v.extend(parse_items(ITEMS_SIDE_SOURCE, false).expect("craft-items-side.tsv"));
        v
    })
}

pub fn item(id: u16) -> Option<&'static ItemInfo> {
    static INDEX: OnceLock<HashMap<u16, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| items().iter().enumerate().map(|(i, v)| (v.id, i)).collect());
    index.get(&id).map(|i| &items()[*i])
}

/// An item's name (its LandSandBoat name, else the engine's own; the id
/// when it has neither).
pub fn item_name(id: u16) -> String {
    match (item(id), crate::inventory::Item::decode(u32::from(id))) {
        (Some(i), _) => i.name.clone(),
        (None, Ok(i)) => i.label().to_string(),
        (None, Err(_)) => format!("item {id}"),
    }
}

/// Whether `id` is a satchel item (a crafting item outside the catalog).
pub fn satchel_item(id: u16) -> bool {
    item(id).is_some_and(|i| !i.catalog)
}

/// Whether the bag keeps `id` when the engine has an item for it: a crafting
/// item of the satchel stays there, but a piece monsters drop is worn, so
/// the bag has it (an older build's satchel copy moves there).
pub fn bag_item(id: u16) -> Option<crate::inventory::Item> {
    crate::inventory::Item::decode(u32::from(id))
        .ok()
        .filter(|i| !satchel_item(id) || crate::drop_gear::contains(*i))
}

/// re919: whether `id` is a satchel item of re876's table (it rides in the
/// `.crafts` satchel older builds read; the others in [`Extras::satchel`]).
pub fn legacy_satchel_item(id: u16) -> bool {
    item(id).is_some_and(|i| !i.catalog && i.legacy)
}

/// A crystal's element (0 Fire, 1 Ice, 2 Wind, 3 Earth, 4 Lightning, 5
/// Water, 6 Light, 7 Dark; LandSandBoat's `crystalProps`).
pub fn element(crystal: u16) -> Option<u8> {
    match crystal {
        4096..=4103 => Some((crystal - 4096) as u8),
        4238..=4245 => Some((crystal - 4238) as u8),
        6506..=6513 => Some((crystal - 6506) as u8),
        _ => None,
    }
}

pub const ELEMENTS: [&str; 8] = [
    "Fire",
    "Ice",
    "Wind",
    "Earth",
    "Lightning",
    "Water",
    "Light",
    "Dark",
];

/// One synthesis recipe (`craft-recipes.tsv`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// LandSandBoat's `synth_recipes.ID` (re919: kept whole; ids reach
    /// past 65535).
    pub id: u32,
    /// Levels by recipe column (0 Woodworking .. 7 Cooking).
    pub skills: [u8; 8],
    pub crystal: u16,
    pub hq_crystal: u16,
    /// Ascending, zero-padded.
    pub ingredients: [u16; 8],
    /// NQ, HQ1, HQ2, HQ3 (item, quantity).
    pub results: [(u16, u8); 4],
    pub name: String,
    pub tag: String,
    /// re919: a desynthesis (`craft-desynth.tsv`): ingredient 1 is the item
    /// taken apart, the results its materials.
    pub desynth: bool,
    /// re919: the key item the recipe needs (`craft-key-recipes.tsv`; 0 =
    /// none).
    pub key_item: u16,
}

impl Recipe {
    pub fn level(&self, craft: Craft) -> u8 {
        craft.column().map_or(0, |c| self.skills[c])
    }
    /// The craft the recipe belongs to (its highest level; the first on a
    /// tie, as LandSandBoat's `skillType`).
    pub fn main_craft(&self) -> Craft {
        let mut best = (Craft::Woodworking, 0);
        for c in Craft::SYNTHESIS {
            if self.level(c) > best.1 {
                best = (c, self.level(c));
            }
        }
        best.0
    }
    /// The crafts the recipe involves, with their levels.
    pub fn involved(&self) -> impl Iterator<Item = (Craft, u8)> + '_ {
        Craft::SYNTHESIS
            .into_iter()
            .map(|c| (c, self.level(c)))
            .filter(|(_, l)| *l > 0)
    }
    /// Each ingredient with how many the recipe takes.
    pub fn materials(&self) -> Vec<(u16, u16)> {
        let mut out: Vec<(u16, u16)> = Vec::new();
        for i in self.ingredients.iter().copied().filter(|i| *i != 0) {
            match out.iter_mut().find(|(id, _)| *id == i) {
                Some(e) => e.1 += 1,
                None => out.push((i, 1)),
            }
        }
        out
    }
    pub fn takes_crystal(&self, crystal: u16) -> bool {
        crystal != 0 && (crystal == self.crystal || crystal == self.hq_crystal)
    }
    pub fn summary(&self) -> String {
        let crafts: Vec<String> = self
            .involved()
            .map(|(c, l)| format!("{} {l}", c.label()))
            .collect();
        format!("{} ({})", self.name, crafts.join(", "))
    }
}

/// The kind of recipe table [`parse_recipes`] reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Table {
    Synthesis,
    Desynthesis,
    /// A key-item column after the id.
    KeyItem,
}

fn parse_recipes(src: &str, table: Table) -> Result<Vec<Recipe>, String> {
    let mut out = Vec::new();
    for line in src.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut c: Vec<&str> = line.split('\t').collect();
        let mut key_item = 0u16;
        if table == Table::KeyItem {
            if c.len() != 30 {
                return Err(format!("key-item recipe: {line}"));
            }
            key_item = c
                .remove(1)
                .parse()
                .ok()
                .filter(|k| *k != 0)
                .ok_or_else(|| format!("recipe key item: {line}"))?;
        }
        if c.len() != 29 {
            return Err(format!("recipe: {line}"));
        }
        let n = |i: usize| -> Result<u32, String> {
            c[i].parse()
                .map_err(|_| format!("recipe column {i}: {line}"))
        };
        let mut skills = [0u8; 8];
        for (k, s) in skills.iter_mut().enumerate() {
            *s = n(1 + k)? as u8;
        }
        let mut ingredients = [0u16; 8];
        for (k, s) in ingredients.iter_mut().enumerate() {
            *s = n(11 + k)? as u16;
        }
        let mut sorted: Vec<u16> = ingredients.iter().copied().filter(|i| *i != 0).collect();
        sorted.sort_unstable();
        let mut ingredients = [0u16; 8];
        ingredients[..sorted.len()].copy_from_slice(&sorted);
        let mut results = [(0u16, 0u8); 4];
        for (k, r) in results.iter_mut().enumerate() {
            *r = (n(19 + k)? as u16, n(23 + k)? as u8);
        }
        let crystal = n(9)? as u16;
        if element(crystal).is_none() || results[0].0 == 0 || sorted.is_empty() {
            return Err(format!("recipe crystal/result/ingredients: {line}"));
        }
        out.push(Recipe {
            id: n(0)?,
            skills,
            crystal,
            hq_crystal: n(10)? as u16,
            ingredients,
            results,
            name: c[27].to_string(),
            tag: c[28].to_string(),
            desynth: table == Table::Desynthesis,
            key_item,
        });
    }
    if table == Table::Desynthesis && out.iter().any(|r| r.ingredients[1] != 0) {
        return Err("desynthesis takes one item".into());
    }
    Ok(out)
}

/// The synthesis recipes without a key item (re876's table).
pub fn recipes() -> &'static [Recipe] {
    static TABLE: OnceLock<Vec<Recipe>> = OnceLock::new();
    TABLE.get_or_init(|| {
        parse_recipes(RECIPES_SOURCE, Table::Synthesis).expect("LandSandBoat craft-recipes.tsv")
    })
}

/// re919: the desynthesis recipes.
pub fn desynth_recipes() -> &'static [Recipe] {
    static TABLE: OnceLock<Vec<Recipe>> = OnceLock::new();
    TABLE.get_or_init(|| {
        parse_recipes(DESYNTH_SOURCE, Table::Desynthesis).expect("LandSandBoat craft-desynth.tsv")
    })
}

/// re919: the synthesis recipes that need a key item.
pub fn key_recipes() -> &'static [Recipe] {
    static TABLE: OnceLock<Vec<Recipe>> = OnceLock::new();
    TABLE.get_or_init(|| {
        parse_recipes(KEY_RECIPES_SOURCE, Table::KeyItem)
            .expect("LandSandBoat craft-key-recipes.tsv")
    })
}

/// ENGINE: the Synergy recipes, made with a crystal by the ordinary crafts
/// (`craft-synergy.tsv` says how each got its crystal, craft and level).
pub fn synergy_recipes() -> &'static [Recipe] {
    static TABLE: OnceLock<Vec<Recipe>> = OnceLock::new();
    TABLE
        .get_or_init(|| parse_recipes(SYNERGY_SOURCE, Table::Synthesis).expect("craft-synergy.tsv"))
}

/// re919: every recipe: synthesis, key-item synthesis, desynthesis; and the
/// Synergy recipes.
pub fn all_recipes() -> impl Iterator<Item = &'static Recipe> {
    recipes()
        .iter()
        .chain(key_recipes())
        .chain(desynth_recipes())
        .chain(synergy_recipes())
}

fn all_index() -> &'static [&'static Recipe] {
    static ALL: OnceLock<Vec<&'static Recipe>> = OnceLock::new();
    ALL.get_or_init(|| all_recipes().collect())
}

/// Any recipe by its LandSandBoat id (the three tables share one id space).
pub fn recipe(id: u32) -> Option<&'static Recipe> {
    static INDEX: OnceLock<HashMap<u32, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        all_index()
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id, i))
            .collect()
    });
    index.get(&id).map(|i| all_index()[*i])
}

/// The recipe a crystal and up to eight ingredients make (LandSandBoat's
/// key: the crystal's element and the ascending ingredients; a later row
/// with the same key wins, as its map load does). re919: desynthesis and
/// key-item recipes share the key space (no key repeats across them).
pub fn find(crystal: u16, ingredients: &[u16]) -> Option<&'static Recipe> {
    static INDEX: OnceLock<HashMap<(u8, [u16; 8]), usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        all_index()
            .iter()
            .enumerate()
            .filter_map(|(i, r)| element(r.crystal).map(|e| ((e, r.ingredients), i)))
            .collect()
    });
    let e = element(crystal)?;
    let mut sorted: Vec<u16> = ingredients.iter().copied().filter(|i| *i != 0).collect();
    if sorted.is_empty() || sorted.len() > 8 {
        return None;
    }
    sorted.sort_unstable();
    let mut key = [0u16; 8];
    key[..sorted.len()].copy_from_slice(&sorted);
    index.get(&(e, key)).map(|i| all_index()[*i])
}

/// re919: a guild key item (`craft-key-items.tsv`): sold by its guild for
/// guild points from a craft rank (LandSandBoat's union representatives).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildKeyItem {
    pub guild: Craft,
    pub id: u16,
    pub rank: u8,
    pub points: u32,
    /// LandSandBoat's enum name in title case (the owned name, when the
    /// viewer has one, replaces it).
    pub name: String,
}

impl GuildKeyItem {
    /// ENGINE: no guild points are kept, so the key item costs its guild
    /// point price in gil.
    pub fn gil(&self) -> u32 {
        self.points
    }
    /// Whether a guild sells it (rank 255 rows are key items a recipe
    /// needs that come from elsewhere: a quest or a later reward).
    pub fn sold(&self) -> bool {
        self.rank <= LAST_RANK
    }
}

/// re919: the guild key items, in table order (a key item two guilds sell
/// is listed under each).
pub fn guild_key_items() -> &'static [GuildKeyItem] {
    static TABLE: OnceLock<Vec<GuildKeyItem>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = Vec::new();
        for line in KEY_ITEMS_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let c: Vec<&str> = line.split('\t').collect();
            assert_eq!(c.len(), 5, "craft-key-items.tsv row");
            let n = |i: usize| -> u32 { c[i].parse().expect("craft-key-items.tsv") };
            out.push(GuildKeyItem {
                guild: Craft::decode(n(0) as u8).expect("craft-key-items.tsv guild"),
                id: n(1) as u16,
                rank: n(2) as u8,
                points: n(3),
                name: c[4].to_string(),
            });
        }
        out
    })
}

/// re919: the distinct guild key item ids, ascending (bit `i` of
/// [`Extras`]'s key items is id `i`).
pub fn guild_key_ids() -> &'static [u16] {
    static IDS: OnceLock<Vec<u16>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut v: Vec<u16> = guild_key_items().iter().map(|k| k.id).collect();
        v.sort_unstable();
        v.dedup();
        assert!(v.len() <= 64, "guild key items fit the bit set");
        v
    })
}

/// re919: a key item's name (LandSandBoat's; the id when it has none).
pub fn key_item_name(id: u16) -> String {
    guild_key_items()
        .iter()
        .find(|k| k.id == id)
        .map_or_else(|| format!("key item {id}"), |k| k.name.clone())
}

/// The test item a craft's guild master takes for `new_rank` (1..=10).
pub fn test_item(craft: Craft, new_rank: u8) -> Option<u16> {
    static TABLE: OnceLock<Vec<[u16; 10]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut rows = vec![[0u16; 10]; CRAFTS];
        for line in RANKS_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let c: Vec<u16> = line
                .split('\t')
                .map(|v| v.parse().expect("craft-ranks.tsv"))
                .collect();
            assert_eq!(c.len(), 11, "craft-ranks.tsv row");
            rows[usize::from(c[0])].copy_from_slice(&c[1..]);
        }
        rows
    });
    (1..=LAST_RANK)
        .contains(&new_rank)
        .then(|| table[craft.index()][usize::from(new_rank) - 1])
}

/// That test item with its article ("a Bronze Ingot").
pub fn test_item_name(craft: Craft, new_rank: u8) -> String {
    let name = test_item(craft, new_rank).map_or_else(String::new, item_name);
    let an = name.starts_with(['A', 'E', 'I', 'O', 'U']);
    format!("{} {name}", if an { "an" } else { "a" })
}

/// Every rank test item (the guild masters' scenes name them).
pub fn test_items() -> impl Iterator<Item = u16> {
    Craft::ALL
        .into_iter()
        .flat_map(|c| (1..=LAST_RANK).filter_map(move |r| test_item(c, r)))
}

/// LandSandBoat's `materialLossRates` (percent; unlisted 50).
pub fn loss_rate(item: u16) -> u8 {
    match item {
        489 | 9091 => 0,
        722 | 860 | 1288..=1292 | 1409 | 2169 => 100,
        _ => 50,
    }
}

/// A guild master (`guild-masters.tsv`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildMaster {
    pub craft: Craft,
    pub zone: u16,
    pub name: &'static str,
    /// The owned event of a talk; the next one answers a rank test item.
    pub event: u16,
}

impl GuildMaster {
    /// "Mevreauche, Northern San d'Oria (E-6)".
    pub fn place(&self) -> String {
        let square = crate::lsb_npcs::area_npcs(self.zone)
            .find(|r| r.name == self.name)
            .and_then(|r| {
                crate::map_grid::grid(self.zone, r.position).and_then(|g| g.square(r.position))
            });
        format!(
            "{}, {}{}",
            self.name,
            crate::warp_network::zone_label(self.zone),
            square.map_or_else(String::new, |s| format!(" ({s})"))
        )
    }
}

/// Every guild master, by craft (Smithing has two).
pub fn guild_masters() -> &'static [GuildMaster] {
    static TABLE: OnceLock<Vec<GuildMaster>> = OnceLock::new();
    TABLE.get_or_init(|| {
        MASTERS_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|line| {
                let c: Vec<&'static str> = line.split('\t').collect();
                assert_eq!(c.len(), 4, "guild-masters.tsv row");
                GuildMaster {
                    craft: Craft::decode(c[0].parse().expect("guild-masters.tsv guild"))
                        .expect("guild-masters.tsv guild"),
                    zone: c[1].parse().expect("guild-masters.tsv zone"),
                    name: c[2],
                    event: c[3].parse().expect("guild-masters.tsv event"),
                }
            })
            .collect()
    })
}

/// Where a craft's guild masters stand ("Mevreauche, Northern San d'Oria
/// (E-6) or Ghemp, Metalworks (H-8)").
pub fn guild_master_places(craft: Craft) -> String {
    let places: Vec<String> = guild_masters()
        .iter()
        .filter(|m| m.craft == craft)
        .map(GuildMaster::place)
        .collect();
    places.join(" or ")
}

/// ENGINE: how a synthesis raises a craft `under` tenths of a level under
/// the recipe: the chance in percent, and the least and the most it rises
/// (tenths). `None` at or over the recipe's level.
pub fn rise(under: i32) -> Option<(u32, u8, u8)> {
    if under <= 0 {
        return None;
    }
    let d = under.unsigned_abs().div_ceil(10).min(15);
    let chance = (60 + 5 * d).min(100);
    let most = (2 + d / 2).min(5) as u8;
    let least = (1 + d.saturating_sub(9) / 2) as u8;
    Some((chance, least, most))
}

/// ENGINE: the crafting items outside the catalog, by LandSandBoat id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Satchel {
    rows: [(u16, u16); SATCHEL_KINDS],
}

impl Default for Satchel {
    fn default() -> Self {
        Self {
            rows: [(0, 0); SATCHEL_KINDS],
        }
    }
}

impl Satchel {
    pub fn count(&self, id: u16) -> u16 {
        self.rows
            .iter()
            .find(|r| r.0 == id && r.1 > 0)
            .map_or(0, |r| r.1)
    }
    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|r| r.1 == 0)
    }
    /// The held items in ascending id order.
    pub fn held(&self) -> Vec<(u16, u16)> {
        let mut v: Vec<(u16, u16)> = self.rows.iter().copied().filter(|r| r.1 > 0).collect();
        v.sort_unstable();
        v
    }
    /// Whether `count` more of `id` fit.
    pub fn fits(&self, id: u16, count: u16) -> bool {
        let mut t = *self;
        t.add(id, count)
    }
    pub fn add(&mut self, id: u16, count: u16) -> bool {
        if count == 0 || !satchel_item(id) {
            return false;
        }
        if let Some(r) = self.rows.iter_mut().find(|r| r.0 == id && r.1 > 0) {
            let Some(n) = r.1.checked_add(count).filter(|n| *n <= SATCHEL_STACK) else {
                return false;
            };
            r.1 = n;
            return true;
        }
        if count > SATCHEL_STACK {
            return false;
        }
        match self.rows.iter_mut().find(|r| r.1 == 0) {
            Some(r) => {
                *r = (id, count);
                true
            }
            None => false,
        }
    }
    pub fn remove(&mut self, id: u16, count: u16) -> bool {
        let Some(r) = self.rows.iter_mut().find(|r| r.0 == id && r.1 > 0) else {
            return false;
        };
        if count == 0 || r.1 < count {
            return false;
        }
        r.1 -= count;
        if r.1 == 0 {
            *r = (0, 0);
        }
        true
    }
}

/// A synthesis outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The synthesis broke on this craft.
    Break(Craft),
    /// Normal quality.
    Normal,
    /// High quality, tier 1..=3.
    High(u8),
}

/// Why a synthesis is cancelled before anything is spent (LandSandBoat's
/// `SynthesisResult` cancel codes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancel {
    /// 0x03: no recipe takes these materials.
    BadRecipe,
    /// 0x06: a craft is more than 15 levels under the recipe.
    SkillTooLow,
    /// 0x07: a RARE result is already held.
    RareItem,
    /// ENGINE: the materials are not all held.
    Missing,
    /// ENGINE: the bag or the satchel has no room for the result.
    NoRoom,
}

impl Cancel {
    pub fn text(self) -> &'static str {
        match self {
            Cancel::BadRecipe => {
                "Synthesis canceled. That combination of materials cannot be synthesized."
            }
            Cancel::SkillTooLow => {
                "Synthesis canceled. That formula is beyond your current craft skill level."
            }
            Cancel::RareItem => {
                "Synthesis canceled. You cannot hold more than one item of that type."
            }
            Cancel::Missing => "Synthesis canceled. You do not have all of the materials.",
            Cancel::NoRoom => "Synthesis canceled. You do not have room for the result.",
        }
    }
}

/// One skill change a synthesis made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Risen by `amount` tenths to `total`.
    Gain {
        craft: Craft,
        amount: u8,
        total: u16,
    },
    /// Reached a new whole level (up or down).
    Level { craft: Craft, level: u8 },
    /// Dropped by `amount` tenths to `total` (the combined limit).
    Drop {
        craft: Craft,
        amount: u8,
        total: u16,
    },
}

/// re919: what re876's `.crafts` record cannot hold without older builds
/// refusing it (they check every satchel item against their own table):
/// the guild key items held and the satchel of the items
/// `craft-items-more.tsv` adds. It rides in its own sidecar
/// (`world_host::craft_extras`, `.craftextra`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Extras {
    /// Bit `i`: [`guild_key_ids`]`[i]` is held.
    keys: u64,
    /// Only items outside re876's table ([`legacy_satchel_item`] false).
    pub satchel: Satchel,
}

impl Extras {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn bit(id: u16) -> Option<u64> {
        guild_key_ids()
            .iter()
            .position(|k| *k == id)
            .map(|i| 1u64 << i)
    }
    pub fn has_key(&self, id: u16) -> bool {
        Self::bit(id).is_some_and(|b| self.keys & b != 0)
    }
    /// Grant a guild key item; false when held or not a guild key item.
    pub fn grant_key(&mut self, id: u16) -> bool {
        match Self::bit(id) {
            Some(b) if self.keys & b == 0 => {
                self.keys |= b;
                true
            }
            _ => false,
        }
    }
    /// The held key items, ascending.
    pub fn keys(&self) -> Vec<u16> {
        guild_key_ids()
            .iter()
            .enumerate()
            .filter(|(i, _)| self.keys & (1 << i) != 0)
            .map(|(_, k)| *k)
            .collect()
    }
    pub fn validate(&self) -> Result<(), String> {
        if guild_key_ids().len() < 64 && self.keys >> guild_key_ids().len() != 0 {
            return Err("Invalid crafting key items".into());
        }
        let held = self.satchel.held();
        if held.windows(2).any(|w| w[0].0 == w[1].0)
            || held
                .iter()
                .any(|(id, n)| !satchel_item(*id) || legacy_satchel_item(*id) || *n > SATCHEL_STACK)
        {
            return Err("Invalid crafting extras satchel".into());
        }
        Ok(())
    }
    /// The sidecar bytes: version 1, the key-item bits (u64), the satchel
    /// row count (u16) and rows (id u16, count u16).
    pub fn encode(&self) -> Vec<u8> {
        let held = self.satchel.held();
        let mut b = Vec::with_capacity(11 + 4 * held.len());
        b.push(1);
        b.extend_from_slice(&self.keys.to_le_bytes());
        b.extend_from_slice(&(held.len() as u16).to_le_bytes());
        for (id, n) in held {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b
    }
    /// The extras and the bytes they used.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let bad = || "Invalid crafting extras".to_string();
        if b.len() < 11 || b[0] != 1 {
            return Err(bad());
        }
        let mut e = Self {
            keys: u64::from_le_bytes(b[1..9].try_into().unwrap()),
            ..Self::default()
        };
        let n = usize::from(u16::from_le_bytes([b[9], b[10]]));
        if n > SATCHEL_KINDS {
            return Err(bad());
        }
        let rows = b.get(11..11 + 4 * n).ok_or_else(bad)?;
        for (k, row) in rows.chunks(4).enumerate() {
            let id = u16::from_le_bytes([row[0], row[1]]);
            let count = u16::from_le_bytes([row[2], row[3]]);
            if count == 0 {
                return Err(bad());
            }
            e.satchel.rows[k] = (id, count);
        }
        e.validate()?;
        Ok((e, 11 + 4 * n))
    }
}

/// Crafting skills, guild ranks and the satchel (`.crafts` sidecar).
/// re919: and [`Extras`] (`.craftextra`; not in [`Record::encode`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Record {
    skill: [u16; CRAFTS],
    rank: [u8; CRAFTS],
    rng: u64,
    pub satchel: Satchel,
    pub extra: Extras,
}

impl Record {
    /// re919: whether the part [`Record::encode`] writes (re876's `.crafts`
    /// record) is the default.
    pub fn legacy_is_default(&self) -> bool {
        Record {
            extra: Extras::default(),
            ..*self
        }
        .is_default()
    }
    /// re919: the satchel an item rides in (re876's for its own table,
    /// else the extras').
    pub fn satchel_for(&self, id: u16) -> &Satchel {
        if legacy_satchel_item(id) {
            &self.satchel
        } else {
            &self.extra.satchel
        }
    }
    pub fn satchel_for_mut(&mut self, id: u16) -> &mut Satchel {
        if legacy_satchel_item(id) {
            &mut self.satchel
        } else {
            &mut self.extra.satchel
        }
    }
    /// re919: every satchel item held (both satchels), ascending.
    pub fn satchel_held(&self) -> Vec<(u16, u16)> {
        let mut v = self.satchel.held();
        v.extend(self.extra.satchel.held());
        v.sort_unstable();
        v
    }
    pub fn skill(&self, craft: Craft) -> u16 {
        self.skill[craft.index()]
    }
    /// The whole level (skill / 10, as LandSandBoat truncates).
    pub fn level(&self, craft: Craft) -> u8 {
        (self.skill(craft) / 10) as u8
    }
    pub fn rank(&self, craft: Craft) -> u8 {
        self.rank[craft.index()]
    }
    pub fn cap(&self, craft: Craft) -> u16 {
        rank_cap(self.rank(craft))
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// `12.3 Recruit` style, and `(capped)` at the rank's cap.
    pub fn summary(&self, craft: Craft) -> String {
        let s = self.skill(craft);
        format!(
            "{}.{} {}{}",
            s / 10,
            s % 10,
            rank_name(self.rank(craft)),
            if s >= self.cap(craft) {
                " (capped)"
            } else {
                ""
            }
        )
    }
    /// re900: the raised crafts for a one-line summary: highest skill
    /// first (ties in [`Craft::ALL`] order), short names and skill only,
    /// at most `most` of them and then how many more ("Smith 110.0, Cook
    /// 105.4 +3 more"); empty with no craft raised. The full list (ranks,
    /// caps) is the Crafts page's.
    pub fn brief(&self, most: usize) -> String {
        let mut raised: Vec<Craft> = Craft::ALL
            .into_iter()
            .filter(|c| self.skill(*c) > 0 || self.rank(*c) > 0)
            .collect();
        raised.sort_by_key(|c| std::cmp::Reverse(self.skill(*c)));
        let shown: Vec<String> = raised
            .iter()
            .take(most)
            .map(|c| {
                let s = self.skill(*c);
                format!("{} {}.{}", c.short_label(), s / 10, s % 10)
            })
            .collect();
        let mut out = shown.join(", ");
        if raised.len() > shown.len() {
            out.push_str(&format!(" +{} more", raised.len() - shown.len()));
        }
        out
    }
    /// The tenths above [`COMMON_CAP`] of the synthesis crafts.
    pub fn specialization(&self) -> u16 {
        Craft::SYNTHESIS
            .iter()
            .map(|c| self.skill(*c).saturating_sub(COMMON_CAP))
            .sum()
    }
    /// For tests and tools: set a craft's skill and rank.
    pub fn with(mut self, craft: Craft, skill: u16, rank: u8) -> Self {
        self.skill[craft.index()] = skill.min(MAX_SKILL);
        self.rank[craft.index()] = rank.min(LAST_RANK);
        self
    }
    pub fn validate(&self) -> Result<(), String> {
        for c in Craft::ALL {
            if self.rank(c) > LAST_RANK || self.skill(c) > self.cap(c) {
                return Err("Invalid craft skill or rank".into());
            }
        }
        let held = self.satchel.held();
        // re919: re876's satchel holds re876's items only (older builds
        // refuse any other).
        if held.windows(2).any(|w| w[0].0 == w[1].0)
            || held
                .iter()
                .any(|(id, n)| !legacy_satchel_item(*id) || *n > SATCHEL_STACK)
        {
            return Err("Invalid crafting satchel".into());
        }
        self.extra.validate()
    }

    fn random(&mut self) -> f64 {
        if self.rng == 0 {
            self.rng = 0x9e37_79b9_7f4a_7c15;
        }
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        // xorshift64*: the multiplied output.
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A whole number in `0..n`.
    fn below(&mut self, n: u32) -> u32 {
        ((self.random() * f64::from(n)) as u32).min(n - 1)
    }

    /// Why the recipe cannot be attempted at these skills (a craft more
    /// than 15 levels under it).
    pub fn blocker(&self, recipe: &Recipe) -> Option<Cancel> {
        recipe
            .involved()
            .any(|(c, l)| i32::from(self.skill(c)) < i32::from(l) * 10 - 150)
            .then_some(Cancel::SkillTooLow)
    }

    /// LandSandBoat `calculateSynthResult` without gear modifiers.
    pub fn outcome(&mut self, recipe: &Recipe) -> Outcome {
        self.outcome_with(recipe, [0; CRAFTS], Default::default())
    }
    /// [`Self::outcome`] with the levels worn gear adds and what the meal
    /// does.
    pub fn outcome_with(
        &mut self,
        recipe: &Recipe,
        worn: [u8; CRAFTS],
        meal: crate::meals::Craft,
    ) -> Outcome {
        let mut final_tier = 4u8;
        let mut can_hq = true;
        for (craft, level) in recipe.involved() {
            let more = worn[craft as usize];
            let d = i32::from(level) - i32::from(self.level(craft)) - i32::from(more);
            let mut success = 95.0;
            let tier = if d >= 4 {
                success = 80.0 - 10.0 * f64::from(d - 3);
                can_hq = false;
                0
            } else if d >= 1 {
                success = 95.0 - 5.0 * f64::from(d);
                can_hq = false;
                0
            } else if d >= -10 {
                1
            } else if d >= -30 {
                2
            } else if d >= -50 {
                3
            } else {
                4
            };
            final_tier = final_tier.min(tier);
            let success: f64 = f64::min(success + f64::from(meal.success), 99.0);
            if self.random() * 100.0 > success {
                return Outcome::Break(craft);
            }
        }
        if !can_hq {
            return Outcome::Normal;
        }
        let chance: f64 = match final_tier {
            4 => 50.0,
            3 => 25.0,
            2 => 6.25,
            1 => 1.5625,
            _ => 0.0,
        };
        let chance = chance + 100.0 * f64::from(meal.quality) / 512.0;
        if self.random() * 100.0 > chance.min(80.0) || chance == 0.0 {
            return Outcome::Normal;
        }
        if final_tier <= 1 {
            return Outcome::High(1);
        }
        let allowed = if final_tier == 2 { 1 } else { 2 };
        let mut up = 0;
        for _ in 0..allowed {
            if self.random() * 100.0 <= 25.0 {
                up += 1;
            } else {
                break;
            }
        }
        Outcome::High(1 + up)
    }

    /// re919: LandSandBoat `calculateDesynthResult` without gear
    /// modifiers: per involved craft (difficulty d = recipe level - level)
    /// success 40 % (d 0 or less), `40 - 5 (d - 1)` (1..=7), `10 - 10 (d -
    /// 7) / 3` (8+; none from 10); then high quality at 60 % (whatever the
    /// level gap), of which half rise to HQ2 and a third of those to HQ3
    /// (NQ, HQ1, HQ2, HQ3 = 40, 30, 20, 10 %).
    pub fn desynth_outcome(&mut self, recipe: &Recipe) -> Outcome {
        for (craft, level) in recipe.involved() {
            let d = i32::from(level) - i32::from(self.level(craft));
            let success = if d >= 8 {
                10.0 - 10.0 * f64::from(d - 7) / 3.0
            } else if d >= 1 {
                40.0 - 5.0 * f64::from(d - 1)
            } else {
                40.0
            };
            if self.random() * 100.0 > success {
                return Outcome::Break(craft);
            }
        }
        if self.random() * 100.0 > 60.0 {
            return Outcome::Normal;
        }
        if self.random() * 100.0 < 50.0 {
            if self.random() * 100.0 < 100.0 / 3.0 {
                return Outcome::High(3);
            }
            return Outcome::High(2);
        }
        Outcome::High(1)
    }

    /// Whether a broken synthesis loses this ingredient.
    pub fn loses(&mut self, item: u16) -> bool {
        self.loses_with(item, 0)
    }
    /// [`Self::loses`] with `less` percent points off the chance.
    pub fn loses_with(&mut self, item: u16, less: u8) -> bool {
        let base = loss_rate(item);
        if base == 0 {
            return false;
        }
        let chance = u32::from(base.saturating_sub(less).clamp(20, 100));
        // LandSandBoat rolls 1..=100 and loses at or under the chance.
        self.below(100) < chance
    }

    /// ENGINE: the skill-ups of a synthesis ([`rise`]) at `percent` (the
    /// Settings skill-up rate; 100 = 1x) under `limit` (re877: the combined
    /// limit only with [`CraftLimit::Retail`]).
    pub fn skill_up(
        &mut self,
        recipe: &Recipe,
        broke: bool,
        percent: u16,
        limit: CraftLimit,
    ) -> Vec<Change> {
        self.skill_up_with(recipe, broke, percent, limit, 0)
    }
    /// [`Self::skill_up`] with `more` percent points on the chance.
    pub fn skill_up_with(
        &mut self,
        recipe: &Recipe,
        broke: bool,
        percent: u16,
        limit: CraftLimit,
        more: u8,
    ) -> Vec<Change> {
        let mut out = Vec::new();
        for (craft, level) in recipe.involved() {
            let max = self.cap(craft);
            let skill = self.skill(craft);
            if skill >= max {
                continue;
            }
            let Some((points, least, most)) = rise(i32::from(level) * 10 - i32::from(skill)) else {
                continue;
            };
            let mut chance = f64::from(points + u32::from(more)) / 100.0;
            chance *= f64::from(percent) / 100.0;
            if broke && !recipe.desynth {
                chance /= 2.0;
            }
            if self.random() >= chance {
                continue;
            }
            let mut amount = least + self.below(u32::from(most - least) + 1) as u8;
            amount = amount.min((max - skill) as u8);
            // The combined limit over the common cap.
            let mut lower = None;
            if limit.is_retail() && skill + u16::from(amount) > COMMON_CAP {
                let points = self.specialization() + u16::from(amount);
                if points > SPECIALIZATION_POINTS {
                    let mut best = (None, COMMON_CAP);
                    for c in Craft::SYNTHESIS {
                        if c != craft && self.skill(c) > best.1 {
                            best = (Some(c), self.skill(c));
                        }
                    }
                    match best.0 {
                        Some(c) => lower = Some(c),
                        // ENGINE: no other craft to lower, so no rise
                        // (LandSandBoat would raise and lower this one).
                        None => continue,
                    }
                }
            }
            let before = skill / 10;
            let total = skill + u16::from(amount);
            self.skill[craft.index()] = total;
            out.push(Change::Gain {
                craft,
                amount,
                total,
            });
            if total / 10 > before {
                out.push(Change::Level {
                    craft,
                    level: (total / 10) as u8,
                });
            }
            if let Some(c) = lower {
                let had = self.skill(c);
                let down = u16::from(amount).min(had);
                let total = had - down;
                self.skill[c.index()] = total;
                out.push(Change::Drop {
                    craft: c,
                    amount: down as u8,
                    total,
                });
                if total / 10 < had / 10 {
                    out.push(Change::Level {
                        craft: c,
                        level: (total / 10) as u8,
                    });
                }
            }
        }
        out
    }

    /// re878: raise Fishing by `amount` tenths, to its rank's cap (the
    /// combined limit is the synthesis crafts' only).
    pub fn raise_fishing(&mut self, amount: u16) -> Vec<Change> {
        let craft = Craft::Fishing;
        let skill = self.skill(craft);
        let amount = amount.min(self.cap(craft).saturating_sub(skill)).min(255);
        if amount == 0 {
            return Vec::new();
        }
        let total = skill + amount;
        self.skill[craft.index()] = total;
        let mut out = vec![Change::Gain {
            craft,
            amount: amount as u8,
            total,
        }];
        if total / 10 > skill / 10 {
            out.push(Change::Level {
                craft,
                level: (total / 10) as u8,
            });
        }
        out
    }

    /// Whether the craft waits for its next rank test: at its rank's cap,
    /// below Expert.
    pub fn held_back(&self, craft: Craft) -> bool {
        self.rank(craft) < LAST_RANK && self.skill(craft) >= self.cap(craft)
    }
    /// What a craft at its cap needs: the test item and who takes it.
    pub fn test_advice(&self, craft: Craft) -> Option<String> {
        self.test_ready(craft)?;
        Some(format!(
            "Take {} to the guild master {}",
            test_item_name(craft, self.rank(craft) + 1),
            guild_master_places(craft)
        ))
    }
    /// The test item the craft's guild master would take now (within two
    /// levels of the rank's cap, below Expert).
    pub fn test_ready(&self, craft: Craft) -> Option<u16> {
        let next = self.rank(craft) + 1;
        let cap_level = rank_cap(self.rank(craft)) / 10;
        (next <= LAST_RANK && u16::from(self.level(craft)) + 2 >= cap_level)
            .then(|| test_item(craft, next))
            .flatten()
    }
    /// Why the craft cannot take its next rank test now.
    pub fn test_blocker(&self, craft: Craft) -> Option<String> {
        let next = self.rank(craft) + 1;
        if next > LAST_RANK {
            return Some(format!("{} is the last rank", rank_name(self.rank(craft))));
        }
        if self.test_ready(craft).is_none() {
            let cap = rank_cap(self.rank(craft)) / 10;
            return Some(format!(
                "Reach level {} for the {} test",
                cap - 2,
                rank_name(next)
            ));
        }
        None
    }
    /// The rank a passed test grants (the test item already taken).
    pub fn advance(&mut self, craft: Craft) -> Result<u8, String> {
        if self.test_ready(craft).is_none() {
            return Err("The rank test is not open".into());
        }
        self.rank[craft.index()] += 1;
        Ok(self.rank(craft))
    }
    /// LandSandBoat's renounceable crafts: Artisan or above and not the
    /// highest synthesis craft (the first highest on a tie). re877: only
    /// under the retail limit; with no limit nothing is renounced.
    pub fn renounceable(&self, craft: Craft, limit: CraftLimit) -> bool {
        if !limit.is_retail() || craft == Craft::Fishing || self.rank(craft) < RENOUNCE_RANK {
            return false;
        }
        let mut highest = (Craft::Woodworking, 0u16);
        for c in Craft::SYNTHESIS {
            if self.skill(c) > highest.1 {
                highest = (c, self.skill(c));
            }
        }
        highest.0 != craft
    }
    /// Renounce to Craftsman 70.0.
    pub fn renounce(&mut self, craft: Craft, limit: CraftLimit) -> Result<(), String> {
        if !self.renounceable(craft, limit) {
            return Err("That craft cannot be renounced".into());
        }
        self.rank[craft.index()] = RENOUNCE_RANK - 1;
        self.skill[craft.index()] = COMMON_CAP;
        Ok(())
    }

    /// The sidecar bytes: version 1, skills (u16 each), ranks, the random
    /// state, the satchel row count (u16) and rows (id u16, count u16).
    pub fn encode(&self) -> Vec<u8> {
        let held = self.satchel.held();
        let mut b = Vec::with_capacity(FIXED_SIZE + 4 * held.len());
        b.push(1);
        for s in self.skill {
            b.extend_from_slice(&s.to_le_bytes());
        }
        b.extend_from_slice(&self.rank);
        b.extend_from_slice(&self.rng.to_le_bytes());
        b.extend_from_slice(&(held.len() as u16).to_le_bytes());
        for (id, n) in held {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b
    }
    /// The record and the bytes it used.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let bad = || "Invalid crafting record".to_string();
        if b.len() < FIXED_SIZE || b[0] != 1 {
            return Err(bad());
        }
        let mut r = Self::default();
        let mut at = 1;
        for s in r.skill.iter_mut() {
            *s = u16::from_le_bytes([b[at], b[at + 1]]);
            at += 2;
        }
        r.rank.copy_from_slice(&b[at..at + CRAFTS]);
        at += CRAFTS;
        r.rng = u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        at += 8;
        let n = usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
        at += 2;
        if n > SATCHEL_KINDS {
            return Err(bad());
        }
        let rows = b.get(at..at + 4 * n).ok_or_else(bad)?;
        for (k, row) in rows.chunks(4).enumerate() {
            let id = u16::from_le_bytes([row[0], row[1]]);
            let count = u16::from_le_bytes([row[2], row[3]]);
            if count == 0 {
                return Err(bad());
            }
            r.satchel.rows[k] = (id, count);
        }
        at += 4 * n;
        r.validate()?;
        Ok((r, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re900: the summary's craft list: highest first, short names, skill
    /// only, at most `most` and then how many more.
    #[test]
    fn brief_lists_the_highest_crafts_then_a_count() {
        assert_eq!(Record::default().brief(5), "");
        let r = Record::default()
            .with(Craft::Alchemy, 431, 4)
            .with(Craft::Smithing, 1054, 10)
            .with(Craft::Cooking, 1100, 10)
            .with(Craft::Fishing, 1100, 10);
        assert_eq!(
            r.brief(5),
            "Fish 110.0, Cook 110.0, Smith 105.4, Alchemy 43.1"
        );
        assert_eq!(r.brief(2), "Fish 110.0, Cook 110.0 +2 more");
        // A rank without skill still counts as raised.
        assert_eq!(
            Record::default().with(Craft::Bonecraft, 0, 1).brief(5),
            "Bone 0.0"
        );
    }

    #[test]
    fn tables_parse_and_every_test_item_is_known() {
        assert!(recipes().len() > 3000);
        assert!(items().len() > 6000);
        for c in Craft::ALL {
            for rank in 1..=LAST_RANK {
                let id = test_item(c, rank).unwrap();
                assert!(item(id).is_some(), "{c:?} rank {rank} item {id}");
            }
        }
        assert_eq!(test_item(Craft::Smithing, 11), None);
        assert_eq!(test_item(Craft::Smithing, 0), None);
        // Arrowwood Lumber (recipe 2): one Arrowwood Log, a Wind Crystal.
        let r = recipe(2).unwrap();
        assert_eq!(r.name, "Arrowwood Lumber");
        assert_eq!(r.level(Craft::Woodworking), 2);
        assert_eq!(find(4098, &[688]).map(|r| r.id), Some(2));
        // An HQ crystal of the same element finds the same recipe.
        assert_eq!(find(4240, &[688]).map(|r| r.id), Some(2));
        assert_eq!(find(4096, &[688]), None);
        assert_eq!(item_name(4096), "Fire Crystal");
        assert!(!satchel_item(4096) && satchel_item(688));
    }

    #[test]
    fn ranks_cap_skills_and_the_last_rank_reaches_110() {
        assert_eq!(rank_cap(0), 100);
        assert_eq!(rank_cap(9), 1000);
        assert_eq!(rank_cap(LAST_RANK), MAX_SKILL);
        assert_eq!(rank_name(LAST_RANK), "Expert");
        assert_eq!(rank_name(15), "Legend");
        let r = Record::default();
        assert_eq!(r.cap(Craft::Cooking), 100);
        // A test opens two levels under the cap and grants the next rank.
        let mut r = Record::default().with(Craft::Smithing, 79, 0);
        assert!(r.test_ready(Craft::Smithing).is_none());
        assert!(r.test_blocker(Craft::Smithing).unwrap().contains("level 8"));
        r = r.with(Craft::Smithing, 80, 0);
        assert_eq!(r.test_ready(Craft::Smithing), test_item(Craft::Smithing, 1));
        assert_eq!(r.advance(Craft::Smithing), Ok(1));
        assert_eq!(r.cap(Craft::Smithing), 200);
        // Veteran 100.0 to Expert: the last test; Expert has none.
        let mut r = Record::default().with(Craft::Alchemy, 1000, 9);
        assert_eq!(r.advance(Craft::Alchemy), Ok(10));
        assert_eq!(r.cap(Craft::Alchemy), 1100);
        assert!(r.test_ready(Craft::Alchemy).is_none());
        assert!(r.advance(Craft::Alchemy).is_err());
        // A skill over its rank's cap is refused.
        let mut bad = Record::default();
        bad.skill[2] = 101;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn skill_ups_stop_at_the_rank_cap_and_at_110() {
        let r = recipe(2).unwrap().clone(); // Woodworking 2
        let mut rec = Record::default();
        let mut gained = 0;
        for _ in 0..5000 {
            for ch in rec.skill_up(&r, false, 1000, CraftLimit::Retail) {
                if let Change::Gain { amount, .. } = ch {
                    gained += u32::from(amount);
                }
            }
        }
        // Recipe 2 raises only a skill under its level.
        assert!((20..25).contains(&rec.skill(Craft::Woodworking)));
        assert_eq!(gained, u32::from(rec.skill(Craft::Woodworking)));
        // A harder one stops at Amateur's 10.0.
        let hard = recipes()
            .iter()
            .find(|r| r.level(Craft::Woodworking) == 14 && r.involved().count() == 1)
            .unwrap();
        for _ in 0..500 {
            rec.skill_up(hard, false, 100, CraftLimit::None);
        }
        assert_eq!(rec.skill(Craft::Woodworking), 100);
        assert!(rec.held_back(Craft::Woodworking));
        // At 110.0 (Expert) nothing rises, even at 10x.
        let top = recipes()
            .iter()
            .filter(|r| r.involved().count() == 1)
            .find(|r| r.level(Craft::Cooking) == 110)
            .unwrap()
            .clone();
        let mut rec = Record::default().with(Craft::Cooking, 1099, 10);
        let mut changes = Vec::new();
        for _ in 0..2000 {
            changes.extend(rec.skill_up(&top, false, 1000, CraftLimit::Retail));
        }
        assert_eq!(rec.skill(Craft::Cooking), MAX_SKILL);
        assert!(changes.contains(&Change::Level {
            craft: Craft::Cooking,
            level: 110
        }));
        assert_eq!(rec.skill_up(&top, false, 1000, CraftLimit::Retail), vec![]);
    }

    /// The engine's curve: nothing at or over the recipe's level; under it
    /// the chance and the amounts only grow with the distance, to 0.5.
    #[test]
    fn a_skill_rises_faster_the_farther_it_is_under_the_recipe() {
        assert_eq!(rise(0), None);
        assert_eq!(rise(-1), None);
        assert_eq!(rise(1), Some((65, 1, 2)));
        assert_eq!(rise(10), rise(1));
        assert_eq!(rise(50), Some((85, 1, 4)));
        assert_eq!(rise(60), Some((90, 1, 5)));
        assert_eq!(rise(80), Some((100, 1, 5)));
        assert_eq!(rise(150), Some((100, 4, 5)));
        assert_eq!(rise(999), rise(150));
        let mut last = (0, 0, 0);
        for under in 1..=200 {
            let (chance, least, most) = rise(under).unwrap();
            assert!(chance >= last.0 && least >= last.1 && most >= last.2);
            assert!(chance <= 100 && least <= most && most <= 5);
            last = (chance, least, most);
        }

        let r53 = recipes()
            .iter()
            .find(|r| r.level(Craft::Smithing) == 53 && r.involved().count() == 1)
            .unwrap();
        let trials = 20_000;
        // The share of syntheses that raise Smithing from `skill`, and the
        // least and the most they do.
        let sample = |skill: u16, percent: u16, broke: bool| {
            let mut rec = Record::default();
            let (mut ups, mut least, mut most) = (0, 9, 0);
            for _ in 0..trials {
                rec = rec.with(Craft::Smithing, skill, 9);
                for change in rec.skill_up(r53, broke, percent, CraftLimit::None) {
                    if let Change::Gain { amount, .. } = change {
                        ups += 1;
                        least = least.min(amount);
                        most = most.max(amount);
                    }
                }
            }
            (f64::from(ups) / f64::from(trials), least, most)
        };
        let near = |got: f64, want: f64| assert!((got - want).abs() < 0.02, "{got} {want}");
        // One level under, five, ten.
        let one = sample(520, 100, false);
        near(one.0, 0.65);
        assert_eq!((one.1, one.2), (1, 2));
        let five = sample(480, 100, false);
        near(five.0, 0.85);
        assert_eq!((five.1, five.2), (1, 4));
        let ten = sample(430, 100, false);
        assert_eq!(ten, (1., 1, 5));
        // The Settings rate scales the chance, up to certain; a break
        // halves it.
        near(sample(480, 50, false).0, 0.425);
        assert_eq!(sample(480, 200, false).0, 1.);
        near(sample(480, 100, true).0, 0.425);
        // At the recipe's level and over it: never, at any rate.
        for skill in [530, 531, 600, 900] {
            assert_eq!(sample(skill, 1000, false).0, 0.);
        }
        // Just under: it may pass the level by what is left of the roll.
        near(sample(529, 100, false).0, 0.65);
        // Too hard: more than 15 levels under the recipe.
        let hard = recipes()
            .iter()
            .find(|r| r.level(Craft::Cooking) == 30)
            .unwrap();
        assert_eq!(Record::default().blocker(hard), Some(Cancel::SkillTooLow));
        let ok = Record::default().with(Craft::Cooking, 150, 2);
        assert_eq!(ok.blocker(hard), None);
    }

    #[test]
    fn the_combined_limit_lowers_the_highest_other_craft() {
        let top = recipes()
            .iter()
            .filter(|r| r.involved().count() == 1)
            .find(|r| r.level(Craft::Cooking) == 110)
            .unwrap()
            .clone();
        // Smithing 110.0 holds all 40.0 points: a Cooking rise past 70
        // lowers Smithing by the same amount.
        let mut rec =
            Record::default()
                .with(Craft::Smithing, 1100, 10)
                .with(Craft::Cooking, 700, 7);
        let mut changes = Vec::new();
        while changes.is_empty() {
            changes = rec.skill_up(&top, false, 1000, CraftLimit::Retail);
        }
        let Change::Gain { amount, .. } = changes[0] else {
            panic!("{changes:?}")
        };
        assert!(changes.contains(&Change::Drop {
            craft: Craft::Smithing,
            amount,
            total: 1100 - u16::from(amount)
        }));
        assert_eq!(rec.specialization(), SPECIALIZATION_POINTS);
        // At the limit a craft rises only by lowering another.
        let mut solo = Record::default().with(Craft::Cooking, 1099, 10);
        solo = solo.with(Craft::Smithing, 701, 7);
        let before = solo.specialization();
        assert_eq!(before, 400);
        for _ in 0..200 {
            solo.skill_up(&top, false, 1000, CraftLimit::Retail);
        }
        assert_eq!(solo.specialization(), 400);
        assert!(solo.skill(Craft::Smithing) <= 701);
        // With no other craft above 70.0, nothing rises.
        // Cooking 109.9 with Smithing 70.0: 39.9 points, the last tenth
        // fits and nothing is lowered.
        let mut one =
            Record::default()
                .with(Craft::Cooking, 1099, 10)
                .with(Craft::Smithing, 700, 7);
        assert_eq!(one.specialization(), 399);
        for _ in 0..200 {
            one.skill_up(&top, false, 1000, CraftLimit::Retail);
        }
        assert_eq!(one.skill(Craft::Cooking), 1100);
        assert_eq!(one.skill(Craft::Smithing), 700);
        // Renouncing: Artisan or above, not the highest.
        let mut r = Record::default()
            .with(Craft::Smithing, 1100, 10)
            .with(Craft::Cooking, 750, 7);
        let retail = CraftLimit::Retail;
        assert!(!r.renounceable(Craft::Smithing, retail));
        assert!(r.renounceable(Craft::Cooking, retail));
        // re877: with no limit nothing is renounced.
        assert!(!r.renounceable(Craft::Cooking, CraftLimit::None));
        assert!(r.renounce(Craft::Cooking, CraftLimit::None).is_err());
        r.renounce(Craft::Cooking, retail).unwrap();
        assert_eq!((r.skill(Craft::Cooking), r.rank(Craft::Cooking)), (700, 6));
        assert!(r.renounce(Craft::Fishing, retail).is_err());
    }

    /// re877: with no combined limit all eight synthesis crafts rise to
    /// 110.0 together and none is lowered.
    #[test]
    fn with_no_limit_all_eight_crafts_reach_110() {
        let mut rec = Record::default();
        for c in Craft::SYNTHESIS {
            rec = rec.with(c, 1000, 10);
        }
        // A recipe of each craft at level 100 or more, single craft.
        let tops: Vec<Recipe> = Craft::SYNTHESIS
            .iter()
            .map(|c| {
                recipes()
                    .iter()
                    .filter(|r| r.main_craft() == *c && r.involved().count() == 1)
                    .max_by_key(|r| r.level(*c))
                    .unwrap()
                    .clone()
            })
            .collect();
        for _ in 0..20_000 {
            for r in &tops {
                for change in rec.skill_up(r, false, 1000, CraftLimit::None) {
                    assert!(!matches!(change, Change::Drop { .. }), "{change:?}");
                }
            }
            if Craft::SYNTHESIS.iter().all(|c| rec.skill(*c) == MAX_SKILL) {
                break;
            }
        }
        for c in Craft::SYNTHESIS {
            assert_eq!(rec.skill(c), MAX_SKILL, "{c:?}");
            assert!(!rec.renounceable(c, CraftLimit::None));
        }
        assert_eq!(rec.specialization(), 8 * (MAX_SKILL - COMMON_CAP));
        assert!(rec.validate().is_ok());
        assert_eq!(Record::decode(&rec.encode()).unwrap().0, rec);
        // Per-craft rank caps still apply: Veteran stops at 100.0.
        let mut capped = Record::default().with(Craft::Cooking, 995, 9);
        for _ in 0..2000 {
            capped.skill_up(&tops[7], false, 1000, CraftLimit::None);
        }
        assert_eq!(capped.skill(Craft::Cooking), 1000);
        // The retail limit on the same record lowers another craft.
        let mut retail =
            Record::default()
                .with(Craft::Smithing, 1100, 10)
                .with(Craft::Cooking, 1000, 10);
        let mut dropped = false;
        for _ in 0..2000 {
            dropped |= retail
                .skill_up(&tops[7], false, 1000, CraftLimit::Retail)
                .iter()
                .any(|c| matches!(c, Change::Drop { .. }));
        }
        assert!(dropped);
        assert!(retail.skill(Craft::Smithing) < MAX_SKILL);
        assert_eq!(CraftLimit::default(), CraftLimit::None);
        for l in CraftLimit::ALL {
            assert_eq!(CraftLimit::from_id(l.id()), Some(l));
        }
    }

    #[test]
    fn outcomes_break_and_rise_to_hq_by_the_level_gap() {
        let r = recipe(2).unwrap().clone();
        let count = |rec: Record| {
            let mut rec = rec;
            let mut o = [0u32; 5];
            for _ in 0..20000 {
                match rec.outcome(&r) {
                    Outcome::Break(_) => o[0] += 1,
                    Outcome::Normal => o[1] += 1,
                    Outcome::High(t) => o[1 + usize::from(t)] += 1,
                }
            }
            o
        };
        // At the recipe's level: 5 % breaks, HQ 1/64.
        let at = count(Record::default().with(Craft::Woodworking, 20, 0));
        assert!((900..1100).contains(&at[0]), "{at:?}");
        assert!(at[2] > 150 && at[2] < 500 && at[3] == 0, "{at:?}");
        // 60 levels over: HQ tier 4 (1/2), upgrades to HQ2/HQ3.
        let far = count(Record::default().with(Craft::Woodworking, 700, 7));
        assert!(far[2] > far[3] && far[3] > far[4] && far[4] > 0, "{far:?}");
        // Five levels under: 80 - 10 * 2 = 60 % success, never HQ.
        let hard = recipes()
            .iter()
            .find(|r| r.level(Craft::Cooking) == 10 && r.involved().count() == 1)
            .unwrap()
            .clone();
        let mut rec = Record::default().with(Craft::Cooking, 50, 0);
        let mut broke = 0;
        for _ in 0..10000 {
            match rec.outcome(&hard) {
                Outcome::Break(c) => {
                    assert_eq!(c, Craft::Cooking);
                    broke += 1
                }
                Outcome::High(_) => panic!("HQ under the recipe"),
                Outcome::Normal => {}
            }
        }
        assert!((3700..4300).contains(&broke), "{broke}");
        // Loss: half the ingredients, none of a 0-rate item.
        let mut rec = Record::default();
        let lost = (0..10000).filter(|_| rec.loses(688)).count();
        assert!((4700..5300).contains(&lost), "{lost}");
        assert!(!(0..100).any(|_| rec.loses(489)));
    }

    #[test]
    fn records_round_trip_and_refuse_bad_bytes() {
        let mut r = Record::default()
            .with(Craft::Smithing, 1100, 10)
            .with(Craft::Fishing, 55, 0);
        assert!(r.satchel.add(688, 12));
        assert!(r.satchel.add(689, 3));
        assert!(!r.satchel.add(4096, 1), "catalog items stay in the bag");
        assert!(r.satchel.remove(689, 3));
        assert!(r.satchel.add(691, SATCHEL_STACK));
        assert!(!r.satchel.add(691, 1));
        let _ = r.random();
        let b = r.encode();
        let (back, used) = Record::decode(&b).unwrap();
        assert_eq!((back, used), (r, b.len()));
        let mut bad = b.clone();
        bad[0] = 2;
        assert!(Record::decode(&bad).is_err());
        let mut bad = b.clone();
        bad[1 + 2 * 2] = 0xff; // Smithing past its cap
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&b[..b.len() - 1]).is_err());
        assert!(Record::default().is_default());
    }

    #[test]
    fn supplies_sell_bought_materials_and_not_crafted_ones() {
        // Arrowwood Log: an Auction House material no recipe makes.
        let log = item(688).unwrap();
        assert!(!log.made);
        assert_eq!(log.buy_price(), Some((log.sell * 4).max(10)));
        // Arrowwood Lumber is crafted: only a guild sells it.
        let lumber = item(705).unwrap();
        assert!(lumber.made);
        assert_eq!(lumber.buy_price().is_some(), lumber.guild);
        // HQ crystals are never sold.
        assert_eq!(item(4238).unwrap().buy_price(), None);
    }

    /// Every synthesis craft can reach 110 from what the supplies sell and
    /// the recipes make (no recipe gap over 15 levels on the way, and one of
    /// level 110: a craft rises only under its recipe's level).
    #[test]
    fn every_synthesis_craft_reaches_110_from_supplies() {
        let mut have: std::collections::HashSet<u16> = items()
            .iter()
            .filter(|i| i.buy_price().is_some())
            .map(|i| i.id)
            .collect();
        let mut feasible = std::collections::HashSet::new();
        loop {
            let mut changed = false;
            for r in recipes() {
                if feasible.contains(&r.id) {
                    continue;
                }
                if have.contains(&r.crystal) && r.materials().iter().all(|(i, _)| have.contains(i))
                {
                    feasible.insert(r.id);
                    for (res, _) in r.results {
                        if res != 0 {
                            have.insert(res);
                        }
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for c in Craft::SYNTHESIS {
            let mut levels: Vec<u8> = recipes()
                .iter()
                .filter(|r| feasible.contains(&r.id) && r.main_craft() == c && r.level(c) <= 110)
                .map(|r| r.level(c))
                .collect();
            levels.sort_unstable();
            levels.dedup();
            assert!(levels[0] <= 5, "{c:?} starts at {}", levels[0]);
            assert_eq!(levels.last(), Some(&110), "{c:?} tops at {levels:?}");
            assert!(
                levels.windows(2).all(|w| w[1] - w[0] <= 15),
                "{c:?} {levels:?}"
            );
        }
    }

    /// Every craft has a guild master, each a person of his zone.
    #[test]
    fn guild_masters_stand_where_the_table_says() {
        assert_eq!(guild_masters().len(), 10);
        for c in Craft::ALL {
            assert!(guild_masters().iter().any(|m| m.craft == c), "{c:?}");
        }
        for m in guild_masters() {
            assert!(
                crate::lsb_npcs::area_npcs(m.zone).any(|r| r.name == m.name),
                "{m:?}"
            );
            assert!(!m.place().contains("Area "), "{}", m.place());
        }
        let r = Record::default().with(Craft::Smithing, 100, 0);
        assert!(r.held_back(Craft::Smithing));
        let advice = r.test_advice(Craft::Smithing).unwrap();
        assert!(
            advice.starts_with(&format!("Take a {} to", item_name(16530)))
                && advice.contains("Mevreauche, Northern San d'Oria (E-6)")
                && advice.contains("Ghemp, Metalworks"),
            "{advice}"
        );
        assert!(!Record::default()
            .with(Craft::Smithing, 1100, 10)
            .held_back(Craft::Smithing));
    }

    /// re919: the desynthesis, key-item recipe and guild key-item tables
    /// parse, every item they name is known, the catalog flags match the
    /// engine catalog and no recipe key repeats across the tables.
    #[test]
    fn extra_tables_parse_and_share_the_key_space() {
        assert!(desynth_recipes().len() > 500, "{}", desynth_recipes().len());
        assert!(key_recipes().len() > 400, "{}", key_recipes().len());
        let mut keys = std::collections::HashSet::new();
        for r in all_recipes() {
            assert!(
                keys.insert((element(r.crystal).unwrap(), r.ingredients)),
                "{} repeats a key",
                r.id
            );
            for id in std::iter::once(r.crystal)
                .chain(r.ingredients.iter().copied())
                .chain(r.results.iter().map(|x| x.0))
                .filter(|i| *i != 0)
            {
                assert!(item(id).is_some(), "recipe {} item {id}", r.id);
            }
            assert_eq!(recipe(r.id), Some(r));
            assert_eq!(find(r.crystal, &r.ingredients), Some(r));
        }
        // The Synergy recipes: within the crafts' reach, one craft at least.
        assert!(synergy_recipes().len() > 600, "{}", synergy_recipes().len());
        for r in synergy_recipes() {
            assert!(r.id > 200_000 && (1..=110).contains(&r.level(r.main_craft())));
            assert!(r.results.iter().all(|(i, n)| *i != 0 && *n > 0), "{}", r.id);
        }
        // Lauan Shield (desynth): an Earth Crystal takes the shield apart
        // into Lauan Lumber (1, HQ 2).
        let d = recipe(16).unwrap();
        assert!(d.desynth && d.key_item == 0);
        assert_eq!((d.crystal, d.ingredients[0]), (4100, 12289));
        assert_eq!(d.results[0], (706, 1));
        assert_eq!(d.results[1], (706, 2));
        // Arrowwood Lumber from three logs needs Lumberjack (1986).
        let k = recipe(3).unwrap();
        assert_eq!((k.desynth, k.key_item), (false, 1986));
        assert_eq!(key_item_name(1986), "Lumberjack");
        // The items re919 adds are not re876's and keep the catalog rule;
        // a piece of kept gear may also be a satchel material (the conquest
        // gear: an older build's satchel copy stays a satchel item).
        for i in items() {
            let kept =
                crate::inventory::Item::decode(u32::from(i.id)).is_ok_and(|x| x.kept_beside());
            if !i.legacy && !kept {
                assert!(
                    i.catalog == crate::inventory::Item::decode(u32::from(i.id)).is_ok(),
                    "{} {}",
                    i.id,
                    i.name
                );
            }
        }
        assert!(legacy_satchel_item(688) && !legacy_satchel_item(1606));
        assert!(satchel_item(1606));
        // Guild key items: 45 offers, the three unsold recipe keys.
        assert_eq!(guild_key_items().iter().filter(|k| k.sold()).count(), 45);
        let unsold: Vec<u16> = guild_key_items()
            .iter()
            .filter(|k| !k.sold())
            .map(|k| k.id)
            .collect();
        assert_eq!(unsold, [1982, 2038, 2046]);
        for r in key_recipes() {
            assert!(guild_key_ids().contains(&r.key_item), "{}", r.id);
        }
    }

    /// re919: desynthesis breaks at 60 % at or over the recipe's level,
    /// more under it, and its results split 40/30/20/10 % NQ/HQ1/HQ2/HQ3.
    #[test]
    fn desynthesis_follows_its_own_break_and_quality_rates() {
        let r = recipe(16).unwrap().clone(); // Woodworking 7
        let count = |rec: Record| {
            let mut rec = rec;
            let mut o = [0u32; 5];
            for _ in 0..40000 {
                match rec.desynth_outcome(&r) {
                    Outcome::Break(_) => o[0] += 1,
                    Outcome::Normal => o[1] += 1,
                    Outcome::High(t) => o[1 + usize::from(t)] += 1,
                }
            }
            o
        };
        let at = count(Record::default().with(Craft::Woodworking, 700, 7));
        assert!((23000..25000).contains(&at[0]), "{at:?}");
        let ok = f64::from(40000 - at[0]);
        for (k, want) in [(1, 0.4), (2, 0.3), (3, 0.2), (4, 0.1)] {
            let got = f64::from(at[k]) / ok;
            assert!((got - want).abs() < 0.03, "{k} {got} {at:?}");
        }
        // Five levels under (level 2): 40 - 5 * 4 = 20 % success.
        let under = count(Record::default().with(Craft::Woodworking, 20, 0));
        assert!((31000..33000).contains(&under[0]), "{under:?}");
        // Ten under: never.
        let r10 = desynth_recipes()
            .iter()
            .find(|x| x.involved().count() == 1 && x.level(Craft::Woodworking) == 10)
            .unwrap()
            .clone();
        let mut rec = Record::default();
        assert!((0..2000).all(|_| matches!(rec.desynth_outcome(&r10), Outcome::Break(_))));
        // Skill-ups: as a synthesis two levels under, broken or not.
        let rate = |broke: bool| {
            let mut ups = 0;
            let mut rec = Record::default();
            for _ in 0..40000 {
                rec = rec.with(Craft::Woodworking, 50, 0);
                if !rec.skill_up(&r, broke, 100, CraftLimit::None).is_empty() {
                    ups += 1;
                }
            }
            f64::from(ups) / 40000.0
        };
        assert!((rate(false) - 0.7).abs() < 0.02);
        assert!((rate(true) - 0.7).abs() < 0.02);
    }

    /// re919: the extras round-trip, hold key items and only the added
    /// items; re876's satchel refuses them, so older builds never meet one.
    #[test]
    fn extras_round_trip_and_keep_the_legacy_satchel_legacy() {
        let mut r = Record::default().with(Craft::Woodworking, 200, 2);
        assert!(r.legacy_is_default() || r.skill(Craft::Woodworking) > 0);
        assert!(r.extra.grant_key(1986));
        assert!(!r.extra.grant_key(1986));
        assert!(!r.extra.grant_key(1));
        assert!(r.extra.has_key(1986) && !r.extra.has_key(1984));
        assert_eq!(r.extra.keys(), [1986]);
        assert!(r.satchel_for_mut(1606).add(1606, 5));
        assert!(r.satchel_for_mut(688).add(688, 2));
        assert_eq!(r.satchel.count(1606), 0);
        assert_eq!(r.extra.satchel.count(1606), 5);
        assert_eq!(r.satchel_held(), [(688, 2), (1606, 5)]);
        assert!(r.validate().is_ok());
        // The .crafts bytes carry none of it.
        let (back, _) = Record::decode(&r.encode()).unwrap();
        assert!(back.extra.is_default());
        let b = r.extra.encode();
        let (e, used) = Extras::decode(&b).unwrap();
        assert_eq!((e, used), (r.extra, b.len()));
        let mut bad = b.clone();
        bad[0] = 2;
        assert!(Extras::decode(&bad).is_err());
        assert!(Extras::decode(&b[..b.len() - 1]).is_err());
        // A legacy item in the extras, or an added one in re876's
        // satchel, is refused.
        let mut wrong = r;
        assert!(wrong.extra.satchel.add(689, 1));
        assert!(wrong.validate().is_err());
        let mut wrong = r;
        assert!(wrong.satchel.add(1606, 1));
        assert!(wrong.validate().is_err());
        // Extras only: re876's part stays default.
        let mut only = Record::default();
        only.extra.grant_key(2040);
        assert!(only.legacy_is_default() && !only.is_default());
    }
}
