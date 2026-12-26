//! Gardening: a seed planted in a flowerpot of the Mog House, fed crystals
//! as it grows, and harvested (`content/lsb/gardening.tsv`; the pots stand in
//! [`crate::mog_room`]).
//!
//! The stages, how long each lasts, what a crystal does and how the yield is
//! picked follow LandSandBoat's behaviour, described here in the project's
//! own words; the day, the moon, the pot's kind and the furniture do not
//! count, as in its default settings.
//!
//! - A tree (fruit, cactus, cutting, sapling) takes a crystal twice, the
//!   others once. A plant waiting for its crystal goes on without it when
//!   its time is up.
//! - A stage nobody looked at the plant in wilts it when the stage is longer
//!   than [`WILT_DAYS`].
//! - ENGINE: the original counts in Vana'diel days that pass whether or not
//!   anybody plays. This world stands still while it is not played, so a
//!   plant's day is one Vana'diel hour ([`DAY_TICKS`]).
use std::collections::HashMap;
use std::sync::LazyLock;

pub const SOURCE: &str = include_str!("../content/lsb/gardening.tsv");
/// ENGINE: a plant's day (a Vana'diel hour).
pub const DAY_TICKS: u64 = crate::clock::TICKS_PER_MINUTE * 60;
/// A plant not looked at for so many of its days wilts.
pub const WILT_DAYS: u32 = 36;
/// The highest strength a planting rolls.
pub const MAX_STRENGTH: u8 = 32;
/// The fire crystal; the other seven follow in element order.
const FIRE_CRYSTAL: u16 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plant {
    Fruit = 1,
    Herb,
    Grain,
    Vegetable,
    Cactus,
    Cutting,
    Sapling,
    Wildgrass,
}
impl Plant {
    pub const ALL: [Self; 8] = [
        Self::Fruit,
        Self::Herb,
        Self::Grain,
        Self::Vegetable,
        Self::Cactus,
        Self::Cutting,
        Self::Sapling,
        Self::Wildgrass,
    ];
    /// What grows from this seed.
    pub fn of_seed(item: u16) -> Option<Self> {
        Some(match item {
            572 => Self::Herb,
            573 => Self::Vegetable,
            574 => Self::Fruit,
            575 => Self::Grain,
            1236 => Self::Cactus,
            1237 => Self::Cutting,
            1238 => Self::Sapling,
            2235 => Self::Wildgrass,
            _ => return None,
        })
    }
    /// Two crystals, and the longer way to grow.
    pub fn tree(self) -> bool {
        matches!(
            self,
            Self::Fruit | Self::Cactus | Self::Cutting | Self::Sapling
        )
    }
    /// The element a plant leans to (1 fire to 8 dark).
    fn element(self) -> u8 {
        match self {
            Self::Grain => 1,
            Self::Cutting => 2,
            Self::Herb => 3,
            Self::Vegetable => 4,
            Self::Wildgrass => 5,
            Self::Fruit => 6,
            Self::Cactus => 7,
            Self::Sapling => 8,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fruit => "fruit",
            Self::Herb => "herbs",
            Self::Grain => "grain",
            Self::Vegetable => "vegetables",
            Self::Cactus => "a cactus",
            Self::Cutting => "a tree cutting",
            Self::Sapling => "a tree sapling",
            Self::Wildgrass => "wildgrass",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Sown,
    FirstSprouts,
    FirstGrowth,
    /// Waits for a tree's first crystal.
    FirstCrystal,
    SecondSprouts,
    SecondGrowth,
    /// Waits for the last crystal.
    LastCrystal,
    ThirdSprouts,
    Budding,
    Ripe,
    Wilted,
}
impl Stage {
    const ALL: [Self; 11] = [
        Self::Sown,
        Self::FirstSprouts,
        Self::FirstGrowth,
        Self::FirstCrystal,
        Self::SecondSprouts,
        Self::SecondGrowth,
        Self::LastCrystal,
        Self::ThirdSprouts,
        Self::Budding,
        Self::Ripe,
        Self::Wilted,
    ];
    fn next(self, tree: bool) -> Self {
        match self {
            Self::Sown => Self::FirstSprouts,
            Self::FirstSprouts if tree => Self::FirstGrowth,
            Self::FirstSprouts => Self::SecondGrowth,
            Self::FirstGrowth => Self::FirstCrystal,
            Self::FirstCrystal => Self::SecondSprouts,
            Self::SecondSprouts => Self::SecondGrowth,
            Self::SecondGrowth => Self::LastCrystal,
            Self::LastCrystal => Self::ThirdSprouts,
            Self::ThirdSprouts => Self::Budding,
            Self::Budding | Self::Ripe => Self::Ripe,
            Self::Wilted => Self::Wilted,
        }
    }
}

/// How many of its days a plant spends in a stage; `fed`: reached by a
/// crystal.
pub fn days(plant: Plant, stage: Stage, fed: bool) -> u32 {
    // Sown, first sprouts, first growth, first crystal, second sprouts (and
    // fed), second growth, last crystal, third sprouts (and fed), budding.
    let row: [u32; 11] = match plant {
        Plant::Fruit => [8, 10, 12, 50, 4, 18, 14, 52, 4, 16, 20],
        Plant::Herb => [9, 4, 0, 0, 0, 0, 12, 50, 4, 24, 30],
        Plant::Grain => [1, 2, 0, 0, 0, 0, 6, 62, 4, 24, 36],
        Plant::Vegetable => [18, 4, 0, 0, 0, 0, 2, 56, 1, 16, 30],
        Plant::Cactus => [26, 42, 74, 72, 4, 40, 48, 72, 4, 52, 72],
        Plant::Cutting => [30, 40, 74, 72, 8, 48, 52, 72, 8, 54, 60],
        Plant::Sapling => [48, 62, 74, 80, 22, 60, 80, 86, 26, 64, 108],
        Plant::Wildgrass => [12, 18, 0, 0, 0, 0, 28, 62, 4, 36, 46],
    };
    row[match stage {
        Stage::Sown => 0,
        Stage::FirstSprouts => 1,
        Stage::FirstGrowth => 2,
        Stage::FirstCrystal => 3,
        Stage::SecondSprouts => 4 + usize::from(fed),
        Stage::SecondGrowth => 6,
        Stage::LastCrystal => 7,
        Stage::ThirdSprouts => 8 + usize::from(fed),
        Stage::Budding => 10,
        Stage::Ripe | Stage::Wilted => return 0,
    }]
}

/// A planted flowerpot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pot {
    pub plant: Plant,
    pub stage: Stage,
    /// The first and the last crystal's elements (0: none).
    pub crystals: [u8; 2],
    pub strength: u8,
    /// The stage was entered by feeding.
    fed: bool,
    /// Looked at since the stage began.
    examined: bool,
    /// The world tick the stage ends at.
    until: u64,
}

/// The bytes of an encoded pot.
pub const POT_SIZE: usize = 15;

impl Pot {
    /// Sow at world tick `now`; `roll` is any random number.
    pub fn sow(plant: Plant, roll: u64, now: u64) -> Self {
        Self {
            plant,
            stage: Stage::Sown,
            crystals: [0; 2],
            strength: (roll % (u64::from(MAX_STRENGTH) + 1)) as u8,
            fed: false,
            examined: false,
            until: now + u64::from(days(plant, Stage::Sown, false)) * DAY_TICKS,
        }
    }
    /// Let time pass until world tick `now`.
    pub fn grow(&mut self, now: u64) {
        while !matches!(self.stage, Stage::Ripe | Stage::Wilted) && now >= self.until {
            if !self.examined && days(self.plant, self.stage, self.fed) > WILT_DAYS {
                self.stage = Stage::Wilted;
                return;
            }
            self.enter(self.stage.next(self.plant.tree()), false, self.until);
        }
    }
    fn enter(&mut self, stage: Stage, fed: bool, at: u64) {
        self.stage = stage;
        self.fed = fed;
        self.examined = false;
        self.until = at + u64::from(days(self.plant, stage, fed)) * DAY_TICKS;
    }
    /// Look at the plant: it does not wilt in this stage.
    pub fn examine(&mut self) {
        self.examined = true;
    }
    pub fn takes_crystal(&self) -> bool {
        matches!(self.stage, Stage::FirstCrystal | Stage::LastCrystal)
    }
    /// Feed the crystal `item`: the plant goes on at once.
    pub fn feed(&mut self, item: u16, now: u64) -> bool {
        let Some(element) = crystal_element(item).filter(|_| self.takes_crystal()) else {
            return false;
        };
        self.crystals[usize::from(self.stage == Stage::LastCrystal)] = element;
        self.enter(self.stage.next(self.plant.tree()), true, now);
        self.examined = true;
        true
    }
    /// The plant's strength against the results' weights.
    fn power(&self) -> i32 {
        let mut elements = [0i32; 9];
        elements[usize::from(self.crystals[1])] += 10;
        if self.plant.tree() {
            elements[usize::from(self.crystals[0])] += 10;
        }
        elements[usize::from(self.plant.element())] += 10;
        let best = *elements.iter().max().unwrap();
        let of = |crystal: u8| match crystal {
            0 => best,
            c => elements[usize::from(c)],
        };
        let mut power = of(self.crystals[1]);
        if self.plant.tree() {
            power += of(self.crystals[0]);
        }
        power + ((100 - power) as f32 * f32::from(self.strength) / f32::from(MAX_STRENGTH)) as i32
    }
    /// What a ripe plant gives: the item and how many.
    pub fn harvest(&self) -> Option<(u16, u16)> {
        if self.stage != Stage::Ripe {
            return None;
        }
        let first = if self.plant.tree() {
            self.crystals[0]
        } else {
            0
        };
        pick(
            table().get(&(self.plant as u8, self.crystals[1], first))?,
            self.power(),
        )
    }
    /// How the plant looks.
    pub fn line(&self) -> String {
        let what = self.plant.label();
        match self.stage {
            Stage::Sown => format!("Planted with {what}. Nothing shows yet."),
            Stage::FirstSprouts => format!("The first sprouts of {what} are up."),
            Stage::FirstGrowth | Stage::SecondGrowth => format!("It grows well: {what}."),
            Stage::SecondSprouts | Stage::ThirdSprouts => format!("New sprouts: {what}."),
            Stage::FirstCrystal | Stage::LastCrystal => {
                format!("Growing {what}. It could use a crystal now.")
            }
            Stage::Budding => format!("Almost ripe: {what}."),
            Stage::Ripe => format!("Ripe: {what}. Time to harvest."),
            Stage::Wilted => "The plant has wilted.".into(),
        }
    }
    /// What to do about it.
    pub fn plain_time_left(&self, now: u64) -> Option<u64> {
        (!matches!(self.stage, Stage::Ripe | Stage::Wilted)).then(|| self.until.saturating_sub(now))
    }
    pub fn encode(&self) -> [u8; POT_SIZE] {
        let mut b = [0; POT_SIZE];
        b[0] = self.plant as u8;
        b[1] = self.stage as u8;
        b[2..4].copy_from_slice(&self.crystals);
        b[4] = self.strength;
        b[5] = u8::from(self.fed);
        b[6] = u8::from(self.examined);
        b[7..].copy_from_slice(&self.until.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8; POT_SIZE]) -> Result<Self, String> {
        let bad = || "Invalid flowerpot.".to_owned();
        let pot = Self {
            plant: *Plant::ALL
                .get(usize::from(b[0]).wrapping_sub(1))
                .ok_or_else(bad)?,
            stage: *Stage::ALL.get(usize::from(b[1])).ok_or_else(bad)?,
            crystals: [b[2], b[3]],
            strength: b[4],
            fed: b[5] == 1,
            examined: b[6] == 1,
            until: u64::from_le_bytes(b[7..].try_into().unwrap()),
        };
        if pot.crystals.iter().any(|c| *c > 8)
            || pot.strength > MAX_STRENGTH
            || b[5] > 1
            || b[6] > 1
        {
            return Err(bad());
        }
        Ok(pot)
    }
}

/// The element (1 fire to 8 dark) of an elemental crystal.
pub fn crystal_element(item: u16) -> Option<u8> {
    let n = item.checked_sub(FIRE_CRYSTAL)?;
    (n < 8).then_some(n as u8 + 1)
}

/// One possible yield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Yield {
    pub item: u16,
    pub least: u16,
    pub most: u16,
    pub weight: u16,
}

/// The yield `power` falls on: the weights stand one after another, and the
/// place within its weight says how many.
fn pick(yields: &[Yield], power: i32) -> Option<(u16, u16)> {
    let mut end = 0;
    let mut found = *yields.last()?;
    for y in yields {
        end += i32::from(y.weight);
        if power < end {
            found = *y;
            break;
        }
    }
    let share = (power - (end - i32::from(found.weight))) as f32 / f32::from(found.weight);
    let span = found.most - found.least;
    let more = (share.max(0.) * f32::from(span + 1)) as u16;
    Some((found.item, found.least + more.min(span)))
}

/// Seed kind, last crystal, first crystal.
type Key = (u8, u8, u8);

/// Whether the engine carries `item` at all.
pub fn carried(item: u16) -> bool {
    crate::crafting::item(item).is_some() || crate::inventory::Item::decode(u32::from(item)).is_ok()
}

fn table() -> &'static HashMap<Key, Vec<Yield>> {
    static TABLE: LazyLock<HashMap<Key, Vec<Yield>>> = LazyLock::new(|| {
        let mut table = parse(SOURCE).expect("gardening.tsv");
        // ENGINE: a yield the engine has no item for is passed over (the
        // others keep their weights).
        for yields in table.values_mut() {
            yields.retain(|y| carried(y.item));
        }
        table
    });
    &TABLE
}

fn parse(text: &str) -> Result<HashMap<Key, Vec<Yield>>, String> {
    let mut out = HashMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let bad = || format!("Bad gardening row: {line}");
        let [seed, last, first, rest] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        let n = |s: &str| s.parse::<u8>().map_err(|_| bad());
        let key = (n(seed)?, n(last)?, n(first)?);
        let yields = rest
            .split(' ')
            .map(|y| {
                let mut f = y.split([':', '-']).map(|v| v.parse::<u16>());
                let mut next = || f.next().and_then(Result::ok).ok_or_else(bad);
                let y = Yield {
                    item: next()?,
                    least: next()?,
                    most: next()?,
                    weight: next()?,
                };
                (y.least > 0 && y.least <= y.most && y.weight > 0)
                    .then_some(y)
                    .ok_or_else(bad)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !(1..=8).contains(&key.0) || key.1 > 8 || key.2 > 8 || out.insert(key, yields).is_some()
        {
            return Err(bad());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plant_yields_something_under_every_crystal() {
        for plant in Plant::ALL {
            for last in 0..=8 {
                for first in 0..=if plant.tree() { 8 } else { 0 } {
                    for strength in [0, 16, MAX_STRENGTH] {
                        let mut pot = Pot::sow(plant, u64::from(strength), 0);
                        assert_eq!(pot.harvest(), None);
                        pot.stage = Stage::Ripe;
                        pot.crystals = [first, last];
                        let (item, count) = pot.harvest().unwrap_or_else(|| panic!("{pot:?}"));
                        assert!(carried(item) && count > 0, "{pot:?}");
                    }
                }
            }
        }
        for (key, yields) in parse(SOURCE).unwrap() {
            assert!(key.2 == 0 || Plant::ALL[usize::from(key.0) - 1].tree());
            assert!(!yields.is_empty());
        }
    }

    #[test]
    fn a_looked_after_plant_ripens_and_a_forgotten_one_wilts() {
        let day = DAY_TICKS;
        // Grain: sown 1, sprouts 2, growth 6, then its crystal.
        let mut pot = Pot::sow(Plant::Grain, 5, 1000);
        pot.grow(1000 + 9 * day - 1);
        assert_eq!(pot.stage, Stage::SecondGrowth);
        assert!(!pot.feed(4096, 0));
        pot.grow(1000 + 9 * day);
        assert_eq!(pot.stage, Stage::LastCrystal);
        assert!(!pot.feed(572, 0), "not a crystal");
        let mut fed = pot;
        let now = 1000 + 10 * day;
        assert!(fed.feed(4099, now));
        assert_eq!(fed.crystals, [0, 4]);
        fed.grow(now + 60 * day);
        assert_eq!(fed.stage, Stage::Ripe);
        assert_eq!(fed.plain_time_left(now), None);
        // Left alone through the 62 days of its crystal stage it wilts...
        let mut left = pot;
        left.grow(1000 + 200 * day);
        assert_eq!(left.stage, Stage::Wilted);
        assert_eq!(left.harvest(), None);
        // ... and looked at once it ripens without one.
        pot.examine();
        pot.grow(1000 + 200 * day);
        assert_eq!(pot.stage, Stage::Ripe);
        // A tree waits for two crystals.
        let mut tree = Pot::sow(Plant::Fruit, 0, 0);
        tree.grow(30 * day);
        assert_eq!(tree.stage, Stage::FirstCrystal);
        assert!(tree.feed(4096, 30 * day));
        tree.grow((30 + 18 + 14) * day);
        assert_eq!(tree.stage, Stage::LastCrystal);
        assert!(tree.feed(4103, 62 * day));
        assert_eq!(tree.crystals, [1, 8]);
    }

    #[test]
    fn a_pot_round_trips() {
        for plant in Plant::ALL {
            let mut pot = Pot::sow(plant, 77, 12_345);
            pot.examine();
            pot.grow(12_345 + 20 * DAY_TICKS);
            assert_eq!(Pot::decode(&pot.encode()).unwrap(), pot);
        }
        for (at, value) in [(0, 0), (0, 9), (1, 11), (2, 9), (4, 33), (5, 2)] {
            let mut b = Pot::sow(Plant::Herb, 1, 1).encode();
            b[at] = value;
            assert!(Pot::decode(&b).is_err(), "{at}");
        }
    }

    #[test]
    fn the_place_in_a_weight_says_how_many() {
        let y = |item, least, most, weight| Yield {
            item,
            least,
            most,
            weight,
        };
        let row = [y(1, 4, 8, 50), y(2, 1, 1, 50)];
        assert_eq!(pick(&row, 0), Some((1, 4)));
        assert_eq!(pick(&row, 10), Some((1, 5)));
        assert_eq!(pick(&row, 49), Some((1, 8)));
        assert_eq!(pick(&row, 50), Some((2, 1)));
        assert_eq!(pick(&row, 200), Some((2, 1)));
        assert_eq!(pick(&[], 1), None);
    }
}
