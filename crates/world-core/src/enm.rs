//! The key items that open a battlefield without an orb: the ENMs' and the
//! Imperial orders of Aht Urhgan (`crate::bcnm`'s `pass`).
//!
//! **Data** (LandSandBoat's scripts read as a behaviour reference; no code
//! copied): each key item, its number in the install's own list, and the
//! days that must pass before its giver hands it out again; the givers and
//! what they ask for (scripts/zones/*/npcs); Venessa's trades.
//!
//! **ENGINE-AUTHORED.**
//! - The wait is counted in Vana'diel days (five; LandSandBoat's is five
//!   days of the clock on the wall).
//! - The Imperial orders cost Imperial Standing in LandSandBoat, which the
//!   engine does not keep (`crate::assault`): Shajaf hands out one of each a
//!   Vana'diel day to a mercenary of Salaheem's Sentinels.
//! - The arenas of Promathia are entered at the mission battlefields' own
//!   gates ([`GATES`]), and the entrance inside stands beside the arrival
//!   (`crate::bcnm::ENTRANCES`).
//! - The givers' words.
//!
//! **Left out.** Censer of Antipathy, Censer of Acrimony and the Shaft gate
//! operating dial are not handed out: the monsters of their fights have no
//! owned rig yet, so the fights are not in the table.

/// One key item that opens a battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass {
    pub key: &'static str,
    pub name: &'static str,
    /// The key item's number in the install's key item list.
    pub key_item: u16,
}

const fn p(key: &'static str, name: &'static str, key_item: u16) -> Pass {
    Pass {
        key,
        name,
        key_item,
    }
}

/// Every pass; the saved records name one by its place here, so new ones go
/// at the end.
pub const PASSES: [Pass; 12] = [
    p("censer-of-abandonment", "Censer of Abandonment", 670),
    p("censer-of-antipathy", "Censer of Antipathy", 671),
    p("censer-of-animus", "Censer of Animus", 672),
    p("censer-of-acrimony", "Censer of Acrimony", 673),
    p("monarch-beard", "Monarch Beard", 674),
    p("astral-covenant", "Astral Covenant", 675),
    p(
        "shaft-2716-operating-lever",
        "Shaft #2716 operating lever",
        676,
    ),
    p("zephyr-fan", "Zephyr Fan", 677),
    p("miasma-filter", "Miasma Filter", 678),
    p(
        "shaft-gate-operating-dial",
        "Shaft gate operating dial",
        707,
    ),
    p(
        "confidential-imperial-order",
        "Confidential Imperial Order",
        807,
    ),
    p("secret-imperial-order", "Secret Imperial Order", 808),
];

/// The pass of table key `key`.
pub fn pass(key: &str) -> Option<u8> {
    PASSES.iter().position(|p| p.key == key).map(|i| i as u8)
}

/// How far on a giver wants the character to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// This many Chains of Promathia missions done.
    Promathia(u8),
    /// This many Treasures of Aht Urhgan missions done.
    AhtUrhgan(u8),
}

/// Someone who hands out a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Giver {
    pub zone: u16,
    pub id: u32,
    pub pass: u8,
    pub after: After,
    /// The item asked for; 0: none.
    pub takes: u16,
    /// The empty pouch handed out to be filled with it; 0: none.
    pub pouch: u16,
    /// Vana'diel days before the next.
    pub days: u8,
    pub words: &'static str,
}

/// Venessa (Ru'Lude Gardens).
pub const VENESSA: (u16, u32) = (243, 0x010f_30b6);
const CENSERS: &str = "Venessa studies the memories of the Promyvions. A censer opens a Spire's Web of Regret, and she trades for the visions found there.";
const SHAJAF: &str = "Shajaf hands Imperial orders to mercenaries. An order opens a battlefield at Talacca Cove, the Jade Sepulcher or the Navukgo Execution Chamber.";

#[allow(clippy::too_many_arguments)]
const fn g(
    (zone, id): (u16, u32),
    pass: u8,
    after: After,
    takes: u16,
    pouch: u16,
    days: u8,
    words: &'static str,
) -> Giver {
    Giver {
        zone,
        id,
        pass,
        after,
        takes,
        pouch,
        days,
        words,
    }
}

/// Every giver's rows.
pub const GIVERS: [Giver; 9] = [
    g(VENESSA, 0, After::Promathia(1), 0, 0, 5, CENSERS),
    g(VENESSA, 2, After::Promathia(1), 0, 0, 5, CENSERS),
    g((26, 0x0101_a07b), 4, After::Promathia(7), 0, 0, 5,
      "Morangeart lends a Monarch Beard: with it the Spatial Displacement of Riverne - Site #A01 leads to Monarch Linn."),
    g((245, 0x010f_5006), 5, After::Promathia(12), 1782, 0, 5,
      "Ghebi Damomohe gives an Astral Covenant for a Florid Stone, which the monsters of Pso'Xja carry. It opens the Shrouded Maw."),
    g((11, 0x0100_b106), 6, After::Nothing, 1781, 0, 5,
      "Twinkbrix gives an operating lever for a Sylvan Stone, which monsters of Movalpolos carry. It works the Rusty Lever to Mine Shaft #2716."),
    g((5, 0x0100_51bb), 7, After::Nothing, 1780, 1779, 5,
      "Zebada makes a Zephyr Fan from Chamnaet Ice. Fill a cotton pouch at the Chamnaet Spring; the fan opens a battlefield at Bearclaw Pinnacle."),
    g((7, 0x0100_71e7), 8, After::Nothing, 1778, 1777, 5,
      "Jakaka makes a Miasma Filter from Parradamo Stones. Fill a flaxen pouch at the Cradle of Rebirth; the filter opens a battlefield at Boneyard Gully."),
    g((50, 0x0103_2089), 10, After::AhtUrhgan(3), 0, 0, 1, SHAJAF),
    g((50, 0x0103_2089), 11, After::AhtUrhgan(3), 0, 0, 1, SHAJAF),
];

/// Venessa's trades: a vision or an image, and what she gives for it.
pub const VISIONS: [(u16, u16); 23] = [
    (1808, 14777),
    (1803, 14772),
    (1805, 14774),
    (1811, 14780),
    (1800, 14769),
    (1802, 14771),
    (1810, 14779),
    (1799, 14768),
    (1798, 14767),
    (1807, 14776),
    (1809, 14778),
    (1806, 14775),
    (1812, 14781),
    (1801, 14770),
    (1804, 14773),
    (1790, 14674),
    (1791, 15431),
    (1792, 15463),
    (1793, 1765),
    (1794, 1766),
    (1795, 1768),
    (1796, 1770),
    (1797, 1772),
];

/// A gate that carries the holder of a pass into its arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub zone: u16,
    pub id: u32,
    pub arena: u16,
    pub pass: u8,
}

/// The mission battlefields' gates: the Memory Fluxes of Promyvion - Holla
/// and - Mea, the Spatial Displacement, the Shrouded Maw's ??? and the Rusty
/// Lever.
pub const GATES: [Gate; 5] = [
    Gate {
        zone: 16,
        id: 0x0101_0136,
        arena: 17,
        pass: 0,
    },
    Gate {
        zone: 20,
        id: 0x0101_4146,
        arena: 21,
        pass: 2,
    },
    Gate {
        zone: 30,
        id: 0x0101_e0ee,
        arena: 31,
        pass: 4,
    },
    Gate {
        zone: 117,
        id: 0x0107_5288,
        arena: 10,
        pass: 5,
    },
    Gate {
        zone: 11,
        id: 0x0100_b0cd,
        arena: 13,
        pass: 6,
    },
];

/// The gate actor `id` of `zone` is.
pub fn gate(zone: u16, id: u32) -> Option<&'static Gate> {
    GATES.iter().find(|g| (g.zone, g.id) == (zone, id))
}

/// The battlefields pass `pass` opens, for its giver's row.
pub fn opens(pass: u8) -> String {
    let names: Vec<&str> = crate::bcnm::table()
        .iter()
        .filter(|f| f.pass == Some(pass))
        .map(|f| f.name.as_str())
        .collect();
    names.join(", ")
}

/// The typed passage (scene, row) from `zone` into `arena`, whichever story
/// passage it is.
pub fn passage(zone: u16, arena: u16) -> Option<(u64, String)> {
    use crate::promathia_zones as pz;
    macro_rules! find {
        ($t:ty) => {
            <$t>::ALL
                .into_iter()
                .find(|p| p.source_area() == zone && p.destination_area() == arena)
                .map(|p| (p.source_scene(), p.row()))
        };
    }
    find!(pz::ArenaPassage)
        .or_else(|| find!(pz::LinnPassage))
        .or_else(|| find!(pz::MawPassage))
        .or_else(|| find!(pz::ShaftPassage))
}

/// The passes held, and when each may be handed out again (ticks of the
/// play clock). Saved in a sidecar of its own; an absent one is the empty
/// state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    held: u16,
    ready: [u64; PASSES.len()],
}

/// The sidecar record's length: a version byte, the held set, a time each.
pub const RECORD: usize = 1 + 2 + 8 * PASSES.len();

impl Held {
    pub fn holds(&self, pass: u8) -> bool {
        self.held & (1 << pass) != 0
    }
    /// Take pass `pass`; `false` when it is held already.
    pub fn give(&mut self, pass: u8) -> bool {
        if usize::from(pass) >= PASSES.len() || self.holds(pass) {
            return false;
        }
        self.held |= 1 << pass;
        true
    }
    /// Spend pass `pass`; `false` when it is not held.
    pub fn spend(&mut self, pass: u8) -> bool {
        let held = self.holds(pass);
        self.held &= !(1 << pass);
        held
    }
    /// The passes held, in table order.
    pub fn passes(&self) -> impl Iterator<Item = &'static Pass> + '_ {
        PASSES
            .iter()
            .enumerate()
            .filter(|(i, _)| self.holds(*i as u8))
            .map(|(_, p)| p)
    }
    /// Ticks still to wait at `now` before its giver hands `pass` out again.
    pub fn wait(&self, pass: u8, now: u64) -> u64 {
        self.ready
            .get(usize::from(pass))
            .map_or(0, |r| r.saturating_sub(now))
    }
    /// The giver hands `pass` out again only at tick `at`.
    pub fn rest(&mut self, pass: u8, at: u64) {
        if let Some(r) = self.ready.get_mut(usize::from(pass)) {
            *r = at;
        }
    }
    pub fn encode(&self) -> [u8; RECORD] {
        let mut b = [0; RECORD];
        b[0] = 1;
        b[1..3].copy_from_slice(&self.held.to_le_bytes());
        for (d, r) in b[3..].as_chunks_mut::<8>().0.iter_mut().zip(self.ready) {
            *d = r.to_le_bytes();
        }
        b
    }
    /// Read a record; one written when there were fewer passes is shorter.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "ENM key item record is damaged".to_owned();
        if b.len() < 3 || b.len() > RECORD || !(b.len() - 3).is_multiple_of(8) || b[0] != 1 {
            return Err(bad());
        }
        let held = u16::from_le_bytes([b[1], b[2]]);
        let count = (b.len() - 3) / 8;
        if u32::from(held) >> count != 0 {
            return Err(bad());
        }
        let mut out = Self {
            held,
            ready: [0; PASSES.len()],
        };
        for (r, s) in out.ready.iter_mut().zip(b[3..].as_chunks::<8>().0) {
            *r = u64::from_le_bytes(*s);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pass_fought_for_has_a_giver_a_way_in_and_items_to_be_had() {
        let mut fought: Vec<u8> = crate::bcnm::table().iter().filter_map(|f| f.pass).collect();
        fought.sort_unstable();
        fought.dedup();
        let mut given: Vec<u8> = GIVERS.iter().map(|g| g.pass).collect();
        given.sort_unstable();
        assert_eq!(fought, given);
        for g in &GIVERS {
            let row = crate::lsb_npcs::row(g.id).unwrap_or_else(|| panic!("{:#x}", g.id));
            assert_eq!(row.zone, g.zone);
            for item in [g.takes, g.pouch] {
                assert!(item == 0 || crate::treasure::carried(item), "{item}");
            }
            if g.pouch != 0 {
                assert!(crate::field_pops::finds()
                    .iter()
                    .any(|f| (f.zone, f.takes, f.item) == (g.zone, g.pouch, g.takes)));
            }
        }
        for g in &GATES {
            assert!(passage(g.zone, g.arena).is_some(), "{g:?}");
            assert!(crate::bcnm::table()
                .iter()
                .any(|f| (f.zone, f.pass) == (g.arena, Some(g.pass))));
            assert!(crate::bcnm::ENTRANCES.iter().any(|e| e.0 == g.arena));
        }
        for (vision, reward) in VISIONS {
            assert!(crate::treasure::carried(vision), "{vision}");
            assert!(crate::treasure::carried(reward), "{reward}");
        }
    }

    #[test]
    fn a_pass_is_held_spent_and_kept_in_its_record() {
        let mut h = Held::default();
        let fan = pass("zephyr-fan").unwrap();
        assert!(!h.holds(fan) && !h.spend(fan));
        assert!(h.give(fan) && !h.give(fan) && h.holds(fan));
        assert_eq!(
            h.passes().map(|p| p.key).collect::<Vec<_>>(),
            ["zephyr-fan"]
        );
        h.rest(fan, 900);
        assert_eq!((h.wait(fan, 100), h.wait(fan, 901)), (800, 0));
        assert_eq!(Held::decode(&h.encode()), Ok(h));
        // A record of when there were fewer passes.
        assert_eq!(Held::decode(&h.encode()[..RECORD - 16]), Ok(h));
        assert!(h.spend(fan) && !h.holds(fan));
        for bad in [&[][..], &[2; RECORD], &[1; 9], &[1, 0xff, 0xff]] {
            assert!(Held::decode(bad).is_err());
        }
    }
}
