//! Temporary items: the separate bag of items that belong to one piece of
//! content (an Assault mission, a Nyzul Isle Investigation) and go when it
//! ends or the character leaves its area.
//!
//! The data is LandSandBoat's (`content/lsb/temporary-items.tsv`,
//! GPL-3.0-or-later data), with a BG-Wiki fact named in the table's header;
//! its item, Vending Box and Armoury Crate scripts were read as a behaviour
//! reference, no code copied. The rules:
//!
//! - **The bag** ([`Bag`]) holds at most one of each item (LandSandBoat's
//!   "You already have that temporary item."), apart from the ordinary bag:
//!   it is never saved, never carried into another area (the authority of
//!   the next area starts with an empty bag) and is emptied as the content
//!   it belongs to ends, and on a restore.
//! - **Use.** An item whose effect the engine carries restores HP and MP at
//!   once (Dusty Potion 300 HP, Dusty Ether 150 MP, Dusty Elixir a quarter
//!   of both, refused while both are full); a use that would do nothing is
//!   refused and the item kept. A tool ([`Use::Tool`]) is worked at a point,
//!   not used.
//! - **Nyzul Isle's Vending Box** (owned event 202) sells one item at a time
//!   for tokens ([`vending_option`]), or every item not held while the
//!   tokens last (the "all" answer); the menu's eighth-bit mask names the
//!   items held ([`vending_mask`]).
//! - **Armoury Crates.** A Nyzul floor monster that is neither notorious
//!   nor a boss leaves one of four crates at [`Rules::crate_chance`] in 100;
//!   examining it draws its items once ([`draw_crate`]: one, a second at 60
//!   in 100, a third at 20 in 100 of those, each a distinct item with 1 to
//!   its most), then plays owned event 2; the answer takes one of the named
//!   item into the bag. The crate goes when it is empty or the floor ends.
//!
//! **ENGINE-AUTHORED** (documented in `docs/STATUS.md`): the effects the
//! engine does not carry (the attribute and attack drinks, Regen, Refresh,
//! Reraise, TP, the boosts, the Vicar's Drink's cures, the fireflies' way
//! out) are refused and the item kept; the vending preferences (the
//! "preferred" answer) are not kept, so that answer buys nothing; the
//! crates' draws come from the engine's own deterministic draws.
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/temporary-items.tsv");

/// The most items the bag holds (the client's temporary bag).
pub const CAPACITY: usize = 80;

/// What using an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Restores this much HP.
    Hp(u16),
    /// Restores this much MP.
    Mp(u16),
    /// Restores these percents of maximum HP and MP; refused while both are
    /// full.
    Share(u8, u8),
    /// Gives this much TP.
    Tp(u16),
    /// Removes what the medicine of this item number does.
    Medicine(u16),
    /// Removes this one (an Antidote).
    Cure(crate::meals::Cure),
    /// Removes up to this many harmful effects a medicine can remove.
    Cures(u8),
    /// A tool worked at a point (a temporary Pickaxe).
    Tool,
    /// Held and shown; its effect is not carried.
    None,
}

/// One temporary item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u16,
    pub name: &'static str,
    pub use_: Use,
}

/// One Vending Box row: the menu's key (LandSandBoat's `itemsTable` key),
/// the item, its cost in tokens and its bit in the held mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ware {
    pub key: u16,
    pub item: u16,
    pub cost: u32,
    pub bit: u32,
}

/// The Nyzul rules of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The item every investigator is given on arrival.
    pub start: u16,
    pub vending_event: u16,
    /// The "all items not held" and "preferred items" answers.
    pub vending_all: i32,
    pub vending_preferred: i32,
    /// The three grades' costs (the menu's parameters 5-7).
    pub grades: [u32; 3],
    pub crate_event: u16,
    /// Percent: a crate left, a second item, a third (of those with two).
    pub crate_chance: u8,
    pub crate_second: u8,
    pub crate_third: u8,
}

/// The whole table.
#[derive(Debug)]
pub struct Tables {
    pub items: Vec<Item>,
    pub wares: Vec<Ware>,
    /// (item, the most of it a crate holds).
    pub crate_items: Vec<(u16, u8)>,
    pub rules: Rules,
    /// The Vending Box (owned id) and its place (server frame).
    pub vending: (u32, [f32; 3]),
    /// The Armoury Crates (owned ids).
    pub crates: Vec<u32>,
}

/// An owned entity id of `zone` (hex).
fn owned(s: &str, zone: u16, line: &str) -> Result<u32, String> {
    let id = u32::from_str_radix(s, 16).map_err(|_| format!("temporary item id: {line}"))?;
    if id >> 24 != 1 || (id >> 12) & 0xfff != u32::from(zone) || id & 0xfff == 0 {
        return Err(format!("temporary item entity of another zone: {line}"));
    }
    Ok(id)
}

pub fn parse(text: &'static str) -> Result<Tables, String> {
    let mut items: Vec<Item> = Vec::new();
    let mut wares: Vec<Ware> = Vec::new();
    let mut crate_items: Vec<(u16, u8)> = Vec::new();
    let mut start = None;
    let mut vending_rule = None;
    let mut crate_rule = None;
    let mut vending = None;
    let mut crates = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("temporary item number: {line}"))
        };
        let wide = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("temporary item: {line}"));
        let small = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("temporary item: {line}"));
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("temporary item place: {line}"))
        };
        match f[..] {
            ["item", id, name, "cure", what, "0"] => {
                let id = wide(id)?;
                if id == 0 || items.iter().any(|i| i.id == id) {
                    return Err(format!("temporary item row: {line}"));
                }
                let use_ = Use::Cure(crate::meals::cure(what).ok_or(line)?);
                items.push(Item { id, name, use_ });
            }
            ["item", id, name, use_, a, b] => {
                let id = wide(id)?;
                let use_ = match (use_, n(a)?, n(b)?) {
                    ("hp", a, 0) if a > 0 => Use::Hp(u16::try_from(a).map_err(|_| line)?),
                    ("mp", a, 0) if a > 0 => Use::Mp(u16::try_from(a).map_err(|_| line)?),
                    ("share", a @ 0..=100, b @ 0..=100) if a + b > 0 => {
                        Use::Share(a as u8, b as u8)
                    }
                    ("tp", a @ 1..=3000, 0) => Use::Tp(a as u16),
                    ("cures", a @ 1..=100, 0) => Use::Cures(a as u8),
                    ("medicine", a, 0) => {
                        let item = u16::try_from(a).map_err(|_| line)?;
                        crate::meals::medicine(item)
                            .filter(|m| !m.cures.is_empty())
                            .ok_or(line)?;
                        Use::Medicine(item)
                    }
                    ("tool", 0, 0) => Use::Tool,
                    ("-", 0, 0) => Use::None,
                    _ => return Err(format!("temporary item use: {line}")),
                };
                if id == 0 || name.is_empty() || items.iter().any(|i| i.id == id) {
                    return Err(format!("temporary item row: {line}"));
                }
                items.push(Item { id, name, use_ });
            }
            ["vend", key, item, cost, bit] => {
                let ware = Ware {
                    key: wide(key)?,
                    item: wide(item)?,
                    cost: n(cost)?,
                    bit: n(bit)?,
                };
                if !ware.bit.is_power_of_two()
                    || ware.bit == 1
                    || ware.cost == 0
                    || wares
                        .iter()
                        .any(|w| w.key == ware.key || w.bit == ware.bit || w.item == ware.item)
                {
                    return Err(format!("temporary item ware: {line}"));
                }
                wares.push(ware);
            }
            ["crate", item, most] => {
                let row = (wide(item)?, small(most)?);
                if row.1 == 0 || crate_items.iter().any(|c| c.0 == row.0) {
                    return Err(format!("temporary item crate: {line}"));
                }
                crate_items.push(row);
            }
            ["rule", "start", item] => start = Some(wide(item)?),
            ["rule", "vending", event, all, preferred, low, mid, high] => {
                vending_rule = Some((
                    wide(event)?,
                    n(all)? as i32,
                    n(preferred)? as i32,
                    [n(low)?, n(mid)?, n(high)?],
                ));
            }
            ["rule", "crate", event, chance, second, third] => {
                crate_rule = Some((wide(event)?, small(chance)?, small(second)?, small(third)?));
            }
            ["npc", "vending", zone, id, "Vending Box", x, y, z] => {
                let zone = wide(zone)?;
                vending = Some((owned(id, zone, line)?, [float(x)?, float(y)?, float(z)?]));
            }
            ["npc", "crate", zone, id, "Armoury Crate"] => {
                crates.push(owned(id, wide(zone)?, line)?);
            }
            _ => return Err(format!("temporary item row: {line}")),
        }
    }
    let (Some(start), Some(v), Some(c), Some(vending)) = (start, vending_rule, crate_rule, vending)
    else {
        return Err("temporary item table shape".into());
    };
    let known = |id: u16| items.iter().any(|i| i.id == id);
    if !known(start)
        || wares
            .iter()
            .any(|w| !known(w.item) || !v.3.contains(&w.cost))
        || crate_items.iter().any(|c| !known(c.0))
        || crates.is_empty()
        || c.1 > 100
        || c.2 > 100
        || c.3 > 100
    {
        return Err("temporary item table references".into());
    }
    Ok(Tables {
        items,
        wares,
        crate_items,
        rules: Rules {
            start,
            vending_event: v.0,
            vending_all: v.1,
            vending_preferred: v.2,
            grades: v.3,
            crate_event: c.0,
            crate_chance: c.1,
            crate_second: c.2,
            crate_third: c.3,
        },
        vending,
        crates,
    })
}

/// The parsed table.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("content/lsb/temporary-items.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Whether `id` is Nyzul Isle's Vending Box or one of its Armoury Crates.
pub fn marker(zone: u16, id: u32) -> bool {
    let t = tables();
    zone == crate::landscapes::NYZUL_ISLE && (id == t.vending.0 || t.crates.contains(&id))
}

/// Temporary item `id`.
pub fn item(id: u16) -> Option<&'static Item> {
    tables().items.iter().find(|i| i.id == id)
}

/// The name shown for temporary item `id`.
pub fn name(id: u16) -> &'static str {
    item(id).map_or("temporary item", |i| i.name)
}

/// The bag of temporary items: at most one of each, in the order received.
/// Session state only, never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bag {
    held: Vec<u16>,
}

impl Bag {
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
    pub fn has(&self, id: u16) -> bool {
        self.held.contains(&id)
    }
    /// The items held, in the order received.
    pub fn held(&self) -> &[u16] {
        &self.held
    }
    /// Receive `id`: `false` when it is held already, unknown, or the bag
    /// is full.
    pub fn give(&mut self, id: u16) -> bool {
        if self.has(id) || item(id).is_none() || self.held.len() >= CAPACITY {
            return false;
        }
        self.held.push(id);
        true
    }
    /// Spend `id`: `false` when it is not held.
    pub fn take(&mut self, id: u16) -> bool {
        let Some(at) = self.held.iter().position(|h| *h == id) else {
            return false;
        };
        self.held.remove(at);
        true
    }
    /// Everything goes (the content ended).
    pub fn clear(&mut self) {
        self.held.clear();
    }
    /// The Vending Box's held mask: bit 0 always (the investigator's
    /// starting item), and each ware's bit whose item is held.
    pub fn vending_mask(&self) -> u32 {
        tables()
            .wares
            .iter()
            .filter(|w| self.has(w.item))
            .fold(1, |m, w| m | w.bit)
    }
}

/// The Vending Box's held mask for `bag` (see [`Bag::vending_mask`]).
pub fn vending_mask(bag: &Bag) -> u32 {
    bag.vending_mask()
}

/// The ware a Vending Box single-item answer names (LandSandBoat's
/// mapping: 4354-4365 the lowest grade's keys less 4096, 4366-4377 the
/// middle grade's less 8180, 4378 the highest's less 12263).
pub fn vending_option(option: i32) -> Option<&'static Ware> {
    let key = match option {
        4354..=4365 => option + 4096,
        4366..=4377 => option + 8180,
        4378 => option + 12263,
        _ => return None,
    };
    tables().wares.iter().find(|w| i32::from(w.key) == key)
}

/// One Vending Box answer applied to `bag` with `tokens`: the items bought,
/// in order, and the tokens left. A single item already held, or one the
/// tokens do not reach, buys nothing; the "all" answer buys every ware
/// whose item is not held while the tokens last (table order); the
/// "preferred" answer buys nothing (no preferences are kept).
pub fn vend(bag: &mut Bag, tokens: u32, option: i32) -> (Vec<u16>, u32) {
    let rules = tables().rules;
    let mut left = tokens;
    let mut bought = Vec::new();
    let mut buy = |bag: &mut Bag, w: &Ware, left: &mut u32| {
        if !bag.has(w.item) && *left >= w.cost && bag.give(w.item) {
            *left -= w.cost;
            bought.push(w.item);
        }
    };
    if option == rules.vending_all {
        for w in &tables().wares {
            buy(bag, w, &mut left);
        }
    } else if let Some(w) = vending_option(option) {
        buy(bag, w, &mut left);
    }
    (bought, left)
}

/// Whether `zone`'s event `event` is the Vending Box's menu (its update
/// options are purchases the viewer reports after the event).
pub fn vending_menu(zone: u16, event: u16) -> bool {
    zone == crate::landscapes::NYZUL_ISLE && event == tables().rules.vending_event
}

/// Whether a Vending Box update option is a purchase answer.
pub fn vending_purchase(option: i32) -> bool {
    let r = tables().rules;
    option == r.vending_all || option == r.vending_preferred || vending_option(option).is_some()
}

/// The temporary item a `/temp` command's text names: a held item whose
/// name starts with it (case and the apostrophe ignored), or the `n`th held
/// (1-based).
pub fn named(bag: &Bag, text: &str) -> Option<u16> {
    let text = text.trim();
    if let Ok(n) = text.parse::<usize>() {
        return bag.held().get(n.checked_sub(1)?).copied();
    }
    let fold = |s: &str| {
        s.chars()
            .filter(|c| *c != '\'')
            .collect::<String>()
            .to_lowercase()
    };
    let want = fold(text);
    if want.is_empty() {
        return None;
    }
    bag.held()
        .iter()
        .copied()
        .find(|id| fold(name(*id)).starts_with(&want))
}

/// The Vending Box menu's eight parameters for these tokens and held
/// mask (LandSandBoat's `startEvent(202, 0, tokens, held, preferred, low,
/// mid, high, 0)`; no preferences are kept).
pub fn vending_params(tokens: u32, mask: u32) -> [i32; 8] {
    let g = tables().rules.grades;
    [
        0,
        i32::try_from(tokens).unwrap_or(i32::MAX),
        mask as i32,
        0,
        g[0] as i32,
        g[1] as i32,
        g[2] as i32,
        0,
    ]
}

/// The menu's reply to an update `option` from the parameters it showed
/// (the tokens and held mask in `params[1]` and `params[2]`): the tokens
/// and the mask after the purchase, as the host applies it ([`vend`]).
/// The viewer serves it during the event; the host reads the answers
/// after it.
pub fn vending_reply(params: [i32; 8], option: i32) -> [i32; 8] {
    let tokens = u32::try_from(params[1]).unwrap_or(0);
    let mask = params[2] as u32;
    // The bag the mask names (the starting item's bit is not a ware).
    let mut bag = Bag::default();
    for w in &tables().wares {
        if mask & w.bit != 0 {
            bag.give(w.item);
        }
    }
    let (_, left) = vend(&mut bag, tokens, option);
    vending_params(left, bag.vending_mask())
}

/// One Armoury Crate's drawn contents: up to three distinct (item, count).
pub type Crate = Vec<(u16, u8)>;

/// A splitmix step: the engine's draws.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Whether a fallen floor monster leaves a crate (draw `seed`).
pub fn crate_left(seed: u64) -> bool {
    mix(seed ^ 0x0063_7261_7465) % 100 < u64::from(tables().rules.crate_chance)
}

/// An Armoury Crate's contents from `seed`: one item, a second at the
/// second chance, a third at the third chance of those; distinct items,
/// each 1 to its most.
pub fn draw_crate(seed: u64) -> Crate {
    let t = tables();
    let mut pool: Vec<(u16, u8)> = t.crate_items.clone();
    let mut draw = {
        let mut s = seed;
        move || {
            s = mix(s);
            s
        }
    };
    let second = draw() % 100 < u64::from(t.rules.crate_second);
    let third = second && draw() % 100 < u64::from(t.rules.crate_third);
    let count = 1 + usize::from(second) + usize::from(third);
    let mut out = Vec::new();
    for _ in 0..count {
        if pool.is_empty() {
            break;
        }
        let (item, most) = pool.remove((draw() % pool.len() as u64) as usize);
        out.push((item, 1 + (draw() % u64::from(most)) as u8));
    }
    out
}

/// The crate event's parameters (`id + count * 65536` for each item).
pub fn crate_params(contents: &Crate) -> [i32; 8] {
    let mut p = [0; 8];
    for (slot, (item, count)) in p.iter_mut().zip(contents) {
        *slot = i32::from(*item) + i32::from(*count) * 65536;
    }
    p
}

/// One Armoury Crate left on the floor: its owned id, where it stands
/// (engine frame), its draw and, once examined, what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: u32,
    pub at: glam::Vec3,
    seed: u64,
    pub contents: Option<Crate>,
}

/// The Armoury Crates standing on the floor under way (session only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crates {
    placed: Vec<Placed>,
}

impl Crates {
    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }
    pub fn is_crate(id: u32) -> bool {
        tables().crates.contains(&id)
    }
    /// A crate is left at `at` (one of the four not standing): its id.
    pub fn leave(&mut self, at: glam::Vec3, seed: u64) -> Option<u32> {
        let id = tables()
            .crates
            .iter()
            .copied()
            .find(|c| self.placed.iter().all(|p| p.id != *c))?;
        self.placed.push(Placed {
            id,
            at,
            seed,
            contents: None,
        });
        Some(id)
    }
    /// Crate `id` examined: its contents, drawn at the first look.
    pub fn open(&mut self, id: u32) -> Option<&Crate> {
        let p = self.placed.iter_mut().find(|p| p.id == id)?;
        if p.contents.is_none() {
            p.contents = Some(draw_crate(p.seed));
        }
        p.contents.as_ref()
    }
    /// One of the `slot`th (1-3) item of crate `id` taken: the item, when
    /// one is left. The crate goes when it holds nothing more (`true` in
    /// the second place).
    pub fn take(&mut self, id: u32, slot: usize) -> Option<(u16, bool)> {
        let at = self.placed.iter().position(|p| p.id == id)?;
        let row = self.placed[at]
            .contents
            .as_mut()?
            .get_mut(slot.checked_sub(1)?)?;
        if row.1 == 0 {
            return None;
        }
        row.1 -= 1;
        let item = row.0;
        let empty = self.placed[at]
            .contents
            .as_ref()
            .is_some_and(|c| c.iter().all(|r| r.1 == 0));
        if empty {
            self.placed.remove(at);
        }
        Some((item, empty))
    }
    /// The item of crate `id`'s `slot`th (1-3) row, while any is left.
    pub fn peek(&self, id: u32, slot: usize) -> Option<u16> {
        self.placed
            .iter()
            .find(|p| p.id == id)?
            .contents
            .as_ref()?
            .get(slot.checked_sub(1)?)
            .filter(|r| r.1 > 0)
            .map(|r| r.0)
    }
    /// Every crate goes (the floor ended): their ids.
    pub fn clear(&mut self) -> Vec<u32> {
        self.placed.drain(..).map(|p| p.id).collect()
    }
}

/// A temporary item line of the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Obtained (`TEMP_ITEM_OBTAINED`).
    Obtained(u16),
    /// Already held (`ALREADY_HAVE_TEMP_ITEM`).
    AlreadyHeld,
    /// Used: the HP and MP restored.
    Used { item: u16, hp: u16, mp: u16 },
    /// Spent at a point or handed over.
    Spent(u16),
    /// The bag emptied as its content ended.
    Gone,
    /// Not enough tokens for the ware asked.
    Tokens,
    /// The bag's list (the `/temp` command): how many are held.
    Held(u8),
    /// The `n`th held item, for the list.
    Listed(u16),
}

impl Event {
    /// The battle log line (the owned texts of `Nyzul_Isle/IDs.lua`'s
    /// comments where it has them; ENGINE otherwise).
    pub fn line(self) -> String {
        match self {
            Self::Obtained(id) => format!("Obtained temporary item: {}!", name(id)),
            Self::AlreadyHeld => "You already have that temporary item.".into(),
            Self::Used { item, hp, mp } => match (hp, mp) {
                (0, 0) => format!("You use the {}.", name(item)),
                (h, 0) => format!("You use the {}. You recover {h} HP.", name(item)),
                (0, m) => format!("You use the {}. You recover {m} MP.", name(item)),
                (h, m) => format!("You use the {}. You recover {h} HP and {m} MP.", name(item)),
            },
            Self::Spent(id) => format!("{} is used up.", name(id)),
            Self::Gone => "Your temporary items are gone.".into(),
            Self::Tokens => "You do not have enough tokens.".into(),
            Self::Held(0) => "You have no temporary items.".into(),
            Self::Held(n) => format!("Temporary items ({n}):"),
            Self::Listed(id) => format!("  {}", name(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses() {
        validate().unwrap();
        let t = tables();
        assert_eq!(t.wares.len(), 25);
        assert_eq!(t.crate_items.len(), 22);
        assert_eq!(t.crates.len(), 4);
        assert_eq!(t.rules.start, 5348);
        assert_eq!(item(5431).unwrap().use_, Use::Hp(300));
        assert_eq!(item(5432).unwrap().use_, Use::Mp(150));
        assert_eq!(item(5433).unwrap().use_, Use::Share(25, 25));
        assert!(parse("item\t1\tx\thp\t0\t0").is_err());
        assert!(parse("bogus").is_err());
    }

    #[test]
    fn the_bag_holds_one_of_each() {
        let mut bag = Bag::default();
        assert!(bag.give(5431));
        assert!(!bag.give(5431));
        assert!(!bag.give(1));
        assert!(bag.give(5433));
        assert_eq!(bag.held(), [5431, 5433]);
        assert!(bag.take(5431));
        assert!(!bag.take(5431));
        assert_eq!(bag.vending_mask(), 1 | 32768);
        bag.clear();
        assert!(bag.is_empty());
        // `/temp NAME` and `/temp N`.
        assert!(bag.give(5431) && bag.give(5385));
        assert_eq!(named(&bag, "dusty"), Some(5431));
        assert_eq!(named(&bag, "Barbarians"), Some(5385));
        assert_eq!(named(&bag, "2"), Some(5385));
        assert_eq!(named(&bag, "3"), None);
        assert_eq!(named(&bag, "ether"), None);
        assert!(vending_menu(crate::landscapes::NYZUL_ISLE, 202));
        assert!(!vending_menu(crate::landscapes::NYZUL_ISLE, 94));
        assert!(vending_purchase(20737) && vending_purchase(4354) && !vending_purchase(0));
    }

    #[test]
    fn the_vending_box_sells_by_option_and_all() {
        assert_eq!(vending_option(4354).unwrap().item, 5385);
        assert_eq!(vending_option(4366).unwrap().item, 5390);
        assert_eq!(vending_option(4378).unwrap().item, 5433);
        assert!(vending_option(4353).is_none());
        let mut bag = Bag::default();
        // 250 tokens do not reach the Dusty Elixir (300).
        assert_eq!(vend(&mut bag, 250, 4378), (Vec::new(), 250));
        assert!(bag.is_empty());
        let (bought, left) = vend(&mut bag, 450, 4378);
        assert_eq!((bought, left), (vec![5433], 150));
        // Held already: nothing.
        assert_eq!(vend(&mut bag, 450, 4378), (Vec::new(), 450));
        // All: every ware not held while the tokens last.
        let (bought, left) = vend(&mut bag, 350, 20737);
        assert_eq!((bought, left), (vec![5385, 5386, 5387], 50));
        assert_eq!(vend(&mut Bag::default(), 1000, 4353), (Vec::new(), 1000));
    }

    #[test]
    fn the_menu_reply_matches_the_purchase() {
        let p = vending_params(500, 1);
        assert_eq!(p, [0, 500, 1, 0, 100, 200, 300, 0]);
        let r = vending_reply(p, 4378);
        assert_eq!(r[1], 200);
        assert_eq!(r[2], 1 | 32768);
        let r = vending_reply(r, 4378);
        assert_eq!(r[1], 200);
    }

    #[test]
    fn a_crate_draws_distinct_items() {
        let mut seen = [0usize; 4];
        for seed in 0..2000u64 {
            let c = draw_crate(seed);
            assert!((1..=3).contains(&c.len()));
            seen[c.len()] += 1;
            for (i, (item, count)) in c.iter().enumerate() {
                let most = tables()
                    .crate_items
                    .iter()
                    .find(|r| r.0 == *item)
                    .unwrap()
                    .1;
                assert!((1..=most).contains(count));
                assert!(c[..i].iter().all(|o| o.0 != *item));
            }
            let p = crate_params(&c);
            assert_eq!(p[0] & 0xffff, i32::from(c[0].0));
        }
        // About 40 % one item, 48 % two, 12 % three.
        assert!(seen[1] > 600 && seen[1] < 1000, "{seen:?}");
        assert!(seen[3] > 150 && seen[3] < 350, "{seen:?}");
        let left = (0..10_000u64).filter(|s| crate_left(*s)).count();
        assert!(left > 450 && left < 750, "{left}");
    }
}
