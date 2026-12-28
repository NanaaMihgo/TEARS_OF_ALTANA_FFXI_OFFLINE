//! Zeni: Sanraku and his assistant Ryo (Aht Urhgan Whitegate) take pictures
//! of monsters for zeni and sell, for zeni, what calls Aht Urhgan's zeni
//! notorious monsters at their ??? (`crate::field_pops`).
//!
//! **Behaviour** (LandSandBoat's scripts read as a behaviour reference, no
//! code copied; the numbers are its `znm_data.lua`'s):
//! - A Soultrapper takes a picture of the monster fought on a blank soul
//!   plate; 7 in 10 come out. A picture is worth more the less HP the monster
//!   has left, the closer it is, the higher its level, and for a notorious
//!   monster; 5 to 150 zeni.
//! - Sanraku takes ten pictures a Vana'diel day.
//! - The first tier of monsters costs zeni alone. Each leaves a trophy;
//!   Sanraku gives a seal for it, and a seal of the tier (three for the
//!   fourth and fifth tiers) with zeni buys what calls the next one.
//!
//! **ENGINE-AUTHORED**:
//! - Ryo sells the Soultrapper and the plates for gil (in LandSandBoat they
//!   cost jettons in the Colosseum, which the engine does not carry).
//! - A picture is taken at once by using a plate from the Items window while
//!   fighting; pictures are kept with the character, not in the bag.
//! - The day's subject of interest is an ecosystem, not one of LandSandBoat's
//!   lists of families; it adds its ecosystem bonus.
//! - Prices stay at LandSandBoat's lowest (its own setting for fixed prices).
//! - A seal whose monster the engine does not carry (Achamoth's) is not asked.
use crate::inventory::Item;

/// Ryo and Sanraku (area, entity).
pub const RYO: (u16, u32) = (50, 0x0103_2229);
pub const SANRAKU: (u16, u32) = (50, 0x0103_2228);
/// ENGINE-AUTHORED prices in gil: the Soultrapper, and [`PLATES`] plates.
pub const TRAPPER_GIL: u32 = 2_000;
pub const PLATES_GIL: u32 = 600;
pub const PLATES: u16 = 12;
/// Seconds between two pictures (LandSandBoat's reuse delay).
pub const REUSE: u64 = 60;
/// Pictures Sanraku takes a day, and the most a character keeps.
pub const A_DAY: u8 = 10;
pub const KEPT: usize = 20;
/// The picture's odds, percent.
pub const SUCCESS: u64 = 70;
/// What the day's subject adds to a picture.
pub const INTEREST: u16 = 25;
const LEAST: f32 = 5.;
const MOST: f32 = 150.;

/// The ecosystems that take their turn as the day's subject.
pub const SUBJECTS: [&str; 8] = [
    "aquan", "amorph", "arcana", "undead", "vermin", "beast", "lizard", "plantoid",
];

/// The seals (key item numbers of the install's list): `seal n` is
/// [`FIRST_SEAL`]` + n`.
pub const FIRST_SEAL: u16 = 998;
pub const SEALS: usize = 18;

/// A trophy and the seal Sanraku gives for it.
pub const TROPHIES: [(u16, u8); 25] = [
    (2616, 0),
    (2618, 0),
    (2613, 1),
    (2614, 1),
    (2610, 2),
    (2611, 3),
    (2612, 4),
    (2609, 5),
    (2626, 6),
    (2627, 6),
    (2628, 6),
    (2623, 7),
    (2620, 8),
    (2621, 9),
    (2619, 11),
    (2636, 12),
    (2637, 12),
    (2638, 12),
    (2634, 13),
    (2635, 13),
    (2633, 13),
    (2630, 14),
    (2631, 15),
    (2632, 16),
    (2629, 17),
];

/// The seals' names, in key item order.
pub const SEAL_NAMES: [&str; SEALS] = [
    "Maroon seal",
    "Apple green seal",
    "Charcoal grey seal",
    "Deep purple seal",
    "Chestnut-colored seal",
    "Lilac-colored seal",
    "Cerise seal",
    "Salmon-colored seal",
    "Purplish grey seal",
    "Gold-colored seal",
    "Copper-colored seal",
    "Bright blue seal",
    "Pine green seal",
    "Amber-colored seal",
    "Fallow-colored seal",
    "Taupe-colored seal",
    "Sienna-colored seal",
    "Lavender-colored seal",
];

/// What Sanraku sells: the item, the monster it calls, the tier and the
/// seals it takes.
#[derive(Clone, Copy, Debug)]
pub struct Lure {
    pub item: u16,
    pub mob: &'static str,
    pub tier: u8,
    pub seals: &'static [u8],
}
impl Lure {
    /// Its price in zeni.
    pub fn zeni(self) -> u32 {
        u32::from(self.tier) * 1000
    }
}
const fn l(item: u16, mob: &'static str, tier: u8, seals: &'static [u8]) -> Lure {
    Lure {
        item,
        mob,
        tier,
        seals,
    }
}
/// In the order of LandSandBoat's menu, without the monsters the engine does
/// not carry (Chamrosh, Iriri Samariri, Reacton, Dextrose, Achamoth).
pub const LURES: [Lure; 26] = [
    l(2580, "Vulpangue", 1, &[]),
    l(2582, "Cheese Hoarder Gigiroon", 1, &[]),
    l(2577, "Iriz Ima", 2, &[0]),
    l(2578, "Lividroot Amooshah", 2, &[0]),
    l(2574, "Armed Gears", 3, &[1]),
    l(2575, "Gotoh Zha the Redolent", 3, &[1]),
    l(2576, "Dea", 3, &[1]),
    l(2573, "Tinnin", 4, &[2, 3, 4]),
    l(2590, "Brass Borer", 1, &[]),
    l(2591, "Claret", 1, &[]),
    l(2592, "Ob", 1, &[]),
    l(2587, "Anantaboga", 2, &[6]),
    l(2584, "Nosferatu", 3, &[7]),
    l(2585, "Khromasoul Bhurborlor", 3, &[7]),
    // Achamoth's copper-coloured seal cannot be had.
    l(2583, "Sarameya", 4, &[8, 9]),
    l(2600, "Velionis", 1, &[]),
    l(2601, "Lil' Apkallu", 1, &[]),
    l(2602, "Chigre", 1, &[]),
    l(2597, "Wulgaru", 2, &[12]),
    l(2598, "Zareehkl the Jubilant", 2, &[12]),
    l(2599, "Verdelet", 2, &[12]),
    l(2594, "Mahjlaef the Paintorn", 3, &[13]),
    l(2595, "Experimental Lamia", 3, &[13]),
    l(2596, "Nuhn", 3, &[13]),
    l(2593, "Tyger", 4, &[14, 15, 16]),
    l(2572, "Pandemonium Warden", 5, &[5, 11, 17]),
];

/// The day's subject.
pub fn subject(day: u32) -> &'static str {
    let n = crate::treasure::mix(u64::from(day) ^ 0x5a6e_695f_6461_7973);
    SUBJECTS[(n % SUBJECTS.len() as u64) as usize]
}

/// What the camera sees.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub level: u8,
    /// HP left, percent.
    pub hp: u8,
    pub notorious: bool,
    /// Yalms to the monster, and its size.
    pub distance: f32,
    pub size: f32,
    pub subject: bool,
}

/// The zeni a picture of `s` is worth, for draw `luck`.
pub fn worth(s: Sight, luck: u64) -> u16 {
    let mut v = 10. * (8. / s.distance.max(0.1)).clamp(1., 1.5) + s.size * 5.;
    v += f32::from(100 - s.hp.min(100)) / 6.;
    if s.notorious {
        v *= if s.level >= 80 { 1.75 } else { 1.5 };
    }
    v += f32::from(s.level) - 75.;
    v = v.clamp(LEAST, MOST) + (luck % 6 + 1) as f32;
    if s.subject {
        v += f32::from(INTEREST);
    }
    v.clamp(LEAST, MOST) as u16
}

/// A character's zeni affairs (kept beside the save, `crate::side_systems`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Purse {
    pub zeni: u32,
    /// The pictures kept, each its worth.
    pub pictures: Vec<u16>,
    /// Bit `n`: [`SEAL_NAMES`]' `n`th seal held.
    pub seals: u32,
    /// The day pictures were last handed in, and how many.
    pub day: u32,
    pub handed: u8,
    /// The tick from which the Soultrapper is ready again.
    pub ready: u64,
}

const HEAD: usize = 4 + 4 + 4 + 1 + 8 + 1;

impl Purse {
    pub fn seal(&self, n: u8) -> bool {
        self.seals & (1 << n) != 0
    }
    /// Pictures Sanraku still takes on `day`.
    pub fn left(&self, day: u32) -> u8 {
        if self.day == day {
            A_DAY.saturating_sub(self.handed)
        } else {
            A_DAY
        }
    }
    /// Hand in the best pictures the day allows: how many, and their zeni.
    pub fn hand_in(&mut self, day: u32) -> (u8, u32) {
        let n = usize::from(self.left(day)).min(self.pictures.len());
        if n == 0 {
            return (0, 0);
        }
        self.pictures.sort_unstable_by(|a, b| b.cmp(a));
        let zeni = self.pictures.drain(..n).map(u32::from).sum();
        if self.day != day {
            (self.day, self.handed) = (day, 0);
        }
        self.handed += n as u8;
        self.zeni = self.zeni.saturating_add(zeni);
        (n as u8, zeni)
    }
    /// Pay for `lure` in zeni and seals; `false` when either is short.
    pub fn pay(&mut self, lure: Lure) -> bool {
        if self.zeni < lure.zeni() || !lure.seals.iter().all(|s| self.seal(*s)) {
            return false;
        }
        self.zeni -= lure.zeni();
        for s in lure.seals {
            self.seals &= !(1 << s);
        }
        true
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(HEAD + 2 * self.pictures.len());
        b.extend_from_slice(&self.zeni.to_le_bytes());
        b.extend_from_slice(&self.seals.to_le_bytes());
        b.extend_from_slice(&self.day.to_le_bytes());
        b.push(self.handed);
        b.extend_from_slice(&self.ready.to_le_bytes());
        b.push(self.pictures.len() as u8);
        for p in &self.pictures {
            b.extend_from_slice(&p.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "zeni record is damaged".to_owned();
        let head = b.get(..HEAD).ok_or_else(bad)?;
        let u32_at = |o: usize| u32::from_le_bytes(head[o..o + 4].try_into().unwrap());
        if b.len() != HEAD + 2 * usize::from(head[21]) {
            return Err(bad());
        }
        let out = Self {
            zeni: u32_at(0),
            seals: u32_at(4),
            day: u32_at(8),
            handed: head[12],
            ready: u64::from_le_bytes(head[13..21].try_into().unwrap()),
            pictures: b[HEAD..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect(),
        };
        out.validate().map(|()| out)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.pictures.len() > KEPT
            || self.pictures.iter().any(|p| f32::from(*p) > MOST)
            || self.handed > A_DAY
            || self.seals >> SEALS != 0
        {
            return Err("zeni record is out of range".into());
        }
        Ok(())
    }
}

/// What the camera and its plates are in the bag.
pub const TRAPPER: Item = Item::Soultrapper;
pub const PLATE: Item = Item::BlankSoulPlate;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weak_close_notorious_monster_makes_the_best_picture() {
        let plain = Sight {
            level: 75,
            hp: 100,
            notorious: false,
            distance: 8.,
            size: 1.,
            subject: false,
        };
        assert_eq!(worth(plain, 0), 16);
        let weak = Sight { hp: 1, ..plain };
        let near = Sight {
            distance: 2.,
            ..weak
        };
        let named = Sight {
            notorious: true,
            level: 85,
            ..near
        };
        let wanted = Sight {
            subject: true,
            ..named
        };
        let v = [plain, weak, near, named, wanted].map(|s| worth(s, 3));
        assert!(v.windows(2).all(|w| w[0] < w[1]), "{v:?}");
        // A low monster is worth the least there is.
        assert!(worth(Sight { level: 5, ..plain }, 0) <= 6);
    }

    /// Every seal a lure asks for is given for a trophy a monster of the
    /// tier below leaves, so the chain can be climbed to its end.
    #[test]
    fn the_chain_can_be_climbed_to_its_end() {
        let t = crate::lsb_mobs::tables().unwrap();
        for lure in LURES {
            for s in lure.seals {
                assert!(
                    TROPHIES.iter().any(|(_, given)| given == s),
                    "{} asks for the {}",
                    lure.mob,
                    SEAL_NAMES[usize::from(*s)]
                );
            }
            assert!(crate::helm::known_item(lure.item), "{}", lure.mob);
            assert!(
                crate::field_pops::items().any(|i| i == lure.item),
                "{} calls nothing",
                lure.mob
            );
        }
        for (item, _) in TROPHIES {
            assert!(crate::helm::known_item(item), "{item}");
        }
        for subject in SUBJECTS {
            assert!(
                t.species.values().any(|s| s.ecosystem == subject),
                "{subject}"
            );
        }
    }

    #[test]
    fn ten_pictures_a_day_and_the_record_keeps_them() {
        let mut p = Purse {
            pictures: (10..25).collect(),
            ..Purse::default()
        };
        assert_eq!(p.hand_in(3), (10, (15..25).sum()));
        assert_eq!(p.hand_in(3), (0, 0));
        assert_eq!(p.hand_in(4).0, 5);
        p.pictures = vec![40];
        p.seals = 1;
        p.ready = 77;
        assert_eq!(Purse::decode(&p.encode()), Ok(p.clone()));
        for n in 0..p.encode().len() {
            assert!(Purse::decode(&p.encode()[..n]).is_err());
        }
        let lure = LURES[2];
        assert!(!p.pay(lure));
        p.zeni = 2500;
        assert!(p.pay(lure) && p.zeni == 500 && p.seals == 0);
    }
}
