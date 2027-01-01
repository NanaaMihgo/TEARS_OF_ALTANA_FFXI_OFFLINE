//! The armour trades: Alphollon C Meriard (Northern San d'Oria) lifts the
//! curse of a cursed piece with its abjuration, and Sagheera (Port Jeuno)
//! turns artifact and relic armour into its +1.
//!
//! **Behaviour** (LandSandBoat's scripts read as a behaviour reference; data
//! `content/lsb/armor-trades.tsv`):
//! - An abjuration and its cursed piece (or the -1) become the piece (or
//!   the +1).
//! - Sagheera, once Chains of Promathia has reached Garden of Antiquity,
//!   keeps Ancient Beastcoins, gives coins for the chips of Limbus, sells
//!   accessories for the coins kept, and takes one upgrade at a time: an
//!   artifact piece with its three materials and coins, or a relic piece
//!   with its -1, a material and ancient currency. It is ready at the next
//!   Vana'diel midnight.
//!
//! **ENGINE-AUTHORED**: both are menus of what is held rather than trades.
use super::{num, rows};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../../content/lsb/armor-trades.tsv");
/// Alphollon C Meriard (Northern San d'Oria) and Sagheera (Port Jeuno).
pub const ALPHOLLON: (u16, u32) = (231, 0x010e_70d2);
pub const SAGHEERA: (u16, u32) = (246, 0x010f_6082);
pub const COIN: u16 = 1875;
/// LandSandBoat's `SAGHEERA_MAX_ABCS`.
pub const MOST_COINS: u32 = 9998;

/// What a trade takes and gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trade {
    /// The piece itself first.
    pub takes: Vec<(u16, u16)>,
    /// Stored Ancient Beastcoins.
    pub coins: u32,
    pub gives: u16,
}

#[derive(Debug, Default)]
pub struct Table {
    pub abjurations: Vec<Trade>,
    pub upgrades: Vec<Trade>,
    /// (item, coins)
    pub shop: Vec<(u16, u32)>,
    pub chips: Vec<(u16, u16)>,
}

pub fn parse(source: &'static str) -> Result<Table, String> {
    const T: &str = "armor-trades.tsv";
    let mut out = Table::default();
    for (n, f) in rows(source) {
        let v = f[1..]
            .iter()
            .map(|s| num::<u16>(T, n, s))
            .collect::<Result<Vec<_>, _>>()?;
        match (f[0], &v[..]) {
            ("abjuration", [abjuration, cursed, reward]) => out.abjurations.push(Trade {
                takes: vec![(*cursed, 1), (*abjuration, 1)],
                coins: 0,
                gives: *reward,
            }),
            ("artifact", [piece, a, b, c, coins, reward]) => out.upgrades.push(Trade {
                takes: vec![(*piece, 1), (*a, 1), (*b, 1), (*c, 1)],
                coins: u32::from(*coins),
                gives: *reward,
            }),
            ("relic", [piece, minus, item, currency, count, reward]) => out.upgrades.push(Trade {
                takes: vec![(*piece, 1), (*minus, 1), (*item, 1), (*currency, *count)],
                coins: 0,
                gives: *reward,
            }),
            ("coins", [item, coins]) => out.shop.push((*item, u32::from(*coins))),
            ("chip", [item, coins]) => out.chips.push((*item, *coins)),
            _ => return Err(format!("{T} line {n}")),
        }
    }
    Ok(out)
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/armor-trades.tsv"))
}

impl Trade {
    /// Whether the engine carries everything of it.
    pub fn carried(&self) -> bool {
        crate::helm::known_item(self.gives)
            && self.takes.iter().all(|(i, _)| crate::helm::known_item(*i))
    }
}

/// The coins Sagheera keeps and the upgrade she works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Coins {
    pub stored: u32,
    /// The piece she will hand over and the Vana'diel day it is ready.
    pub pending: Option<(u16, u32)>,
}

impl Coins {
    pub fn validate(&self) -> Result<(), String> {
        (self.stored <= MOST_COINS && self.pending.is_none_or(|(i, _)| i != 0))
            .then_some(())
            .ok_or_else(|| "ancient beastcoins".into())
    }
    pub fn encode(self) -> Vec<u8> {
        let mut out = self.stored.to_le_bytes().to_vec();
        let (item, day) = self.pending.unwrap_or((0, 0));
        out.extend_from_slice(&item.to_le_bytes());
        out.extend_from_slice(&day.to_le_bytes());
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; 10] = b.try_into().map_err(|_| "beastcoin section")?;
        let item = u16::from_le_bytes([b[4], b[5]]);
        Ok(Self {
            stored: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            pending: (item != 0).then_some((item, u32::from_le_bytes([b[6], b[7], b[8], b[9]]))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_artifact_piece_becomes_its_better_one() {
        use crate::{inventory::Item, loadout};
        for piece in crate::artifact_gear::pieces() {
            let r = &piece.row;
            let Some(armor) = loadout::definition(r.item) else {
                continue;
            };
            let t = table()
                .upgrades
                .iter()
                .find(|t| t.takes[0].0 == r.item as u16)
                .unwrap_or_else(|| panic!("{}", r.name));
            let better = loadout::definition(Item::decode(t.gives.into()).unwrap()).unwrap();
            assert_eq!(
                (better.slots, better.jobs),
                (armor.slots, armor.jobs),
                "{}",
                r.name
            );
        }
    }

    #[test]
    fn the_trades_are_carried() {
        let t = table();
        let name = |t: &Trade| {
            t.takes
                .iter()
                .map(|(i, _)| *i)
                .chain([t.gives])
                .filter(|i| !crate::helm::known_item(*i))
                .collect::<Vec<_>>()
        };
        let missing = |l: &[Trade]| {
            l.iter()
                .filter(|t| !t.carried())
                .map(name)
                .collect::<Vec<_>>()
        };
        let (a, u) = (missing(&t.abjurations), missing(&t.upgrades));
        assert_eq!((t.abjurations.len(), t.upgrades.len()), (242, 205));
        assert!(a.is_empty(), "{} {a:?}", a.len());
        // The Dancer armor of the other gender is not the engine's.
        assert!(u.len() <= 5, "{} {u:?}", u.len());
        for (i, _) in &t.shop {
            assert!(crate::helm::known_item(*i), "{i}");
        }
        for (i, _) in &t.chips {
            assert!(crate::helm::known_item(*i), "{i}");
        }
        assert!(crate::helm::known_item(COIN));
    }
}
