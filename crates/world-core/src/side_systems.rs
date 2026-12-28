//! The side systems of the field and the towns that LandSandBoat has and
//! the engine had not: Treasure Caskets ([`caskets`]), chocobo digging
//! ([`digging`]), the abjuration and upgrade trades ([`armor_trades`]).
//! Their data are LandSandBoat's (`content/lsb/*.tsv`, one table each); its
//! scripts were read as a behaviour reference, no code copied.
//!
//! **What is kept** ([`Record`]) rides beside the save in one sidecar
//! (`world_host::side_systems`, `<file>.sides`): sections by tag, each with
//! its length, so a later build adds one without touching the others and an
//! unknown one is passed over. No sidecar is the empty record.
//!
//! **Menus.** ENGINE-AUTHORED: what the original does with an event menu or
//! a trade window is a menu of the warp-site kind here
//! (`authority::side`): the rows are what the person or object can do now.
pub mod appraisal;
pub mod armor_trades;
pub mod beastman_treasure;
pub mod caskets;
pub mod charts;
pub mod clamming;
pub mod curio;
pub mod digging;
pub mod domain;
pub mod garrison;
pub mod guild_points;
pub mod porter;
pub mod strange_apparatus;
pub mod valor;

use crate::owned_text::Line;

/// The table rows of a `content/lsb` source: the fields by tab.
fn rows(source: &'static str) -> impl Iterator<Item = (usize, Vec<&'static str>)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| (n + 1, l.split('\t').collect()))
}

/// A number of a table row.
fn num<T: std::str::FromStr>(table: &str, line: usize, field: &str) -> Result<T, String> {
    field
        .parse()
        .map_err(|_| format!("{table} line {line}: {field:?}"))
}

/// An owned entity id of `zone` in hex.
fn entity(table: &str, line: usize, zone: u16, field: &str) -> Result<u32, String> {
    u32::from_str_radix(field, 16)
        .ok()
        .filter(|id| id >> 24 == 1 && (id >> 12) & 0xfff == u32::from(zone))
        .ok_or_else(|| format!("{table} line {line}: {field:?} is not of zone {zone}"))
}

/// An item's name for a menu or the log.
pub fn item_name(id: u16) -> String {
    if crate::helm::known_item(id) {
        crate::helm::item_name(id)
    } else {
        crate::temporary_items::item(id).map_or_else(|| format!("item {id}"), |i| i.name.into())
    }
}

/// One line of the log: an owned line with its numbers where the install
/// gives it, else the engine's words, whose `{0}`..`{3}` are the numbers and
/// `{item0}`..`{item3}` the items of those numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub owned: Option<&'static Line>,
    pub engine: &'static str,
    pub n: [i32; 4],
}

impl Event {
    pub const fn new(engine: &'static str, n: [i32; 4]) -> Self {
        Self {
            owned: None,
            engine,
            n,
        }
    }
    pub const fn owned(line: &'static Line, engine: &'static str, n: [i32; 4]) -> Self {
        Self {
            owned: Some(line),
            engine,
            n,
        }
    }
    pub fn line(self) -> String {
        let owned = self
            .owned
            .and_then(|l| crate::owned_text::line(*l, &crate::owned_text::Fill::numbers(&self.n)));
        owned.unwrap_or_else(|| {
            let mut out = self.engine.to_owned();
            for (i, v) in self.n.iter().enumerate() {
                let item = format!("{{item{i}}}");
                if out.contains(&item) {
                    let name = u16::try_from(*v).map_or_else(|_| String::new(), item_name);
                    out = out.replace(&item, &name);
                }
                out = out.replace(&format!("{{{i}}}"), &v.to_string());
            }
            out
        })
    }
}

/// A Vana'diel day of the world clock.
pub fn day(ticks: u64) -> u32 {
    (ticks / (crate::clock::TICKS_PER_MINUTE * 1440)) as u32
}

/// What a character keeps of the side systems.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub dig: digging::Skill,
    pub coins: armor_trades::Coins,
    pub clams: clamming::Kit,
    pub tabs: valor::Tabs,
    pub guild: guild_points::Points,
    pub slips: porter::Slips,
    /// Peddlestox's treasure hunts.
    pub hunts: beastman_treasure::Hunts,
    /// The last Garrison and what it still owes.
    pub garrison: garrison::Kept,
    /// Which Strange Apparatus know the character.
    pub apparatus: strange_apparatus::Known,
    /// Where the unappraised items held came from.
    pub origins: appraisal::Origins,
    /// Domain points.
    pub domain: u32,
    /// Zeni, pictures and Sanraku's seals (`crate::znm`).
    pub znm: crate::znm::Purse,
    /// The key items that open a battlefield (`crate::enm`).
    pub enm: crate::enm::Held,
}

/// The most bytes a record takes.
pub const MAX_BYTES: usize = 1 << 16;

impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// The sections in use: tag, length (u16), bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut section = |tag: u8, bytes: Vec<u8>| {
            out.push(tag);
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
        };
        if self.dig != Default::default() {
            section(1, self.dig.encode());
        }
        if self.coins != Default::default() {
            section(2, self.coins.encode());
        }
        if self.clams != Default::default() {
            section(3, self.clams.encode());
        }
        if self.tabs != Default::default() {
            section(4, self.tabs.encode());
        }
        if self.guild != Default::default() {
            section(5, self.guild.encode());
        }
        if self.slips != Default::default() {
            section(6, self.slips.encode());
        }
        if self.hunts != Default::default() {
            section(7, self.hunts.encode());
        }
        if self.garrison != Default::default() {
            section(8, self.garrison.encode());
        }
        if self.apparatus != Default::default() {
            section(9, self.apparatus.encode());
        }
        if self.origins != Default::default() {
            section(10, self.origins.encode());
        }
        if self.domain != 0 {
            section(11, domain::encode(self.domain));
        }
        if self.znm != Default::default() {
            section(40, self.znm.encode());
        }
        if self.enm != Default::default() {
            section(41, self.enm.encode().to_vec());
        }
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err("side systems record extent".into());
        }
        let mut out = Self::default();
        let (mut at, mut last) = (0, 0u8);
        while at < bytes.len() {
            let head = bytes.get(at..at + 3).ok_or("side systems section head")?;
            let size = usize::from(u16::from_le_bytes([head[1], head[2]]));
            let body = bytes
                .get(at + 3..at + 3 + size)
                .ok_or("side systems section extent")?;
            if head[0] <= last {
                return Err("side systems section order".into());
            }
            last = head[0];
            match head[0] {
                1 => out.dig = digging::Skill::decode(body)?,
                2 => out.coins = armor_trades::Coins::decode(body)?,
                3 => out.clams = clamming::Kit::decode(body)?,
                4 => out.tabs = valor::Tabs::decode(body)?,
                5 => out.guild = guild_points::Points::decode(body)?,
                6 => out.slips = porter::Slips::decode(body)?,
                7 => out.hunts = beastman_treasure::Hunts::decode(body)?,
                8 => out.garrison = garrison::Kept::decode(body)?,
                9 => out.apparatus = strange_apparatus::Known::decode(body)?,
                10 => out.origins = appraisal::Origins::decode(body)?,
                11 => out.domain = domain::decode(body)?,
                40 => out.znm = crate::znm::Purse::decode(body)?,
                41 => out.enm = crate::enm::Held::decode(body)?,
                // A later build's section.
                _ => {}
            }
            at += 3 + size;
        }
        out.validate()?;
        Ok(out)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.dig.validate()?;
        self.clams.validate()?;
        self.tabs.validate()?;
        self.guild.validate()?;
        self.slips.validate()?;
        self.hunts.validate()?;
        self.garrison.validate()?;
        self.znm.validate()?;
        self.coins.validate()
    }
}

/// The session's part, never saved.
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub caskets: caskets::Field,
    pub digging: digging::Session,
    /// The tick the next clamming dig may be at.
    pub clam_at: u64,
    pub valor: valor::Stay,
    /// The storage slip looked at (`porter`).
    pub slip: Option<u8>,
    /// The kind of goods a Curio Vendor Moogle shows (`None`: the kinds).
    pub curio: Option<curio::Kind>,
    /// The arena a story gate leads to next (`crate::enm::GATES`).
    pub arena: Option<u16>,
    pub garrison: Option<garrison::Run>,
    pub chart: Option<charts::Run>,
}

/// Every table parses (the start-up check).
pub fn validate() -> Result<(), String> {
    caskets::parse(caskets::SOURCE)?;
    curio::parse(curio::SOURCE)?;
    clamming::parse(clamming::SOURCE)?;
    digging::parse(digging::SOURCE)?;
    armor_trades::parse(armor_trades::SOURCE)?;
    guild_points::parse(guild_points::SOURCE)?;
    porter::parse(porter::SOURCE)?;
    beastman_treasure::parse(beastman_treasure::SOURCE)?;
    garrison::parse(garrison::SOURCE)?;
    appraisal::parse(appraisal::SOURCE)?;
    charts::parse(charts::SOURCE)?;
    strange_apparatus::parse(strange_apparatus::SOURCE)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_parse() {
        validate().unwrap();
    }

    #[test]
    fn a_record_round_trips_and_passes_over_a_later_section() {
        assert!(Record::decode(&[]).unwrap().is_default());
        let mut r = Record::default();
        r.dig.gain(true);
        r.coins.stored = 40;
        r.coins.pending = Some((3, 77));
        let mut bytes = r.encode();
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        bytes.extend_from_slice(&[200, 2, 0, 9, 9]);
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        bytes.pop();
        assert!(Record::decode(&bytes).is_err());
    }

    #[test]
    fn an_event_fills_its_numbers_and_items() {
        let e = Event::new("{0} and {item1}", [7, 4112, 0, 0]);
        assert_eq!(e.line(), format!("7 and {}", item_name(4112)));
    }
}
