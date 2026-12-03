//! Awaheen's Imperial coin exchange (Nashmau): a resident who changes one
//! coin into several of the coin below it.
//!
//! **Data.** `content/lsb/coin-exchange.tsv` (LandSandBoat, GPL-3.0-or-later,
//! a data copy of `Awaheen.lua`'s exchange rates with its source commit in
//! the header) names the resident, his owned offer event and the exchange.
//!
//! **ENGINE-AUTHORED.** There is no trade window: talking to him while
//! holding an Imperial Gold Piece changes one into five Imperial Mythril
//! Pieces (what the Assault promotions need, `crate::assault`); his
//! exchanges of the smaller coins are left out (the table header says why).
//! No save record or identity changes: the coins are ordinary bag items.
use std::sync::OnceLock;

/// The table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/coin-exchange.tsv");

/// One exchange of one resident.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    pub zone: u16,
    /// LandSandBoat's NPC name (a row of `content/lsb/npc-list.tsv`).
    pub npc: String,
    /// The owned event his block joins (his offer).
    pub event: u16,
    /// The event's third parameter: the first coin its lines name.
    pub first_param: u16,
    /// The coin taken (one).
    pub given: u16,
    /// The coin handed back, and how many.
    pub gives: u16,
    pub count: u16,
}

/// Parse the table; a row the parser does not understand is refused.
pub fn parse(source: &str) -> Result<Vec<Exchange>, String> {
    let mut out = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let at = |what: &str| format!("coin-exchange.tsv line {}: {what}", n + 1);
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 8 || f[0] != "exchange" {
            return Err(at("row"));
        }
        let num = |s: &str| s.parse::<u16>().map_err(|_| at("number"));
        let row = Exchange {
            zone: num(f[1])?,
            npc: f[2].replace('_', " "),
            event: num(f[3])?,
            first_param: num(f[4])?,
            given: num(f[5])?,
            gives: num(f[6])?,
            count: num(f[7])?,
        };
        if row.npc.is_empty() || row.count == 0 || row.given == row.gives {
            return Err(at("exchange"));
        }
        for item in [row.given, row.gives] {
            if crate::inventory::Item::decode(u32::from(item)).is_err() {
                return Err(at("a coin the bag does not hold"));
            }
        }
        out.push(row);
    }
    Ok(out)
}

/// The exchanges (the table is validated once).
pub fn table() -> &'static [Exchange] {
    static T: OnceLock<Vec<Exchange>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("coin-exchange.tsv"))
}

/// The exchange of the resident whose owned id is `actor`, if any.
pub fn of(actor: u32) -> Option<&'static Exchange> {
    table().iter().find(|e| {
        crate::lsb_npcs::rows()
            .iter()
            .any(|r| r.zone == e.zone && r.name == e.npc && r.id == actor)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Awaheen of Nashmau changes one Imperial Gold Piece into five
    /// Imperial Mythril Pieces (LandSandBoat's rate), and is a placed
    /// resident of the engine's NPC list.
    #[test]
    fn awaheen_changes_a_gold_piece_into_five_mythril_pieces() {
        let t = table();
        assert_eq!(t.len(), 1);
        let e = &t[0];
        assert_eq!((e.zone, e.npc.as_str()), (53, "Awaheen"));
        assert_eq!((e.given, e.gives, e.count), (2187, 2186, 5));
        assert_eq!((e.event, e.first_param), (240, 2184));
        let row = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == 53 && r.name == "Awaheen")
            .unwrap();
        assert_eq!(of(row.id), Some(e));
        assert_eq!(of(row.id + 1), None);
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        assert!(parse("exchange\t53\tAwaheen\t240\t2184\t2187\t2186\n").is_err());
        assert!(parse("swap\t53\tAwaheen\t240\t2184\t2187\t2186\t5\n").is_err());
        assert!(parse("exchange\t53\tAwaheen\t240\t2184\t2187\t2186\t0\n").is_err());
        assert!(parse("exchange\t53\tAwaheen\t240\t2184\t2187\t65535\t5\n").is_err());
        assert_eq!(parse("# only a comment\n").unwrap(), Vec::new());
    }

    /// A route to First Lieutenant: the Imperial Gold and Mythril Pieces the
    /// carried quests pay (each once) cover every one the carried quests
    /// take (the Second and First Lieutenant tests' 3 + 5 gold and 6
    /// mythril, and any other), once Awaheen changes enough gold into
    /// mythril.
    #[test]
    fn the_carried_quests_pay_the_coins_the_promotions_take() {
        use crate::quest_log as ql;
        const GOLD: u16 = 2187;
        const MYTHRIL: u16 = 2186;
        let paid = |coin: u16| -> u32 {
            ql::chains()
                .iter()
                .map(|c| {
                    u32::from(c.item == Some(coin))
                        + c.steps
                            .iter()
                            .flat_map(|s| &s.gifts)
                            .filter(|(i, _)| *i == coin)
                            .map(|(_, n)| u32::from(*n))
                            .sum::<u32>()
                })
                .sum::<u32>()
                + ql::table().iter().filter(|q| q.item == Some(coin)).count() as u32
        };
        let taken = |coin: u16| -> u32 {
            ql::chains()
                .iter()
                .flat_map(|c| &c.steps)
                .flat_map(|s| &s.trade)
                .filter(|(i, _)| *i == coin)
                .map(|(_, n)| u32::from(*n))
                .sum::<u32>()
                + ql::table()
                    .iter()
                    .flat_map(|q| &q.trade)
                    .filter(|(i, _)| *i == coin)
                    .map(|(_, n)| u32::from(*n))
                    .sum::<u32>()
        };
        let promotions = |coin: u16| -> u32 {
            ql::chains()
                .iter()
                .filter(|c| c.promotion)
                .flat_map(|c| &c.steps)
                .flat_map(|s| &s.trade)
                .filter(|(i, _)| *i == coin)
                .map(|(_, n)| u32::from(*n))
                .sum()
        };
        assert_eq!((promotions(GOLD), promotions(MYTHRIL)), (8, 6));
        let ex = &table()[0];
        assert_eq!((ex.given, ex.gives), (GOLD, MYTHRIL));
        let (gold, mythril) = (paid(GOLD), paid(MYTHRIL));
        let (want_gold, want_mythril) = (taken(GOLD), taken(MYTHRIL));
        // Gold pieces changed at Awaheen to make up the mythril.
        let changed = want_mythril
            .saturating_sub(mythril)
            .div_ceil(u32::from(ex.count));
        assert!(
            gold >= want_gold + changed,
            "gold {gold} of {want_gold} + {changed} changed; mythril {mythril} of {want_mythril}"
        );
    }
}
