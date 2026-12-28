//! Peddlestox's beastmen's treasure in Yuhtunga Jungle, Yhoator Jungle and
//! the Western Altepa Desert.
//!
//! **Behaviour** (LandSandBoat's beastmen treasure logic read as a
//! behaviour reference; data `content/lsb/beastmen-treasure.tsv`):
//! - She stands in each area on one day of the week only, and asks for four
//!   things the area's beastmen carry.
//! - For them she names one of eight places. There a Pickaxe, which breaks,
//!   digs up 4,000 gil and four things: a stone, a seed or the area's goods,
//!   a beastcoin, and a Beastmen's Seal or the area's own piece of equipment.
//!   Then she asks anew.
//!
//! **ENGINE-AUTHORED**: her events are menus; she names the map square
//! instead of marking the map; the four things are handed over, not cast
//! for; the areas' maps are not asked for (the engine opens every map).
use super::{entity, num, rows};
use crate::owned_text::Line;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/beastmen-treasure.tsv");
pub const PICKAXE: u16 = 605;
pub const GIL: u32 = 4000;
pub const SITES: u8 = 8;

/// Her lines, by their place after the first of each area's block.
pub mod lines {
    use super::Line;
    const fn l(zone: u16, first: u32, n: u32) -> Line {
        Line::new(zone, first + n, 0).anchored(first + 13, "Whaddo I look like here, a charity?")
    }
    const fn block(zone: u16, first: u32, hint: u32) -> [Line; 5] {
        [
            l(zone, first, hint),
            l(zone, first, 4),
            l(zone, first, 13),
            l(zone, first, 11),
            l(zone, first, 15),
        ]
    }
    /// By area: what she looks for, bring all four, no charity, the place is
    /// marked, the casket dug up.
    pub static LINES: [[Line; 5]; 3] = [
        block(123, 7738, 0),
        block(124, 7713, 1),
        block(125, 7399, 2),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pool {
    Stone,
    Seed,
    Coin,
    Seal,
}

#[derive(Clone, Debug)]
pub struct Hunt {
    pub zone: u16,
    pub keeper: u32,
    /// The day of the week she is there, 0 Firesday.
    pub weekday: u32,
    pub first_site: u32,
    pub wants: [u16; 4],
    /// The area's own piece of equipment, five in seven of the last pool.
    pub prize: u16,
    /// The area's goods, three in seven of the seeds' pool.
    pub goods: u16,
    /// Server frame (y down), by place.
    pub sites: Vec<[f32; 3]>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub hunts: Vec<Hunt>,
    loot: Vec<(Pool, u16, u32)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "beastmen-treasure.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let bad = || format!("{T} line {n}: {f:?}");
        match *f.as_slice() {
            ["hunt", zone, keeper, weekday, first, a, b, c, d, prize, goods] => {
                let zone = num(T, n, zone)?;
                out.hunts.push(Hunt {
                    zone,
                    keeper: entity(T, n, zone, keeper)?,
                    weekday: num(T, n, weekday)?,
                    first_site: entity(T, n, zone, first)?,
                    wants: [num(T, n, a)?, num(T, n, b)?, num(T, n, c)?, num(T, n, d)?],
                    prize: num(T, n, prize)?,
                    goods: num(T, n, goods)?,
                    sites: Vec::new(),
                });
            }
            ["site", zone, place, x, y, z] => {
                let zone: u16 = num(T, n, zone)?;
                let hunt = out
                    .hunts
                    .iter_mut()
                    .find(|h| h.zone == zone)
                    .ok_or_else(bad)?;
                if num::<usize>(T, n, place)? != hunt.sites.len() {
                    return Err(bad());
                }
                hunt.sites
                    .push([num(T, n, x)?, num(T, n, y)?, num(T, n, z)?]);
            }
            ["loot", pool, item, weight] => {
                let pool = match pool {
                    "stone" => Pool::Stone,
                    "seed" => Pool::Seed,
                    "coin" => Pool::Coin,
                    "seal" => Pool::Seal,
                    _ => return Err(bad()),
                };
                out.loot.push((pool, num(T, n, item)?, num(T, n, weight)?));
            }
            _ => return Err(bad()),
        }
    }
    if out.hunts.len() != PLACES
        || out
            .hunts
            .iter()
            .any(|h| h.sites.len() != usize::from(SITES) || h.weekday > 7)
        || out.loot.iter().any(|(.., w)| *w == 0)
    {
        return Err(format!("{T}: an area or a place is missing"));
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/beastmen-treasure.tsv"))
}

/// The hunt of `zone` and its place in the record.
pub fn hunt(zone: u16) -> Option<(usize, &'static Hunt)> {
    table()
        .hunts
        .iter()
        .enumerate()
        .find(|(_, h)| h.zone == zone)
}

/// The dig place of actor `id`: its hunt's place and its own number.
pub fn site(id: u32) -> Option<(usize, u8)> {
    let (at, h) = hunt(((id >> 12) & 0xfff) as u16)?;
    let n = id.checked_sub(h.first_site)?;
    (n < u32::from(SITES)).then_some((at, n as u8))
}

impl Hunt {
    /// Whether she is here on the `day` of the world clock.
    pub fn open(&self, day: u32) -> bool {
        day % 8 == self.weekday
    }
    /// What a dig finds: one thing of each pool.
    pub fn finds(&self, mut draw: impl FnMut() -> u64) -> [u16; 4] {
        [Pool::Stone, Pool::Seed, Pool::Coin, Pool::Seal].map(|pool| {
            let own = match pool {
                Pool::Seed => Some((self.goods, 3)),
                Pool::Seal => Some((self.prize, 5)),
                Pool::Stone | Pool::Coin => None,
            };
            let all: Vec<(u16, u32)> = table()
                .loot
                .iter()
                .filter(|(p, ..)| *p == pool)
                .map(|(_, i, w)| (*i, *w))
                .chain(own)
                .collect();
            let mut at = (draw() % u64::from(all.iter().map(|(_, w)| w).sum::<u32>())) as u32;
            all.iter()
                .find(|(_, w)| {
                    let here = at < *w;
                    at = at.saturating_sub(*w);
                    here
                })
                .expect("the draw is under the pool's weight")
                .0
        })
    }
}

/// The areas of the table.
const PLACES: usize = 3;

/// How far each area's hunt is: 0 not asked, 1 she waits for the four
/// things, else 2 and the number of the place to dig at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hunts([u8; PLACES]);

impl Hunts {
    pub fn asked(self, at: usize) -> bool {
        self.0[at] == 1
    }
    pub fn ask(&mut self, at: usize) {
        self.0[at] = 1;
    }
    /// The place she named.
    pub fn place(self, at: usize) -> Option<u8> {
        self.0[at].checked_sub(2)
    }
    pub fn name(&mut self, at: usize, place: u8) {
        self.0[at] = 2 + place % SITES;
    }
    pub fn dug(&mut self, at: usize) {
        self.0[at] = 0;
    }
    pub fn encode(self) -> Vec<u8> {
        self.0.to_vec()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let out = Self(
            bytes
                .try_into()
                .map_err(|_| "beastmen's treasure record extent")?,
        );
        out.validate().map(|()| out)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.0.iter().any(|s| *s >= 2 + SITES) {
            return Err("beastmen's treasure place".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_wanted_and_found_is_an_item_of_the_engine() {
        let known = |i: u16| assert!(crate::helm::known_item(i), "item {i}");
        for h in &table().hunts {
            h.wants.iter().copied().for_each(known);
            known(h.prize);
            known(h.goods);
            assert_eq!(crate::lsb_npcs::row(h.keeper).unwrap().name, "Peddlestox");
        }
        table().loot.iter().for_each(|(_, i, _)| known(*i));
        known(PICKAXE);
    }

    #[test]
    fn a_dig_finds_one_of_each_pool_and_the_prize_five_in_seven() {
        let h = &table().hunts[0];
        let mut n = 0u64;
        let mut prizes = 0;
        for _ in 0..7 {
            let f = h.finds(|| {
                n += 1;
                n / 4
            });
            assert!((769..=814).contains(&f[0]) && (748..=750).contains(&f[2]));
            prizes += u32::from(f[3] == h.prize);
        }
        assert_eq!(prizes, 5);
        assert!(h.open(3) && h.open(11) && !h.open(4));
    }

    #[test]
    fn a_record_round_trips() {
        let mut r = Hunts::default();
        r.ask(0);
        r.name(2, 7);
        assert_eq!(Hunts::decode(&r.encode()), Ok(r));
        assert_eq!((r.asked(0), r.place(0), r.place(2)), (true, None, Some(7)));
        assert!(Hunts::decode(&[0, 0, 10]).is_err() && Hunts::decode(&[0]).is_err());
    }

    #[test]
    fn a_place_is_known_by_its_actor() {
        let h = &table().hunts[1];
        assert_eq!(site(h.first_site + 7), Some((1, 7)));
        assert_eq!(site(h.first_site + 8), None);
        assert_eq!(site(h.keeper), None);
    }
}
