//! Zone weather schedule (re725; moved from the viewer in re764).
//!
//! **Engine-authored policy.** The original client receives the weather
//! from the server; this offline engine has none, so it rolls its own.
//! Which weathers an area has is the set of weather folders its owned zone
//! file defines (`content/weather/zone-weather.tsv`, folder tags only); how
//! often each comes up ([`BASE_WEIGHTS`]) and the slot length are authored.
//! The weather is a pure function of the area and the saved world clock
//! (never stored), so Continue shows the same weather. The viewer presents
//! it (`viewer::zone_weather`); from re764 the authority reads the same
//! function for the field monsters that come out only in their element's
//! weather (LandSandBoat's weather elementals, `field_spawns::dormant`).
use std::collections::BTreeMap;

/// The client's weather folder tags in weather-id order (the
/// `formats::weather::TAGS` list, repeated so the authority needs no format
/// reader; a test keeps the two equal).
pub const TAGS: [[u8; 4]; 20] = [
    *b"fine", *b"suny", *b"clod", *b"mist", *b"dryw", *b"heat", *b"rain", *b"squl", *b"dust",
    *b"sand", *b"wind", *b"stom", *b"snow", *b"bliz", *b"thdr", *b"bolt", *b"aura", *b"ligt",
    *b"fogd", *b"dark",
];

/// One weather slot: 3 Vana'diel hours (7.2 real minutes at 60 Hz).
pub const SLOT_TICKS: u64 = 3 * 60 * 144;
/// The first 30 game minutes of a slot blend from the previous weather.
pub const BLEND_TICKS: u64 = 30 * 144;

/// The engine-authored base weight of each weather (TAGS order): clear
/// skies dominate, storms are rare. A table row may override a weight.
pub const BASE_WEIGHTS: [([u8; 4], u16); 20] = [
    (*b"fine", 24),
    (*b"suny", 30),
    (*b"clod", 20),
    (*b"mist", 7),
    (*b"dryw", 7),
    (*b"heat", 4),
    (*b"rain", 13),
    (*b"squl", 4),
    (*b"dust", 7),
    (*b"sand", 5),
    (*b"wind", 9),
    (*b"stom", 3),
    (*b"snow", 15),
    (*b"bliz", 5),
    (*b"thdr", 5),
    (*b"bolt", 3),
    (*b"aura", 3),
    (*b"ligt", 3),
    (*b"fogd", 5),
    (*b"dark", 10),
];

pub const TABLE: &str = include_str!("../content/weather/zone-weather.tsv");

/// The weather id (index into `formats::weather::TAGS`) of a tag.
pub fn id_of(tag: &[u8]) -> Option<u8> {
    TAGS.iter().position(|t| t == tag).map(|i| i as u8)
}

/// The tag name of a weather id.
pub fn name(id: u8) -> &'static str {
    TAGS.get(usize::from(id))
        .and_then(|t| std::str::from_utf8(t).ok())
        .unwrap_or("?")
}

/// Per-area weathers and weights.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Table {
    areas: BTreeMap<u16, Vec<(u8, u16)>>,
}

/// Parse a `FFXI_ZONE_WEATHER_V1` table.
pub fn parse(text: &str) -> Result<Table, String> {
    let mut table = Table::default();
    let mut header = false;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim_end();
        if line.trim().is_empty() {
            if raw.trim() == "# FFXI_ZONE_WEATHER_V1" {
                header = true;
            }
            continue;
        }
        let (area, tags) = line
            .split_once('\t')
            .ok_or_else(|| format!("line {}: expected area<TAB>tags", n + 1))?;
        let area: u16 = area
            .trim()
            .parse()
            .map_err(|_| format!("line {}: bad area {area:?}", n + 1))?;
        let mut weathers = Vec::new();
        for item in tags.split_whitespace() {
            let (tag, weight) = match item.split_once(':') {
                Some((tag, w)) => (
                    tag,
                    Some(
                        w.parse::<u16>()
                            .map_err(|_| format!("line {}: bad weight in {item}", n + 1))?,
                    ),
                ),
                None => (item, None),
            };
            let id = id_of(tag.as_bytes())
                .ok_or_else(|| format!("line {}: unknown weather {tag}", n + 1))?;
            let weight = weight.unwrap_or(BASE_WEIGHTS[usize::from(id)].1);
            if weathers.iter().any(|(w, _)| *w == id) {
                return Err(format!("line {}: {tag} listed twice", n + 1));
            }
            if weight > 0 {
                weathers.push((id, weight));
            }
        }
        if weathers.is_empty() {
            return Err(format!("line {}: area {area} has no weather", n + 1));
        }
        if table.areas.insert(area, weathers).is_some() {
            return Err(format!("line {}: area {area} listed twice", n + 1));
        }
    }
    if !header {
        return Err("not a FFXI_ZONE_WEATHER_V1 table".into());
    }
    Ok(table)
}

/// The built-in table (`content/weather/zone-weather.tsv`).
pub fn table() -> &'static Table {
    static TABLE_CELL: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE_CELL.get_or_init(|| parse(TABLE).expect("built-in zone weather table"))
}

/// splitmix64 finalizer (shared with the viewer's wind and lightning).
pub fn mix(mut x: u64) -> u64 {
    // splitmix64 finalizer.
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Table {
    pub fn weathers(&self, area: u16) -> Option<&[(u8, u16)]> {
        self.areas.get(&area).map(Vec::as_slice)
    }
    pub fn len(&self) -> usize {
        self.areas.len()
    }
    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }
    /// Whether the area shows open sky (it has a weather other than the
    /// indoor darkness/glare/aura sets).
    pub fn outdoor(&self, area: u16) -> bool {
        self.weathers(area)
            .is_some_and(|w| w.iter().any(|(id, _)| !matches!(*id, 16 | 17 | 19)))
    }
    /// The weather of `area` in slot `slot`: a weighted pick from a hash of
    /// both. Deterministic.
    pub fn pick(&self, area: u16, slot: u64) -> Option<u8> {
        let weathers = self.weathers(area)?;
        let total: u64 = weathers.iter().map(|(_, w)| u64::from(*w)).sum();
        let mut roll = mix(u64::from(area) << 48 ^ slot ^ 0x5745_4154_4845_5231) % total;
        for (id, w) in weathers {
            if roll < u64::from(*w) {
                return Some(*id);
            }
            roll -= u64::from(*w);
        }
        weathers.last().map(|(id, _)| *id)
    }
    /// re764: the weather id of `area` at host tick `tick` (the saved
    /// world clock): its slot's pick.
    pub fn id_at(&self, area: u16, tick: u64) -> Option<u8> {
        self.pick(area, tick / SLOT_TICKS)
    }
    /// A digest of the table (binds the Classic presenter's normal stamp).
    pub fn digest(&self) -> u64 {
        let mut h = 0x5a4f_4e45_5754_4852u64;
        for (area, weathers) in &self.areas {
            h = mix(h ^ u64::from(*area));
            for (id, w) in weathers {
                h = mix(h ^ (u64::from(*id) << 16 | u64::from(*w)));
            }
        }
        h
    }
}

/// re764: the element a weather id brings (the original game's pairing:
/// hot spell and heat wave fire, snow and blizzards ice, wind and gales
/// wind, dust and sand storms earth, thunder and thunderstorms thunder,
/// rain and squalls water, auroras and stellar glare light, gloom and
/// darkness dark), as an index of [`crate::lsb_mobs::ELEMENTS`]; `None` for
/// clear, sunny, cloudy and misty weather.
pub fn element(id: u8) -> Option<u8> {
    match TAGS.get(usize::from(id))? {
        b"dryw" | b"heat" => Some(0),
        b"snow" | b"bliz" => Some(1),
        b"wind" | b"stom" => Some(2),
        b"dust" | b"sand" => Some(3),
        b"thdr" | b"bolt" => Some(4),
        b"rain" | b"squl" => Some(5),
        b"aura" | b"ligt" => Some(6),
        b"fogd" | b"dark" => Some(7),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_the_format_readers() {
        assert_eq!(TAGS, formats::weather::TAGS);
    }

    #[test]
    fn weather_elements_pair_with_the_elementals() {
        let e = |t: &[u8]| {
            element(id_of(t).unwrap()).map(|i| crate::lsb_mobs::ELEMENTS[usize::from(i)])
        };
        assert_eq!(e(b"rain"), Some("water"));
        assert_eq!(e(b"thdr"), Some("thunder"));
        assert_eq!(e(b"heat"), Some("fire"));
        assert_eq!(e(b"wind"), Some("wind"));
        assert_eq!(e(b"suny"), None);
        assert_eq!(e(b"mist"), None);
        let t = table();
        for slot in 0..50 {
            assert_eq!(t.id_at(82, slot * SLOT_TICKS + 5), t.pick(82, slot));
        }
    }
}
