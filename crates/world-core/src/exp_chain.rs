//! Experience, limit and capacity chains: monsters defeated in a row, each
//! before the last one's time runs out, pay more.
//!
//! Only a monster that checks as an even match or better counts (a base
//! experience of 200 or more, `crate::check`). The first one opens the chain;
//! each further one within the time pays the chain's bonus and sets a
//! shorter time. The times by level and the bonuses are LandSandBoat's
//! (`charutils.cpp`, GPL-3.0-or-later, read as a behaviour reference); limit
//! points take the same chain as experience. A capacity chain asks for a
//! monster above level 99, adds 5 percent a link up to 50, and always has 30
//! seconds.
/// Host ticks a second.
const TICKS: u32 = 60;

/// The least base experience of a monster that counts.
pub const LEAST_BASE: u16 = 200;
/// Percent paid by the chain's number (0 the first defeat, 6 and up the last).
const PERCENT: [u32; 7] = [100, 120, 125, 130, 140, 150, 155];
/// Seconds to the next defeat by the chain's number; a row per level band.
const SECONDS: [(u8, [u16; 7]); 7] = [
    (10, [50, 40, 30, 20, 10, 6, 2]),
    (20, [100, 80, 60, 40, 20, 8, 4]),
    (30, [150, 120, 90, 60, 30, 10, 5]),
    (40, [200, 160, 120, 80, 40, 40, 30]),
    (50, [250, 200, 150, 100, 50, 50, 50]),
    (60, [300, 240, 180, 120, 90, 60, 60]),
    (u8::MAX, [360, 300, 240, 165, 105, 60, 60]),
];
const CAPACITY_SECONDS: u32 = 30;

/// A running chain: the number the next defeat has, and the ticks to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chain {
    next: u16,
    left: u32,
}

/// What one defeat pays: percent of its points, and the chain number shown
/// (0: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub percent: u32,
    pub number: u16,
}
const ALONE: Link = Link {
    percent: 100,
    number: 0,
};

fn seconds(level: u8, number: u16) -> u32 {
    let row = SECONDS
        .iter()
        .find(|(top, _)| level <= *top)
        .map_or(&SECONDS[6].1, |(_, row)| row);
    u32::from(row[usize::from(number).min(6)])
}

impl Chain {
    pub fn new(next: u16, left: u32) -> Result<Self, String> {
        if (next == 0) != (left == 0) || left > seconds(u8::MAX, 0) * TICKS {
            return Err("Invalid chain".into());
        }
        Ok(Self { next, left })
    }
    /// The number of the next defeat (0: no chain runs) and the ticks left.
    pub fn parts(self) -> (u16, u32) {
        (self.next, self.left)
    }
    pub fn tick(&mut self) {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            self.next = 0;
        }
    }
    fn link(&mut self, time: impl Fn(u16) -> u32) -> u16 {
        let number = self.next;
        self.left = time(number) * TICKS;
        self.next = number.saturating_add(1);
        number
    }
    /// A monster whose base experience is `base` falls to a player of
    /// `level`.
    pub fn defeat(&mut self, level: u8, base: u16) -> Link {
        if base < LEAST_BASE {
            return ALONE;
        }
        let number = self.link(|n| seconds(level, n));
        Link {
            percent: PERCENT[usize::from(number).min(6)],
            number,
        }
    }
    /// A monster of `foe` falls to a player who earns capacity points.
    pub fn capacity(&mut self, foe: u8) -> Link {
        if foe <= 99 {
            return ALONE;
        }
        let number = self.link(|_| CAPACITY_SECONDS);
        Link {
            percent: 100 + 5 * u32::from(number.min(10)),
            number,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_pays_more_and_leaves_less_time() {
        let mut c = Chain::default();
        assert_eq!(c.defeat(8, 199), ALONE);
        assert_eq!(c, Chain::default());
        assert_eq!(c.defeat(8, 200), ALONE);
        assert_eq!(c.parts(), (1, 50 * TICKS));
        let paid: Vec<_> = (0..7).map(|_| c.defeat(8, 250).percent).collect();
        assert_eq!(paid, [120, 125, 130, 140, 150, 155, 155]);
        assert_eq!(c.parts(), (8, 2 * TICKS));
        // An easy monster neither counts nor breaks it.
        assert_eq!(c.defeat(8, 60), ALONE);
        assert_eq!(c.parts().0, 8);
        for _ in 0..2 * TICKS {
            c.tick();
        }
        assert_eq!(c, Chain::default());
        assert_eq!(c.defeat(75, 200).number, 0);
        assert_eq!(c.parts(), (1, 360 * TICKS));
    }

    #[test]
    fn a_capacity_chain_asks_for_a_monster_above_the_player() {
        let mut c = Chain::default();
        assert_eq!(c.capacity(99), ALONE);
        assert_eq!(c.capacity(100), ALONE);
        for n in 1..=12 {
            let link = c.capacity(105);
            assert_eq!(link.number, n);
            assert_eq!(link.percent, 100 + 5 * u32::from(n.min(10)));
        }
        assert!(Chain::new(0, 5).is_err() && Chain::new(1, 0).is_err());
        assert_eq!(Chain::new(3, 60).unwrap().parts(), (3, 60));
    }
}
